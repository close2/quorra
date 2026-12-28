//! The host's half: a `ScriptRunner` whose runs happen in a confined worker it starts when first
//! asked (ADR 1609).
//!
//! # Spawned on the first trigger, never at open
//!
//! RFC 0008 section 6.6: a document with no script, or a reader whose level runs none, must not pay
//! for a process. So [`ScriptWorker::new`] finds nothing and starts nothing; the first
//! [`ScriptRunner::run`] a view state makes starts the worker, and a host whose level is `off`
//! supplies no runner at all, so the first run never comes.
//!
//! # A deadline per trigger, enforced from outside
//!
//! The engine's own budgets — wall time between execution slices, steps, loop iterations, the
//! sizes a built-in is asked for — stop every script they can see. What they cannot see is named in
//! ADR 1590: work inside one native call that calls back into script, and growth through an
//! operator. Those are this process's to bound, and the bound is the kernel's: a run that has not
//! answered by [`DEADLINE`] has its worker killed, as `confined_transport::Canceller` kills, and
//! the address-space ceiling aborts one that grows past it. Either way the trigger that was running
//! is named, the field keeps its value, and the next trigger starts another worker — holding
//! nothing, so the scripts it needs cross again, once each.
//!
//! # A new worker is brought back to where the last one was
//!
//! A realm holds what a document's scripts left in it (ADR 1602): the functions the name tree's
//! scripts defined at the open, and the fields as it was last told of them. A worker started after
//! a loss holds neither, so before it runs the trigger it was started for it is told every field
//! this runner has heard of, and every document-level script it has run is run in it again, in the
//! order first run, its edits set aside because they were made the first time.
//!
//! # And a bound on how often that happens
//!
//! A script that kills its worker kills it every time it runs, and a keystroke script runs on every
//! key. So after [`MAX_DEATHS`] deaths in one document no worker is started again, and every later
//! trigger is answered with the sentence saying so — RFC 0008 section 6.8's row for a crashed
//! engine: scripts stop running for the document, and every field is as it was.
//!
//! # A question is held in the worker, never on a host's thread
//!
//! A script's `app.alert` or `app.response` comes back from the worker as a question in place of
//! the run's outcome, the script held mid-call. The run answers at once, having changed nothing,
//! and later triggers of the document queue behind it; [`ScriptWorker::take_question`] hands the
//! question to the window, [`ScriptWorker::answer`] sends the person's answer and runs the queue,
//! and each finished run waits for `ScriptRunner::take_resumed` (ADRs 1627, 1628).

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use confined_transport::{Canceller, Host, TransportError};
use pdf_model::aform::Trigger;
use pdf_model::view::{
    DocumentState, FieldState, Resumed, ScriptEdit, ScriptEvent, ScriptResult, ScriptRunner,
    ScriptSite,
};
use pdf_model::xfa::{FormAnswers, FormError, FormLanguage, Occurrence, Ran, Scalar, Step};
use pdf_script::told::{change_document, change_field};
use pdf_script::wire::encode_answer;
use pdf_script::{Answer, Ending, Outcome, Question, Request};

use crate::form_wire::{
    Done, FRAME_FORM_RUN, FormAnswer, FormQuestion, FormRun, MAX_NODES, MAX_QUESTIONS,
    MAX_VALUE_BYTES, decode_question, encode_answer as encode_form_answer, encode_form_run,
};
use crate::wire::{
    DEFAULT_WALL, FRAME_ANSWER, FRAME_RUN, IDENTITY, MAX_RUN_BYTES, MAX_SCRIPT_BYTES, Reply, Run,
    decode_reply, encode_run,
};

/// How long one trigger's run may take before its worker is killed.
///
/// Measured (ADR 1609): a run the engine's own budgets stop — `pdf_script::Budget::FIELD_EVENT`'s
/// 100 ms of wall time or its step count, whichever comes first — answered at worst 103 ms after
/// the exchange began in a debug build and 76 ms in release, slowest of ten each at a load of four;
/// a run that finishes answers in a millisecond or two. A quarter of a second is more than twice
/// the slowest: past every run the engine stops by itself, with room for a loaded machine, and
/// still short of what a person typing reads as the field having hung.
pub const DEADLINE: Duration = Duration::from_millis(250);

/// How many workers one document may lose before no other is started.
///
/// Each loss is a trigger that did not finish in its time, reported by name; a document that loses this many
/// is one whose scripts kill their worker as a matter of course, and starting a fifth costs the
/// reader a process per keystroke for nothing.
pub const MAX_DEATHS: usize = 4;

/// How long a script's question waits on the person before the runner answers it itself, with the
/// answer a closed dialogue gives (ADR 1627).
///
/// A question is a person's to answer and has no deadline a script could meet; this bounds the case
/// where nobody does — a window that lost its card, a person who walked away — so that a document's
/// scripts are not held for ever behind one dialogue. Two minutes is longer than any person takes
/// over a dialogue of a sentence or two, and the bound is applied at the runner's next call after
/// it passes, since a runner keeps no thread of its own.
pub const ANSWER_WAIT: Duration = Duration::from_mins(2);

/// Most triggers a runner queues behind a script that waits on a person.
///
/// A person with a question in front of them is not typing into the form, so what queues is the
/// rest of a sequence already under way — the open's library, a commit's calculations — and a form
/// with more than this in one sequence is one whose further triggers are named as not run.
const MAX_QUEUED: usize = 256;

/// Longest the triggers queued behind an answered question run in one call, after which the rest
/// wait for the runner's next call.
///
/// They run on the thread that handed the answer over, which is a window's; `pdf_model::view`'s
/// one second for a sequence of scripts is the same bound for the same reason.
const DRAIN_TIME: Duration = Duration::from_secs(1);

/// Most document-level scripts a runner keeps to run again in a worker started after a loss.
///
/// Table 32's name tree holds a document's library, a handful of entries in every census document
/// that has one; past this many the rest are not kept, and a later worker is told so.
const MAX_LIBRARY: usize = 1024;

/// Most bytes of script text the scripts a host has sent one worker may come to.
///
/// The worker's own bound, mirrored, so that a run the worker would refuse to hold is declined here
/// with the same reason before it crosses.
const MAX_HELD_BYTES: usize = 8 << 20;

/// The index a timer's expression is held under in the worker, one slot that each new expression
/// replaces.
///
/// `app.setTimeOut`'s `cExpr` is a script built at run time, often with a counter in it, so
/// holding each text for the document's life would fill both tables — this runner's and the
/// worker's [`MAX_HELD_BYTES`] and script count — with expressions that never run again, and then
/// refuse every script not yet held, field scripts included. The slot is past every index
/// [`State::next_index`] can reach before the worker's script count refuses it (ADR 8123).
const TIMER_SLOT: u32 = u32::MAX;

/// What starting the worker and its first run cost: RFC 0008 section 6.6's `script_open`.
///
/// Measured where it happens, after the first present and never before it, because the worker is
/// started by the first trigger and a trigger cannot fire before there is a page to type into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenCost {
    /// From asking for the worker to reading its greeting: the program's start and its
    /// confinement.
    pub spawn: Duration,
    /// The first run's exchange: the engine constructed, the bridge installed and the script run,
    /// with the frames both ways.
    pub first_run: Duration,
}

impl OpenCost {
    /// The line a timeline prints, one `key=value` pair per figure in milliseconds.
    #[must_use]
    pub fn line(&self) -> String {
        format!(
            "script_open spawn_ms={:.3} first_run_ms={:.3}",
            self.spawn.as_secs_f64() * 1000.0,
            self.first_run.as_secs_f64() * 1000.0
        )
    }
}

/// Why a worker was lost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cause {
    /// It had not answered when the deadline came, so it was killed.
    Deadline(Duration),
    /// It ended without answering — the address-space ceiling's abort, the filter's kill, a
    /// panic — as far as the host can tell.
    Died(String),
    /// It answered with bytes that are not a reply, so it was killed rather than believed.
    Garbled(String),
    /// The deadline ran out as its answer arrived. The answer is kept and the worker is not: a
    /// document whose every script takes the whole deadline costs a worker each time, and is
    /// stopped as one whose scripts take longer is.
    Late(Duration),
}

