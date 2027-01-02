//! The confined print worker (RFC 0017 section 4.4, phase 4): the document read, interpreted and
//! written as a package or a band stream in a process of its own, which its broker holds in a job
//! object and which is refused win32k from its creation, while every call into Windows' print system
//! is the broker's (ADRs 5077 to 5081, 5157).
//!
//! ```text
//!   broker (quorra-print --confined)                  worker (quorra-print, confined)
//!   ────────────────────────────────                  ───────────────────────────────
//!   Confined::start ─ created suspended, win32k
//!                     refused, job object, resumed ──► as_started: the policy read back
//!                    ◄──────────────────────────────── hello { win32k }
//!   serve: start { name, arguments } + document ─────► the job, as PrintJob runs it
//!          call answered by ThisProcess   ◄──────────► Brokered: printers, spool, ask, …
//!                    ◄──────────────────────────────── done { lines, status, report } + package
//! ```
//!
//! A C caller's job is held in the same worker and driven a step at a time rather than run whole
//! ([`stepped`], ADR 5254).
//!
//! **What crosses to the broker is what crossed into `abi` before**: names, settings, a ticket, a
//! package or a band stream this tree wrote, a PNG sample — and now the document's bytes, which
//! the broker reads from the file and writes to the worker without reading them itself. The broker
//! parses nothing the worker sends but these frames, held to limits ([`wire`]), and the band
//! stream, through `print_job::gdi::read`, which forbids `unsafe` (ADR 5080).
//!
//! **What is installed is said, layer by layer** ([`Installed`]): the job object's ceiling where the
//! broker holds the worker in one, win32k where the worker's read-back says it is refused, and the
//! file system and the network where the worker's token says it is in an `AppContainer` with no
//! capability (ADR 5159), and its privileges where its token holds none but the traverse check's
//! (ADR 5221), each named as open where it is not.

pub mod band;
mod grant;
pub mod policy;
pub mod stepped;
pub mod time;
pub mod wire;

use std::io::{PipeReader, PipeWriter, Read, Write};
use std::process::Command;
use std::time::{Duration, Instant};

use print_job::capabilities::InputBin;
use serde_json::{Value, json};

use crate::system::{BandJob, PrintSystem};
use crate::{DevicePaper, Error, Job, JobTicket, QueueDefaults, SheetPaper, Spooled, dialog};
pub use grant::{grant, grant_the_print_worker, grant_where_missing};
pub use policy::{Asked, Policy, Sent, Turn};
pub use time::ProcessorTime;
use wire::{Frame, WireError};

/// The worker's program, beside `quorra-print` (ADR 5157): the job's half that reads the document,
/// built without `user32.dll` or `gdi32.dll` among its imports, so that it starts with win32k
/// refused from its creation. It reads its job from standard input rather than its command line.
pub const WORKER_PROGRAM: &str = "quorra-print-worker";

/// The `AppContainer` the broker starts a worker in, with no capability (ADR 5159): its profile's
/// name, made once and kept.
pub const APP_CONTAINER: &str = "quorra-print-worker";

/// Whether the broker refuses win32k to the worker it starts, from the worker's creation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Win32kAtStart {
    /// `PROCESS_CREATION_MITIGATION_POLICY_WIN32K_SYSTEM_CALL_DISABLE_ALWAYS_ON` (ADR 5157).
    Refused,
    /// Not asked for: a probe's control, which shows what the policy takes away.
    Open,
}

/// Whether the broker creates the worker with a restricted token made from its own (ADR 5221).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenAtStart {
    /// `CreateRestrictedToken` with `DISABLE_MAX_PRIVILEGE` and the administrators group
    /// deny-only, combined with the `AppContainer` where one is named.
    Restricted,
    /// The broker's own token: a probe's control, which shows what the restriction takes away.
    Full,
}

/// The job object's ceiling on each worker process's committed memory (ADR 5078): the confined
/// interpreter's four gibibytes (`pdf_sandbox::INTERPRETER_ADDRESS_SPACE_LIMIT`, the ceiling the
/// viewer's confined worker reads a document under), and one more for the package, which RFC 0017
/// section 3.8's default budget holds to 512 MB and which is held twice while it is written out.
pub const MEMORY_CEILING: u64 = 5 << 30;

/// The largest payload the worker reads: the document. A file past it is refused by the broker
/// before it is read.
pub const DOCUMENT_LIMIT: u64 = 2 << 30;

/// The largest payload the broker reads from the worker: a package or a band stream, which the job
/// holds to its spool budget before it is written, so anything past the ceiling is not a package.
pub const PACKAGE_LIMIT: u64 = MEMORY_CEILING;

/// How long a worker may take to report a job once the print system has answered it (ADR 10730).
///
/// A choice. Nothing is left to do then but to write a few lines and, for a job driven in steps, the
/// package a second time to its broker, which takes a second or so at the default budget; and a
/// person who waits a minute for a job that is in the queue still learns that it is there.
pub const REPORT_WITHIN: Duration = Duration::from_mins(1);

/// The confinement line where no worker was started to be confined.
pub const NOT_STARTED: &str = "no worker was started, so nothing confines the document's reading";

/// The call a worker makes before it reads a page (ADR 10610).
const PAGE_BEGUN: &str = "page_begun";

/// The largest payload either side reads in a call: a PNG sample, a `DEVMODE`.
const CALL_LIMIT: u64 = 1 << 20;

/// Whether win32k's system calls are refused to the worker, as it read the policy back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Win32k {
    /// `DisallowWin32kSystemCalls` is set and reads back set.
    Refused,
    /// The policy does not read back set, with the system's reason.
    NotRefused(String),
    /// This build is not for Windows, where the policy is not a thing to ask for.
    NotWindows,
}

impl Win32k {
    /// The policy the worker's process was created with, read back from inside it (ADRs 5079 and
    /// 5157) before it reads a byte of the document: what the system answered.
    #[must_use]
    pub fn as_started() -> Self {
        #[cfg(windows)]
        {
            match crate::abi::confine::win32k_refused() {
                Ok(()) => Self::Refused,
                Err(error) => Self::NotRefused(error.to_string()),
            }
        }
        #[cfg(not(windows))]
        {
            Self::NotWindows
        }
    }

