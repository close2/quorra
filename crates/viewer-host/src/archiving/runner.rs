//! A window's conversion, run in `quorra-transform-worker` behind the broker's fences: started,
//! its lines passed on as the worker says them, stopped with a kill, and one at a time (ADR 4441,
//! `doc/questions/A1751`).
//!
//! **The worker is the one the command line already runs every verb in** (ADR 2140), and a window
//! states its conversion the way the command line does: `archive --to <target> --profile <name>`,
//! or `--config <file>` for an operator's profile, which the worker reads into the plan the
//! in-process route builds. The document and the outputs never touch a path the worker could
//! name: [`WindowWorld`] answers the document with the bytes the window opened, the password with
//! the one it opened them with, and every output with memory, and the fences admit only what the
//! command line names (`pdf_transform::confined::serve`).
//!
//! **A stop is a kill** — `confined_transport::Canceller`, whose argument is that a cancel the
//! document can decline is no cancel — and the outputs a pass had not committed are taken back
//! with the worker, so a stopped conversion writes nothing (ADR 4442).
//!
//! **The in-process route is a fallback the person accepts, and only where the worker is
//! missing** (ADR 4443): [`Converter::start`] answers [`NotStarted::WorkerMissing`] with the
//! question, holds the conversion, and runs it on a thread of this process only where
//! [`Converter::answer_unconfined`] is told yes. That thread cannot be ended from outside; its stop
//! throws the result away, and says so.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use confined_transport::Canceller;
use pdf_transform::Sinks;
use pdf_transform::confined::{
    Fences, IDENTITY, Reading, Stopped, WORKER_PATH_VARIABLE, WORKER_PROGRAM, World,
};
use pdf_transform::pattern::Pattern;
use pdf_transform::tool::{ToolRequest, ToolResult};
use viewer_core::{Archiving, DocumentId, Secret};

use super::{Converted, Planned, convert, planned, target_word};

/// The name the worker is given for the document; the broker answers it with the window's bytes.
///
/// A fixed name rather than the document's path, because the path is the person's and the command
/// line's grammar reads a leading `-` as a flag and a `:` as a page range.
const DOCUMENT: &str = "document.pdf";

/// The one output's name, held in memory on this side.
pub(super) const OUTPUT: &str = "archive.pdf";

/// The descriptor the worker is told the password is on; the broker answers it from the window.
const PASSWORD_DESCRIPTOR: u32 = 3;

/// Outputs by name, whole: what a committed pass hands the window.
type Outputs = Arc<Mutex<Vec<(String, Vec<u8>)>>>;

/// One output being written, shared by its writer and the pass that opened it.
type Growing = Arc<Mutex<Vec<u8>>>;

/// The key that stops a conversion, as a window names it.
pub const STOP_KEY: &str = "Shift+Escape";

/// What a window takes from its [`Converter`] on each look.
#[derive(Debug)]
pub enum Arrived {
    /// The worker is running as this process, which is not the window's.
    Started(u32),
    /// A line the conversion said, in the order it said it.
    Said(String),
    /// The conversion finished, with the path of the document it read.
    Finished {
        /// Where the document was read from, which is where the file goes beside.
        path: PathBuf,
        /// The result; its lines have been said already, one [`Self::Said`] each.
        converted: Converted,
    },
    /// The conversion was stopped, and wrote nothing.
    Stopped(String),
}

/// Why [`Converter::start`] started nothing.
#[derive(Debug)]
pub enum NotStarted {
    /// One conversion is already running in this window; the sentence says which, and the key
    /// that stops it.
    Busy(String),
    /// The profile cannot be used; the lines say why.
    Refused(Vec<String>),
    /// The worker program is not where it is looked for; the conversion is held and this is the
    /// question whose answer goes to [`Converter::answer_unconfined`].
    WorkerMissing(crate::restriction::Question),
    /// No thread could be started; the sentence says so.
    NoThread(String),
}

/// Where the worker program is looked for.
#[derive(Debug, Clone)]
enum Locate {
    /// `QUORRA_TRANSFORM_WORKER`, then beside this executable.
    Beside,
    /// At one path, as a test or a host names it; missing where no file is there.
    At(PathBuf),
}

impl Locate {
    /// The program, or the sentence that says where it was not.
    fn find(&self) -> Result<PathBuf, String> {
        match self {
            Self::Beside => {
                confined_transport::program_beside_executable(WORKER_PROGRAM, WORKER_PATH_VARIABLE)
                    .map_err(|missing| missing.to_string())
            }
            Self::At(path) if path.is_file() => Ok(path.clone()),
            Self::At(path) => Err(format!("not found at {}", path.display())),
        }
    }
}