/// One worker lost, and the trigger it was running.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Death {
    /// Where the script that was running runs.
    pub site: ScriptSite,
    /// The script, as a report names it: `the format script of Total`.
    pub subject: String,
    /// Why the worker was lost.
    pub cause: Cause,
}

impl Death {
    /// The sentence a report carries.
    #[must_use]
    pub fn sentence(&self) -> String {
        let what = format!("{} did not finish and changed nothing", self.subject);
        match &self.cause {
            Cause::Deadline(deadline) => format!(
                "{what}: its worker had not answered after {} ms and was stopped",
                deadline.as_millis()
            ),
            Cause::Died(detail) => format!("{what}: its worker stopped ({detail})"),
            Cause::Garbled(why) => {
                format!("{what}: its worker answered with something that is not a reply ({why})")
            }
            Cause::Late(deadline) => format!(
                "{} finished as its {} ms ran out, and its worker was stopped",
                self.subject,
                deadline.as_millis()
            ),
        }
    }
}

/// A runner whose scripts run in `pdf-script-worker`, started on the first trigger.
#[derive(Debug)]
pub struct ScriptWorker {
    /// The worker program, where the host named one; found beside this executable otherwise.
    program: Option<PathBuf>,
    /// How long a run may take.
    deadline: Duration,
    /// The wall-clock budget each run states to the worker (ADR 5014).
    wall: Duration,
    /// How long a question waits on the person before the runner answers it.
    answer_wait: Duration,
    /// The clock that wait is measured against, where a test holds one; [`Instant::now`] otherwise.
    clock: Option<Arc<HeldClock>>,
    /// The reader's offset from UTC at a moment, where the host states one; UTC otherwise.
    local_offset: Option<LocalOffset>,
    /// The worker and what it holds.
    state: Mutex<State>,
}

/// The host's answer to "how far east of UTC is the reader's local time at this moment", in
/// seconds, for a moment in milliseconds since 1970 — what [`ScriptWorker::with_local_offset`]
/// takes.
///
/// A function of the moment rather than one number, because an offset changes with daylight
/// saving time and a runner outlives the change. It runs in the host, never in the confined worker,
/// which reads no time zone (RFC 0008 section 4.2).
#[derive(Clone)]
pub struct LocalOffset(Arc<dyn Fn(u64) -> i32 + Send + Sync>);

impl LocalOffset {
    /// The offset `at` answers.
    #[must_use]
    pub fn new(at: impl Fn(u64) -> i32 + Send + Sync + 'static) -> Self {
        Self(Arc::new(at))
    }

    /// The offset at `moment`, in seconds east of UTC.
    #[must_use]
    pub fn at(&self, moment: u64) -> i32 {
        (self.0)(moment)
    }
}

impl std::fmt::Debug for LocalOffset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("LocalOffset(..)")
    }
}

/// Whether the running worker's realm holds the document-level scripts run so far.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum LibraryState {
    /// It does, or it is the first worker.
    #[default]
    Current,
    /// It replaced a lost worker for a form run, which carries no library.
    Owed,
}

/// What a [`ScriptWorker`] holds between runs.
#[derive(Debug, Default)]
struct State {
    /// The running worker, from the first trigger until it is lost.
    host: Option<Host>,
    /// The index each script text was given, for the worker now running.
    held: HashMap<String, u32>,
    /// Their bytes, together.
    held_bytes: usize,
    /// The index the next new script is given.
    next_index: u32,
    /// The expression the running worker holds in [`TIMER_SLOT`]: the last timer's to cross, or
    /// `None` where that is not known, after a refused run, so the next timer's crosses again.
    timer: Option<String>,
    /// The bytes [`Self::held_bytes`] counts for [`TIMER_SLOT`], which leave it with the next
    /// expression to cross.
    timer_bytes: usize,
    /// Every field this runner has been told of, by name, as last told and as the scripts held on
    /// a person have left them since: what a new worker's realm is told before its first run, and
    /// what a refused run's successor carries in its place (ADR 9953).
    fields: BTreeMap<String, FieldState>,
    /// Whether every field in [`Self::fields`] has been told to the running worker, or is in a run
    /// already queued for it.
    told: bool,
    /// The document as a whole, kept as [`Self::fields`] are.
    document: Option<DocumentState>,
    /// Whether [`Self::document`] has been told to the running worker, likewise.
    document_told: DocumentTold,
    /// Whether the running worker replaced a lost one for a form run, which has no document-level
    /// script to restore it from: the next JavaScript trigger tells it what it holds
    /// ([`ScriptWorker::restore`]).
    held_library: LibraryState,
    /// The document-level scripts run so far, label and text, in the order first run.
    library: Vec<(String, String)>,
    /// How many workers have been started.
    spawns: usize,
    /// Each worker lost, in order.
    deaths: Vec<Death>,
    /// The first worker's start and first run.
    open_cost: Option<OpenCost>,
    /// The first start's duration, until the first run completes the open cost.
    pending_spawn: Option<Duration>,
    /// Set once no worker will be started again, with the sentence saying why.
    stopped: Option<String>,
    /// The script held on a person's answer, where one is.
    waiting: Option<Waiting>,
    /// The triggers handed over while a script waits, in the order handed over.
    queued: VecDeque<Queued>,
    /// The runs that were held and have since finished, in the order they finished.
    resumed: VecDeque<Resumed>,
    /// Whether the last run handed back was held rather than finished.
    holding: bool,
    /// Set when the wait of a question a host took ran out and the runner answered it; taken by
    /// [`ScriptWorker::question_withdrawn`].
    withdrawn: bool,
}

/// What the running worker knows of the document as a whole.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum DocumentTold {
    /// The next run is to carry it.
    #[default]
    Owed,
    /// It has crossed, or is in a run already queued.
    Told,
    /// It is what took a run past [`MAX_RUN_BYTES`]. The runs after that one go without it until
    /// the host tells of it again, since one that no message holds would stop every script of the
    /// document (ADR 9953).
    TooLong,
}

impl State {
    /// `request` with what the worker is owed of the document added to it: the fields `changed`
    /// names, or every field where the worker was never told or a run that carried some was
    /// refused; and the document as a whole where that is owed.
    fn tell(&mut self, request: &mut Request, changed: &[FieldState]) {
        request.fields = if self.told {
            // As they stand here, which is ahead of what the host told where a script held on a
            // person finished since.
            changed
                .iter()
                .filter_map(|field| self.fields.get(&field.name))
                .cloned()
                .collect()
        } else {
            self.told = true;
            self.fields.values().cloned().collect()
        };
        if self.document_told == DocumentTold::Owed {
            request.document.clone_from(&self.document);
            self.document_told = DocumentTold::Told;
        }
    }

    /// Records that a run which carried `fields` fields, and the document where `document`, did
    /// not reach the realm: the next run carries both again.
    fn owe(&mut self, fields: usize, document: bool) {
        if fields > 0 {
            self.told = false;
        }
        if document && self.document_told == DocumentTold::Told {
            self.document_told = DocumentTold::Owed;
        }
    }

    /// Hands what a run that did not reach the realm carried to the next one there is: the trigger
    /// at the front of the queue, or, where none waits, whichever comes ([`Self::owe`]). A trigger
    /// already queued was told only what changed after the refused one, so it would otherwise
    /// calculate with what the refused one replaced (ADR 9953).
    fn hand_on(&mut self, fields: usize, document: bool) {
        let Some(next) = self.queued.front_mut() else {
            self.owe(fields, document);
            return;
        };
        if fields > 0 {
            next.request.fields = self.fields.values().cloned().collect();
        }
        if document && next.request.document.is_none() && self.document_told == DocumentTold::Told {
            next.request.document.clone_from(&self.document);
        }
    }
}

