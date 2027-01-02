//! A job's settings and state carried between a broker and the worker that holds the job (ADR
//! 5254): the C ABI's job is driven one step at a time, each step taken in the worker under the
//! settings the broker holds, and what the step left — its stage, status, report, findings, question,
//! stop and package — sent back for the broker's readers to read.
//!
//! The encoding is the one `confined::wire` writes for the print system's calls: JSON headers, each
//! value by a word or a number of its own, read back strictly, so a frame that is not of its shape
//! is a [`WireError`] rather than a guess.

use std::io::{Read, Write};
use std::num::NonZeroU64;
use std::time::Duration;

use serde_json::{Value, json};

use super::{
    AnnotationAsked, Delivered, LayerAsked, Loss, Output, Prepared, PrintJob, Question,
    Restriction, Route, Scaling, Settings, Stage, Status, Stop, Tray, TrayAsked, Treatment,
    pages_per_sheet, paper_named, scaling_named, tray_named,
};
use crate::confined::wire::{
    WireError, bins_from, bins_to, number, shape, spooled_from, spooled_to, text, texts,
};
use crate::confined::{ConfinedError, Sent, Start};
use crate::system::PrintSystem;
use crate::{Duplex, Paper, Spooled};
use pdf_model::restriction::Operation;
use print_job::job::Level;

/// A step the broker asks the worker's job to take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    /// None: the state as it stands, which the broker reads once the document is opened.
    State,
    /// [`PrintJob::choose_printer`].
    Choose,
    /// [`PrintJob::prepare`].
    Prepare,
    /// [`PrintJob::answer`].
    Answer(bool),
    /// [`PrintJob::deliver`].
    Deliver,
    /// [`PrintJob::run`].
    Run,
}

impl Step {
    fn word(self) -> &'static str {
        match self {
            Self::State => "state",
            Self::Choose => "choose",
            Self::Prepare => "prepare",
            Self::Answer(_) => "answer",
            Self::Deliver => "deliver",
            Self::Run => "run",
        }
    }

    /// Whether a job at `stage` takes this step: the stages each step's own first line names.
    pub(crate) fn follows(self, stage: Stage) -> bool {
        match self {
            Self::State | Self::Choose => stage == Stage::Opened,
            Self::Prepare => matches!(stage, Stage::Opened | Stage::Chosen),
            Self::Answer(_) => stage == Stage::Asking,
            Self::Deliver => stage == Stage::Ready,
            Self::Run => !matches!(stage, Stage::Delivered | Stage::Stopped),
        }
    }
}

/// What a step answered, as the step's own method returns it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Outcome {
    /// A step whose success is `()`, or the state step.
    Done,
    /// [`PrintJob::prepare`]'s.
    Prepared(Prepared),
    /// [`PrintJob::deliver`]'s.
    Delivered(Delivered),
    /// [`PrintJob::run`]'s.
    Ran(Status),
}

/// The step's frame, with the broker's settings, which the worker's job takes before the step.
pub(crate) fn step_to(step: Step, settings: &Settings) -> Result<Value, WireError> {
    let yes = match step {
        Step::Answer(yes) => Some(yes),
        _ => None,
    };
    Ok(json!({ "step": step.word(), "yes": yes, "settings": settings_to(settings)? }))
}