/// How the conversion running now is stopped.
#[derive(Debug)]
enum Stop {
    /// The worker is killed.
    Worker(Canceller),
    /// The in-process thread's result is thrown away when it ends.
    Thread(Arc<AtomicBool>),
}

/// The conversion running now.
#[derive(Debug)]
struct Running {
    /// What was asked for, for the busy sentence.
    asked: Archiving,
    /// How it is stopped.
    stop: Stop,
    /// Whether a stop was asked for already.
    stopping: bool,
}

/// Everything one conversion needs, held while the person is asked about a missing worker.
struct Job {
    /// The document it was asked of.
    document: DocumentId,
    /// Where the document was read from.
    path: PathBuf,
    /// Its bytes, as the window opened them.
    bytes: pdf_syntax::FileBytes,
    /// What was asked for.
    asked: Archiving,
    /// The password the document opened with, where it needed one.
    password: Option<Secret>,
}

impl std::fmt::Debug for Job {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The bytes and the password are not printed: one is large and the other is a secret.
        out.debug_struct("Job")
            .field("document", &self.document)
            .field("path", &self.path)
            .field("asked", &self.asked)
            .finish_non_exhaustive()
    }
}

/// What a window calls to have a conversion woken for: a loop that can be woken from another
/// thread passes one, a window that polls passes nothing.
pub type Wake = Option<Box<dyn Fn() + Send>>;

/// A window's conversions: at most one running, its lines and its end collected on the window's
/// timer, and a stop.
///
/// [`crate::submit::Submitter`]'s shape and for its reason: held by the window for its life,
/// [`Self::collect`] is what the window's timer calls, and [`Self::interval`] is whether that timer
/// runs at all.
#[derive(Debug)]
pub struct Converter {
    /// Where the conversion's thread puts what it says.
    sender: Sender<Arrived>,
    /// Where the window takes it from.
    receiver: Receiver<Arrived>,
    /// The conversion running now.
    running: Option<Running>,
    /// Where the worker is looked for.
    worker: Locate,
    /// The conversion held while the person is asked whether to run it in this process.
    awaiting: Option<Job>,
    /// The worker's process, shared with the thread that started it, for [`Self::process_id`].
    canceller: Option<Canceller>,
    /// Whether a worker that has started waits to be stopped: [`Self::holding_the_worker`].
    held: bool,
}

impl Default for Converter {
    fn default() -> Self {
        Self::new()
    }
}

impl Converter {
    /// A window with no conversion running, whose worker is looked for as the command line looks
    /// for it.
    #[must_use]
    pub fn new() -> Self {
        Self::looking(Locate::Beside)
    }

    /// A window whose worker is the program at `program`, and missing where no file is there.
    #[must_use]
    pub fn with_worker(program: PathBuf) -> Self {
        Self::looking(Locate::At(program))
    }

    /// One whose worker, once started, is given nothing to do until it is stopped, for a test of the
    /// stop: on a machine that converts faster than the test presses the key, there would be nothing
    /// left to end.
    #[must_use]
    pub fn holding_the_worker(self) -> Self {
        Self { held: true, ..self }
    }

    fn looking(worker: Locate) -> Self {
        let (sender, receiver) = channel();
        Self {
            sender,
            receiver,
            running: None,
            worker,
            awaiting: None,
            canceller: None,
            held: false,
        }
    }

    /// Starts one conversion of the document read from `path`, opened with `password` where it
    /// needed one (ADR 1967), in the worker; and answers the sentence a window says.
    ///
    /// `wake` is called on the conversion's thread each time something is on the channel.
    ///
    /// # Errors
    ///
    /// [`NotStarted`]: another is running, the profile cannot be used, the worker is missing (the
    /// conversion is then held for [`Self::answer_unconfined`]), or no thread could be started.
    pub fn start(
        &mut self,
        document: DocumentId,
        path: PathBuf,
        bytes: pdf_syntax::FileBytes,
        asked: Archiving,
        password: Option<Secret>,
        wake: Wake,
    ) -> Result<String, NotStarted> {
        if let Some(running) = &self.running {
            return Err(NotStarted::Busy(busy(&running.asked)));
        }
        let mut lines = Vec::new();
        let Some(planned) = planned(&asked, &mut lines) else {
            return Err(NotStarted::Refused(lines));
        };
        let mut job = Job {
            document,
            path,
            bytes,
            asked,
            password,
        };
        let program = match self.worker.find() {
            Ok(program) => program,
            Err(missing) => {
                let question = unconfined_question(&missing);
                self.awaiting = Some(job);
                return Err(NotStarted::WorkerMissing(question));
            }
        };
        job.asked.profile.clone_from(&planned.name);
        let arguments = command_line(&job.asked, &planned, job.password.is_some(), None);
        let fences = fences(&job.asked, &planned, job.password.is_some());
        let canceller = Canceller::new();
        let sender = self.sender.clone();
        let started = canceller.clone();
        let asked = job.asked.clone();
        let held = self.held;
        std::thread::Builder::new()
            .name("archive".to_owned())
            .spawn(move || {
                in_the_worker(Confined {
                    job,
                    program,
                    arguments,
                    fences,
                    canceller: started,
                    lines,
                    sender,
                    wake,
                    json: false,
                    held,
                });
            })
            .map_err(|error| {
                NotStarted::NoThread(format!("archive: no thread to convert on: {error}"))
            })?;
        let said = format!(
            "converting to {} under the profile {:?}; the report follows as it runs, and \
             {STOP_KEY} stops it (ISO 19005: in the confined worker {WORKER_PROGRAM})",
            asked.target, asked.profile
        );
        self.canceller = Some(canceller.clone());
        self.running = Some(Running {
            asked,
            stop: Stop::Worker(canceller),
            stopping: false,
        });
        Ok(said)
    }