/// A script held in its worker on a person's answer.
#[derive(Debug)]
struct Waiting {
    /// What it asked.
    question: Question,
    /// Whether the host has taken the question to put it.
    taken: bool,
    /// When it asked.
    since: Instant,
    /// Where the script runs.
    site: ScriptSite,
    /// The event's field, or empty.
    field: String,
    /// The script, as a report names it.
    subject: String,
}

/// A trigger handed over while a script waits, to run once it has finished.
#[derive(Debug)]
struct Queued {
    /// The request, its script included.
    request: Request,
    /// The script, as a report names it.
    subject: String,
}

/// What one exchange with a worker came back with.
#[derive(Debug)]
enum Exchanged {
    /// The run finished.
    Finished(Outcome),
    /// The run's script asked a question and is held.
    Asked(Question),
}

impl ScriptWorker {
    /// A runner that will start the worker found beside this executable — or named by
    /// [`crate::WORKER_PATH_VARIABLE`] — at its first trigger. Starts nothing now.
    #[must_use]
    pub fn new() -> Self {
        Self {
            program: None,
            deadline: DEADLINE,
            wall: DEFAULT_WALL,
            answer_wait: ANSWER_WAIT,
            clock: None,
            local_offset: None,
            state: Mutex::new(State::default()),
        }
    }

    /// A runner that will start `program` at its first trigger. Starts nothing now.
    #[must_use]
    pub fn with_program(program: impl Into<PathBuf>) -> Self {
        Self {
            program: Some(program.into()),
            ..Self::new()
        }
    }

    /// This runner with another deadline per trigger.
    #[must_use]
    pub fn with_deadline(mut self, deadline: Duration) -> Self {
        self.deadline = deadline;
        self
    }

    /// This runner with its scripts held inside the worker to another wall-clock budget than
    /// [`DEFAULT_WALL`], `pdf_script::Budget::FIELD_EVENT`'s.
    ///
    /// For a host whose verdicts must not be a measure of the machine — a test of a count, run on
    /// one loaded processor — as [`Self::with_deadline`] is; the deadline still kills a worker that
    /// does not keep its wall, so a host lifting one lifts the other (ADR 5014). Every other
    /// budget the worker holds a run to is its own.
    #[must_use]
    pub fn with_wall(mut self, wall: Duration) -> Self {
        self.wall = wall;
        self
    }

    /// This runner with another wait for a question's answer than [`ANSWER_WAIT`].
    #[must_use]
    pub fn with_answer_wait(mut self, wait: Duration) -> Self {
        self.answer_wait = wait;
        self
    }

    /// This runner with its questions' wait measured against `clock`, which stands still until its
    /// holder moves it: a question is then withdrawn when the holder moves the clock past its wait,
    /// and never by itself (ADR 1794).
    #[must_use]
    pub fn with_clock(mut self, clock: Arc<HeldClock>) -> Self {
        self.clock = Some(clock);
        self
    }

    /// This runner with the reader's local time stated by `offset`, which each run asks at its
    /// own moment and hands the worker as [`Request::utc_offset_seconds`].
    ///
    /// The offset is this viewer's state, as the window's view is: it says how the reader's
    /// clock reads, and asking it is not a call out of the process for the script (CLAUDE.md's
    /// JavaScript exclusion). **A runner no host stated one for reads UTC**, and that is a choice
    /// written down rather than a silence (ADR 9193): the worker cannot read a zone, and a host
    /// that cannot read one either has no better answer to give.
    #[must_use]
    pub fn with_local_offset(mut self, offset: LocalOffset) -> Self {
        self.local_offset = Some(offset);
        self
    }

    /// The request a run at this moment asks for, with the host's local offset at that moment, and
    /// nothing yet of the document's fields or state ([`State::tell`]).
    fn request_now(&self, event: &ScriptEvent<'_>) -> Request {
        let moment = now();
        let offset = self
            .local_offset
            .as_ref()
            .map_or(0, |offset| offset.at(moment));
        let bare = ScriptEvent {
            fields: &[],
            document: None,
            ..*event
        };
        Request::of(&bare, moment, offset)
    }

    /// The moment a question's wait is measured at.
    fn read_clock(&self) -> Instant {
        self.clock
            .as_ref()
            .map_or_else(Instant::now, |clock| clock.now())
    }

    /// How many workers this runner has started.
    #[must_use]
    pub fn spawns(&self) -> usize {
        self.state().spawns
    }

    /// Each worker lost, with the trigger it was running.
    #[must_use]
    pub fn deaths(&self) -> Vec<Death> {
        self.state().deaths.clone()
    }

    /// What the running worker reported its kernel granted, where a worker is running.
    #[must_use]
    pub fn confinement(&self) -> Option<pdf_sandbox::lockdown::Confinement> {
        self.state().host.as_ref().map(Host::confinement)
    }

    /// What the first worker's start and first run cost, once both have happened.
    #[must_use]
    pub fn open_cost(&self) -> Option<OpenCost> {
        self.state().open_cost
    }

    /// The state, recovered from a poisoned lock: nothing under it panics, so a poisoned lock is a
    /// panic elsewhere, and the state is still whole.
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The worker program.
    fn program(&self) -> Result<PathBuf, String> {
        if let Some(program) = &self.program {
            return Ok(program.clone());
        }
        confined_transport::program_beside_executable(
            crate::WORKER_PROGRAM,
            crate::WORKER_PATH_VARIABLE,
        )
        .map_err(|missing| {
            format!(
                "the script worker `{}` was {missing}; build it with `cargo build -p \
                 pdf-script-worker --features engine --bins`, or name it in {}",
                crate::WORKER_PROGRAM,
                crate::WORKER_PATH_VARIABLE
            )
        })
    }

    /// Runs one event in the worker, starting one where none is running.
    fn run_event(&self, event: &ScriptEvent<'_>) -> Result<Outcome, Vec<String>> {
        let mut state = self.state();
        state.holding = false;
        let subject = subject(event);
        for field in event.fields {
            state.fields.insert(field.name.clone(), field.clone());
        }
        if let Some(document) = event.document {
            // A new worker is told of the fields held here, so one that is gone leaves with the
            // realm's (ADR 10229).
            if let Some(names) = &document.fields {
                let names: std::collections::BTreeSet<&str> =
                    names.iter().map(String::as_str).collect();
                state.fields.retain(|name, _| names.contains(name.as_str()));
            }
            state.document = Some(document.clone());
            state.document_told = DocumentTold::Owed;
        }
        if event.site == ScriptSite::Library
            && state.library.len() < MAX_LIBRARY
            && !state
                .library
                .iter()
                .any(|(label, text)| label == event.label && text == event.script)
        {
            state
                .library
                .push((event.label.to_owned(), event.script.to_owned()));
        }
        if let Some(stopped) = &state.stopped {
            return Err(vec![stopped.clone()]);
        }
        if event.script.len() > MAX_SCRIPT_BYTES {
            state.owe(event.fields.len(), false);
            return Err(vec![format!(
                "{subject} is not run: it is {} bytes, past the {MAX_SCRIPT_BYTES} a script \
                 worker is handed",
                event.script.len()
            )]);
        }
        self.expire(&mut state);
        self.drain(&mut state);
        if state.waiting.is_some() || !state.queued.is_empty() {
            return self.queue(&mut state, event, subject);
        }

        let mut report = Vec::new();
        let replaced = state.host.is_none() && self.start_host(&mut state, &mut report)?;
        let owed = std::mem::take(&mut state.held_library) == LibraryState::Owed;
        if owed || replaced {
            self.restore(&mut state, event, &mut report);
            if state.host.is_none() {
                return Err(report);
            }
        }

        let mut request = self.request_now(event);
        state.tell(&mut request, event.fields);
        match self.exchange(&mut state, event.site, &subject, request, &mut report) {
            Ok(Exchanged::Finished(mut outcome)) => {
                if !report.is_empty() {
                    report.append(&mut outcome.log);
                    outcome.log = report;
                }
                Ok(outcome)
            }
            Ok(Exchanged::Asked(question)) => {
                state.holding = true;
                let mut outcome = Outcome::unchanged(Ending::Finished);
                outcome.notes.push(format!(
                    "{subject} asked {} and is held in its worker until the person answers; \
                     what it does is applied then (ADR 1627)",
                    question.summary()
                ));
                outcome.log = report;
                state.waiting = Some(Waiting {
                    question,
                    taken: false,
                    since: self.read_clock(),
                    site: event.site,
                    field: event.field.to_owned(),
                    subject,
                });
                Ok(outcome)
            }
            Err(()) => Err(report),
        }
    }