    fn to_json(&self) -> Value {
        match self {
            Self::Refused => json!({ "refused": true }),
            Self::NotRefused(why) => json!({ "refused": false, "why": why }),
            Self::NotWindows => json!({ "refused": false, "why": null }),
        }
    }

    fn from_json(value: &Value) -> Result<Self, WireError> {
        match (&value["refused"], &value["why"]) {
            (Value::Bool(true), _) => Ok(Self::Refused),
            (Value::Bool(false), Value::String(why)) => Ok(Self::NotRefused(why.clone())),
            (Value::Bool(false), Value::Null) => Ok(Self::NotWindows),
            _ => Err(wire::shape("win32k's state")),
        }
    }
}

/// Whether the worker runs in an `AppContainer`, as it read its own token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Container {
    /// `TokenIsAppContainer` reads true: no file, registry key or network it was not given.
    Inside,
    /// It does not, with the reason.
    Outside(String),
    /// This build is not for Windows.
    NotWindows,
}

impl Container {
    /// The worker's token read for `TokenIsAppContainer` (ADR 5159), beside [`Win32k::as_started`].
    #[must_use]
    pub fn as_started() -> Self {
        #[cfg(windows)]
        {
            match crate::abi::confine::in_app_container() {
                Ok(true) => Self::Inside,
                Ok(false) => Self::Outside("its token is not an AppContainer's".to_owned()),
                Err(error) => Self::Outside(error.to_string()),
            }
        }
        #[cfg(not(windows))]
        {
            Self::NotWindows
        }
    }

    fn to_json(&self) -> Value {
        match self {
            Self::Inside => json!({ "inside": true }),
            Self::Outside(why) => json!({ "inside": false, "why": why }),
            Self::NotWindows => json!({ "inside": false, "why": null }),
        }
    }

    fn from_json(value: &Value) -> Result<Self, WireError> {
        match (&value["inside"], &value["why"]) {
            (Value::Bool(true), _) => Ok(Self::Inside),
            (Value::Bool(false), Value::String(why)) => Ok(Self::Outside(why.clone())),
            (Value::Bool(false), Value::Null) => Ok(Self::NotWindows),
            _ => Err(wire::shape("the AppContainer's state")),
        }
    }
}

/// Whether the worker's token is restricted, as it read its own token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    /// It holds no privilege but `SeChangeNotifyPrivilege`, and no administrators group that
    /// grants it access.
    Restricted,
    /// It holds more, with what it holds.
    NotRestricted(String),
    /// This build is not for Windows.
    NotWindows,
}

impl Token {
    /// The worker's token read for its privileges and groups (ADR 5221), beside
    /// [`Win32k::as_started`].
    #[must_use]
    pub fn as_started() -> Self {
        #[cfg(windows)]
        {
            match crate::abi::confine::token_is_restricted() {
                Ok(()) => Self::Restricted,
                Err(error) => Self::NotRestricted(error.to_string()),
            }
        }
        #[cfg(not(windows))]
        {
            Self::NotWindows
        }
    }

    fn to_json(&self) -> Value {
        match self {
            Self::Restricted => json!({ "restricted": true }),
            Self::NotRestricted(why) => json!({ "restricted": false, "why": why }),
            Self::NotWindows => json!({ "restricted": false, "why": null }),
        }
    }

    fn from_json(value: &Value) -> Result<Self, WireError> {
        match (&value["restricted"], &value["why"]) {
            (Value::Bool(true), _) => Ok(Self::Restricted),
            (Value::Bool(false), Value::String(why)) => Ok(Self::NotRestricted(why.clone())),
            (Value::Bool(false), Value::Null) => Ok(Self::NotWindows),
            _ => Err(wire::shape("the token's state")),
        }
    }
}

/// What confines one worker, each layer as it was found rather than as it was asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    /// The job object's ceiling in bytes, where the worker is held in one.
    pub job_object: Option<u64>,
    /// Whether win32k is refused to it.
    pub win32k: Win32k,
    /// Whether its token is restricted.
    pub token: Token,
    /// Whether it runs in an `AppContainer`.
    pub container: Container,
}

impl Installed {
    /// The report's confinement line (RFC 0017 section 4.4's stated loss, narrowed to what is
    /// open): every layer that holds, then every one that does not, named.
    #[must_use]
    pub fn sentence(&self) -> String {
        let mut held = Vec::new();
        let mut open = Vec::new();
        match self.job_object {
            Some(ceiling) => held.push(format!(
                "a job object holds its committed memory to {ceiling} bytes and ends it with this \
                 process"
            )),
            None => open.push("no job object holds its memory".to_owned()),
        }
        match &self.win32k {
            Win32k::Refused => held.push("win32k's system calls are refused to it".to_owned()),
            Win32k::NotRefused(why) => open.push(format!("win32k is not refused to it ({why})")),
            Win32k::NotWindows => open.push("win32k is not refused to it".to_owned()),
        }
        match &self.token {
            Token::Restricted => held.push(
                "a restricted token holds no privilege but the traverse check's and no \
                 administrators group"
                    .to_owned(),
            ),
            Token::NotRestricted(why) => open.push(format!("its token is not restricted ({why})")),
            Token::NotWindows => open.push("its token is not restricted".to_owned()),
        }
        match &self.container {
            Container::Inside => held.push(
                "an AppContainer with no capability closes its file system and network to it"
                    .to_owned(),
            ),
            Container::Outside(why) => open.push(format!(
                "its file system and network are not closed (it is in no AppContainer: {why})"
            )),
            Container::NotWindows => open.push(
                "its file system and network are not closed (RFC 0017 section 4.4)".to_owned(),
            ),
        }
        let platform = if cfg!(windows) {
            ""
        } else {
            ", on a build not for Windows"
        };
        if held.is_empty() {
            format!(
                "the document is read in a worker process{platform}: {}",
                open.join("; ")
            )
        } else if open.is_empty() {
            format!(
                "the document is read in a confined worker{platform}: {}",
                held.join(", and ")
            )
        } else {
            format!(
                "the document is read in a confined worker{platform}: {}; {}",
                held.join(", and "),
                open.join("; ")
            )
        }
    }
}

