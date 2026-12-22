//! A sequence of scripts stopped by its budget is counted, and said even once the report is full
//! (ADR 3469).
//!
//! ISO 32000-2 §12.7.3, Table 224's `/CO`: "the order in which the document's fields are
//! recalculated". ADR 1603 holds a commit's walk of it to a time budget; the stop is the reason
//! the values after it are what they are, so the report's cap may not hide it, and a caller that
//! holds a figure to the bytes needs the count.

#![expect(
    clippy::expect_used,
    reason = "test code: an explanatory panic is the intended failure"
)]

use std::fmt::Write as _;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pdf_model::view::{
    Entered, MIN_PERIOD, ScriptEdit, ScriptEvent, ScriptResult, ScriptRunner, ScriptSite, ViewState,
};
use pdf_syntax::Document;

/// Calculated fields in the fixture: more than the report keeps (256 sentences), so that one
/// commit's walk fills it with each field's "not run" sentence.
const CALCULATED: usize = 300;

/// One page: the text field `In` (object 4), then `CALCULATED` text fields `C0`… each with a `/C`
/// script that is not one call of the library, all of them in `/CO`.
fn form() -> Document {
    let first = 5_usize;
    let calculated: Vec<usize> = (first..first + CALCULATED).collect();
    let references = |ids: &[usize]| {
        ids.iter().fold(String::new(), |mut out, id| {
            let _ = write!(out, "{id} 0 R ");
            out
        })
    };
    let mut fields = vec![4_usize];
    fields.extend(&calculated);
    let mut bodies = vec![
        format!(
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [{}] /CO [{}] >> >>",
            references(&fields),
            references(&calculated)
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 612 792] >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /Annots [{}] >>",
            references(&fields)
        ),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (In) /Rect [10 10 100 30] /F 4 /P 3 0 R \
         /DA (/Helv 10 Tf 0 g) >>"
            .to_owned(),
    ];
    for (index, _) in calculated.iter().enumerate() {
        bodies.push(format!(
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (C{index}) /Rect [10 40 100 60] /F 4 \
             /P 3 0 R /DA (/Helv 10 Tf 0 g) /AA << /C << /S /JavaScript \
             /JS (event.value = 1 + 1;) >> >> >>"
        ));
    }
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in bodies.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref_at = out.len();
    let size = bodies.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    Document::open(out.into_bytes()).expect("the fixture opens")
}

/// Types into `In` and commits it, which walks `/CO` with `In` as the source.
fn commit(view: &mut ViewState, document: &Document, text: &str) {
    assert_eq!(
        view.set_field(document, "In", &Entered::Text(text.to_owned())),
        1,
        "the text field takes the value"
    );
    view.commit_field(document, "In");
}

#[test]
fn a_walk_the_budget_stops_is_counted_and_said_past_a_full_report() {
    let document = form();
    let mut view = ViewState::of(&document);
    commit(&mut view, &document, "one");
    assert_eq!(
        view.sequences_stopped(),
        0,
        "the default second is not reached"
    );
    let full = view.script_reports().len();
    assert!(
        full >= 256,
        "{CALCULATED} unrun calculations fill the report: {full} sentence(s)"
    );

    view.hold_sequences_to(Duration::ZERO);
    commit(&mut view, &document, "two");
    assert_eq!(
        view.sequences_stopped(),
        1,
        "the zero budget stops the walk"
    );
    let stop = view
        .script_reports()
        .iter()
        .find(|sentence| sentence.starts_with("the calculation order was stopped at entry"))
        .expect("the stop is said although the report was full");
    assert!(stop.contains(&format!("of {CALCULATED}")), "{stop}");
}