    /// Starts the worker, which is not running; answers whether it replaces one that was lost, in
    /// which case what it needs to know is the caller's to tell it ([`Self::restore`]).
    ///
    /// # Errors
    ///
    /// The sentences saying why no worker will run, once none can.
    fn start_host(&self, state: &mut State, report: &mut Vec<String>) -> Result<bool, Vec<String>> {
        let program = self.program().map_err(|sentence| {
            let stopped = format!("scripts stopped running for this document: {sentence}");
            state.stopped = Some(stopped.clone());
            vec![stopped]
        })?;
        let started = Instant::now();
        match Host::start_under(
            &program,
            &IDENTITY,
            pdf_sandbox::lockdown::Profile::Script,
            &Canceller::new(),
        ) {
            Ok(host) => {
                if let Some(shortfall) = host.confinement().shortfall() {
                    report.push(format!("the script worker started: {shortfall}"));
                }
                if state.open_cost.is_none() && state.pending_spawn.is_none() {
                    state.pending_spawn = Some(started.elapsed());
                }
                state.host = Some(host);
                state.held.clear();
                state.held_bytes = 0;
                state.timer = None;
                state.timer_bytes = 0;
                state.told = false;
                if state.document_told == DocumentTold::Told {
                    state.document_told = DocumentTold::Owed;
                }
                state.spawns = state.spawns.saturating_add(1);
                Ok(state.spawns > 1)
            }
            Err(error) => {
                let stopped = format!("scripts stopped running for this document: {error}");
                state.stopped = Some(stopped.clone());
                Err(vec![stopped])
            }
        }
    }

    /// Why a form script cannot be handed to the worker now, where it cannot.
    fn form_run_refusal(&self, state: &mut State, subject: &str, script: &str) -> Option<String> {
        if let Some(stopped) = &state.stopped {
            return Some(stopped.clone());
        }
        if script.len() > MAX_SCRIPT_BYTES {
            return Some(format!(
                "{subject} is not run: it is {} bytes, past the {MAX_SCRIPT_BYTES} a script \
                 worker is handed",
                script.len()
            ));
        }
        self.expire(state);
        self.drain(state);
        (state.waiting.is_some() || !state.queued.is_empty()).then(|| {
            format!(
                "{subject} is not run: a script of this document is waiting on a person's \
                 answer, and the worker is held in it"
            )
        })
    }

    /// Runs one script of an XFA form's in the worker, answering the questions it puts about the
    /// form from `form`, under the deadline of one run (ADR 2524).
    ///
    /// Not run, and said so, when no worker will start, when a script of this document waits on a
    /// person's answer (the worker is then held in that script), or when the script is past the
    /// bound a run carries. A worker lost in the run is replaced at the next trigger, as for a
    /// JavaScript one; a run that reached the deadline reports itself past `steps_left`, so that
    /// the activation it belongs to ends there (XFA 3.3 page 380 recommends a means of ending a
    /// seemingly infinite loop, and a script that spends the wall clock is one).
    fn run_form(
        &self,
        form: &mut dyn FormAnswers,
        node: usize,
        language: FormLanguage,
        script: &str,
        steps_left: u64,
    ) -> Ran {
        let refused = |sentence: String| Ran {
            steps: 0,
            outcome: Err(sentence),
        };
        let subject = format!("a {} script of container {node}", language.name());
        let mut state = self.state();
        if let Some(why) = self.form_run_refusal(&mut state, &subject, script) {
            return refused(why);
        }
        let Ok(here) = u32::try_from(node) else {
            return refused(format!(
                "{subject} is not run: its container's number is past u32"
            ));
        };
        let mut report = Vec::new();
        if state.host.is_none() {
            match self.start_host(&mut state, &mut report) {
                // The library a lost worker held is the JavaScript path's to tell its successor,
                // at the next trigger it handles, because it needs a trigger to do it with.
                Ok(true) => state.held_library = LibraryState::Owed,
                Ok(false) => {}
                Err(sentences) => return refused(sentences.join("; ")),
            }
        }
        let site = ScriptSite::Field(Trigger::Calculate);
        let run = FormRun {
            node: here,
            language,
            steps_left,
            wall: self.wall,
            script: script.to_owned(),
        };
        let Some(host) = state.host.as_mut() else {
            return refused(format!("{subject} is not run: no script worker is running"));
        };
        let canceller = host.canceller();
        let exchanged = within(self.deadline, &canceller, || converse(host, form, &run));
        let (conversed, fired) = match exchanged {
            Ok(result) => result,
            Err(sentence) => return refused(format!("{subject} is not run: {sentence}")),
        };
        let lost = |state: &mut State, cause: Cause, report: &mut Vec<String>| {
            lose(state, site, &subject, cause, report);
        };
        match conversed {
            Conversed::Done(done) => {
                let steps = match charged(done.steps, steps_left) {
                    Ok(steps) => steps,
                    Err(sentence) => {
                        if let Some(host) = state.host.take() {
                            host.canceller().cancel();
                        }
                        lost(&mut state, Cause::Garbled(sentence), &mut report);
                        // Past what it was handed, so the activation ends here too.
                        return Ran {
                            steps: steps_left.saturating_add(1),
                            outcome: Err(report.join("; ")),
                        };
                    }
                };
                if fired {
                    lost(&mut state, Cause::Late(self.deadline), &mut report);
                }
                Ran {
                    steps,
                    outcome: done.outcome.map_err(|sentence| {
                        if report.is_empty() {
                            sentence
                        } else {
                            format!("{}; {sentence}", report.join("; "))
                        }
                    }),
                }
            }
            Conversed::Lost(TransportError::Cancelled) if fired => {
                lost(&mut state, Cause::Deadline(self.deadline), &mut report);
                Ran {
                    steps: steps_left.saturating_add(1),
                    outcome: Err(report.join("; ")),
                }
            }
            Conversed::Lost(error) => {
                let detail = match error {
                    TransportError::WorkerDied { detail } => detail,
                    other => other.to_string(),
                };
                lost(&mut state, Cause::Died(detail), &mut report);
                refused(report.join("; "))
            }
            Conversed::Garbled(sentence) => {
                if let Some(host) = state.host.take() {
                    host.canceller().cancel();
                }
                lost(&mut state, Cause::Garbled(sentence), &mut report);
                refused(report.join("; "))
            }
        }
    }

    /// Queues a trigger behind the script that waits, and answers that it is held.
    fn queue(
        &self,
        state: &mut State,
        event: &ScriptEvent<'_>,
        subject: String,
    ) -> Result<Outcome, Vec<String>> {
        if state.queued.len() >= MAX_QUEUED {
            state.owe(event.fields.len(), false);
            return Err(vec![format!(
                "{subject} is not run: a script of this document waits on the person's answer \
                 and {MAX_QUEUED} triggers already wait behind it"
            )]);
        }
        let mut request = self.request_now(event);
        state.tell(&mut request, event.fields);
        state.holding = true;
        let mut outcome = Outcome::unchanged(Ending::Finished);
        outcome.notes.push(format!(
            "{subject} waits behind a script of this document that asked the person a question, \
             and runs in order once that is answered (ADR 1627)"
        ));
        state.queued.push_back(Queued { request, subject });
        Ok(outcome)
    }

    /// The question a script of this document is waiting on, handed over once: `None` where none
    /// waits, and where this one has been taken already (ADR 1628).
    ///
    /// What a host polls after every command, to put the question to the person on its own
    /// thread; [`Self::answer`] is how the answer comes back. Triggers still queued behind an
    /// answered question run here first, for at most `DRAIN_TIME`.
    pub fn take_question(&self) -> Option<Question> {
        let mut state = self.state();
        self.expire(&mut state);
        // A queue a drain left part of runs on here, a host's poll after each command being the
        // runner's next chance.
        self.drain(&mut state);
        let waiting = state.waiting.as_mut()?;
        if waiting.taken {
            return None;
        }
        waiting.taken = true;
        Some(waiting.question.clone())
    }