/// The worker's half: `header`'s settings taken and its step taken, and the state the step left as
/// a header and a payload. `package_sent` is whether the package the job holds has crossed already;
/// it crosses once, with the first state that holds it.
///
/// # Errors
///
/// [`WireError::Shape`] where the frame is not a step.
pub(crate) fn take_step(
    job: &mut PrintJob,
    header: &Value,
    package_sent: &mut bool,
) -> Result<(Value, Vec<u8>), WireError> {
    job.settings = settings_from(&header["settings"])?;
    let result = match text(header, "step")? {
        "state" => Ok(Value::Null),
        "choose" => job.choose_printer().map(|()| Value::Null),
        "prepare" => job.prepare().map(|prepared| {
            json!(match prepared {
                Prepared::Ready => "ready",
                Prepared::Asking => "asking",
            })
        }),
        "answer" => {
            let yes = header["yes"].as_bool().ok_or_else(|| shape("the answer"))?;
            job.answer(yes).map(|()| Value::Null)
        }
        "deliver" => job.deliver().map(|delivered| match delivered {
            Delivered::Package => json!("package"),
            Delivered::Spooled(spooled) => json!({ "spooled": spooled_to(&spooled) }),
        }),
        "run" => Ok(json!(job.run().code())),
        _ => return Err(shape("the step")),
    };
    let result = match result {
        Ok(value) => json!({ "ok": value }),
        Err(stop) => json!({ "stop": stop_to(&stop) }),
    };
    let (package, payload) = match job.package() {
        Some(_) if *package_sent => (json!("kept"), Vec::new()),
        Some(bytes) => {
            *package_sent = true;
            (json!(true), bytes.to_vec())
        }
        None => (json!(false), Vec::new()),
    };
    let state = json!({
        "result": result,
        "stage": job.stage as u32,
        "status": job.record.status.code(),
        "lines": job.record.lines,
        "restrictions": job.record.restrictions.iter().map(restriction_to).collect::<Vec<_>>(),
        "losses": job.record.losses.iter().map(loss_to).collect::<Vec<_>>(),
        "question": job.question.as_ref().map(|question| json!({
            "restrictions": question.restrictions,
            "losses": question.losses.iter().map(loss_to).collect::<Vec<_>>(),
        })),
        "stop": job.stop.as_ref().map(stop_to),
        "spooled": job.spooled.as_ref().map(spooled_to),
        "report": job.report_json(),
        "package": package,
    });
    Ok((state, payload))
}

/// The state a step left, as the worker states it.
struct State {
    stage: Stage,
    status: Status,
    lines: Vec<String>,
    restrictions: Vec<Restriction>,
    losses: Vec<Loss>,
    question: Option<Question>,
    stop: Option<Stop>,
    spooled: Option<Spooled>,
}

impl State {
    fn from_json(state: &Value) -> Result<Self, WireError> {
        Ok(Self {
            stage: stage_from(&state["stage"])?,
            status: status_from(&state["status"])?,
            lines: texts(&state["lines"], "the report's lines")?,
            restrictions: list(&state["restrictions"], "the restrictions", restriction_from)?,
            losses: list(&state["losses"], "the losses", loss_from)?,
            question: match &state["question"] {
                Value::Null => None,
                question => Some(Question {
                    restrictions: texts(&question["restrictions"], "the question's restrictions")?,
                    losses: list(&question["losses"], "the question's losses", loss_from)?,
                }),
            },
            stop: match &state["stop"] {
                Value::Null => None,
                made => Some(stop_from(made)?),
            },
            spooled: match &state["spooled"] {
                Value::Null => None,
                spooled => Some(spooled_from(spooled)?),
            },
        })
    }

    /// Whether this is a state the job's own code leaves after `step` answered `outcome`: a step
    /// that went on reached its stage, one that did not stopped the job, and a job that goes on has
    /// neither a stop nor a stop's status. `package` is whether the job's package has crossed.
    fn is_one_a_step_leaves(
        &self,
        step: Step,
        outcome: &Result<Outcome, Stop>,
        package: bool,
    ) -> bool {
        let or_stopped = |stage| {
            if self.stop.is_some() {
                Stage::Stopped
            } else {
                stage
            }
        };
        let reached = match (outcome, step) {
            (Err(_), _) | (Ok(Outcome::Done), Step::Answer(false)) => Stage::Stopped,
            (Ok(Outcome::Prepared(Prepared::Ready)), _)
            | (Ok(Outcome::Done), Step::Answer(true)) => Stage::Ready,
            (Ok(Outcome::Prepared(Prepared::Asking)), _) => Stage::Asking,
            (Ok(Outcome::Delivered(_)), _) => Stage::Delivered,
            // `run` answers its status alone, and a document that does not open is the first state's.
            (Ok(Outcome::Ran(_)), _) => or_stopped(Stage::Delivered),
            (Ok(Outcome::Done), Step::Choose) => Stage::Chosen,
            (Ok(Outcome::Done), _) => or_stopped(Stage::Opened),
        };
        let goes_on = matches!(self.status, Status::Printed | Status::Warned);
        let stands = match &self.stop {
            None => goes_on && self.stage != Stage::Stopped,
            Some(made) => !goes_on && self.stage == Stage::Stopped && made.status == self.status,
        };
        let answered = match outcome {
            Err(made) => self.stop.as_ref() == Some(made),
            Ok(Outcome::Ran(status)) => *status == self.status,
            Ok(Outcome::Delivered(Delivered::Package)) => self.spooled.is_none(),
            Ok(Outcome::Delivered(Delivered::Spooled(spooled))) => {
                self.spooled.as_ref() == Some(spooled)
            }
            Ok(Outcome::Done | Outcome::Prepared(_)) => true,
        };
        let holds = match self.stage {
            Stage::Asking => package && self.question.is_some(),
            Stage::Ready | Stage::Delivered => package,
            Stage::Opened | Stage::Chosen | Stage::Stopped => true,
        };
        self.stage == reached && stands && answered && holds
    }