    /// One conversion in the worker, waited for on the calling thread: what the C library's session
    /// call runs, which hands its caller the file, the report's lines and its JSON rather than a
    /// window's lines as they come (ADR 4553).
    ///
    /// The worker is started as [`Self::start`] starts it, behind the same fences and from the
    /// same window-side world, but under `--report=json`: the JSON is what the worker writes on
    /// its standard output, and the lines are the plan's and what it writes on its standard error.
    /// A missing worker is said in the last line and nothing is converted: the unconfined route is
    /// a person's to accept (ADR 4443), and a library has a caller rather than a person.
    #[must_use]
    pub fn convert_and_wait(
        &self,
        document: DocumentId,
        bytes: pdf_syntax::FileBytes,
        mut asked: Archiving,
        password: Option<Secret>,
    ) -> Converted {
        let mut lines = Vec::new();
        let nothing = |asked, lines| Converted {
            document,
            asked,
            written: None,
            lines,
            json: None,
        };
        let Some(planned) = planned(&asked, &mut lines) else {
            return nothing(asked, lines);
        };
        let program = match self.worker.find() {
            Ok(program) => program,
            Err(missing) => {
                lines.push(format!(
                    "A part of this program is missing, so nothing was converted. Installing it \
                     again helps (ADR 4553: the confined worker {WORKER_PROGRAM} is {missing}, \
                     and this library converts nowhere else — build it with `cargo build -p \
                     quorra-transform --bins`, or name it with ${WORKER_PATH_VARIABLE})"
                ));
                return nothing(asked, lines);
            }
        };
        asked.profile.clone_from(&planned.name);
        let arguments = command_line(&asked, &planned, password.is_some(), Some("json"));
        let fences = fences(&asked, &planned, password.is_some());
        // Nobody reads the lines as they come: they are in the result's own, so the receiving end
        // is dropped and each send to it is discarded (`Said::line`).
        let (sender, _) = channel();
        let again = asked.clone();
        let (said, ended) = conversion_in_the_worker(Confined {
            job: Job {
                document,
                path: PathBuf::from(DOCUMENT),
                bytes,
                asked,
                password,
            },
            program,
            arguments,
            fences,
            canceller: Canceller::new(),
            lines,
            sender,
            wake: None,
            json: true,
            held: false,
        });
        match ended {
            Arrived::Finished { converted, .. } => converted,
            // Nothing holds this conversion's canceller, so it ends by finishing; were it ever
            // stopped, the stop is the result's last line and nothing is written.
            other => {
                let mut lines = said.lines;
                lines.extend(match other {
                    Arrived::Said(line) | Arrived::Stopped(line) => Some(line),
                    Arrived::Started(_) | Arrived::Finished { .. } => None,
                });
                nothing(again, lines)
            }
        }
    }

