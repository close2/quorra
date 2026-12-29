//! What a confined print's worker may ask of its broker, step by step (ADR 10611).
//!
//! The worker reads the document, so a document may have taken it over; the broker holds it to
//! what the person asked for. What the broker holds is only what it knows itself: the settings the
//! person or the host gave, what the dialog and the question answered, and what was sent. Nothing a
//! worker says about its job's state is believed here but one thing that only holds it closer: that
//! its question waits.
//!
//! | turn | reads the queue | dialog | question | sends |
//! |---|---|---|---|---|
//! | the whole job | yes | where `--choose` asked | where a person is there | to a queue |
//! | the state, an answer | no | no | no | no |
//! | choose | yes | yes | no | no |
//! | prepare | the first time | no | no | no |
//! | deliver | no | no | no | once prepared, to a queue |
//! | run | where not yet prepared | no | where a person is there | to a queue |
//!
//! Over the table stand five rules, which hold from one step to the next:
//!
//! 1. **One queue.** The dialog's choice, since the person made it there; else the queue named when
//!    the job was prepared; else the system's default. A queue chosen in the dialog is looked up in
//!    no list, because the dialog may just have connected it.
//! 2. **A dialog that was to open must have answered.** After a cancel, a failure, or no dialog at
//!    all, nothing is sent.
//! 3. **One question.** After a no, or a question that could not be put, nothing is sent; nor is it
//!    while a question the worker said waits has no yes. Once it is answered, by the person or by
//!    the host for them, none is put again (ADR 10688).
//! 4. **One job**, under the name it was given, no larger than the budget it was prepared under,
//!    followed for as long as the person said and no longer.
//! 5. **A chosen job goes under the dialog's own `DEVMODE`**, byte for byte.
//!
//! **What became of the job is the print system's to say** (ADR 10687): [`Sent`] keeps its answer,
//! and a worker's report that states anything else is not taken ([`Policy::settled`]). A worker's
//! words that no field holds are its own, so the print system's are written after them, by the broker
//! ([`Policy::told`], ADR 10731). Once a job was put, nothing more is asked of this process.

use std::time::Duration;

use serde_json::{Value, json};

use super::wire::{self, Frame};
use super::{CALL_LIMIT, ConfinedError, Finished, Start, answer, devmode_of, wait_of};
use crate::job::{Status, Stop, not_spooled};
use crate::system::PrintSystem;
use crate::wait::Ended;
use crate::{Spooled, dialog};

/// What the person, or the host for them, asked of the job: the broker's own copy.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Asked {
    /// The job's name, which the queue shows.
    pub name: String,
    /// The queue named; the system's default where `None`.
    pub printer: Option<String>,
    /// Whether the job goes to a queue, rather than its package to the caller.
    pub to_queue: bool,
    /// Whether somebody is there to be asked the job's one question.
    pub person: bool,
    /// The most bytes a job may be.
    pub max_spool: u64,
    /// How long the job is followed in the queue.
    pub wait: Option<Duration>,
}

/// The step of the job the worker is taking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    /// The whole job in one run, the print dialog first where `dialog`.
    Whole {
        /// Whether the person asked for the dialog.
        dialog: bool,
    },
    /// The job's state read, and nothing done.
    State,
    /// The dialog.
    Choose,
    /// The pages read and written.
    Prepare,
    /// The caller's answer to the job's question.
    Answer(bool),
    /// The job sent.
    Deliver,
    /// Every step not yet taken, but the dialog.
    Run,
}

/// What one turn permits: a row of the module's table.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one column of the table, a yes or a no"
)]
struct Permits {
    queue: bool,
    dialog: bool,
    question: bool,
    send: bool,
}

/// What became of the print dialog.
#[derive(Debug, Clone, Default)]
enum Dialog {
    /// Nobody asked for one.
    #[default]
    Unasked,
    /// Asked for, and not answered yet.
    Owed,
    /// The person's choice.
    Chosen {
        /// The queue.
        printer: String,
        /// The whole `DEVMODE`.
        devmode: Vec<u8>,
    },
    /// Cancelled, or not opened: nothing is sent.
    Closed,
}