/// `ALL APPLICATION PACKAGES`, the SID every `AppContainer` is matched by: what an install grants
/// read and execute on each of [`shipped_workers`] (ADRs 5159 and 10612).
pub const ANY_PACKAGE: &str = "S-1-15-2-1";

/// The workers a Windows archive ships, each by its program's name: what `quorra-print --install`
/// grants, what the archive's packaging step looks for, and what
/// `tools/conformance/tests/workflow_platforms.rs` holds against every worker this tree builds, so
/// that one added later is not forgotten (ADR 10612). A line that begins with `#` is a comment.
pub fn shipped_workers() -> impl Iterator<Item = &'static str> {
    include_str!("shipped-workers.txt")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
}

/// Whether the `AppContainer` named `container` may start `program`: on Windows, whether the
/// file's own access-control list grants [`ANY_PACKAGE`] or that container read and execute
/// (ADR 5197); on another system there is no container to ask, and it may.
///
/// The system's own answer is `CreateProcessW` refusing the worker with access denied, which says
/// nothing of why; this reads the reason first, so a broker refuses by name and before it creates
/// anything.
///
/// # Errors
///
/// [`Error::Call`] where the file's access-control list cannot be read, as for a file that is not
/// there.
pub fn container_may_run(program: &std::path::Path, container: &str) -> Result<bool, Error> {
    #[cfg(windows)]
    {
        crate::abi::confine::container_may_run(program.as_os_str(), container)
    }
    #[cfg(not(windows))]
    {
        let _ = (program, container);
        Ok(true)
    }
}

/// How long a worker's start took, stage by stage (ADR 5198): what a print's start costs the
/// person who asked for it, before the document is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StartTimes {
    /// The `AppContainer`'s profile made, or found where it exists; zero where none was named.
    pub profile: Duration,
    /// The process created suspended, put in its job object and resumed, the profile's time
    /// included.
    pub created: Duration,
    /// From its resumption to its hello read: the program loaded and its token and policy read
    /// back.
    pub hello: Duration,
}

impl StartTimes {
    /// The times as ADR 4711's report carries them, in whole microseconds.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let micros = |duration: Duration| u64::try_from(duration.as_micros()).unwrap_or(u64::MAX);
        json!({
            "profile_us": micros(self.profile),
            "created_us": micros(self.created),
            "hello_us": micros(self.hello),
        })
    }
}

/// A confined worker refused, ended or misread.
#[derive(Debug, thiserror::Error)]
pub enum ConfinedError {
    /// The worker's process did not start.
    #[error("the worker did not start: {0}")]
    Start(std::io::Error),
    /// The job object was not made, or the worker not put in it; the worker is ended unread.
    #[error("the worker was not put in a job object, so it was ended unread: {0}")]
    Held(Error),
    /// A confinement layer requested on Windows did not hold on the started worker.
    #[error("the worker started without the confinement asked for: {0}")]
    Unconfined(String),
    /// A message did not read, either way.
    #[error("a message between the broker and the worker does not read: {0}")]
    Wire(#[from] WireError),
    /// The worker sent a message out of turn.
    #[error("the worker sent {0} out of turn")]
    OutOfTurn(String),
    /// The worker ended without its report.
    #[error("the worker ended without its report ({ended}){said}{memory}")]
    Ended {
        /// Its exit, as the system states it.
        ended: String,
        /// The last line it wrote to its standard error, after a colon, where it wrote one.
        said: String,
        /// The job object's peak and ceiling, where it was held in one.
        memory: String,
    },
    /// The worker used all the processor time it was given, and was ended for that (ADR 10610).
    #[error(
        "the worker was ended because it had used all the processor time it was given, {} s over \
         all its threads together{said}",
        allowed.as_secs()
    )]
    OutOfTime {
        /// What it was given.
        allowed: Duration,
        /// The last line it wrote to its standard error, after a colon, where it wrote one.
        said: String,
    },
    /// The print system had answered the job and the worker did not report it, and was ended for
    /// that (ADR 10730).
    #[error(
        "the worker was ended because it had not reported the job {} s after the print system \
         answered it{said}",
        within.as_secs()
    )]
    Silent {
        /// What it was given.
        within: Duration,
        /// The last line it wrote to its standard error, after a colon, where it wrote one.
        said: String,
    },
    /// The worker's report is not what the print system answered, so nothing in it is taken (ADR
    /// 10687).
    #[error("the worker's report is not what became of the job: {0}")]
    Contradicted(String),
}

/// What the broker sends to start the job: the document's path as the report names it, the
/// job's name in the queue, the command line the job's options are read from, §7.6's password
/// where the reader gave one, and the report's confinement line, which only the broker knows whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Start {
    /// The document's path, for the report; the worker never opens it.
    pub path: String,
    /// The job's name in the queue.
    pub name: String,
    /// The options, as `quorra-print` reads them.
    pub arguments: Vec<String>,
    /// The password, read once by the broker from its standard input.
    pub password: Option<String>,
    /// [`Installed::sentence`] for this worker.
    pub confinement: String,
    /// Whether the broker drives the job one step at a time ([`stepped`], the C ABI's job, ADR
    /// 5254) rather than the worker running it whole from [`Self::arguments`].
    pub steps: bool,
}

/// What a worker reports when its job is done: the report, its status and, where the caller takes
/// the package, the package.
#[derive(Debug, Clone, PartialEq)]
pub struct Finished {
    /// The report's lines.
    pub lines: Vec<String>,
    /// The exit status, RFC 0017 section 4.2's.
    pub status: i32,
    /// ADR 4711's object.
    pub report: Value,
    /// The package or band stream, where the job's output is the caller's.
    pub package: Option<Vec<u8>>,
}

/// The worker's process: on Windows the handle `CreateProcessW` gave, elsewhere `std`'s child.
#[cfg(windows)]
type Process = std::os::windows::io::OwnedHandle;
#[cfg(not(windows))]
type Process = std::process::Child;