    /// Whether this says of the job what the print system answered, where it was `sent`; and, where
    /// it was not, that nothing was, a package handed to the caller being the one way a job is
    /// delivered without a queue.
    fn says_what_became_of_it(&self, sent: Option<&Sent>, to_queue: bool) -> bool {
        match sent {
            None => {
                self.spooled.is_none()
                    && self.status != Status::StillQueued
                    && !(to_queue && self.stage == Stage::Delivered)
            }
            Some(sent) => {
                sent.is_told_in(&self.lines)
                    && match sent.stop() {
                        None => {
                            self.stage == Stage::Delivered
                                && self.spooled.as_ref() == sent.spooled()
                        }
                        Some(stop) => self.stop.as_ref() == Some(&stop) && self.spooled.is_none(),
                    }
            }
        }
    }
}

/// The broker's half: the state a step left, taken into `job`'s readers, and what the step
/// answered — where it is a state the step can leave and says of the job what the print system said
/// (ADR 10687). Where it is not, `job` is untouched.
///
/// # Errors
///
/// [`ConfinedError::Wire`] where the frame is not a state, or its outcome is not the step's;
/// [`ConfinedError::Contradicted`] where it is not what became of the job.
pub(crate) fn take_state(
    job: &mut PrintJob,
    step: Step,
    state: &Value,
    payload: Vec<u8>,
) -> Result<Result<Outcome, Stop>, ConfinedError> {
    let Some(carried) = job.carried.as_mut() else {
        return Err(shape("a state of a job with no worker").into());
    };
    let left = State::from_json(state)?;
    let package = match &state["package"] {
        Value::Bool(true) => Some(payload),
        Value::Bool(false) => None,
        Value::String(word) if word == "kept" => carried.package.take(),
        _ => return Err(shape("the package").into()),
    };
    let outcome = outcome_from(step, &state["result"])?;
    let to_queue = job.settings.output == Output::Queue;
    if !left.is_one_a_step_leaves(step, &outcome, package.is_some())
        || !left.says_what_became_of_it(carried.worker.sent(), to_queue)
    {
        return Err(ConfinedError::Contradicted(format!(
            "after the step {:?} it states status {} and the stage {:?}, and {}",
            step.word(),
            left.status.code(),
            left.stage,
            carried.worker.policy().became()
        )));
    }
    if left.stage == Stage::Asking {
        carried.worker.wait_for_an_answer();
    }
    carried.package = package;
    carried.report = state["report"].clone();
    job.stage = left.stage;
    job.record.status = left.status;
    job.record.lines = match job
        .carried
        .as_ref()
        .and_then(|carried| carried.worker.sent())
    {
        Some(sent) => sent.after(left.lines),
        None => left.lines,
    };
    job.record.restrictions = left.restrictions;
    job.record.losses = left.losses;
    job.question = left.question;
    job.stop = left.stop;
    job.spooled = left.spooled;
    Ok(outcome)
}

/// What `step` answered, from the state's `result`.
fn outcome_from(step: Step, result: &Value) -> Result<Result<Outcome, Stop>, WireError> {
    if let Some(stop) = result.get("stop") {
        return Ok(Err(stop_from(stop)?));
    }
    let ok = result.get("ok").ok_or_else(|| shape("the step's result"))?;
    Ok(Ok(match (step, ok) {
        (Step::State | Step::Choose | Step::Answer(_), Value::Null) => Outcome::Done,
        (Step::Prepare, Value::String(word)) if word == "ready" => {
            Outcome::Prepared(Prepared::Ready)
        }
        (Step::Prepare, Value::String(word)) if word == "asking" => {
            Outcome::Prepared(Prepared::Asking)
        }
        (Step::Deliver, Value::String(word)) if word == "package" => {
            Outcome::Delivered(Delivered::Package)
        }
        (Step::Deliver, ok) if ok.get("spooled").is_some() => {
            Outcome::Delivered(Delivered::Spooled(spooled_from(&ok["spooled"])?))
        }
        (Step::Run, ok) => Outcome::Ran(status_from(ok)?),
        _ => return Err(shape("the step's result")),
    }))
}