    /// The person's answer to [`NotStarted::WorkerMissing`]'s question: `true` runs the held
    /// conversion on a thread of this process, unconfined; `false` runs nothing. Answers what the
    /// window says.
    pub fn answer_unconfined(&mut self, proceed: bool, wake: Wake) -> String {
        let Some(job) = self.awaiting.take() else {
            return "nothing was waiting to be converted".to_owned();
        };
        if !proceed {
            return format!(
                "nothing was converted to {}: you answered \"{}\", and {WORKER_PROGRAM} is \
                 missing (ADR 4443)",
                job.asked.target,
                crate::restriction::DO_NOT
            );
        }
        if let Some(running) = &self.running {
            return busy(&running.asked);
        }
        let thrown_away = Arc::new(AtomicBool::new(false));
        let sender = self.sender.clone();
        let asked = job.asked.clone();
        let flag = Arc::clone(&thrown_away);
        let spawned = std::thread::Builder::new()
            .name("archive".to_owned())
            .spawn(move || in_this_process(job, &flag, &sender, wake.as_deref()));
        if let Err(error) = spawned {
            return format!("archive: no thread to convert on: {error}");
        }
        let said = format!(
            "converting to {} under the profile {:?} in this process, unconfined, as you \
             answered: the document's bytes reach the converter with this window's files and \
             network (ADR 4443); {STOP_KEY} throws its result away, and cannot end it sooner",
            asked.target, asked.profile
        );
        self.running = Some(Running {
            asked,
            stop: Stop::Thread(thrown_away),
            stopping: false,
        });
        said
    }

    /// Stops the conversion running now: the worker is killed and nothing is written. `None`
    /// where none is running, for the key's other meaning to have it.
    pub fn stop(&mut self) -> Option<String> {
        let running = self.running.as_mut()?;
        running.stopping = true;
        Some(match &running.stop {
            Stop::Worker(canceller) => {
                canceller.cancel();
                format!(
                    "stopping the conversion to {}: {WORKER_PROGRAM} is ended, and nothing is \
                     written",
                    running.asked.target
                )
            }
            Stop::Thread(thrown_away) => {
                thrown_away.store(true, Ordering::SeqCst);
                format!(
                    "the conversion to {} runs in this process and cannot be ended sooner; its \
                     result is thrown away when it does, and nothing is written",
                    running.asked.target
                )
            }
        })
    }

    /// The worker's process while one is running, for a host or a test that would see it.
    #[must_use]
    pub fn process_id(&self) -> Option<u32> {
        self.running.as_ref()?;
        self.canceller.as_ref()?.process_id()
    }

    /// Whether a conversion is running.
    #[must_use]
    pub const fn is_running(&self) -> bool {
        self.running.is_some()
    }

    /// Everything said since the last look, in order; a conversion that finished or was stopped
    /// leaves the window free for the next.
    ///
    /// A conversion that finished after [`Self::stop`] was asked for arrives as stopped, its file
    /// thrown away: the worker can end and send its result in the moment before the stop reaches
    /// it, and the stop has already told the person that nothing is written (ADR 5485).
    pub fn collect(&mut self) -> Vec<Arrived> {
        let stopping = self
            .running
            .as_ref()
            .is_some_and(|running| running.stopping);
        let arrived: Vec<Arrived> = self
            .receiver
            .try_iter()
            .map(|one| match one {
                Arrived::Finished { converted, .. } if stopping => {
                    Arrived::Stopped(stopped(converted.asked.target))
                }
                other => other,
            })
            .collect();
        if arrived
            .iter()
            .any(|one| matches!(one, Arrived::Finished { .. } | Arrived::Stopped(_)))
        {
            self.running = None;
            self.canceller = None;
        }
        arrived
    }

    /// How long to wait before looking again, or `None` where nothing is running — which is what
    /// stops a window's timer, so an idle window wakes for this never.
    #[must_use]
    pub const fn interval(&self) -> Option<Duration> {
        if self.running.is_none() {
            None
        } else {
            Some(crate::submit::LOOK)
        }
    }
}

/// What a window says when a second conversion is asked for while one runs.
fn busy(asked: &Archiving) -> String {
    format!(
        "not started: this window is converting to {} under the profile {:?} already, and \
         converts one document at a time; {STOP_KEY} stops it",
        asked.target, asked.profile
    )
}

/// The question a missing worker puts: running in this process is the person's to accept.
fn unconfined_question(missing: &str) -> crate::restriction::Question {
    crate::restriction::Question {
        reasons: format!(
            "A part of this program is missing, so nothing was converted. Installing it again \
             helps (ISO 19005: the confined worker {WORKER_PROGRAM} is {missing} — build it with \
             `cargo build -p quorra-transform --bins`, or name it with ${WORKER_PATH_VARIABLE}; \
             without it the conversion would run unconfined in this window's own process)"
        ),
        choice: format!(
            "\"{}\" converts in this process, unconfined, this once; \"{}\" converts nothing \
             (ADR 4443).",
            crate::restriction::GO_AHEAD,
            crate::restriction::DO_NOT
        ),
    }
}