/// The worker's exit as the system states it, waited for; with `end`, it is ended first.
fn exit_of(process: &mut Process, end: bool) -> std::io::Result<String> {
    #[cfg(windows)]
    {
        crate::abi::confine::exit(process, end)
            .map(|code| format!("exit code {code:#x}"))
            .map_err(std::io::Error::other)
    }
    #[cfg(not(windows))]
    {
        if end {
            drop(process.kill());
        }
        process.wait().map(|status| {
            status
                .code()
                .map_or_else(|| status.to_string(), |code| format!("exit code {code:#x}"))
        })
    }
}

/// Whether every confinement layer requested at start actually holds on the worker.
#[cfg(any(windows, test))]
fn verify_confinement(
    win32k_asked: Win32kAtStart,
    token_asked: TokenAtStart,
    container_asked: Option<&str>,
    installed: &Installed,
) -> Result<(), String> {
    if installed.job_object.is_none() {
        return Err("no job object holds its memory".to_owned());
    }
    if win32k_asked == Win32kAtStart::Refused && installed.win32k != Win32k::Refused {
        return Err(format!("win32k is not refused ({:?})", installed.win32k));
    }
    if token_asked == TokenAtStart::Restricted && installed.token != Token::Restricted {
        return Err(format!(
            "its token is not restricted ({:?})",
            installed.token
        ));
    }
    if container_asked.is_some() && installed.container != Container::Inside {
        return Err(format!(
            "it is not inside an AppContainer ({:?})",
            installed.container
        ));
    }
    Ok(())
}

#[cfg(not(windows))]
/// Clears inherited broker secrets and sets a safe working directory on a worker command.
fn sanitize_command(command: &mut Command) {
    command.env_clear();
    for key in [
        "PATH",
        "LANG",
        "LC_ALL",
        "TZ",
        "SYSTEMROOT",
        "WINDIR",
        "RUST_BACKTRACE",
        "LLVM_PROFILE_FILE",
    ] {
        if let Some(value) = std::env::var_os(key) {
            command.env(key, value);
        }
    }
    if std::path::Path::new("/").is_dir() {
        command.current_dir("/");
    }
}

/// A worker process, held — on Windows — in a job object of its own.
#[derive(Debug)]
pub struct Confined {
    process: Process,
    input: PipeWriter,
    output: PipeReader,
    /// The last of what the worker wrote to its standard error.
    said: Option<std::thread::JoinHandle<String>>,
    #[cfg(windows)]
    job: crate::abi::confine::Job,
    ceiling: Option<u64>,
    /// The processor time it has been given so far.
    time: ProcessorTime,
    win32k: Win32k,
    token: Token,
    container: Container,
    times: StartTimes,
    /// How long it has for its report once the print system has answered its job.
    report_within: Duration,
    /// When that has passed, where the print system has answered.
    report_until: Option<Instant>,
    /// Whether the worker process has already been terminated and reaped.
    exited: bool,
}

impl Drop for Confined {
    fn drop(&mut self) {
        if !self.exited {
            self.exited = true;
            drop(exit_of(&mut self.process, true));
        }
    }
}

impl Confined {
    /// Starts `command`'s program with its arguments as a worker, its standard streams piped,
    /// held on Windows in a job object whose ceilings are `ceiling` bytes of memory and `time` of
    /// the processor (ADR 10610) before its first instruction runs, with win32k refused from its creation where `win32k` asks (ADR 5157),
    /// with a restricted token where `token` asks (ADR 5221), and in the `AppContainer` named
    /// `container`, with no capability, where one is named (ADR 5159) — the two made as one
    /// token; then reads its hello. On Windows only the program and the arguments are read from
    /// `command`: a worker is given the system's directory and the two variables that name it (ADR
    /// 10614), and in a container this process's `LOCALAPPDATA`, without which Windows starts none
    /// (ADR 10690).
    ///
    /// # Errors
    ///
    /// [`ConfinedError::Start`] where the process did not start; [`ConfinedError::Held`] where it
    /// was not put in a job object, and it is then ended; [`ConfinedError::Wire`] or
    /// [`ConfinedError::Ended`] where its hello did not come.
    pub fn start(
        command: &mut Command,
        ceiling: u64,
        time: ProcessorTime,
        win32k: Win32kAtStart,
        token: TokenAtStart,
        container: Option<&str>,
    ) -> Result<Self, ConfinedError> {
        let asked = Instant::now();
        #[cfg(windows)]
        let (process, job, input, output, errors, profile) = {
            use crate::abi::confine::{Ceilings, Layers, NotStarted, Started};
            let arguments: Vec<&std::ffi::OsStr> = command.get_args().collect();
            let Started {
                process,
                job,
                input,
                output,
                errors,
                profile,
            } = crate::abi::confine::start(
                command.get_program(),
                &arguments,
                Ceilings {
                    memory: ceiling,
                    processor_time: Some(time.allowed()),
                },
                Layers {
                    refuse_win32k: win32k == Win32kAtStart::Refused,
                    restrict_token: token == TokenAtStart::Restricted,
                    container,
                },
            )
            .map_err(|error| match error {
                NotStarted::Created(error) => ConfinedError::Start(std::io::Error::other(error)),
                NotStarted::Held(error) => ConfinedError::Held(error.into()),
            })?;
            (process, job, input, output, errors, profile)
        };
        #[cfg(not(windows))]
        let (process, input, output, errors) = {
            use std::os::fd::OwnedFd;
            use std::process::Stdio;
            let _ = (ceiling, win32k, token, container);
            sanitize_command(command);
            let mut child = command
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(ConfinedError::Start)?;
            let (Some(input), Some(output), Some(errors)) =
                (child.stdin.take(), child.stdout.take(), child.stderr.take())
            else {
                drop(child.kill());
                drop(child.wait());
                return Err(ConfinedError::Start(std::io::Error::other(
                    "a standard stream was not piped",
                )));
            };
            (
                child,
                PipeWriter::from(OwnedFd::from(input)),
                PipeReader::from(OwnedFd::from(output)),
                PipeReader::from(OwnedFd::from(errors)),
            )
        };
        #[cfg(not(windows))]
        let profile = Duration::ZERO;
        let created = asked.elapsed();
        let mut confined = Self {
            process,
            input,
            output,
            said: None,
            #[cfg(windows)]
            job,
            ceiling: cfg!(windows).then_some(ceiling),
            time,
            win32k: Win32k::NotWindows,
            token: Token::NotWindows,
            container: Container::NotWindows,
            times: StartTimes {
                profile,
                created,
                hello: Duration::ZERO,
            },
            report_within: REPORT_WITHIN,
            report_until: None,
            exited: false,
        };
        // Without a reader the worker would wait on a full pipe, so a thread the system does not
        // give ends it.
        let errors_read = std::thread::Builder::new().spawn(move || last_line(errors));
        confined.said = Some(errors_read.map_err(ConfinedError::Start)?);
        let hello = confined.next(CALL_LIMIT)?;
        confined.times.hello = asked.elapsed().saturating_sub(created);
        confined.win32k = Win32k::from_json(&hello.header["hello"])?;
        confined.token = Token::from_json(&hello.header["token"])?;
        confined.container = Container::from_json(&hello.header["container"])?;
        #[cfg(windows)]
        if let Err(reason) = verify_confinement(win32k, token, container, &confined.installed()) {
            confined.exited = true;
            drop(exit_of(&mut confined.process, true));
            return Err(ConfinedError::Unconfined(reason));
        }
        Ok(confined)
    }

