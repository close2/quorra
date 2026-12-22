//! The worker's half of a document's scripts: a runner that asks the window's (ADRs 5382, 5397).
//!
//! **This process can start no process** — `execve`, `fork` and `vfork` are on none of its lists —
//! so the runner a reader's level makes, which starts `pdf-script-worker`, kills it at its
//! deadline and starts another after a loss, is the window's. What the worker's viewer is handed
//! instead is a [`Relay`] per document, numbered, whose every call is an exchange with the window
//! inside the command that made it: `pdf_sandbox`'s lists gain nothing, and the levels, `warn`'s
//! sentence, the deadline, the respawn and the death bound stay one implementation, the
//! in-process window's (ADR 1616 §1).
//!
//! **Only while the window waits.** The command loop marks its exchanges
//! (`confined_transport::link::while_the_host_waits`), and a viewer runs a script only inside a
//! command, so a call is written only to a window that is reading for that command's answer.
//!
//! **A relay that has asked for no run polls nothing** (ADR 5416). The viewer polls each scripted
//! document's runner after every command, and each poll was a call: six per page turned, each a
//! round trip, which made a turn three to five times dearer at `on` than at `off`
//! (`examples/relay_cost.rs`). The window makes a runner only at a number's first run and answers
//! every other call on a number with none as a runner that holds nothing, so until this relay has
//! asked for a run it already knows each poll's answer, and gives it without asking.
//!
//! **Nor does one whose runner holds nothing** (ADR 5447). Each answer from the window ends with
//! whether its runner holds nothing — no script waiting on a person, no question, no finished run
//! untaken, no withdrawal unsaid — and only a run changes that; so once a run has finished and been
//! answered, the relay knows each poll's answer again until its next run.
//!
//! **A form's script is run there too, and its form stays here** (ADR 5501). An XFA form's script
//! reaches its form through three questions, `pdf_model::xfa::FormAnswers`'; the window's runner
//! asks them back while the run's call is out, each as a frame this relay answers from the form the
//! worker's view state handed it, and the run's answer is the frame that ends the call.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use pdf_model::view::{Resumed, ScriptEvent, ScriptResult, ScriptRunner};
use pdf_model::xfa::{FormAnswers, FormLanguage, Ran};
use viewer_core::{ScriptAnswer, ScriptAsks, ScriptQuestion, ScriptRunners};

use crate::protocol::form_calls::{
    FormAnswer, FormQuestion, FormRun, decode_form_question, encode_form_answer,
};
use crate::protocol::script_calls::{Answered, Call, decode_answered, encode_call};
use crate::protocol::{
    FRAME_FORM_ANSWER, FRAME_FORM_QUESTION, FRAME_REFUSAL, FRAME_SCRIPT, FRAME_SCRIPT_ANSWER,
};

/// Largest answer a relay reads, in bytes.
///
/// A run carries at most `pdf_script_worker::wire::MAX_RUN_BYTES` in, and what comes back is the
/// event's value and change, the fields the script assigned and its sentences: sixteen mebibytes
/// is more than a form's worth of each. An answer past it is read past rather than held, and the
/// run is reported as one the window did not answer.
const MOST_ANSWER: usize = 16 << 20;

/// The number the next relay is given: one sequence for the worker's life, so that a relay made
/// under a level sent again never shares a number with one the window still holds a runner for.
static NEXT: AtomicU64 = AtomicU64::new(0);

/// The numbers of the relays whose documents have closed, and whose runners the window still holds.
///
/// Kept rather than sent from [`Relay`]'s drop: a document's last handle may go on a thread that
/// outlives the exchange, and a call is written only to a window that is reading for one.
static CLOSED: Mutex<Vec<u64>> = Mutex::new(Vec::new());

/// Tells the window which runners it can let go of, their documents having closed (ADR 9571).
///
/// Called by the command loop once a command has been performed and before its answer is written,
/// while the window is still reading for that answer.
pub(crate) fn release_the_closed() {
    let closed = std::mem::take(&mut *CLOSED.lock().unwrap_or_else(PoisonError::into_inner));
    for number in closed {
        // A release that could not be asked is the failed socket `holds_nothing` describes, whose
        // window lets go of every runner with the worker.
        let relay = Relay::numbered(number);
        drop(relay.ask(&Call::Release));
    }
}

/// What makes a [`Relay`] per document: the maker the worker's viewer is handed for `ask`, `warn`
/// and `on` when the level crosses as a command.
#[derive(Debug)]
pub(crate) struct Relays;

impl Relays {
    /// A maker, as `viewer_core::Scripting` holds one.
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self)
    }
}

impl ScriptRunners for Relays {
    fn runner(&self) -> Arc<dyn ScriptRunner> {
        self.runner_that_asks().0
    }

    /// The relay is its own desk, as the window's script worker is: a question is held where the
    /// script runs, and it is the window's runner that holds it (ADR 1628).
    fn runner_that_asks(&self) -> (Arc<dyn ScriptRunner>, Option<Arc<dyn ScriptAsks>>) {
        let relay = Arc::new(Relay::numbered(NEXT.fetch_add(1, Ordering::Relaxed)));
        let desk: Arc<dyn ScriptAsks> = Arc::clone(&relay) as Arc<dyn ScriptAsks>;
        (relay, Some(desk))
    }
}