/// The command line that states the conversion `planned` is, as `quorra-transform` reads it.
pub(super) fn command_line(
    asked: &Archiving,
    planned: &Planned,
    password: bool,
    report: Option<&str>,
) -> Vec<String> {
    let mut arguments = vec![
        "archive".to_owned(),
        "--to".to_owned(),
        target_word(asked.target),
    ];
    arguments.extend(report.map(|report| format!("--report={report}")));
    let (flag, value) = planned.file.as_ref().map_or_else(
        || ("--profile", planned.name.clone()),
        |file| ("--config", file.display().to_string()),
    );
    arguments.push(flag.to_owned());
    arguments.push(value);
    if password {
        arguments.push("--password-fd".to_owned());
        arguments.push(PASSWORD_DESCRIPTOR.to_string());
    }
    arguments.extend([DOCUMENT.to_owned(), "-o".to_owned(), OUTPUT.to_owned()]);
    arguments
}

/// What the worker may be given: the document by its fixed name, the operator's profile and its
/// press, the password's descriptor, the one output, and the profile's tools.
pub(super) fn fences(asked: &Archiving, planned: &Planned, password: bool) -> Fences {
    let mut named = vec![PathBuf::from(DOCUMENT)];
    named.extend(planned.file.clone());
    named.extend(planned.press.clone());
    let derived = planned
        .plan
        .derivations
        .iter()
        .map(|derivation| (derivation.site.clone(), derivation.tool.clone()));
    let fetched = planned
        .plan
        .resolutions
        .iter()
        .map(|resolution| (resolution.site.clone(), resolution.tool.clone()));
    Fences {
        password_list: None,
        chooses_a_password: false,
        named,
        descriptors: if password {
            vec![PASSWORD_DESCRIPTOR]
        } else {
            Vec::new()
        },
        outputs: OUTPUT.parse::<Pattern>().into_iter().collect(),
        to_stdout: false,
        beside: None,
        tools: derived.chain(fetched).collect(),
        target: target_word(asked.target),
    }
}

/// One conversion bound for the worker, as its thread holds it.
struct Confined {
    job: Job,
    program: PathBuf,
    arguments: Vec<String>,
    fences: Fences,
    canceller: Canceller,
    lines: Vec<String>,
    sender: Sender<Arrived>,
    wake: Wake,
    /// Whether the worker writes its report as JSON on its standard output.
    json: bool,
    /// [`Converter::holding_the_worker`].
    held: bool,
}

/// What a window says of a conversion its stop ended.
fn stopped(target: impl std::fmt::Display) -> String {
    format!("stopped: the conversion to {target} wrote nothing")
}

/// The conversion's thread: the worker started, served from [`WindowWorld`], and its end sent.
fn in_the_worker(confined: Confined) {
    let (mut said, ended) = conversion_in_the_worker(confined);
    said.send(ended);
}

/// The worker started, served from [`WindowWorld`], and waited for: what it said, and how it
/// ended — [`Arrived::Finished`] or [`Arrived::Stopped`], not yet sent.
fn conversion_in_the_worker(confined: Confined) -> (Said, Arrived) {
    let Confined {
        job,
        program,
        arguments,
        fences,
        canceller,
        lines,
        sender,
        wake,
        json,
        held,
    } = confined;
    let mut served = serve(Serving {
        bytes: job.bytes,
        password: job.password,
        chosen: Vec::new(),
        files: Vec::new(),
        program,
        arguments,
        fences,
        canceller,
        lines,
        sender,
        wake,
        json,
        held,
    });
    if served.stopped {
        let stopped = Arrived::Stopped(stopped(job.asked.target));
        return (served.said, stopped);
    }
    if let Err(why) = &served.ended {
        served
            .said
            .line(format!("cannot convert: {WORKER_PROGRAM}: {why}"));
    }
    let converted = Converted {
        document: job.document,
        asked: job.asked,
        written: served.output(OUTPUT),
        lines: served.said.lines.clone(),
        json: served
            .json
            .map(|json| json.trim().to_owned())
            .filter(|json| !json.is_empty()),
    };
    let finished = Arrived::Finished {
        path: job.path,
        converted,
    };
    (served.said, finished)
}

/// One command line bound for the worker, with what the window gives it.
pub(crate) struct Serving {
    pub(crate) bytes: pdf_syntax::FileBytes,
    pub(crate) password: Option<Secret>,
    /// Passwords the worker is to choose, by the descriptors it is told they are on.
    pub(crate) chosen: Vec<(u32, Secret)>,
    /// Files the window has in its memory, by the names the command line has for them.
    pub(crate) files: Vec<(PathBuf, Vec<u8>)>,
    pub(crate) program: PathBuf,
    pub(crate) arguments: Vec<String>,
    pub(crate) fences: Fences,
    pub(crate) canceller: Canceller,
    /// What is said before the worker says anything.
    pub(crate) lines: Vec<String>,
    pub(crate) sender: Sender<Arrived>,
    pub(crate) wake: Wake,
    /// Whether the worker writes its report as JSON on its standard output.
    pub(crate) json: bool,
    /// Whether the worker, once started, waits to be stopped ([`Converter::holding_the_worker`]).
    pub(crate) held: bool,
}