    /// The person's answer to the question last taken: the held script resumes in its worker under
    /// a fresh deadline per trigger, finishes, and the triggers queued behind it run in order; each
    /// finished run waits for [`ScriptRunner::take_resumed`] (ADR 1627).
    ///
    /// Nothing waits where the question's wait has run out, or the worker was lost, and then the
    /// answer is kept nowhere. **An answer is only ever the taken question's** (ADR 1641): the wait
    /// is checked first, so an answer that arrives after it ran out is not handed to a question a
    /// queued script asked since, which the host has not taken and the person has not read.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "the answer is the host's to hand over, and a host hands over what the person gave"
    )]
    pub fn answer(&self, answer: Answer) {
        let mut state = self.state();
        self.expire(&mut state);
        if !state.waiting.as_ref().is_some_and(|waiting| waiting.taken) {
            return;
        }
        self.resume(&mut state, &answer, None);
    }

    /// Whether a question a host took has been withdrawn since last asked: its wait ran out and
    /// the runner answered it as a closed dialogue answers, so the host drops the card it shows.
    /// True once per withdrawal, and never for a question no host took (ADR 1641).
    ///
    /// A host asks this before [`Self::take_question`] in the same poll, so that a card is dropped
    /// before the card of a question a queued script asked since is put.
    pub fn question_withdrawn(&self) -> bool {
        let mut state = self.state();
        self.expire(&mut state);
        std::mem::take(&mut state.withdrawn)
    }

    /// Whether this runner holds nothing a host's poll would be answered with: no script held on
    /// a person's answer, so no question to take and none whose wait can run out; no trigger
    /// queued behind one; no finished run untaken; and no withdrawal unsaid.
    ///
    /// **Only a run changes it from true.** A question, a withdrawal and a resumed run all follow
    /// from a script held on a person, and a script is held only by a run; so a host told `true`
    /// knows every poll's answer until it hands this runner its next run, which is what lets the
    /// confined worker's relay stop asking the window (ADR 5447).
    #[must_use]
    pub fn holds_nothing(&self) -> bool {
        let state = self.state();
        state.waiting.is_none()
            && state.queued.is_empty()
            && state.resumed.is_empty()
            && !state.withdrawn
    }

    /// When the question a host has taken is withdrawn if nobody answers it: the moment a host
    /// with nothing else to do wakes to ask [`Self::question_withdrawn`], so that the card is
    /// dropped as the wait runs out rather than at the person's next action, the runner keeping no
    /// thread of its own (ADR 1641). `None` where no taken question waits.
    #[must_use]
    pub fn question_deadline(&self) -> Option<Instant> {
        let state = self.state();
        let waiting = state.waiting.as_ref().filter(|waiting| waiting.taken)?;
        waiting.since.checked_add(self.answer_wait)
    }

    /// Answers a question whose wait has run out with its closed-dialogue answer: at the moment
    /// [`Self::question_deadline`] names, so that a host woken then finds it withdrawn.
    fn expire(&self, state: &mut State) {
        let now = self.read_clock();
        let expired = state.waiting.as_ref().is_some_and(|waiting| {
            now.saturating_duration_since(waiting.since) >= self.answer_wait
        });
        if !expired {
            return;
        }
        let Some((question, taken)) = state
            .waiting
            .as_ref()
            .map(|waiting| (waiting.question.clone(), waiting.taken))
        else {
            return;
        };
        state.withdrawn |= taken;
        let note = format!(
            "its question was not answered within {} ms, so the runner answered it as a closed \
             dialogue answers (ADR 1627)",
            self.answer_wait.as_millis()
        );
        self.resume(state, &question.dismissed(), Some(note));
    }

    /// Hands the held script its answer, keeps what it then did, and runs the queue behind it
    /// until a run finishes asking another question or the queue is empty.
    fn resume(&self, state: &mut State, answer: &Answer, note: Option<String>) {
        let Some(waiting) = state.waiting.take() else {
            return;
        };
        let mut report = Vec::new();
        let finished = match self.send(
            state,
            waiting.site,
            &waiting.subject,
            FRAME_ANSWER,
            &encode_answer(answer),
            &mut report,
        ) {
            Ok(Reply::Outcome(outcome)) => Some(outcome),
            Ok(Reply::Refused(sentence)) => {
                report.push(format!("{} did not resume: {sentence}", waiting.subject));
                None
            }
            Ok(Reply::Asked(_)) => {
                if let Some(host) = state.host.take() {
                    host.canceller().cancel();
                }
                // The engine puts one question per run, so this is no answer of an honest worker's.
                let cause =
                    Cause::Garbled("a second question where its outcome was due".to_owned());
                lose(state, waiting.site, &waiting.subject, cause, &mut report);
                None
            }
            Err(()) => None,
        };
        let mut result = finished.map_or_else(
            || ScriptResult {
                rc: true,
                value: None,
                change: None,
                edits: Vec::new(),
                report: Vec::new(),
            },
            |outcome| outcome.result(),
        );
        if let Some(note) = note {
            result.report.insert(0, note);
        }
        carry(state, waiting.site, &waiting.field, &result);
        result.report.extend(report);
        state.resumed.push_back(Resumed {
            site: waiting.site,
            field: waiting.field,
            result,
        });
        self.drain(state);
    }

    /// Runs the queue in order until a run asks a question, the queue is empty, or
    /// [`DRAIN_TIME`] has passed.
    fn drain(&self, state: &mut State) {
        let started = Instant::now();
        while state.waiting.is_none() && started.elapsed() < DRAIN_TIME {
            let Some(queued) = state.queued.pop_front() else {
                break;
            };
            self.run_queued(state, queued);
        }
    }

    /// Runs one trigger that waited in the queue, keeping what it did.
    fn run_queued(&self, state: &mut State, queued: Queued) {
        let site = queued.request.site;
        let field = queued.request.field.clone();
        let mut report = Vec::new();
        let outcome = if state.host.is_some() {
            self.exchange(state, site, &queued.subject, queued.request, &mut report)
        } else {
            report.push(format!(
                "{} is not run: the script worker it waited for was lost",
                queued.subject
            ));
            Err(())
        };
        match outcome {
            Ok(Exchanged::Asked(question)) => {
                state.waiting = Some(Waiting {
                    question,
                    taken: false,
                    since: self.read_clock(),
                    site,
                    field,
                    subject: queued.subject,
                });
            }
            Ok(Exchanged::Finished(outcome)) => {
                let mut result = outcome.result();
                result.report.extend(report);
                carry(state, site, &field, &result);
                state.resumed.push_back(Resumed {
                    site,
                    field,
                    result,
                });
            }
            Err(()) => state.resumed.push_back(Resumed {
                site,
                field,
                result: ScriptResult {
                    rc: true,
                    value: None,
                    change: None,
                    edits: Vec::new(),
                    report,
                },
            }),
        }
    }

    /// Tells a worker started after a loss what its realm held: every field, and every
    /// document-level script run so far, each run again with its edits set aside; the trigger that
    /// comes next tells every field and the document once more, over what those scripts wrote.
    fn restore(&self, state: &mut State, event: &ScriptEvent<'_>, report: &mut Vec<String>) {
        let library = state.library.clone();
        for (label, text) in library {
            if event.site == ScriptSite::Library && event.label == label && event.script == text {
                continue;
            }
            let mut request = self.request_now(event);
            request.site = ScriptSite::Library;
            request.field = String::new();
            request.label.clone_from(&label);
            request.script = text;
            request.event = pdf_script::Event {
                value: String::new(),
                change: String::new(),
                selection_start: 0,
                selection_end: 0,
                will_commit: false,
                commit_key: 0,
                field_full: false,
                change_ex: String::new(),
                source: String::new(),
                shift: false,
                modifier: false,
                key_down: false,
                rich_value: String::new(),
            };
            state.tell(&mut request, &[]);
            let subject = format!("the document-level script {label}");
            let exchanged =
                match self.exchange(state, ScriptSite::Library, &subject, request, report) {
                    // A library run again asked the person once already; its question is answered as a
                    // closed dialogue answers rather than put twice.
                    Ok(Exchanged::Asked(question)) => self
                        .send(
                            state,
                            ScriptSite::Library,
                            &subject,
                            FRAME_ANSWER,
                            &encode_answer(&question.dismissed()),
                            report,
                        )
                        .map(|reply| match reply {
                            Reply::Outcome(outcome) => outcome,
                            _ => Outcome::unchanged(Ending::Declined(
                                "it did not finish after its question".to_owned(),
                            )),
                        }),
                    Ok(Exchanged::Finished(outcome)) => Ok(outcome),
                    Err(()) => Err(()),
                };
            match exchanged {
                Ok(outcome) if outcome.ending == Ending::Finished => {}
                Ok(outcome) => report.push(format!(
                    "{subject}, run again in a new script worker, {}",
                    outcome
                        .ending
                        .sentence()
                        .unwrap_or_else(|| "did not finish".to_owned())
                )),
                Err(()) => return,
            }
        }
        // What a library writes when it runs, the realm makes in its own table over what it was
        // told, and the person's changes since the first time it ran are the later ones.
        state.owe(1, true);
    }

    /// [`Self::attempt`], and what a run that did not reach the realm carried handed to the next
    /// ([`State::hand_on`]): the host counts each field as told once it has handed it over, and
    /// does not tell it again (ADR 9953).
    fn exchange(
        &self,
        state: &mut State,
        site: ScriptSite,
        subject: &str,
        request: Request,
        report: &mut Vec<String>,
    ) -> Result<Exchanged, ()> {
        let (fields, document) = (request.fields.len(), request.document.is_some());
        let exchanged = self.attempt(state, site, subject, request, report);
        if exchanged.is_err() {
            state.hand_on(fields, document);
        }
        exchanged
    }

    /// Sends one request to the running worker under the deadline, the script crossing first where
    /// the worker does not hold it, and reads the outcome back; or records the loss and answers
    /// `Err` with the sentences in `report`.
    fn attempt(
        &self,
        state: &mut State,
        site: ScriptSite,
        subject: &str,
        mut request: Request,
        report: &mut Vec<String>,
    ) -> Result<Exchanged, ()> {
        let text = std::mem::take(&mut request.script);
        let timer = site == ScriptSite::Timer;
        let held = if timer {
            (state.timer.as_ref() == Some(&text)).then_some(TIMER_SLOT)
        } else {
            state.held.get(&text).copied()
        };
        // A timer's expression leaves the slot as the next one arrives, on both sides.
        let leaving = if timer { state.timer_bytes } else { 0 };
        let (new_script, index) = if let Some(index) = held {
            (None, index)
        } else {
            let index = if timer { TIMER_SLOT } else { state.next_index };
            if state
                .held_bytes
                .saturating_sub(leaving)
                .saturating_add(text.len())
                > MAX_HELD_BYTES
            {
                report.push(format!(
                    "{subject} is not run: the script worker holds {} bytes of this document's \
                     scripts and it would take them past {MAX_HELD_BYTES}",
                    state.held_bytes
                ));
                return Err(());
            }
            (Some((index, text)), index)
        };
        let mut run = Run {
            new_script,
            script: index,
            request,
            wall: self.wall,
        };
        let bytes = encode_run(&run);
        if bytes.len() > MAX_RUN_BYTES {
            report.push(format!(
                "{subject} is not run: its event is {} bytes, past the {MAX_RUN_BYTES} a script \
                 worker reads",
                bytes.len()
            ));
            if run.request.document.take().is_some() && encode_run(&run).len() <= MAX_RUN_BYTES {
                state.document_told = DocumentTold::TooLong;
                report.push(
                    "the document's annotations, layers and pages are too much for one run to \
                     carry: until they are less, its scripts read them as they were last told"
                        .to_owned(),
                );
            }
            return Err(());
        }

        let started = Instant::now();
        let reply = self.send(state, site, subject, FRAME_RUN, &bytes, report)?;
        let spent = started.elapsed();
        if let Some((index, text)) = run.new_script {
            state.held_bytes = state
                .held_bytes
                .saturating_sub(leaving)
                .saturating_add(text.len());
            if timer {
                state.timer_bytes = text.len();
                state.timer = Some(text);
            } else {
                state.held.insert(text, index);
                state.next_index = state.next_index.saturating_add(1);
            }
        }
        if let Some(spawn) = state.pending_spawn.take() {
            state.open_cost = Some(OpenCost {
                spawn,
                first_run: spent,
            });
        }
        match reply {
            Reply::Outcome(outcome) => Ok(Exchanged::Finished(outcome)),
            Reply::Asked(question) => Ok(Exchanged::Asked(question)),
            Reply::Refused(sentence) => {
                // A refusal may come before the worker held the text or after: which expression
                // the slot holds is no longer known, and running it by index could run the last.
                if timer {
                    state.timer = None;
                }
                report.push(format!("{subject} is not run: {sentence}"));
                Err(())
            }
        }
    }

    /// Sends one frame to the running worker under the deadline and reads its reply; or records
    /// the loss and answers `Err` with the sentences in `report`.
    ///
    /// **The deadline is the exchange's**: a run's ends when the worker answers it, with its
    /// outcome or with a question, and the exchange that carries the answer to a question has a
    /// deadline of its own, as long, from the moment the answer is sent. The time between, which is
    /// a person reading, is no exchange's; the engine's own wall budget leaves it out the same way
    /// (ADR 1627).
    fn send(
        &self,
        state: &mut State,
        site: ScriptSite,
        subject: &str,
        kind: u8,
        bytes: &[u8],
        report: &mut Vec<String>,
    ) -> Result<Reply, ()> {
        let Some(host) = state.host.as_mut() else {
            return Err(());
        };
        let canceller = host.canceller();
        let exchanged = within(self.deadline, &canceller, || {
            host.exchange(kind, bytes, None)
        });
        let (answer, fired) = match exchanged {
            Ok(result) => result,
            Err(sentence) => {
                report.push(format!("{subject} is not run: {sentence}"));
                return Err(());
            }
        };
        let reply = match answer {
            Ok((kind, payload)) => decode_reply(kind, &payload),
            Err(TransportError::Cancelled) if fired => {
                lose(state, site, subject, Cause::Deadline(self.deadline), report);
                return Err(());
            }
            Err(error) => {
                let detail = match error {
                    TransportError::WorkerDied { detail } => detail,
                    other => other.to_string(),
                };
                lose(state, site, subject, Cause::Died(detail), report);
                return Err(());
            }
        };
        match reply {
            Ok(reply) if fired => answered_late(state, site, subject, self.deadline, reply, report),
            Ok(reply) => Ok(reply),
            Err(error) => {
                if let Some(host) = state.host.take() {
                    host.canceller().cancel();
                }
                lose(
                    state,
                    site,
                    subject,
                    Cause::Garbled(error.to_string()),
                    report,
                );
                Err(())
            }
        }
    }
}