/// One document's runner in the worker: every call is asked of the runner the window made for the
/// same number.
#[derive(Debug)]
pub(crate) struct Relay {
    /// Which of the window's runners answers this document's calls.
    number: u64,
    /// Whether the window's runner for [`Self::number`] may hold something a poll is answered with:
    /// set by a run, and cleared when an answer says the runner holds nothing (ADR 5447). Before
    /// the first run the window holds no runner for the number at all, which holds nothing.
    ran: AtomicBool,
    /// Whether this relay has asked for a run, so that the window has made a runner for
    /// [`Self::number`], which this relay's end lets go.
    made: AtomicBool,
}

impl Drop for Relay {
    fn drop(&mut self) {
        if *self.made.get_mut() {
            CLOSED
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(self.number);
        }
    }
}

impl Relay {
    /// A relay that has asked for nothing.
    fn numbered(number: u64) -> Self {
        Self {
            number,
            ran: AtomicBool::new(false),
            made: AtomicBool::new(false),
        }
    }

    /// Marks that a run is asked for: the window makes a runner for it, which may hold something
    /// after it.
    fn runs(&self) {
        self.made.store(true, Ordering::Release);
        self.ran.store(true, Ordering::Release);
    }

    /// Asks the window `call`, and answers what the window's runner answered or the sentence
    /// saying why it could not be asked.
    fn ask(&self, call: &Call) -> Result<Answered, String> {
        self.ask_answering(call, None)
    }

    /// [`Self::ask`], answering from `form` every question the window's runner asks about it while
    /// the call is out (ADR 5501); a call with no form admits no question.
    fn ask_answering(
        &self,
        call: &Call,
        mut form: Option<&mut dyn FormAnswers>,
    ) -> Result<Answered, String> {
        let admitted: &[u8] = if form.is_some() {
            &[FRAME_SCRIPT_ANSWER, FRAME_REFUSAL, FRAME_FORM_QUESTION]
        } else {
            &[FRAME_SCRIPT_ANSWER, FRAME_REFUSAL]
        };
        let mut sending = (FRAME_SCRIPT, encode_call(self.number, call));
        let (kind, bytes) = loop {
            // The window may have written its next commands before it read this call — a batch
            // crosses at once (ADR 5486) — so the answer is the first frame that is one, and the
            // commands before it are held for the worker's reader.
            let (kind, bytes, descriptors) =
                confined_transport::link::exchange_with_the_host_holding(
                    sending.0,
                    &sending.1,
                    MOST_ANSWER,
                    admitted,
                )
                .map_err(|error| error.to_string())?;
            leak(descriptors);
            match (kind, form.as_deref_mut()) {
                (FRAME_FORM_QUESTION, Some(form)) => {
                    let question =
                        decode_form_question(&bytes).map_err(|error| error.to_string())?;
                    sending = (
                        FRAME_FORM_ANSWER,
                        encode_form_answer(&answered_from(form, question)),
                    );
                }
                _ => break (kind, bytes),
            }
        };
        if kind == FRAME_REFUSAL {
            return Err(String::from_utf8_lossy(&bytes).into_owned());
        }
        if kind != FRAME_SCRIPT_ANSWER {
            return Err(format!("the window answered with a frame of kind {kind}"));
        }
        let (answered, holds_nothing) =
            decode_answered(call, &bytes).map_err(|error| error.to_string())?;
        // The window's runner holds nothing, and only this relay's next run can change that: every
        // poll until then answers what the window would (ADR 5447).
        if holds_nothing {
            self.ran.store(false, Ordering::Release);
        }
        Ok(answered)
    }

    /// Asks the window `call`, a poll or an answer, and gives `take` of what it answered; or, where
    /// this relay has asked for no run, gives what the window would answer without asking — a
    /// runner that holds nothing, `T::default()` (ADR 5416).
    fn polled<T: Default>(&self, call: &Call, take: impl FnOnce(Answered) -> T) -> T {
        if !self.ran.load(Ordering::Acquire) {
            return T::default();
        }
        holds_nothing(self.ask(call), take)
    }
}

/// Lets go of what arrived with an answer without closing it.
///
/// A script's answer carries no descriptor, and dropping one would kill this process:
/// `OwnedFd::drop` asks `fcntl(F_GETFD)` first, which is off the allow-list (trap 32, ADR 0880).
/// One a window should never have sent is leaked, bounded by `RLIMIT_NOFILE`.
fn leak(descriptors: Vec<confined_transport::link::ReceivedDescriptor>) {
    // Off Unix nothing can arrive, and the vector is empty by construction.
    #[cfg(unix)]
    for arrived in descriptors {
        std::mem::forget(arrived);
    }
    #[cfg(not(unix))]
    drop(descriptors);
}