/// What became of a [`Serving`].
pub(crate) struct Served {
    pub(crate) said: Said,
    /// Whether it was stopped, and what it wrote is nothing.
    pub(crate) stopped: bool,
    /// Whether the worker came to its end, and why not.
    pub(crate) ended: Result<(), String>,
    /// Whether the worker ended before it answered, as one does that reaches the bound of its memory.
    pub(crate) died: bool,
    /// The outputs of the pass that committed.
    outputs: Vec<(String, Vec<u8>)>,
    json: Option<String>,
}

impl Served {
    /// The output called `name`, once, where the worker came to its end with it.
    pub(crate) fn output(&mut self, name: &str) -> Option<Vec<u8>> {
        let outputs = std::mem::take(&mut self.outputs);
        if self.ended.is_err() || self.stopped {
            return None;
        }
        outputs
            .into_iter()
            .find(|(held, _)| held == name)
            .map(|(_, bytes)| bytes)
    }

    /// What it wrote on its standard output, where that was kept apart ([`Serving::json`]).
    pub(crate) fn printed(&self) -> &str {
        self.json.as_deref().unwrap_or_default() // not a repair: a run that was not asked has none.
    }
}

/// The program every verb runs in, where it is looked for beside this one.
///
/// # Errors
///
/// Where it was looked for and is not.
pub(crate) fn worker() -> Result<PathBuf, String> {
    Locate::Beside.find()
}

/// Runs one command line in the worker, on the calling thread, until it ends or is stopped.
pub(crate) fn serve(serving: Serving) -> Served {
    let committed = Arc::new(Mutex::new(Vec::new()));
    let mut world = WindowWorld {
        bytes: serving.bytes,
        password: serving.password,
        chosen: serving.chosen,
        files: serving.files,
        said: Said {
            sender: serving.sender,
            partial: String::new(),
            cut: false,
            lines: Vec::new(),
            left_out: 0,
            wake: serving.wake,
        },
        committed: Arc::clone(&committed),
        json: serving.json.then(String::new),
    };
    for line in serving.lines {
        world.said.line(line);
    }
    // `quorra-transform-worker` applies `Profile::Interpreter` itself on Unix; on Windows the
    // starter lays that profile's layers and ceiling on before it runs (ADRs 5285, 5309).
    let mut died = false;
    let ended = match confined_transport::Host::start_under(
        &serving.program,
        &IDENTITY,
        pdf_sandbox::lockdown::Profile::Interpreter,
        &serving.canceller,
    ) {
        Ok(mut host) => {
            // The faces a document names and does not embed come from this machine through the
            // transport's port, as the command line's broker gives them (ADR 0880).
            host.offer(Box::new(|request| {
                pdf_font::provider::open_a_face(request)
                    .map(|(identity, content)| confined_transport::Provided { identity, content })
            }));
            if let Some(process) = serving.canceller.process_id() {
                world.said.send(Arrived::Started(process));
            }
            while serving.held && !serving.canceller.is_cancelled() {
                std::thread::sleep(Duration::from_millis(1));
            }
            let confinement = host.confinement();
            if !confinement.is_enforced() {
                world.said.line(format!(
                    "note: {WORKER_PROGRAM} is not confined on this machine — {confinement:?} — \
                     so the document is parsed with this user's files and network after all"
                ));
            }
            pdf_transform::confined::serve(
                &mut host,
                &mut world,
                &serving.fences,
                &serving.arguments,
            )
            .map(|_| ())
            .map_err(|stopped| {
                died = matches!(
                    stopped,
                    Stopped::Transport(confined_transport::TransportError::WorkerDied { .. })
                );
                stopped.to_string()
            })
        }
        Err(error) => Err(error.to_string()),
    };
    world.said.flush();
    let outputs = std::mem::take(&mut *committed.lock().unwrap_or_else(PoisonError::into_inner));
    Served {
        said: world.said,
        stopped: serving.canceller.is_cancelled(),
        ended,
        died,
        outputs,
        json: world.json,
    }
}