/// What became of the job's one question.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Question {
    /// Nobody has put it, and the worker has not said that there is one.
    #[default]
    Unput,
    /// The worker said that it waits.
    Waits,
    /// The person said yes, or the host for them.
    Yes,
    /// They said no, or it could not be put: nothing is sent, whatever is answered after it.
    No,
}

/// What the job was prepared under, which a setting changed later does not move: the job here
/// goes where it was prepared for as well.
#[derive(Debug, Clone)]
struct Prepared {
    printer: Option<String>,
    person: bool,
    max_spool: u64,
}

/// The line between what the worker says of its document and what the print system answered (ADR
/// 10731).
pub const ANSWERED: &str =
    "the lines above are the confined worker's; what the print system answered is below";

/// A job put to a queue, with what the print system answered: the one account of whether it printed
/// that no document has touched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    /// The queue.
    pub printer: String,
    /// What was put to it, in bytes: the package's length, or the band stream's.
    pub bytes: usize,
    /// What the queue took, or the stop its refusal is.
    pub answered: Result<Spooled, Stop>,
}

impl Sent {
    /// The report's lines for a job whose worker's own report is not taken: what was sent, and
    /// what is not known because `why`. Nobody is to print it again for want of a report, unless the
    /// queue says that it failed there: then it is to be printed again. Where the job stopped,
    /// [`Self::stop`]'s sentence comes after them.
    #[must_use]
    pub fn lines(&self, why: &str) -> Vec<String> {
        const KNOWN: &str = "what the document lost, or was printed past, is known only as far as \
                             it is said here";
        match &self.answered {
            Ok(spooled) => {
                let again = match spooled.waited {
                    Some(Ended::Failed(_)) => "",
                    None | Some(Ended::Printed(_) | Ended::StillQueued(_)) => {
                        ". Printing it again prints it twice"
                    }
                };
                vec![
                    spooled.sentence(&self.printer),
                    format!("the job was sent, and its report is not whole: {why}; {KNOWN}{again}"),
                ]
            }
            Err(_) => vec![format!(
                "the job was put to {}, and its report is not whole: {why}; {KNOWN}",
                self.printer
            )],
        }
    }

    /// What the queue took, where it took the job.
    #[must_use]
    pub fn spooled(&self) -> Option<&Spooled> {
        self.answered.as_ref().ok()
    }

    /// The stop the print system's own answer is: the job refused, or, under a wait, failed in the
    /// queue or still there.
    #[must_use]
    pub fn stop(&self) -> Option<Stop> {
        match &self.answered {
            Ok(spooled) => spooled.stop(),
            Err(stop) => Some(stop.clone()),
        }
    }

    /// The status of a job whose worker's own report is not taken. One that printed has something
    /// to read, which is what status 1 says; the print system's own refusal, a failure in the queue
    /// or a ceiling that passed is said as it always is.
    #[must_use]
    pub fn status(&self) -> Status {
        self.stop().map_or(Status::Warned, |stop| stop.status)
    }

    /// What the print system answered, in the lines the job's own code ends its report with: what the
    /// queue took, and how a followed job ended there or why it stopped.
    #[must_use]
    pub fn account(&self) -> Vec<String> {
        let mut lines: Vec<String> = self
            .spooled()
            .map(|spooled| spooled.sentence(&self.printer))
            .into_iter()
            .collect();
        match (self.stop(), self.spooled().and_then(Spooled::printed)) {
            (Some(stop), _) => lines.push(stop.why),
            (None, printed) => lines.extend(printed),
        }
        lines
    }

    /// The worker's `lines`, and after them, under [`ANSWERED`], the broker's own [`Self::account`],
    /// which is taken out of theirs (ADR 10731).
    pub(crate) fn after(&self, mut lines: Vec<String>) -> Vec<String> {
        let account = self.account();
        lines.retain(|line| line != ANSWERED && !account.contains(line));
        lines.push(ANSWERED.to_owned());
        lines.extend(account);
        lines
    }

    /// Whether a report's `lines` say what the print system answered, in the sentences an honest
    /// worker says it in.
    pub(crate) fn is_told_in(&self, lines: &[String]) -> bool {
        self.spooled()
            .map(|spooled| spooled.sentence(&self.printer))
            .into_iter()
            .chain(self.stop().map(|stop| stop.why))
            .all(|told| lines.contains(&told))
    }
}