/// `form`'s answer to one question the window's runner asked of it: `Form`'s own (ADR 5501).
fn answered_from(form: &mut dyn FormAnswers, question: FormQuestion) -> FormAnswer {
    // not a repair: a container number this reader's own form issued, widened back; one past
    // `usize` names no container, which the form says.
    let node = |number: u64| usize::try_from(number).unwrap_or(usize::MAX);
    match question {
        // The wire carries the form's refusal as the variant it is (ADR 6806), which the window's
        // runner composes into the script's error in the words it always had.
        FormQuestion::Resolve { here, path } => FormAnswer::Nodes(
            form.resolve(node(here), &path)
                .map(|nodes| nodes.into_iter().map(container_number).collect()),
        ),
        FormQuestion::Value(number) => FormAnswer::Value(form.value(node(number))),
        FormQuestion::Set(number, value) => FormAnswer::Set(form.set(node(number), value)),
    }
}

/// A container's number as the wire carries it.
pub(crate) fn container_number(node: usize) -> u64 {
    // not a repair: a count of this reader's own containers, which `MAX_FORM_NODES` bounds far
    // below `u64`.
    u64::try_from(node).unwrap_or(u64::MAX)
}

/// What a call that could not be asked answers with, where the call is not a run.
///
/// **A call that cannot be asked is a socket that has failed**: the worker's own answer to the
/// command is written to the same socket next and fails with it, and the window starts a worker
/// again (`crate::resume`). Until then the call answers as a runner that holds nothing does —
/// nothing waits, nothing has finished, no question is out — and a run says why it did not run.
fn holds_nothing<T>(answered: Result<Answered, String>, take: impl FnOnce(Answered) -> T) -> T
where
    T: Default,
{
    match answered {
        Ok(answered) => take(answered),
        Err(_) => T::default(),
    }
}

impl ScriptRunner for Relay {
    /// The event crosses as the request `pdf_script::Request::of` builds from it. The moment and
    /// the offset `Date` reads are the window's runner's to state, since it builds its own request
    /// from the event this one carries, so they cross as zero.
    fn run(&self, event: &ScriptEvent<'_>) -> ScriptResult {
        // Before the call, so that a run whose call fails still has every later poll asked.
        self.runs();
        match self.ask(&Call::Run(Box::new(pdf_script::Request::of(event, 0, 0)))) {
            Ok(Answered::Ran(result)) => result,
            Ok(other) => not_run(&format!("the window answered another call: {other:?}")),
            Err(why) => not_run(&why),
        }
    }

    /// The script crosses as a [`FormRun`], and the form stays here: each question the window's
    /// runner asks about it is answered from `form` while the call is out (ADR 5501).
    fn run_form_script_asking(
        &self,
        form: &mut dyn FormAnswers,
        node: usize,
        language: FormLanguage,
        script: &str,
        steps_left: u64,
    ) -> Ran {
        // Before the call, as a run's is: a form's script may leave the window's runner holding.
        self.runs();
        let call = Call::FormRun(Box::new(FormRun {
            node: container_number(node),
            language,
            steps_left,
            script: script.to_owned(),
        }));
        let why = match self.ask_answering(&call, Some(form)) {
            Ok(Answered::FormRan(ran)) => return ran,
            Ok(other) => format!("the window answered another call: {other:?}"),
            Err(why) => why,
        };
        Ran {
            steps: 0,
            outcome: Err(format!(
                "not run: the window did not answer for this script: {why}"
            )),
        }
    }

    /// Asked whatever this relay holds: the note is the level's, not a held run's.
    fn form_runs_note(&self) -> Option<String> {
        holds_nothing(self.ask(&Call::FormRunsNote), |answered| match answered {
            Answered::FormRunsNote(note) => note,
            _ => None,
        })
    }

    fn waiting(&self) -> bool {
        self.polled(&Call::Waiting, |answered| {
            matches!(answered, Answered::Waiting(true))
        })
    }

    fn take_resumed(&self) -> Option<Resumed> {
        self.polled(&Call::TakeResumed, |answered| match answered {
            Answered::Resumed(resumed) => resumed,
            _ => None,
        })
    }
}

impl ScriptAsks for Relay {
    fn take_question(&self) -> Option<ScriptQuestion> {
        self.polled(&Call::TakeQuestion, |answered| match answered {
            Answered::Question(question) => question,
            _ => None,
        })
    }

    fn answer(&self, answer: ScriptAnswer) {
        // An answer that could not be delivered is the failed socket `holds_nothing` describes:
        // the window's runner withdraws the question when its wait runs out, as it does for an
        // answer nobody gave.
        self.polled(&Call::Answer(answer), |_| ());
    }

    fn withdrawn(&self) -> bool {
        self.polled(&Call::Withdrawn, |answered| {
            matches!(answered, Answered::Withdrawn(true))
        })
    }
}

/// A run the window did not answer: the field as it was, and the sentence saying why.
fn not_run(why: &str) -> ScriptResult {
    ScriptResult {
        rc: true,
        value: None,
        change: None,
        edits: Vec::new(),
        report: vec![format!(
            "not run: the window did not answer for this script: {why}"
        )],
    }
}