/// How a conversation about a form's script ended.
enum Conversed {
    /// The worker said the run was over.
    Done(Done),
    /// The pipe or the worker failed.
    Lost(TransportError),
    /// The worker said something this side does not read.
    Garbled(String),
}

/// Sends the run and answers the worker's questions about `form` until it says the run is over.
///
/// **Every number a question carries is the worker's claim**: a container is looked up in the
/// form and one it does not hold reads as null and refuses an assignment, a list is held to
/// [`MAX_NODES`], a text to [`MAX_VALUE_BYTES`], and the questions to [`MAX_QUESTIONS`], after
/// which each is answered with a sentence and the script ends with the error it is.
fn converse(host: &mut Host, form: &mut dyn FormAnswers, run: &FormRun) -> Conversed {
    if let Err(error) = host.send(FRAME_FORM_RUN, &encode_form_run(run), None) {
        return Conversed::Lost(error);
    }
    let here = usize::try_from(run.node).unwrap_or(usize::MAX);
    let mut asked = 0usize;
    loop {
        let (kind, payload) = match host.receive() {
            Ok(frame) => frame,
            Err(error) => return Conversed::Lost(error),
        };
        let question = match decode_question(kind, &payload) {
            Ok(question) => question,
            Err(error) => return Conversed::Garbled(error.to_string()),
        };
        if let FormQuestion::Done(done) = question {
            return Conversed::Done(done);
        }
        asked = asked.saturating_add(1);
        let answer = answer_form(form, here, &question, asked > MAX_QUESTIONS);
        let (kind, bytes) = encode_form_answer(&answer);
        if let Err(error) = host.send(kind, &bytes, None) {
            return Conversed::Lost(error);
        }
    }
}