/// The broker's record of one job, held from its first step to its last.
#[derive(Debug, Clone, Default)]
pub struct Policy {
    asked: Asked,
    permits: Permits,
    dialog: Dialog,
    prepared: Option<Prepared>,
    default_printer: Option<String>,
    installed: Option<Vec<String>>,
    question: Question,
    /// A job was put to the print system, whatever it answered.
    put: bool,
    pub(super) sent: Option<Sent>,
}

fn out_of_turn(what: impl Into<String>) -> ConfinedError {
    ConfinedError::OutOfTurn(what.into())
}

impl Policy {
    /// The policy for a job run whole: the dialog first where `dialog`, else the queue `asked`
    /// names.
    #[must_use]
    pub fn whole(asked: Asked, dialog: bool) -> Self {
        let mut policy = Self::default();
        policy.begin(Turn::Whole { dialog }, asked);
        policy
    }

    /// The job's next step, under the settings of the moment: the module's table.
    pub fn begin(&mut self, turn: Turn, asked: Asked) {
        self.asked = asked;
        let first = self.prepared.is_none();
        let to_queue = self.asked.to_queue;
        self.permits = match turn {
            Turn::Whole { dialog } => {
                if dialog {
                    self.dialog = Dialog::Owed;
                }
                self.prepare(dialog);
                Permits {
                    queue: true,
                    dialog,
                    question: self.person(),
                    send: to_queue,
                }
            }
            Turn::State => Permits::default(),
            Turn::Answer(yes) => {
                if self.question != Question::No {
                    self.question = if yes { Question::Yes } else { Question::No };
                }
                Permits::default()
            }
            Turn::Choose => {
                // The dialog opens once, before anything is prepared, for a job that goes to a
                // queue; asked for at any other moment it stops the job, here as in the process.
                let opens = first && to_queue && matches!(self.dialog, Dialog::Unasked);
                self.dialog = if opens { Dialog::Owed } else { Dialog::Closed };
                Permits {
                    queue: opens,
                    dialog: opens,
                    ..Permits::default()
                }
            }
            Turn::Prepare => {
                self.prepare(false);
                Permits {
                    queue: first,
                    ..Permits::default()
                }
            }
            Turn::Deliver => Permits {
                send: !first && to_queue,
                ..Permits::default()
            },
            Turn::Run => {
                self.prepare(false);
                Permits {
                    queue: first,
                    question: self.person(),
                    send: to_queue,
                    ..Permits::default()
                }
            }
        };
    }

    /// The job put to a queue and what the print system answered, where one was.
    #[must_use]
    pub fn sent(&self) -> Option<&Sent> {
        self.sent.as_ref()
    }

    /// The worker says its job's question waits: nothing is sent until it has a yes.
    pub(crate) fn wait_for_an_answer(&mut self) {
        if self.question == Question::Unput {
            self.question = Question::Waits;
        }
    }

    /// The status of a job run whole, where what the worker `finished` with says of the job what
    /// the print system said here. What it adds, the losses and the notes, only it can know.
    ///
    /// # Errors
    ///
    /// [`ConfinedError::Contradicted`] where it says that a job printed, failed or was not sent and
    /// the broker knows otherwise, or where the caller was to be given a package and was not.
    pub fn settled(&self, finished: &Finished) -> Result<Status, ConfinedError> {
        let Some(status) = Status::from_code(finished.status) else {
            return Err(ConfinedError::Contradicted(format!(
                "status {} is none of RFC 0017's",
                finished.status
            )));
        };
        let printed = matches!(status, Status::Printed | Status::Warned);
        let report = &finished.report;
        let agrees = match &self.sent {
            Some(sent) => {
                sent.is_told_in(&finished.lines)
                    && report["printer"] == sent.printer.as_str()
                    && sent.stop().map_or(printed, |stop| status == stop.status)
            }
            None if self.asked.to_queue => !printed && status != Status::StillQueued,
            // The caller's package is what it asked for, and there is one where nothing stopped.
            None => status != Status::StillQueued && finished.package.is_some() == printed,
        };
        if agrees
            && (report["stage"] == "delivered") == printed
            && report["stopped"].is_null() == printed
        {
            return Ok(status);
        }
        let became = if printed && !self.asked.to_queue {
            "no whole package came with it"
        } else {
            self.became()
        };
        Err(ConfinedError::Contradicted(format!(
            "it states status {}, and {became}",
            status.code()
        )))
    }