/// The accepted fallback's thread: [`convert`] in this process, its lines sent one by one, and
/// its result thrown away where a stop was asked for.
fn in_this_process(
    job: Job,
    thrown_away: &AtomicBool,
    sender: &Sender<Arrived>,
    wake: Option<&(dyn Fn() + Send)>,
) {
    let target = job.asked.target;
    let converted = convert(job.document, job.bytes, job.asked, job.password);
    // A window that has closed has no receiver, and what nobody can read is owed to nobody: each
    // discard below is the window's absence rather than a lost error.
    if thrown_away.load(Ordering::SeqCst) {
        let _ = sender.send(Arrived::Stopped(format!(
            "stopped: the conversion to {target} ended and its result was thrown away; nothing \
             was written"
        )));
    } else {
        for line in &converted.lines {
            let _ = sender.send(Arrived::Said(line.clone()));
        }
        let _ = sender.send(Arrived::Finished {
            path: job.path,
            converted,
        });
    }
    if let Some(wake) = wake {
        wake();
    }
}

/// A line the worker wrote, escaped: the worker parsed a hostile document, and a line it passes on
/// can be text the document wrote — an escape sequence or a bidirectional override bound for the
/// reader's terminal (ADR 4040's rule for every worker's words).
fn worker_s(line: &str) -> String {
    crate::untrusted::said(line, crate::untrusted::SENTENCE_BYTES)
}

/// The most lines of a worker's this window keeps and shows; a conversion says a line for each
/// thing it changed or could not, and a person reads none past this many (ADR 10414).
const MOST_LINES: usize = 10_000;

/// The most bytes of outputs one pass holds in this process's memory (ADR 10414): two gigabytes,
/// the most a frame carries, which is past what a window's document may be.
const MOST_HELD: usize = 1 << 31;

/// What the worker says, as whole lines on the window's channel.
pub(crate) struct Said {
    sender: Sender<Arrived>,
    /// The part of a line the worker has not ended yet.
    partial: String,
    /// Whether the line being read has been said as far as a line is, so that the rest of it is
    /// passed over until it ends.
    cut: bool,
    /// Every line, for [`Converted::lines`]: at most [`MOST_LINES`] of the worker's.
    pub(crate) lines: Vec<String>,
    /// How many lines past that were left out, which [`Said::flush`] says.
    left_out: u64,
    wake: Wake,
}

impl Said {
    /// Takes `text`, saying each line it ends. What is kept of an unended line is one byte past a
    /// sentence's bound at most, so a worker that never ends one costs this process nothing.
    fn text(&mut self, text: &str) {
        for piece in text.split_inclusive('\n') {
            let (body, ended) = piece
                .strip_suffix('\n')
                .map_or((piece, false), |body| (body, true));
            if !self.cut {
                let room = crate::untrusted::SENTENCE_BYTES
                    .saturating_add(1)
                    .saturating_sub(self.partial.len());
                let end = body.ceil_char_boundary(room);
                self.partial.push_str(&body[..end]);
                self.cut = self.partial.len() > crate::untrusted::SENTENCE_BYTES;
            }
            if ended {
                self.end_line();
            }
        }
    }

    /// Says the line read so far, and starts the next.
    fn end_line(&mut self) {
        let line = std::mem::take(&mut self.partial);
        self.cut = false;
        let line = line.trim_end_matches('\r');
        if line.trim().is_empty() {
            return;
        }
        if self.lines.len() < MOST_LINES {
            self.line(worker_s(line));
        } else {
            self.left_out = self.left_out.saturating_add(1);
        }
    }

    fn flush(&mut self) {
        self.end_line();
        if self.left_out > 0 {
            let left_out = std::mem::take(&mut self.left_out);
            self.line(format!("{left_out} more lines are left out"));
        }
    }

    fn line(&mut self, line: String) {
        self.lines.push(line.clone());
        // See `in_this_process` for why a send to a closed window is discarded.
        let _ = self.sender.send(Arrived::Said(line));
        if let Some(wake) = &self.wake {
            wake();
        }
    }

    fn send(&mut self, arrived: Arrived) {
        let _ = self.sender.send(arrived);
        if let Some(wake) = &self.wake {
            wake();
        }
    }
}

/// The window, as the worker's world: the document it opened, the password it opened it with,
/// the files it holds, its outputs in memory and its lines on the channel. Nothing here opens the
/// person's files but the operator's profile and press, which the fences name.
struct WindowWorld {
    bytes: pdf_syntax::FileBytes,
    password: Option<Secret>,
    chosen: Vec<(u32, Secret)>,
    files: Vec<(PathBuf, Vec<u8>)>,
    said: Said,
    /// The outputs of the last pass that committed.
    committed: Outputs,
    /// What the worker wrote on its standard output, where it was asked for its report as JSON;
    /// `None` where its standard output is lines like its standard error's.
    json: Option<String>,
}