    /// What confines this worker.
    #[must_use]
    pub fn installed(&self) -> Installed {
        Installed {
            job_object: self.ceiling,
            win32k: self.win32k.clone(),
            token: self.token.clone(),
            container: self.container.clone(),
        }
    }

    /// How long this worker took to start, stage by stage (ADR 5198).
    #[must_use]
    pub fn start_times(&self) -> StartTimes {
        self.times
    }

    /// The worker's standard input and output, for a caller that speaks to it itself (a probe).
    pub fn pipes(&mut self) -> (&mut PipeWriter, &mut PipeReader) {
        (&mut self.input, &mut self.output)
    }
}

impl Confined {
    /// Runs `start` under the [`Policy`] of a job that may ask for nothing: a probe's.
    ///
    /// # Errors
    ///
    /// As [`Self::serve_with`].
    pub fn serve(
        self,
        start: &Start,
        document: &[u8],
        system: &mut dyn PrintSystem,
    ) -> Result<Finished, ConfinedError> {
        self.serve_with(start, document, system, &mut Policy::default())
    }

    /// Runs `start` and `document`, enforcing `policy` on every call the worker makes. What it
    /// answers is the worker's word alone: [`Policy::settled`] says whether it is taken.
    ///
    /// # Errors
    ///
    /// [`ConfinedError`] where a message does not read, violates `policy`, comes out of turn, or
    /// the worker ends before its report.
    pub fn serve_with(
        mut self,
        start: &Start,
        document: &[u8],
        system: &mut dyn PrintSystem,
        policy: &mut Policy,
    ) -> Result<Finished, ConfinedError> {
        self.send_start(start, document)?;
        loop {
            let frame = self.next(PACKAGE_LIMIT)?;
            if let Some(done) = frame.header.get("done") {
                let finished = Finished {
                    lines: wire::texts(&done["lines"], "the report's lines")?,
                    status: wire::number(&done["status"], "the status")?,
                    report: done["report"].clone(),
                    package: (done["package"] == Value::Bool(true)).then_some(frame.payload),
                };
                // It has nothing left to do, and is not waited for as long as it likes to stay.
                self.exited = true;
                drop(exit_of(&mut self.process, true));
                return Ok(finished);
            }
            self.answer(&frame, policy, system)?;
        }
    }

    /// One call of the worker's answered: a page begun by this broker itself, and every other by
    /// `system` as far as `policy` permits it.
    fn answer(
        &mut self,
        frame: &Frame,
        policy: &mut Policy,
        system: &mut dyn PrintSystem,
    ) -> Result<(), ConfinedError> {
        let (answer, payload) = if frame.header["call"] == PAGE_BEGUN {
            policy.may_read(PAGE_BEGUN)?;
            let megapixels = frame.header["megapixels"]
                .as_f64()
                .ok_or_else(|| wire::shape("a page's megapixels"))?;
            let answered = match self.allow(self.time.with_page(megapixels)) {
                Ok(()) => json!({ "answer": null }),
                Err(error) => json!({ "error": wire::error_to(&error) }),
            };
            (answered, Vec::new())
        } else {
            policy.answer(frame, system)?
        };
        if policy.sent().is_some() {
            // From the print system's answer on, whatever time the job took to get there: the
            // person's own wait in the queue is part of that answer.
            self.report_until = Instant::now().checked_add(self.report_within);
        }
        self.say(&answer, &payload)
    }

    /// One frame written to the worker; a failed pipe is its death, read as such.
    ///
    /// Under the report's bound as [`Self::next`] is: a worker that does not read leaves a write
    /// waiting on a full pipe as one that does not answer leaves a read.
    fn say(&mut self, header: &Value, payload: &[u8]) -> Result<(), ConfinedError> {
        let input = &mut self.input;
        let said = by(self.report_until, &mut self.process, || {
            wire::write(input, header, payload).map_err(WireError::Pipe)
        });
        match said {
            Some(Ok(())) => Ok(()),
            Some(Err(error)) => Err(self.ended(&error.to_string())),
            None => Err(self.silent()),
        }
    }