    /// `finished`, which [`Self::settled`] took, with what this process knows of the job in its own
    /// words, over the worker's: the document and what confines its reading, which `start` told the
    /// worker, and the print system's answer (ADR 10731).
    #[must_use]
    pub fn told(&self, finished: Finished, start: &Start) -> Finished {
        let mut finished = finished;
        let mine = [
            ("document", start.path.as_str()),
            ("confinement", start.confinement.as_str()),
        ];
        let mut lines: Vec<String> = mine
            .iter()
            .map(|(field, held)| format!("{field}: {held}"))
            .collect();
        lines.extend(finished.lines.into_iter().filter(|line| {
            !mine.iter().any(|(field, _)| {
                line.strip_prefix(field)
                    .is_some_and(|rest| rest.starts_with(": "))
            })
        }));
        if let Some(sent) = &self.sent {
            lines = sent.after(lines);
        }
        if let Some(report) = finished.report.as_object_mut() {
            for (field, held) in mine {
                report.insert(field.to_owned(), json!(held));
            }
            report.insert("status".to_owned(), json!(finished.status));
            report.insert("lines".to_owned(), json!(lines));
            if let Some(stop) = self.sent.as_ref().and_then(Sent::stop) {
                report.insert("stopped".to_owned(), json!(stop.why));
            }
            let handed = match &self.sent {
                Some(sent) => Some(sent.bytes),
                None => finished.package.as_ref().map(Vec::len),
            };
            let delivered = report.get("stage") == Some(&json!("delivered"));
            state_bytes(report, handed.filter(|_| delivered));
        }
        finished.lines = lines;
        finished
    }