impl World for WindowWorld {
    fn read(&mut self, path: &Path, how: Reading) -> std::io::Result<Vec<u8>> {
        if let Some((_, bytes)) = self.files.iter().find(|(name, _)| name == path) {
            return Ok(bytes.clone());
        }
        match how {
            Reading::Bytes => std::fs::read(path),
            Reading::Whole => pdf_syntax::read_file(path),
        }
    }

    fn document(&mut self, _path: &Path) -> std::io::Result<pdf_syntax::FileBytes> {
        // The fences admit one name, so whichever the worker asked for is the window's document.
        Ok(self.bytes.clone())
    }

    fn password(&mut self, descriptor: u32) -> std::io::Result<String> {
        let chosen = self
            .chosen
            .iter()
            .find_map(|(named, secret)| (*named == descriptor).then_some(secret));
        chosen
            .or(self.password.as_ref())
            .map(|secret| secret.reveal().to_owned())
            .ok_or_else(|| std::io::Error::other("the window holds no password for this document"))
    }

    fn ask_for_password(
        &mut self,
        _which: &pdf_transform::confined::AskedFor,
    ) -> std::io::Result<Option<String>> {
        // A window asks in its own dialogue, before the worker starts.
        Ok(None)
    }

    fn password_list(&mut self, _named: &Path) -> std::io::Result<Vec<u8>> {
        // A window converts the document it has open, so the password is known by then.
        Err(std::io::Error::other(
            "a window's conversion names no list of passwords",
        ))
    }

    fn is_terminal(&mut self) -> bool {
        false
    }

    fn answer(&mut self) -> std::io::Result<String> {
        Err(std::io::Error::other(
            "a window's conversion has no terminal to answer from",
        ))
    }

    fn print(&mut self, text: &str) {
        match &mut self.json {
            Some(json) => json.push_str(text),
            None => self.said.text(text),
        }
    }

    fn say(&mut self, text: &str) {
        self.said.text(text);
    }

    fn sinks(&self, _to_stdout: bool) -> Box<dyn Sinks> {
        Box::new(Staged::holding(MOST_HELD, Arc::clone(&self.committed)))
    }

    fn execute(&mut self, request: &ToolRequest) -> Result<ToolResult, String> {
        pdf_transform::executor::execute(request).map_err(|error| error.to_string())
    }

    fn read_beside(&mut self, path: &Path) -> std::io::Result<Vec<u8>> {
        Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            format!(
                "{}: a window's conversion reads nothing beside the document",
                path.display()
            ),
        ))
    }
}

/// One pass's outputs in memory, put where the window takes them only at the commit: a pass that
/// failed, or a worker that was killed, leaves nothing (ADR 3812's rule, on this side).
struct Staged {
    pass: Mutex<Vec<(String, Growing)>>,
    /// How many bytes more the pass may write, over all its outputs.
    room: Arc<AtomicUsize>,
    committed: Outputs,
}

impl Staged {
    /// A pass whose outputs hold at most `most` bytes together.
    fn holding(most: usize, committed: Outputs) -> Self {
        Self {
            pass: Mutex::new(Vec::new()),
            room: Arc::new(AtomicUsize::new(most)),
            committed,
        }
    }
}

impl Sinks for Staged {
    fn open(&self, name: &str) -> std::io::Result<Box<dyn Write + Send + '_>> {
        let bytes = Arc::new(Mutex::new(Vec::new()));
        self.pass
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((name.to_owned(), Arc::clone(&bytes)));
        Ok(Box::new(Writer {
            bytes,
            room: Arc::clone(&self.room),
        }))
    }

    fn discard(&self, name: &str) -> std::io::Result<()> {
        self.pass
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|(held, bytes)| {
                let taken_back = held == name;
                if taken_back {
                    let length = bytes.lock().unwrap_or_else(PoisonError::into_inner).len();
                    self.room.fetch_add(length, Ordering::SeqCst);
                }
                !taken_back
            });
        Ok(())
    }

    fn commit(&self) -> std::io::Result<()> {
        let whole = self
            .pass
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(|(name, bytes)| {
                let bytes = bytes.lock().unwrap_or_else(PoisonError::into_inner).clone();
                (name.clone(), bytes)
            })
            .collect();
        *self
            .committed
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = whole;
        Ok(())
    }
}

/// An output being written into memory.
struct Writer {
    bytes: Growing,
    room: Arc<AtomicUsize>,
}

impl Write for Writer {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.room
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |room| {
                room.checked_sub(data.len())
            })
            .map_err(|_| {
                std::io::Error::new(
                    std::io::ErrorKind::QuotaExceeded,
                    "the conversion wrote more than a window holds in memory".to_owned(),
                )
            })?;
        self.bytes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests;