fn list<T>(
    value: &Value,
    what: &str,
    each: impl Fn(&Value) -> Result<T, WireError>,
) -> Result<Vec<T>, WireError> {
    value
        .as_array()
        .ok_or_else(|| shape(what))?
        .iter()
        .map(each)
        .collect()
}

fn stop_to(stop: &Stop) -> Value {
    json!({ "status": stop.status.code(), "why": stop.why })
}

fn stop_from(value: &Value) -> Result<Stop, WireError> {
    Ok(Stop {
        status: status_from(&value["status"])?,
        why: text(value, "why")?.to_owned(),
    })
}

fn status_from(value: &Value) -> Result<Status, WireError> {
    Status::from_code(number(value, "a status")?).ok_or_else(|| shape("a status"))
}

fn stage_from(value: &Value) -> Result<Stage, WireError> {
    Ok(match number::<u32>(value, "the stage")? {
        0 => Stage::Opened,
        1 => Stage::Chosen,
        2 => Stage::Asking,
        3 => Stage::Ready,
        4 => Stage::Delivered,
        5 => Stage::Stopped,
        _ => return Err(shape("the stage")),
    })
}

fn loss_to(loss: &Loss) -> Value {
    json!({ "page": loss.page, "sentence": loss.sentence })
}

fn loss_from(value: &Value) -> Result<Loss, WireError> {
    Ok(Loss {
        page: number(&value["page"], "a loss's page")?,
        sentence: text(value, "sentence")?.to_owned(),
    })
}

fn restriction_to(restriction: &Restriction) -> Value {
    json!({
        "note": restriction.note,
        "treatment": match restriction.treatment {
            Treatment::Warned => "warned",
            Treatment::Asked => "asked",
            Treatment::Refused => "refused",
        },
    })
}

fn restriction_from(value: &Value) -> Result<Restriction, WireError> {
    Ok(Restriction {
        note: text(value, "note")?.to_owned(),
        treatment: match text(value, "treatment")? {
            "warned" => Treatment::Warned,
            "asked" => Treatment::Asked,
            "refused" => Treatment::Refused,
            _ => return Err(shape("a restriction's treatment")),
        },
    })
}

/// Every setting, each by the word or number RFC 0017 section 4.2's option takes where it has one.
fn settings_to(settings: &Settings) -> Result<Value, WireError> {
    let Settings {
        printer,
        copies,
        duplex,
        pages,
        paper,
        dpi,
        jpeg_passthrough,
        native_colour,
        context_colour_in_runs,
        tiled_brush_in_runs,
        tiled_paths_as_brushes,
        operations,
        losses,
        wait,
        output,
        interactive,
        max_spool,
        no_fallback,
        raster,
        route,
        scaling,
        per_sheet,
        collate,
        tray,
        paper_by_page,
        layers,
        hidden,
    } = settings;
    Ok(json!({
        "printer": printer,
        "copies": copies,
        "duplex": duplex.map(|duplex| match duplex {
            Duplex::Simplex => "simplex",
            Duplex::FlipShortEdge => "short-edge",
            Duplex::FlipLongEdge => "long-edge",
        }),
        "pages": pages,
        "paper": paper.map(paper_word),
        "dpi": dpi,
        "jpeg_passthrough": jpeg_passthrough,
        "native_colour": native_colour,
        "context_colour_in_runs": context_colour_in_runs,
        "tiled_brush_in_runs": tiled_brush_in_runs,
        "tiled_paths_as_brushes": tiled_paths_as_brushes,
        "operations": operations
            .iter()
            .map(|&(operation, level)| [operation.word(), level_word(level)])
            .collect::<Vec<_>>(),
        "losses": losses.map(level_word),
        "wait": wait.map(|wait| [wait.as_secs(), u64::from(wait.subsec_nanos())]),
        "output": match output {
            Output::Queue => "queue",
            Output::Package => "package",
        },
        "interactive": interactive,
        "max_spool": max_spool.map(NonZeroU64::get),
        "no_fallback": no_fallback,
        "raster": raster,
        "route": route.word(),
        "scaling": scaling.map(|scaling| match scaling {
            Scaling::ActualSize => "actual",
            Scaling::ShrinkToFit => "shrink",
            Scaling::FitToPage => "fit",
        }),
        "per_sheet": per_sheet.count(),
        "collate": collate,
        "tray": match tray {
            None => Value::Null,
            Some(TrayAsked::Queue(name)) => json!({ "queue": name }),
            Some(TrayAsked::Keyword(Tray::Offered(bin))) => {
                json!({ "offered": bins_to(std::slice::from_ref(bin)) })
            }
            Some(TrayAsked::Keyword(tray)) => json!({ "keyword": tray_word(tray)? }),
        },
        "paper_by_page": paper_by_page,
        "layers": layers
            .iter()
            .map(|layer| json!([layer.group.0, layer.group.1, layer.on]))
            .collect::<Vec<_>>(),
        "hidden": hidden
            .iter()
            .map(|one| json!([one.annotation.0, one.annotation.1, one.hidden]))
            .collect::<Vec<_>>(),
    }))
}