    /// The worker held to `time` from here on.
    #[cfg_attr(
        not(windows),
        expect(
            clippy::unnecessary_wraps,
            reason = "only Windows' job object can refuse the change"
        )
    )]
    fn allow(&mut self, time: ProcessorTime) -> Result<(), Error> {
        #[cfg(windows)]
        if let Some(memory) = self.ceiling.filter(|_| time != self.time) {
            crate::abi::confine::allow_processor_time(
                &self.job,
                crate::abi::confine::Ceilings {
                    memory,
                    processor_time: Some(time.allowed()),
                },
            )?;
        }
        self.time = time;
        Ok(())
    }

    /// `start` and `document` written to the worker; a failed pipe is its death, read as such.
    fn send_start(&mut self, start: &Start, document: &[u8]) -> Result<(), ConfinedError> {
        let header = json!({
            "start": {
                "path": start.path,
                "name": start.name,
                "arguments": start.arguments,
                "password": start.password,
                "confinement": start.confinement,
                "steps": start.steps,
            }
        });
        self.say(&header, document)
    }

    /// The worker's next frame; its end or a failed pipe is its death, read as such.
    fn next(&mut self, limit: u64) -> Result<Frame, ConfinedError> {
        let output = &mut self.output;
        let read = by(self.report_until, &mut self.process, || {
            wire::read(output, limit)
        });
        match read {
            None => Err(self.silent()),
            Some(Ok(Some(frame))) => Ok(frame),
            Some(Ok(None)) => Err(self.ended("its output ended")),
            Some(Err(WireError::Pipe(error))) => Err(self.ended(&error.to_string())),
            Some(Err(error)) => {
                self.exited = true;
                drop(exit_of(&mut self.process, true));
                Err(error.into())
            }
        }
    }

    /// The worker's death, said: its exit, its last line, and the job object's peak and ceiling; or
    /// that it had used the processor time it was given, which is no matter of memory.
    ///
    /// **It is ended before it is waited for**: a closed pipe is the worker's to choose, and one
    /// that closes a pipe and stays would hold this wait, and the window behind it, for as long as
    /// it liked. One that closed its pipes on the way out has its exit code already, which ending
    /// it does not change (ADR 10114).
    fn ended(&mut self, how: &str) -> ConfinedError {
        self.exited = true;
        let ended = match exit_of(&mut self.process, true) {
            Ok(ended) => ended,
            Err(error) => format!("{how}; its exit was not read: {error}"),
        };
        let said = self.last_words();
        #[cfg(windows)]
        if crate::abi::confine::processor_time(&self.process)
            .is_ok_and(|used| used >= self.time.allowed())
        {
            return ConfinedError::OutOfTime {
                allowed: self.time.allowed(),
                said,
            };
        }
        #[cfg(windows)]
        let memory = match (crate::abi::confine::peak(&self.job), self.ceiling) {
            (Ok(peak), Some(ceiling)) => format!(
                "; its peak committed memory was {peak} bytes, under the job object's ceiling of \
                 {ceiling}"
            ),
            (Err(error), _) => format!("; the job object's peak was not read: {error}"),
            (Ok(_), None) => String::new(),
        };
        #[cfg(not(windows))]
        let memory = String::new();
        ConfinedError::Ended {
            ended,
            said,
            memory,
        }
    }

    /// The worker ended by [`by`] for the time it took over its report, said.
    fn silent(&mut self) -> ConfinedError {
        self.exited = true;
        ConfinedError::Silent {
            within: self.report_within,
            said: self.last_words(),
        }
    }

    /// The last line an ended worker wrote to its standard error, after a colon, or nothing.
    fn last_words(&mut self) -> String {
        // The thread ends with the worker's standard error, which the worker's end closed.
        self.said
            .take()
            .and_then(|thread| thread.join().ok())
            .filter(|said| !said.is_empty())
            .map_or_else(String::new, |said| format!(": {said}"))
    }
}

/// What `talk` said over the worker's pipe, or `None` where it had not finished `until` then and the
/// worker was ended for it. With no such moment `talk` is waited for as long as it takes.
///
/// A pipe has no deadline of its own on either system, so `talk` runs on a thread and this one keeps
/// the time: the worker's end closes the pipe, which ends a read or a write that waited on it. The
/// moment is one for everything the worker still has to say, so a byte a minute buys it nothing.
fn by<T: Send>(
    until: Option<Instant>,
    process: &mut Process,
    talk: impl FnOnce() -> Result<T, WireError> + Send,
) -> Option<Result<T, WireError>> {
    let Some(until) = until else {
        return Some(talk());
    };
    let (talking, talked) = std::sync::mpsc::channel::<()>();
    std::thread::scope(|scope| {
        let thread = std::thread::Builder::new().spawn_scoped(scope, move || {
            // Dropped when the talk is over, or panics, which is what the other end waits for.
            let _talking = talking;
            talk()
        });
        let thread = match thread {
            Ok(thread) => thread,
            Err(error) => return Some(Err(WireError::Pipe(error))),
        };
        let left = until.saturating_duration_since(Instant::now());
        let in_time = talked.recv_timeout(left) != Err(std::sync::mpsc::RecvTimeoutError::Timeout);
        if !in_time {
            drop(exit_of(process, true));
        }
        let said = thread
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        in_time.then_some(said)
    })
}

/// The last non-empty line of `errors`, read to its end, at most 4 KiB of it kept.
fn last_line(mut errors: impl Read) -> String {
    let mut kept = Vec::new();
    let mut buffer = [0_u8; 4096];
    while let Ok(read) = errors.read(&mut buffer) {
        if read == 0 {
            break;
        }
        kept.extend_from_slice(&buffer[..read]);
        let excess = kept.len().saturating_sub(4096);
        kept.drain(..excess);
    }
    String::from_utf8_lossy(&kept)
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap_or_default()
        .trim()
        .to_owned()
}