/// The answer to one question about `form`, or a refusal where `exhausted`.
fn answer_form(
    form: &mut dyn FormAnswers,
    here: usize,
    question: &FormQuestion,
    exhausted: bool,
) -> FormAnswer {
    // A bound of this side's is said in its own words, as `FormError::Unasked`: the form itself
    // was not asked (ADR 6806).
    let too_many = || {
        FormError::Unasked(format!(
            "a run of more than {MAX_QUESTIONS} questions about the form"
        ))
    };
    match question {
        FormQuestion::Resolve(path) => FormAnswer::Nodes(if exhausted {
            Err(too_many())
        } else {
            told(form, here, path)
        }),
        // A path from a container the worker names is that container's children (XFA 3.3 page
        // 107's `resolveNode` of a node), so it is the path qualified by `$` from there; the
        // number is the worker's claim, and one the form does not hold names nothing.
        FormQuestion::ResolveFrom(from, path) => FormAnswer::Nodes(if exhausted {
            Err(too_many())
        } else {
            let qualified: Vec<Step> = std::iter::once(Step {
                name: "$".to_owned(),
                occurrence: Occurrence::Same,
            })
            .chain(path.iter().cloned())
            .collect();
            told(
                form,
                usize::try_from(*from).unwrap_or(usize::MAX),
                &qualified,
            )
        }),
        FormQuestion::Read(node) => FormAnswer::Value(if exhausted {
            Err(too_many())
        } else {
            match form.value(usize::try_from(*node).unwrap_or(usize::MAX)) {
                Ok(Scalar::Text(text)) if text.len() > MAX_VALUE_BYTES => {
                    Err(FormError::Unasked(format!(
                        "the value is {} bytes, past the {MAX_VALUE_BYTES} a script is told",
                        text.len()
                    )))
                }
                value => value,
            }
        }),
        FormQuestion::Write(node, value) => FormAnswer::Ack(if exhausted {
            Err(too_many())
        } else {
            form.set(usize::try_from(*node).unwrap_or(usize::MAX), value.clone())
        }),
        // The caller returns on `Done` before it asks.
        FormQuestion::Done(_) => FormAnswer::Ack(Err(FormError::Unasked(
            "a run's end is not a question".to_owned(),
        ))),
    }
}

/// The containers `path` names from `from`, as the numbers a worker is told, held to
/// [`MAX_NODES`].
fn told(form: &mut dyn FormAnswers, from: usize, path: &[Step]) -> Result<Vec<u32>, FormError> {
    // The wire carries the form's refusal as the variant it is (ADR 6806); the worker composes its
    // words into the script's error.
    let nodes = form.resolve(from, path)?;
    if nodes.len() > MAX_NODES {
        return Err(FormError::Unasked(format!(
            "the reference names {} objects, past the {MAX_NODES} a script is told",
            nodes.len()
        )));
    }
    nodes
        .into_iter()
        .map(|node| {
            u32::try_from(node)
                .map_err(|_| FormError::Unasked("a container's number is past u32".to_owned()))
        })
        .collect()
}

/// A clock that stands still until its holder moves it: what a test hands a runner through
/// [`ScriptWorker::with_clock`], so that a question's wait runs out when the test says and never
/// while the machine happens to be slow (ADR 1794).
///
/// A runner reads the time for one thing only — how long a question has waited on the person — and
/// reads it here when it was given this clock.
#[derive(Debug)]
pub struct HeldClock {
    /// The moment the clock reads.
    now: Mutex<Instant>,
}

impl HeldClock {
    /// A clock that reads the moment it was made, until it is moved.
    #[must_use]
    pub fn new() -> Self {
        Self {
            now: Mutex::new(Instant::now()),
        }
    }

    /// The moment it reads.
    #[must_use]
    pub fn now(&self) -> Instant {
        *self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Moves it on by `by`, and answers the moment it then reads; `None`, the clock unmoved, where
    /// that is past what an [`Instant`] can hold.
    #[must_use]
    pub fn advance(&self, by: Duration) -> Option<Instant> {
        let mut now = self.now.lock().unwrap_or_else(PoisonError::into_inner);
        *now = now.checked_add(by)?;
        Some(*now)
    }
}

impl Default for HeldClock {
    fn default() -> Self {
        Self::new()
    }
}

/// The steps the host charges a run whose worker reports `reported` of the `handed` it was given
/// (review 2385's W10): the count is the worker's claim, and the step budget is the host's.
///
/// - **More than one past `handed`** is no count an engine makes: `pdf_formcalc`'s evaluator
///   stops at the first step past its budget, and the budget is at most `handed`. The worker is
///   refused as one that garbled its reply.
/// - **At least one**, whatever the worker says: a run is a round trip the host paid for, so a
///   cascade of calculations (XFA 3.3 page 379) runs at most `handed` scripts whatever counts come
///   back, and page 380's means of ending a seemingly infinite loop does not rest on the worker's
///   word. The one honest count this raises is a script with no expression in it, which costs one
///   step on this route rather than none.
///
/// # Errors
///
/// The sentence that names the count, where it is past what an engine can report.
fn charged(reported: u64, handed: u64) -> Result<u64, String> {
    if reported > handed.saturating_add(1) {
        return Err(format!(
            "it reported {reported} steps of a run handed {handed}, more than an engine stops at"
        ));
    }
    Ok(reported.max(1))
}

/// Records a lost worker, and stops starting new ones once a document has lost enough.
fn lose(
    state: &mut State,
    site: ScriptSite,
    subject: &str,
    cause: Cause,
    report: &mut Vec<String>,
) {
    state.host = None;
    let death = Death {
        site,
        subject: subject.to_owned(),
        cause,
    };
    report.push(death.sentence());
    state.deaths.push(death);
    if state.deaths.len() >= MAX_DEATHS {
        state.stopped = Some(format!(
            "scripts stopped running for this document: {} script workers were lost, the last \
             running {subject}",
            state.deaths.len()
        ));
    } else {
        report.push("the next trigger starts another script worker".to_owned());
    }
}

/// What is kept of `reply`, which arrived as the deadline ran out: the worker is lost either way
/// and counted as every lost worker is. An outcome is still the run's; a question is not put,
/// because the script that would have its answer went with the worker.
fn answered_late(
    state: &mut State,
    site: ScriptSite,
    subject: &str,
    deadline: Duration,
    reply: Reply,
    report: &mut Vec<String>,
) -> Result<Reply, ()> {
    match reply {
        Reply::Asked(_) => {
            lose(state, site, subject, Cause::Deadline(deadline), report);
            Err(())
        }
        Reply::Outcome(_) | Reply::Refused(_) => {
            lose(state, site, subject, Cause::Late(deadline), report);
            Ok(reply)
        }
    }
}

/// The script an event runs, as a report names it.
fn subject(event: &ScriptEvent<'_>) -> String {
    let on = |what: &str| {
        if event.field.is_empty() {
            what.to_owned()
        } else {
            event.field.to_owned()
        }
    };
    match event.site {
        ScriptSite::Field(trigger) => format!("the {} script of {}", trigger.noun(), event.field),
        ScriptSite::Annotation(trigger) => {
            format!("the /{} script of {}", trigger.key(), on("an annotation"))
        }
        ScriptSite::Page(pdf_model::action::PageTrigger::Open) => {
            format!("the open script of page {}", event.page.saturating_add(1))
        }
        ScriptSite::Page(pdf_model::action::PageTrigger::Close) => {
            format!("the close script of page {}", event.page.saturating_add(1))
        }
        ScriptSite::OpenAction => "the document's open action".to_owned(),
        ScriptSite::Library => format!("the document-level script {}", event.label),
        ScriptSite::Document(trigger) => format!("the document's /{} script", trigger.key()),
        ScriptSite::Timer => "a timer's expression".to_owned(),
        ScriptSite::Outline { .. } => format!("the script of the outline item {:?}", event.label),
    }
}

/// Now, in milliseconds since 1970: the moment `Date` answers for one run.
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

impl Default for ScriptWorker {
    fn default() -> Self {
        Self::new()
    }
}

impl ScriptRunner for ScriptWorker {
    fn run(&self, event: &ScriptEvent<'_>) -> ScriptResult {
        match self.run_event(event) {
            Ok(outcome) => outcome.result(),
            Err(report) => ScriptResult {
                rc: true,
                value: None,
                change: None,
                edits: Vec::new(),
                report,
            },
        }
    }