    /// What became of the job at the print system, for a sentence.
    pub(crate) fn became(&self) -> &'static str {
        match &self.sent {
            None if self.asked.to_queue => "no job was sent to a queue",
            None => "the job is for no queue",
            Some(Sent {
                answered: Err(_), ..
            }) => "the print system refused the job",
            Some(Sent {
                answered: Ok(_), ..
            }) => "the queue took the job",
        }
    }

    /// The settings the job is prepared under, taken the first time.
    fn prepare(&mut self, dialog: bool) {
        if self.prepared.is_none() {
            self.prepared = Some(Prepared {
                printer: self.asked.printer.clone(),
                person: self.asked.person || dialog || matches!(self.dialog, Dialog::Chosen { .. }),
                max_spool: self.asked.max_spool,
            });
        }
    }

    /// Whether the job was prepared with a person there to ask.
    fn person(&self) -> bool {
        self.prepared
            .as_ref()
            .is_some_and(|prepared| prepared.person)
    }

    /// Whether a step that reads the queue, or a page, is under way.
    ///
    /// # Errors
    ///
    /// [`ConfinedError::OutOfTurn`] naming `call` where it is not.
    pub(super) fn may_read(&self, call: &str) -> Result<(), ConfinedError> {
        if self.permits.queue && !self.put {
            Ok(())
        } else {
            Err(out_of_turn(format!(
                "{call:?} in a step that reads no queue"
            )))
        }
    }

    /// Whether the person's own answers let the job go on: a dialog that was to open has chosen,
    /// and no answer was no.
    fn go_on(&self, call: &str) -> Result<(), ConfinedError> {
        match self.dialog {
            Dialog::Owed => Err(out_of_turn(format!("{call:?} before the dialog was asked"))),
            Dialog::Closed => Err(out_of_turn(format!(
                "{call:?} after the dialog chose nothing"
            ))),
            Dialog::Unasked | Dialog::Chosen { .. } if self.question == Question::No => {
                Err(out_of_turn(format!("{call:?} after the person said no")))
            }
            Dialog::Unasked | Dialog::Chosen { .. } => Ok(()),
        }
    }

    /// The one queue this job may name, held against `printer`.
    fn check_printer(
        &mut self,
        printer: &str,
        system: &mut dyn PrintSystem,
    ) -> Result<(), ConfinedError> {
        let instead = |of: &str| {
            Err(out_of_turn(format!(
                "printer {printer:?} instead of {of:?}"
            )))
        };
        if let Dialog::Chosen {
            printer: chosen, ..
        } = &self.dialog
        {
            return if printer == chosen {
                Ok(())
            } else {
                instead(chosen)
            };
        }
        let named = match &self.prepared {
            Some(prepared) => &prepared.printer,
            None => &self.asked.printer,
        };
        if let Some(named) = named {
            if printer != named {
                return instead(named);
            }
        } else {
            if self.default_printer.is_none() {
                self.default_printer = system.default_printer().ok().flatten();
            }
            match &self.default_printer {
                Some(default) if printer == default => {}
                Some(default) => return instead(default),
                None => {
                    return Err(out_of_turn(format!(
                        "printer {printer:?} where none was named and none is the default"
                    )));
                }
            }
        }
        if self.installed.is_none() {
            self.installed = system.printers().ok();
        }
        match &self.installed {
            Some(known) if known.iter().any(|queue| queue == printer) => Ok(()),
            Some(_) => Err(out_of_turn(format!(
                "printer {printer:?}, which is not an installed queue"
            ))),
            None => Err(out_of_turn(format!(
                "printer {printer:?}, where the queues cannot be listed"
            ))),
        }
    }

    /// Whether `devmode` is the dialog's own, where a call carries one.
    fn check_devmode(&self, devmode: Option<&[u8]>) -> Result<(), ConfinedError> {
        match (devmode, &self.dialog) {
            (None, _) => Ok(()),
            (Some(bytes), Dialog::Chosen { devmode, .. }) if devmode == bytes => Ok(()),
            (Some(_), _) => Err(out_of_turn("a DEVMODE the broker's dialog did not issue")),
        }
    }

    /// `frame`'s call held to the job, put to `system`, and what it answered remembered.
    ///
    /// # Errors
    ///
    /// [`ConfinedError::OutOfTurn`] where the call is not one this job may make now;
    /// [`ConfinedError::Wire`] where the frame does not decode.
    pub fn answer(
        &mut self,
        frame: &Frame,
        system: &mut dyn PrintSystem,
    ) -> Result<(Value, Vec<u8>), ConfinedError> {
        let header = &frame.header;
        let call = wire::text(header, "call").map_err(|_| {
            out_of_turn(format!(
                "a message that is neither a call nor done: {header}"
            ))
        })?;
        match call {
            "printers" => {
                self.may_read(call)?;
                let answered = system.printers();
                if let Ok(known) = &answered {
                    self.installed = Some(known.clone());
                }
                return Ok(match answered {
                    Ok(known) => (json!({ "answer": known }), Vec::new()),
                    Err(error) => (json!({ "error": wire::error_to(&error) }), Vec::new()),
                });
            }
            "default_printer" => {
                self.may_read(call)?;
                let answered = system.default_printer();
                if let Ok(default) = &answered {
                    self.default_printer.clone_from(default);
                }
                return Ok(match answered {
                    Ok(default) => (json!({ "answer": default }), Vec::new()),
                    Err(error) => (json!({ "error": wire::error_to(&error) }), Vec::new()),
                });
            }
            "queue_defaults" | "input_bins" => {
                self.may_read(call)?;
                self.check_printer(wire::text(header, "printer")?, system)?;
            }
            "takes_png" => {
                self.may_read(call)?;
                if length(frame) > CALL_LIMIT {
                    return Err(out_of_turn(format!("a PNG sample past {CALL_LIMIT} bytes")));
                }
                self.check_printer(wire::text(header, "printer")?, system)?;
            }
            "device_papers" => {
                self.may_read(call)?;
                self.check_printer(wire::text(header, "printer")?, system)?;
                self.check_devmode(devmode_of(header)?.as_deref())?;
            }
            "choose" => return self.choose(header, system),
            "ask" => return self.ask(frame, system),
            "spool" | "spool_bands" => return self.send(call, frame, system),
            _ => {}
        }
        answer(frame, system)
    }

    /// The dialog, opened once on the queue the job would go to, and its answer remembered.
    fn choose(
        &mut self,
        header: &Value,
        system: &mut dyn PrintSystem,
    ) -> Result<(Value, Vec<u8>), ConfinedError> {
        if !self.permits.dialog || !matches!(self.dialog, Dialog::Owed) {
            return Err(out_of_turn("\"choose\" where no dialog is to open"));
        }
        let request = wire::request_from(&header["request"])?;
        self.check_printer(&request.printer, system)?;
        let answered = system.choose(&request);
        self.dialog = match &answered {
            Ok(dialog::Answer::Print(choice)) => Dialog::Chosen {
                printer: choice.printer.clone(),
                devmode: choice.devmode.clone(),
            },
            Ok(dialog::Answer::Cancelled) | Err(_) => Dialog::Closed,
        };
        Ok(match answered {
            Ok(answer) => (json!({ "answer": wire::answer_to(&answer) }), Vec::new()),
            Err(error) => (json!({ "error": wire::error_to(&error) }), Vec::new()),
        })
    }

    /// The job's question, put once; anything but a yes ends the job's way to a queue.
    fn ask(
        &mut self,
        frame: &Frame,
        system: &mut dyn PrintSystem,
    ) -> Result<(Value, Vec<u8>), ConfinedError> {
        if !self.permits.question
            || self.put
            || !matches!(self.question, Question::Unput | Question::Waits)
        {
            return Err(out_of_turn("\"ask\" where no question is to be put"));
        }
        self.go_on("ask")?;
        self.question = Question::No;
        let answered = answer(frame, system)?;
        if answered.0["answer"] == Value::Bool(true) {
            self.question = Question::Yes;
        }
        Ok(answered)
    }

    /// The job, sent once, and the print system's answer remembered whatever becomes of the worker.
    fn send(
        &mut self,
        call: &str,
        frame: &Frame,
        system: &mut dyn PrintSystem,
    ) -> Result<(Value, Vec<u8>), ConfinedError> {
        if !self.permits.send || self.put {
            return Err(out_of_turn(format!("{call:?} where nothing is to be sent")));
        }
        self.go_on(call)?;
        if self.question == Question::Waits {
            return Err(out_of_turn(format!(
                "{call:?} while the job's question waits"
            )));
        }
        let max_spool = self
            .prepared
            .as_ref()
            .map_or(0, |prepared| prepared.max_spool);
        if length(frame) > max_spool {
            return Err(out_of_turn(format!(
                "{call:?} of more than the job's budget of {max_spool} bytes"
            )));
        }
        let header = &frame.header;
        let name = wire::text(header, "name")?;
        if name != self.asked.name {
            return Err(out_of_turn(format!(
                "{call:?} under the name {name:?} instead of {:?}",
                self.asked.name
            )));
        }
        let printer = wire::text(header, "printer")?;
        self.check_printer(printer, system)?;
        let devmode = devmode_of(header)?;
        self.check_devmode(devmode.as_deref())?;
        if devmode.is_none() && matches!(self.dialog, Dialog::Chosen { .. }) {
            return Err(out_of_turn(format!(
                "{call:?} under a ticket that is not the dialog's DEVMODE"
            )));
        }
        // To the millisecond, which is what the frame carries.
        if wait_of(header)?.map(|wait| wait.as_millis())
            != self.asked.wait.map(|wait| wait.as_millis())
        {
            return Err(out_of_turn(format!(
                "{call:?} with a wait nobody asked for"
            )));
        }
        self.put = true;
        let answered = answer(frame, system)?;
        self.sent = Some(Sent {
            printer: printer.to_owned(),
            bytes: frame.payload.len(),
            // As the worker reads the same answer, so that both say it in the same words.
            answered: match answered.0.get("error") {
                Some(error) => Err(not_spooled(&wire::error_from(error)?)),
                None => Ok(wire::spooled_from(&answered.0["answer"])?),
            },
        });
        Ok(answered)
    }
}

/// ADR 4711's `bytes.sent` in `report`: what a delivered job put to the print system or handed to its
/// caller, counted in this process, and null for one that was not delivered.
pub(crate) fn state_bytes(report: &mut serde_json::Map<String, Value>, sent: Option<usize>) {
    let bytes = report.entry("bytes").or_insert_with(|| json!({}));
    if !bytes.is_object() {
        *bytes = json!({});
    }
    if let Some(bytes) = bytes.as_object_mut() {
        bytes.insert("sent".to_owned(), json!(sent));
    }
}

/// The frame's payload in bytes.
fn length(frame: &Frame) -> u64 {
    u64::try_from(frame.payload.len()).unwrap_or(u64::MAX)
}