/// One page whose open action is a script, which [`Slow`] answers by setting its timers.
fn opening() -> Document {
    let bodies = [
        "<< /Type /Catalog /Pages 2 0 R /OpenAction << /S /JavaScript /JS (go\\(\\);) >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 612 792] >>",
        "<< /Type /Page /Parent 2 0 R >>",
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in bodies.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref_at = out.len();
    let size = bodies.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    Document::open(out.into_bytes()).expect("the fixture opens")
}

/// A runner whose open action sets `count` intervals of [`MIN_PERIOD`], named `t0()`, `t1()`…,
/// and whose every timer run holds the thread for `cost`, as a script that runs to its budget does.
#[derive(Debug)]
struct Slow {
    count: u32,
    cost: Duration,
    ran: Mutex<Vec<String>>,
}

impl Slow {
    /// Every timer expression run so far, in order.
    fn runs(&self) -> Vec<String> {
        self.ran.lock().expect("no run panicked").clone()
    }
}

impl ScriptRunner for Slow {
    fn run(&self, event: &ScriptEvent<'_>) -> ScriptResult {
        let edits = match event.site {
            ScriptSite::OpenAction => (0..self.count)
                .map(|id| ScriptEdit::Timer {
                    id,
                    script: format!("t{id}()"),
                    period: MIN_PERIOD,
                    repeat: true,
                })
                .collect(),
            ScriptSite::Timer => {
                std::thread::sleep(self.cost);
                self.ran
                    .lock()
                    .expect("no run panicked")
                    .push(event.script.to_owned());
                Vec::new()
            }
            _ => Vec::new(),
        };
        ScriptResult {
            rc: true,
            value: None,
            change: None,
            edits,
            report: Vec::new(),
        }
    }
}

/// A view state over [`opening`] whose open sequence has set `count` intervals of `cost` each.
fn timed(document: &Document, count: u32, cost: Duration) -> (ViewState, Arc<Slow>) {
    let runner = Arc::new(Slow {
        count,
        cost,
        ran: Mutex::new(Vec::new()),
    });
    let mut view = ViewState::of(document);
    view.run_scripts_with(Some(runner.clone()));
    view.run_open_scripts(document, 0);
    (view, runner)
}

/// RFC 0008 section 6.8's sequence budget holds the timers due at one tick as it holds every other
/// sequence of scripts (ADR 3469): the tick stops once the budget is spent, says so, and the next
/// tick begins with the first timer this one did not reach, so no timer starves behind the others.
#[test]
fn the_timers_due_at_one_tick_are_held_to_the_sequence_budget() {
    let document = opening();
    let cost = Duration::from_millis(100);
    let (mut view, runner) = timed(&document, 64, cost);
    view.hold_sequences_to(Duration::from_millis(250));
    let began = Instant::now();
    view.run_timers(&document, MIN_PERIOD, 0);
    let spent = began.elapsed();
    assert!(
        spent < Duration::from_millis(250) + cost * 3,
        "one tick ran {} ms of timers",
        spent.as_millis()
    );
    assert_eq!(view.sequences_stopped(), 1, "the tick was stopped");
    assert!(
        view.script_reports()
            .iter()
            .any(|sentence| sentence.starts_with("the timers due at one tick were stopped")),
        "{:?}",
        view.script_reports()
    );
    let first = runner.runs().len();
    assert!(first < 64, "{first} of 64 timers ran in one tick");
    // What the tick cost is owed at half the window's time, so the host is asked to sleep twice
    // that before the timers run again, rather than to tick at once.
    let owed = view.timer_due().unwrap_or_default();
    assert!(
        u128::from(owed) >= spent.as_millis(),
        "the host may tick again after {owed} ms of a {} ms tick",
        spent.as_millis()
    );
    let ran_before = runner.runs().len();
    view.run_timers(&document, MIN_PERIOD, 0);
    assert_eq!(
        runner.runs().len(),
        ran_before,
        "no timer runs while their time is owed"
    );
    // A tick long enough to pay for what the first one cost, at the share timers may take.
    view.run_timers(&document, 1_000, 0);
    let ran = runner.runs();
    assert_eq!(
        ran.get(first).map(String::as_str),
        Some(format!("t{first}()").as_str()),
        "the next tick begins where this one stopped: {ran:?}"
    );
}

/// A timer whose runs each hold the window past what a timer's run may cost is let go after
/// three in a row, and said by name (ADR 1702's timers, under RFC 0008 section 6.8's budgets).
#[test]
fn a_timer_whose_runs_are_stopped_by_their_budget_is_let_go_and_said() {
    let document = opening();
    let (mut view, runner) = timed(&document, 1, Duration::from_millis(120));
    for _ in 0..3 {
        view.run_timers(&document, 10_000, 0);
    }
    assert_eq!(view.timer_due(), None, "the timer is let go");
    assert!(
        view.script_reports()
            .iter()
            .any(|sentence| sentence.contains("t0()") && sentence.contains("let go")),
        "{:?}",
        view.script_reports()
    );
    view.run_timers(&document, 10_000, 0);
    assert_eq!(runner.runs().len(), 3, "it does not run again");
}

/// Text fields in [`formatted`]'s fixture, each with a format script.
const FORMATTED: usize = 100;

/// One page of [`FORMATTED`] text fields `F0`…, each with a value and a `/F` script that is not
/// one call of the library, so that each runs through the runner.
fn formatted() -> Document {
    let first = 4_usize;
    let fields: Vec<usize> = (first..first + FORMATTED).collect();
    let references = fields.iter().fold(String::new(), |mut out, id| {
        let _ = write!(out, "{id} 0 R ");
        out
    });
    let mut bodies = vec![
        format!("<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [{references}] >> >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 612 792] >>".to_owned(),
        format!("<< /Type /Page /Parent 2 0 R /Annots [{references}] >>"),
    ];
    for index in 0..FORMATTED {
        bodies.push(format!(
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (F{index}) /V (v{index}) \
             /Rect [10 40 100 60] /F 4 /P 3 0 R /DA (/Helv 10 Tf 0 g) /AA << /F << /S \
             /JavaScript /JS (event.value = 'shown';) >> >> >>"
        ));
    }
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in bodies.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref_at = out.len();
    let size = bodies.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    Document::open(out.into_bytes()).expect("the fixture opens")
}

/// A runner whose every format run holds the thread for `cost` and shows `shown`, and which counts
/// the runs.
#[derive(Debug)]
struct SlowFormat {
    cost: Duration,
    ran: Mutex<usize>,
}

impl ScriptRunner for SlowFormat {
    fn run(&self, event: &ScriptEvent<'_>) -> ScriptResult {
        let value = if event.site == ScriptSite::Field(pdf_model::aform::Trigger::Format) {
            std::thread::sleep(self.cost);
            let mut ran = self.ran.lock().expect("no run panicked");
            *ran = ran.saturating_add(1);
            Some("shown".to_owned())
        } else {
            None
        };
        ScriptResult {
            rc: true,
            value,
            change: None,
            edits: Vec::new(),
            report: Vec::new(),
        }
    }
}

/// RFC 0008 section 6.5 formats every field whose value changed, and ADR 3469 holds every
/// sequence of scripts to the sequence budget: the format walk a runner's arrival starts stops
/// once the budget is spent, says so, and leaves the fields it did not reach to the next walk,
/// which formats them (review 2483's J02, ADR 4390).
#[test]
fn the_format_walk_is_held_to_the_sequence_budget() {
    let document = formatted();
    let cost = Duration::from_millis(50);
    let runner = Arc::new(SlowFormat {
        cost,
        ran: Mutex::new(0),
    });
    let mut view = ViewState::of(&document);
    view.run_scripts_with(Some(runner.clone()));
    view.hold_sequences_to(Duration::from_millis(250));
    let ran_before = *runner.ran.lock().expect("no run panicked");
    let began = Instant::now();
    view.recalculate_with_runner(&document);
    let spent = began.elapsed();
    let ran = *runner.ran.lock().expect("no run panicked") - ran_before;
    assert!(
        spent < Duration::from_millis(250) + cost * 3,
        "one format walk ran {} ms of formats ({ran} of {FORMATTED})",
        spent.as_millis()
    );
    assert!(
        ran < FORMATTED,
        "{ran} of {FORMATTED} formats ran in one walk"
    );
    assert_eq!(view.sequences_stopped(), 1, "the walk was stopped");
    assert!(
        view.script_reports()
            .iter()
            .any(|sentence| sentence.starts_with("the format walk was stopped")),
        "{:?}",
        view.script_reports()
    );
    // The next walks format what this one did not reach, a budget's worth at a time, and no field
    // this one formatted again: a field not reached keeps no display, and is formatted later.
    for _ in 0..FORMATTED {
        if *runner.ran.lock().expect("no run panicked") - ran_before >= FORMATTED {
            break;
        }
        view.recalculate_with_runner(&document);
    }
    assert_eq!(
        *runner.ran.lock().expect("no run panicked") - ran_before,
        FORMATTED,
        "every field is formatted once, by one walk or the next"
    );
}

/// A runner that answers the open action with the edits it holds.
#[derive(Debug)]
struct Asks(Vec<ScriptEdit>);

impl ScriptRunner for Asks {
    fn run(&self, event: &ScriptEvent<'_>) -> ScriptResult {
        ScriptResult {
            rc: true,
            value: None,
            change: None,
            edits: match event.site {
                ScriptSite::OpenAction => self.0.clone(),
                _ => Vec::new(),
            },
            report: Vec::new(),
        }
    }
}

/// The budget holds what a script leaves to be done as well as the script (RFC 0008 section 6.8,
/// ADR 9738), and a series of resets is one: ISO 32000-2 §12.7.6.3 sets each value to its default,
/// which a second reset finds done.
///
/// Under a budget of nothing the first run of edits is applied and no other, whatever the
/// machine's load, so the count said is the count of runs: 4096 resets that are one leave the one
/// edit after them, and two resets with an edit between leave two.
#[test]
fn the_edits_a_script_leaves_are_held_to_the_budget_and_a_series_of_resets_is_one() {
    let reset = |name: &str| ScriptEdit::Reset {
        fields: (!name.is_empty())
            .then(|| name.to_owned())
            .into_iter()
            .collect(),
    };
    let other = ScriptEdit::ClearTimer { id: 0 };
    let mut series = vec![reset(""); 4096];
    series.push(other.clone());
    for (edits, unapplied) in [
        (series, "1 of the 4097 edits"),
        (
            vec![reset("a"), reset("b"), other.clone()],
            "1 of the 3 edits",
        ),
        (vec![reset("a"), other, reset("a")], "2 of the 3 edits"),
    ] {
        let document = opening();
        let mut view = ViewState::of(&document);
        view.run_scripts_with(Some(Arc::new(Asks(edits))));
        view.hold_sequences_to(Duration::ZERO);
        view.run_open_scripts(&document, 0);
        assert!(
            view.script_reports()
                .iter()
                .any(|sentence| sentence.starts_with(unapplied)),
            "{unapplied}: {:?}",
            view.script_reports()
        );
    }
}