fn settings_from(value: &Value) -> Result<Settings, WireError> {
    let flag = |key: &str| value[key].as_bool().ok_or_else(|| shape(key));
    let max_spool = match &value["max_spool"] {
        Value::Null => None,
        bytes => Some(
            bytes
                .as_u64()
                .and_then(NonZeroU64::new)
                .ok_or_else(|| shape("max_spool"))?,
        ),
    };
    Ok(Settings {
        printer: named(value, "printer", |name| Some(name.to_owned()))?,
        copies: match &value["copies"] {
            Value::Null => None,
            copies => Some(number(copies, "copies")?),
        },
        duplex: named(value, "duplex", |word| match word {
            "simplex" => Some(Duplex::Simplex),
            "short-edge" => Some(Duplex::FlipShortEdge),
            "long-edge" => Some(Duplex::FlipLongEdge),
            _ => None,
        })?,
        pages: pages_from(&value["pages"])?,
        paper: named(value, "paper", paper_named)?,
        dpi: match &value["dpi"] {
            Value::Null => None,
            // Written from an `f32`, so the `f64` read back holds it exactly.
            #[expect(
                clippy::cast_possible_truncation,
                reason = "the number was an f32 when it was written, and is one again"
            )]
            dpi => Some(dpi.as_f64().ok_or_else(|| shape("dpi"))? as f32),
        },
        jpeg_passthrough: flag("jpeg_passthrough")?,
        native_colour: flag("native_colour")?,
        context_colour_in_runs: flag("context_colour_in_runs")?,
        tiled_brush_in_runs: flag("tiled_brush_in_runs")?,
        tiled_paths_as_brushes: flag("tiled_paths_as_brushes")?,
        operations: list(&value["operations"], "the operations", |pair| {
            match pair.as_array().map(Vec::as_slice) {
                Some([Value::String(operation), Value::String(level)]) => Ok((
                    Operation::named(operation).ok_or_else(|| shape("an operation"))?,
                    level_named(level).ok_or_else(|| shape("an operation's level"))?,
                )),
                _ => Err(shape("an operation and its level")),
            }
        })?,
        losses: named(value, "losses", level_named)?,
        wait: wait_from(&value["wait"])?,
        output: match text(value, "output")? {
            "queue" => Output::Queue,
            "package" => Output::Package,
            _ => return Err(shape("output")),
        },
        interactive: flag("interactive")?,
        max_spool,
        no_fallback: flag("no_fallback")?,
        raster: flag("raster")?,
        route: match text(value, "route")? {
            "xps" => Route::Xps,
            "gdi" => Route::Gdi,
            _ => return Err(shape("route")),
        },
        scaling: named(value, "scaling", scaling_named)?,
        per_sheet: pages_per_sheet(number(&value["per_sheet"], "per_sheet")?)
            .ok_or_else(|| shape("per_sheet"))?,
        collate: match &value["collate"] {
            Value::Null => None,
            collate => Some(collate.as_bool().ok_or_else(|| shape("collate"))?),
        },
        tray: tray_from(&value["tray"])?,
        paper_by_page: flag("paper_by_page")?,
        layers: list(&value["layers"], "the layers", |layer| {
            match layer.as_array().map(Vec::as_slice) {
                Some([number_of, generation, Value::Bool(on)]) => Ok(LayerAsked {
                    group: (
                        number(number_of, "a layer")?,
                        number(generation, "a layer's generation")?,
                    ),
                    on: *on,
                }),
                _ => Err(shape("a layer and its state")),
            }
        })?,
        hidden: list(&value["hidden"], "the annotations", |one| {
            match one.as_array().map(Vec::as_slice) {
                Some([number_of, generation, Value::Bool(hidden)]) => Ok(AnnotationAsked {
                    annotation: (
                        number(number_of, "an annotation")?,
                        number(generation, "an annotation's generation")?,
                    ),
                    hidden: *hidden,
                }),
                _ => Err(shape("an annotation and its state")),
            }
        })?,
    })
}