    fn run_form_script_asking(
        &self,
        form: &mut dyn FormAnswers,
        node: usize,
        language: FormLanguage,
        script: &str,
        steps_left: u64,
    ) -> Ran {
        self.run_form(form, node, language, script, steps_left)
    }

    fn waiting(&self) -> bool {
        self.state().holding
    }

    fn take_resumed(&self) -> Option<Resumed> {
        let mut state = self.state();
        self.expire(&mut state);
        state.resumed.pop_front()
    }
}

/// Writes what a finished run changed over the fields and the document the triggers queued behind
/// it carry: each was told them before that run ended, and the run's write is the later one (ADR
/// 9886). The runner's own record of both takes the same changes, since it is what a refused or a
/// lost run's successor carries. Each change is made as the realm made it (`pdf_script::told`).
///
/// A calculation's answer is a change too, the host's to make of `event.value` once it takes the
/// run: a calculation queued behind reads it, as it does where nothing asks a question. The realm
/// does not hold it, so the next run tells it.
///
/// A reset is not carried, since what it leaves is the document's default, which this side does not
/// hold; the host tells of the reset fields with its next trigger.
fn carry(state: &mut State, site: ScriptSite, field: &str, result: &ScriptResult) {
    write_over(state, &result.edits);
    let Some(value) = result
        .value
        .as_ref()
        .filter(|_| result.rc && site == ScriptSite::Field(Trigger::Calculate))
    else {
        return;
    };
    let answer = ScriptEdit::Value {
        field: field.to_owned(),
        value: value.clone(),
    };
    write_over(state, std::slice::from_ref(&answer));
    match (state.queued.front_mut(), state.fields.get(field)) {
        (Some(next), Some(calculated)) => {
            let told = &mut next.request.fields;
            if !told.iter().any(|held| held.name == field) {
                told.push(calculated.clone());
            }
        }
        (None, Some(_)) => state.told = false,
        (_, None) => {}
    }
}

/// Makes `edits` in every queued trigger's fields and document, and in the runner's record.
fn write_over(state: &mut State, edits: &[ScriptEdit]) {
    if edits.is_empty() {
        return;
    }
    let documents = state
        .queued
        .iter_mut()
        .filter_map(|queued| queued.request.document.as_mut());
    for document in documents.chain(&mut state.document) {
        change_document(document, edits);
    }
    let mut of_field: HashMap<&str, Vec<&ScriptEdit>> = HashMap::new();
    for edit in edits {
        if let ScriptEdit::Value { field, .. }
        | ScriptEdit::Property { field, .. }
        | ScriptEdit::Choose { field, .. } = edit
        {
            of_field.entry(field).or_default().push(edit);
        }
    }
    let fields = state
        .queued
        .iter_mut()
        .flat_map(|queued| &mut queued.request.fields);
    for field in fields.chain(state.fields.values_mut()) {
        let made = of_field.get(field.name.as_str());
        for edit in made.into_iter().flatten() {
            change_field(field, edit);
        }
    }
}

/// Runs `work` with a watchdog that cancels the worker if `work` has not returned by `deadline`;
/// answers what `work` returned and whether the watchdog fired, or the sentence saying no watchdog
/// could be armed — in which case `work` is not run, because a run without its deadline is a run
/// the engine's budgets alone bound, and ADR 1590 names what they cannot.
fn within<T>(
    deadline: Duration,
    canceller: &Canceller,
    work: impl FnOnce() -> T,
) -> Result<(T, bool), String> {
    let fired = AtomicBool::new(false);
    let (finished, waiting) = mpsc::channel::<()>();
    let flag = &fired;
    std::thread::scope(|scope| {
        let watchdog = std::thread::Builder::new()
            .name("script deadline".to_owned())
            .spawn_scoped(scope, move || {
                if matches!(
                    waiting.recv_timeout(deadline),
                    Err(RecvTimeoutError::Timeout)
                ) {
                    flag.store(true, Ordering::SeqCst);
                    canceller.cancel();
                }
            });
        if let Err(error) = watchdog {
            return Err(format!("no deadline could be armed for it: {error}"));
        }
        let out = work();
        drop(finished);
        Ok(out)
    })
    .map(|out| (out, fired.load(Ordering::SeqCst)))
}

#[cfg(test)]
mod tests {
    use super::{Cause, Ending, MAX_DEATHS, Outcome, Reply, State, answered_late, charged};
    use pdf_model::view::ScriptSite;
    use std::time::Duration;

    /// Finding 3271-N4. A document whose scripts each answer as the deadline runs out costs a worker
    /// for each: they are counted as lost workers are, its outcomes are kept, and no more are started
    /// after [`MAX_DEATHS`]. A question that arrives so is not put, since nobody waits for its answer.
    #[test]
    fn a_worker_stopped_as_it_answered_is_a_lost_worker() {
        let deadline = Duration::from_secs(1);
        let mut state = State::default();
        let late = |state: &mut State, reply: Reply| {
            let mut report = Vec::new();
            let kept = answered_late(
                state,
                ScriptSite::Library,
                "a script",
                deadline,
                reply,
                &mut report,
            );
            (kept, report.join("; "))
        };
        let finished = || Reply::Outcome(Outcome::unchanged(Ending::Finished));
        for _ in 1..MAX_DEATHS {
            let (kept, said) = late(&mut state, finished());
            assert_eq!(kept, Ok(finished()));
            assert!(said.contains("finished as its 1000 ms ran out"), "{said}");
            assert_eq!(state.stopped, None);
        }
        let question = Reply::Asked(pdf_script::Question::Response {
            question: "are you there?".to_owned(),
            title: None,
            default: String::new(),
            label: None,
            password: false,
        });
        let (kept, _) = late(&mut state, question);
        assert_eq!(kept, Err(()));
        assert_eq!(state.deaths.len(), MAX_DEATHS);
        assert!(matches!(
            state.deaths.last().map(|death| &death.cause),
            Some(Cause::Deadline(_))
        ));
        assert!(state.stopped.is_some());
    }

    /// Review 2385's W10: a run is charged at least one step, so a worker that reports none still
    /// spends the budget, and a count past the first step beyond it is refused.
    #[test]
    fn a_run_is_charged_what_the_host_can_believe() {
        assert_eq!(charged(0, 10), Ok(1));
        assert_eq!(charged(4, 10), Ok(4));
        assert_eq!(charged(11, 10), Ok(11));
        assert!(charged(12, 10).is_err());
        assert!(charged(u64::MAX, u64::MAX).is_ok());
        // Ten runs that each report nothing spend a budget of ten.
        let mut left: u64 = 10;
        let mut runs = 0;
        while left > 0 {
            left = left.saturating_sub(charged(0, left).unwrap_or(u64::MAX));
            runs += 1;
        }
        assert_eq!(runs, 10);
    }
}