/// One call of the worker's, answered by `system`: the answer's header and payload.
fn answer(frame: &Frame, system: &mut dyn PrintSystem) -> Result<(Value, Vec<u8>), ConfinedError> {
    let header = &frame.header;
    // `text` refuses only a `call` that is missing or not a string, and the header the sentence
    // prints shows which.
    let call = wire::text(header, "call").map_err(|_| {
        ConfinedError::OutOfTurn(format!(
            "a message that is neither a call nor done: {header}"
        ))
    })?;
    let answered: Result<Value, Error> = match call {
        "printers" => system.printers().map(Value::from),
        "default_printer" => system.default_printer().map(Value::from),
        "queue_defaults" => system
            .queue_defaults(wire::text(header, "printer")?)
            .map(|queue| wire::queue_to(&queue)),
        "input_bins" => system
            .input_bins(wire::text(header, "printer")?)
            .map(|bins| wire::bins_to(&bins)),
        "takes_png" => system
            .takes_png(wire::text(header, "printer")?, &frame.payload)
            .map(Value::from),
        "device_papers" => {
            let devmode = devmode_of(header)?;
            system
                .device_papers(
                    wire::text(header, "printer")?,
                    ticket_of(header, devmode.as_deref())?,
                    &wire::papers_from(&header["papers"])?,
                )
                .map(|papers| wire::device_papers_to(&papers))
        }
        "choose" => system
            .choose(&wire::request_from(&header["request"])?)
            .map(|answer| wire::answer_to(&answer)),
        "ask" => system
            .ask(
                wire::text(header, "title")?,
                wire::text(header, "question")?,
                wire::text(header, "detail")?,
            )
            .map(Value::from),
        "spool" => {
            let devmode = devmode_of(header)?;
            system
                .spool(&Job {
                    printer: wire::text(header, "printer")?,
                    name: wire::text(header, "name")?,
                    ticket: ticket_of(header, devmode.as_deref())?,
                    package: &frame.payload,
                    wait: wait_of(header)?,
                })
                .map(|spooled| wire::spooled_to(&spooled))
        }
        "spool_bands" => {
            let devmode = devmode_of(header)?;
            let sheets = header["sheets"]
                .as_array()
                .ok_or_else(|| wire::shape("the sheets"))?
                .iter()
                .map(|sheet| match sheet.as_array().map(Vec::as_slice) {
                    Some([width, height, paper]) => Ok((
                        (
                            points(width).ok_or_else(|| wire::shape("a sheet's width"))?,
                            points(height).ok_or_else(|| wire::shape("a sheet's height"))?,
                        ),
                        wire::paper_from(paper)?,
                    )),
                    _ => Err(wire::shape("a sheet")),
                })
                .collect::<Result<Vec<_>, WireError>>()?;
            system
                .spool_bands(&BandJob {
                    printer: wire::text(header, "printer")?,
                    name: wire::text(header, "name")?,
                    ticket: ticket_of(header, devmode.as_deref())?,
                    stream: &frame.payload,
                    sheets: &sheets,
                    png: header["png"].as_bool().ok_or_else(|| wire::shape("png"))?,
                    wait: wait_of(header)?,
                })
                .map(|spooled| wire::spooled_to(&spooled))
        }
        other => return Err(ConfinedError::OutOfTurn(format!("the call {other:?}"))),
    };
    Ok(match answered {
        Ok(value) => (json!({ "answer": value }), Vec::new()),
        Err(error) => (json!({ "error": wire::error_to(&error) }), Vec::new()),
    })
}

/// A sheet's size in points, finite and positive.
fn points(value: &Value) -> Option<f32> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a sheet's size in points was an f32 when the worker wrote it"
    )]
    value
        .as_f64()
        .map(|points| points as f32)
        .filter(|points| points.is_finite() && *points > 0.0)
}

/// A call's `DEVMODE`, where its ticket is one: its bytes, carried as numbers, and one whole
/// `DEVMODE` ([`crate::devmode::whole`]) — the driver that reads it is in this process and is told
/// no length, so what the worker states of it is not believed past what the worker sent (ADR 9672).
fn devmode_of(header: &Value) -> Result<Option<Vec<u8>>, WireError> {
    match &header["ticket"]["devmode"] {
        Value::Null => Ok(None),
        Value::Array(bytes) => {
            let bytes = bytes
                .iter()
                .map(|byte| wire::number(byte, "a DEVMODE byte"))
                .collect::<Result<Vec<u8>, _>>()?;
            crate::devmode::whole(&bytes)
                .map_err(|error| wire::shape(&format!("one whole DEVMODE ({error})")))?;
            Ok(Some(bytes))
        }
        _ => Err(wire::shape("the DEVMODE")),
    }
}

/// A call's ticket: its markup, or the `DEVMODE` [`devmode_of`] read.
fn ticket_of<'a>(header: &'a Value, devmode: Option<&'a [u8]>) -> Result<JobTicket<'a>, WireError> {
    match devmode {
        Some(devmode) => Ok(JobTicket::Devmode(devmode)),
        None => Ok(JobTicket::Markup(
            header["ticket"]["markup"]
                .as_str()
                .ok_or_else(|| wire::shape("the ticket"))?,
        )),
    }
}

/// A ticket for the wire.
fn ticket_to(ticket: JobTicket<'_>) -> Value {
    match ticket {
        JobTicket::Markup(markup) => json!({ "markup": markup }),
        JobTicket::Devmode(devmode) => json!({ "devmode": devmode }),
    }
}

/// A call's ceiling on following the job, in milliseconds.
fn wait_of(header: &Value) -> Result<Option<Duration>, WireError> {
    match &header["wait_ms"] {
        Value::Null => Ok(None),
        wait => Ok(Some(Duration::from_millis(wire::number(wait, "the wait")?))),
    }
}

/// The worker's side: its print system is the broker, over its standard input and output.
pub struct Brokered {
    input: Box<dyn Read + Send>,
    output: Box<dyn Write + Send>,
}

impl std::fmt::Debug for Brokered {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Brokered")
    }
}

impl Brokered {
    /// The worker's end of the pipes, after [`Win32k::as_started`]: its hello sent, then the job's
    /// start read — the document is the start's payload.
    ///
    /// # Errors
    ///
    /// [`WireError`] where the hello is not written or the start does not read.
    pub fn greet(
        mut input: Box<dyn Read + Send>,
        mut output: Box<dyn Write + Send>,
        win32k: &Win32k,
        token: &Token,
        container: &Container,
    ) -> Result<(Self, Start, Vec<u8>), WireError> {
        wire::write(
            &mut output,
            &json!({
                "hello": win32k.to_json(),
                "token": token.to_json(),
                "container": container.to_json(),
            }),
            &[],
        )?;
        let frame = wire::read(&mut input, DOCUMENT_LIMIT)?
            .ok_or_else(|| wire::shape("the job's start"))?;
        let start = &frame.header["start"];
        let start = Start {
            path: wire::text(start, "path")?.to_owned(),
            name: wire::text(start, "name")?.to_owned(),
            arguments: wire::texts(&start["arguments"], "the arguments")?,
            password: wire::text_or_null(start, "password")?,
            confinement: wire::text(start, "confinement")?.to_owned(),
            steps: start["steps"]
                .as_bool()
                .ok_or_else(|| wire::shape("the start's steps"))?,
        };
        Ok((Self { input, output }, start, frame.payload))
    }
}