fn pages_from(value: &Value) -> Result<Option<Vec<(usize, usize)>>, WireError> {
    if value.is_null() {
        return Ok(None);
    }
    list(value, "the pages", |range| {
        match range.as_array().map(Vec::as_slice) {
            Some([first, last]) => Ok((
                number(first, "a page range")?,
                number(last, "a page range")?,
            )),
            _ => Err(shape("a page range")),
        }
    })
    .map(Some)
}

fn wait_from(value: &Value) -> Result<Option<Duration>, WireError> {
    match value.as_array().map(Vec::as_slice) {
        None if value.is_null() => Ok(None),
        Some([seconds, nanos]) => Ok(Some(Duration::new(
            seconds.as_u64().ok_or_else(|| shape("the wait"))?,
            number(nanos, "the wait")?,
        ))),
        _ => Err(shape("the wait")),
    }
}

fn tray_from(value: &Value) -> Result<Option<TrayAsked>, WireError> {
    if value.is_null() {
        return Ok(None);
    }
    Ok(Some(
        if let Some(name) = value.get("queue").and_then(Value::as_str) {
            TrayAsked::Queue(name.to_owned())
        } else if let Some(bins) = value.get("offered") {
            let [bin] = <[_; 1]>::try_from(bins_from(bins)?).map_err(|offered: Vec<_>| {
                WireError::Shape(format!(
                    "the tray names {} offered bins, where it names one",
                    offered.len()
                ))
            })?;
            TrayAsked::Keyword(Tray::Offered(bin))
        } else {
            TrayAsked::Keyword(
                tray_named(text(value, "keyword")?).ok_or_else(|| shape("the tray"))?,
            )
        },
    ))
}

/// `value[key]`, a word or null, read by `read`.
fn named<T>(
    value: &Value,
    key: &str,
    read: impl Fn(&str) -> Option<T>,
) -> Result<Option<T>, WireError> {
    match &value[key] {
        Value::Null => Ok(None),
        Value::String(word) => read(word).map(Some).ok_or_else(|| shape(key)),
        _ => Err(shape(key)),
    }
}

/// `--restrictions`' word for a level.
fn level_word(level: Level) -> &'static str {
    match level {
        Level::Off => "off",
        Level::Warn => "warn",
        Level::Ask => "ask",
        Level::On => "on",
    }
}

/// [`level_word`]'s level.
fn level_named(word: &str) -> Option<Level> {
    match word {
        "off" => Some(Level::Off),
        "warn" => Some(Level::Warn),
        "ask" => Some(Level::Ask),
        "on" => Some(Level::On),
        _ => None,
    }
}

fn paper_word(paper: Paper) -> &'static str {
    match paper {
        Paper::A3 => "a3",
        Paper::A4 => "a4",
        Paper::A5 => "a5",
        Paper::Letter => "letter",
        Paper::Legal => "legal",
        Paper::Tabloid => "tabloid",
    }
}

/// [`tray_named`]'s word for a keyword tray.
fn tray_word(tray: &Tray) -> Result<&'static str, WireError> {
    Ok(match tray {
        Tray::Auto => "auto",
        Tray::Manual => "manual",
        Tray::Cassette => "cassette",
        Tray::Tractor => "tractor",
        Tray::SheetFeeder => "sheet-feeder",
        Tray::Offered(_) => return Err(shape("a keyword tray")),
    })
}

/// The largest step frame the worker reads: a step and the settings, a few hundred bytes.
const STEP_LIMIT: u64 = 1 << 20;