/// The worker's report, last, on `output` — its standard output, which the job's [`Brokered`] wrote
/// its calls to: the worker's job is done once it is written.
///
/// # Errors
///
/// The pipe's.
pub fn finish(output: &mut impl Write, finished: &Finished) -> std::io::Result<()> {
    {
        let header = json!({
            "done": {
                "lines": finished.lines,
                "status": finished.status,
                "report": finished.report,
                "package": finished.package.is_some(),
            }
        });
        wire::write(
            output,
            &header,
            finished.package.as_deref().unwrap_or_default(),
        )
    }
}

impl Brokered {
    /// One call put and its answer read.
    fn call(&mut self, header: &Value, payload: &[u8]) -> Result<Value, Error> {
        let said =
            |error: WireError| Error::Brokered(format!("the broker did not answer: {error}"));
        wire::write(&mut self.output, header, payload)
            .map_err(|error| said(WireError::Pipe(error)))?;
        let frame = wire::read(&mut self.input, CALL_LIMIT)
            .map_err(said)?
            .ok_or_else(|| said(wire::shape("an answer")))?;
        if let Some(error) = frame.header.get("error") {
            return Err(wire::error_from(error).map_err(said)?);
        }
        frame
            .header
            .get("answer")
            .cloned()
            .ok_or_else(|| said(wire::shape("an answer")))
    }

    fn decoded<T>(
        &mut self,
        header: &Value,
        payload: &[u8],
        decode: impl FnOnce(&Value) -> Result<T, WireError>,
    ) -> Result<T, Error> {
        let answer = self.call(header, payload)?;
        decode(&answer)
            .map_err(|error| Error::Brokered(format!("the broker's answer does not read: {error}")))
    }
}

impl PrintSystem for Brokered {
    fn printers(&mut self) -> Result<Vec<String>, Error> {
        self.decoded(&json!({ "call": "printers" }), &[], |answer| {
            wire::texts(answer, "the printers")
        })
    }

    fn default_printer(&mut self) -> Result<Option<String>, Error> {
        self.decoded(
            &json!({ "call": "default_printer" }),
            &[],
            |answer| match answer {
                Value::Null => Ok(None),
                Value::String(name) => Ok(Some(name.clone())),
                _ => Err(wire::shape("the default printer")),
            },
        )
    }

    fn queue_defaults(&mut self, printer: &str) -> Result<QueueDefaults, Error> {
        self.decoded(
            &json!({ "call": "queue_defaults", "printer": printer }),
            &[],
            wire::queue_from,
        )
    }

    fn input_bins(&mut self, printer: &str) -> Result<Vec<InputBin>, Error> {
        self.decoded(
            &json!({ "call": "input_bins", "printer": printer }),
            &[],
            wire::bins_from,
        )
    }

    fn takes_png(&mut self, printer: &str, sample: &[u8]) -> Result<bool, Error> {
        self.decoded(
            &json!({ "call": "takes_png", "printer": printer }),
            sample,
            |answer| {
                answer
                    .as_bool()
                    .ok_or_else(|| wire::shape("the PNG answer"))
            },
        )
    }

    fn device_papers(
        &mut self,
        printer: &str,
        ticket: JobTicket<'_>,
        papers: &[Option<SheetPaper>],
    ) -> Result<Vec<DevicePaper>, Error> {
        let papers: Vec<Value> = papers.iter().map(|&paper| wire::paper_to(paper)).collect();
        self.decoded(
            &json!({
                "call": "device_papers",
                "printer": printer,
                "ticket": ticket_to(ticket),
                "papers": papers,
            }),
            &[],
            wire::device_papers_from,
        )
    }

    fn page_begun(&mut self, megapixels: f64) -> Result<(), Error> {
        self.decoded(
            &json!({ "call": PAGE_BEGUN, "megapixels": megapixels }),
            &[],
            |_| Ok(()),
        )
    }

    /// The worker cannot open a window — win32k is refused it from creation — so the broker opens
    /// the dialog on the pages this worker read and answers with the reader's choice (ADR 5238).
    fn choose(&mut self, request: &dialog::Request) -> Result<dialog::Answer, Error> {
        self.decoded(
            &json!({ "call": "choose", "request": wire::request_to(request) }),
            &[],
            wire::answer_from,
        )
    }

    fn ask(&mut self, title: &str, question: &str, detail: &str) -> Result<bool, Error> {
        self.decoded(
            &json!({ "call": "ask", "title": title, "question": question, "detail": detail }),
            &[],
            |answer| answer.as_bool().ok_or_else(|| wire::shape("the answer")),
        )
    }

    fn spool(&mut self, job: &Job<'_>) -> Result<Spooled, Error> {
        self.decoded(
            &json!({
                "call": "spool",
                "printer": job.printer,
                "name": job.name,
                "ticket": ticket_to(job.ticket),
                "wait_ms": job.wait.map(|wait| u64::try_from(wait.as_millis()).unwrap_or(u64::MAX)),
            }),
            job.package,
            wire::spooled_from,
        )
    }

    fn spool_bands(&mut self, job: &BandJob<'_>) -> Result<Spooled, Error> {
        let sheets: Vec<Value> = job
            .sheets
            .iter()
            .map(|&((width, height), paper)| json!([width, height, wire::paper_to(paper)]))
            .collect();
        self.decoded(
            &json!({
                "call": "spool_bands",
                "printer": job.printer,
                "name": job.name,
                "ticket": ticket_to(job.ticket),
                "sheets": sheets,
                "png": job.png,
                "wait_ms": job.wait.map(|wait| u64::try_from(wait.as_millis()).unwrap_or(u64::MAX)),
            }),
            job.stream,
            wire::spooled_from,
        )
    }
}

#[cfg(test)]
mod tests;