/// The worker's half of a stepped job (`confined::stepped`): the job opened on the document its
/// broker sent, through `system`, and each
/// step the broker sends taken, until the broker's end of the pipe closes. `input` and `output`
/// are the same streams `system` speaks over — the process's standard input and output, which
/// every handle to reads and writes in order.
///
/// # Errors
///
/// [`WireError`] where a step does not read or a state is not written.
pub fn drive(
    system: Box<dyn PrintSystem>,
    start: &Start,
    document: Vec<u8>,
    input: &mut impl Read,
    output: &mut impl Write,
) -> Result<(), WireError> {
    let password = start.password.clone().map(viewer_core::Secret::from);
    let mut job = PrintJob::open_with(&start.name, document, password.as_ref(), system);
    let mut package_sent = false;
    while let Some(frame) = crate::confined::wire::read(input, STEP_LIMIT)? {
        let (state, payload) = take_step(&mut job, &frame.header, &mut package_sent)?;
        crate::confined::wire::write(output, &json!({ "state": state }), &payload)?;
    }
    Ok(())
}

/// What a confined job's broker holds that its in-process job holds elsewhere: the worker, the
/// package it sent, and the report it wrote.
pub(crate) struct Carried {
    pub(crate) worker: crate::confined::stepped::Stepped,
    pub(crate) package: Option<Vec<u8>>,
    pub(crate) report: Value,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::job::PagesPerSheet;

    /// Every setting a C caller can make crosses and reads back as itself.
    #[test]
    fn every_setting_crosses_and_reads_back_as_itself() {
        let settings = Settings {
            printer: Some("A queue".to_owned()),
            copies: Some(3),
            duplex: Some(Duplex::FlipShortEdge),
            pages: Some(vec![(1, 3), (7, 7)]),
            paper: Some(Paper::Letter),
            dpi: Some(312.5),
            jpeg_passthrough: true,
            native_colour: true,
            context_colour_in_runs: true,
            tiled_brush_in_runs: false,
            tiled_paths_as_brushes: true,
            operations: vec![
                (Operation::Print, Level::Off),
                (Operation::PrintFaithfully, Level::Warn),
                (Operation::Print, Level::On),
            ],
            losses: Some(Level::Ask),
            wait: Some(Duration::new(90, 250)),
            output: Output::Package,
            interactive: true,
            max_spool: NonZeroU64::new(1 << 33),
            no_fallback: true,
            raster: true,
            route: Route::Gdi,
            scaling: Some(Scaling::FitToPage),
            per_sheet: PagesPerSheet::Four,
            collate: Some(false),
            tray: Some(TrayAsked::Keyword(Tray::SheetFeeder)),
            paper_by_page: true,
            layers: vec![
                LayerAsked {
                    group: (12, 0),
                    on: false,
                },
                LayerAsked {
                    group: (70_000, 3),
                    on: true,
                },
            ],
            hidden: vec![AnnotationAsked {
                annotation: (70_001, 2),
                hidden: true,
            }],
        };
        let back =
            settings_from(&settings_to(&settings).expect("it is written")).expect("it reads back");
        assert_eq!(format!("{back:?}"), format!("{settings:?}"));
        let default = Settings::default();
        let back =
            settings_from(&settings_to(&default).expect("it is written")).expect("it reads back");
        assert_eq!(format!("{back:?}"), format!("{default:?}"));
    }

    /// A tray that offers other than one bin says how many it offered.
    #[test]
    fn a_tray_of_two_offered_bins_says_how_many() {
        let bin = json!({ "feature": "page", "namespace": "psk", "name": "Tray1",
            "written": "psk:Tray1", "display_name": null });
        let tray = json!({ "offered": [bin.clone(), bin] });
        let Err(WireError::Shape(sentence)) = tray_from(&tray) else {
            panic!("two bins are not a tray");
        };
        assert_eq!(
            sentence,
            "the tray names 2 offered bins, where it names one"
        );
    }

    /// A step frame that is not one is refused by name, and the job is not touched.
    #[test]
    fn a_frame_that_is_not_a_step_is_refused() {
        let mut job = PrintJob::open("none", Vec::new(), None);
        let mut sent = false;
        let header = json!({ "step": "fly", "settings": settings_to(&Settings::default()).expect("written") });
        assert!(take_step(&mut job, &header, &mut sent).is_err());
        assert!(take_step(&mut job, &json!({ "step": "run" }), &mut sent).is_err());
    }
}
