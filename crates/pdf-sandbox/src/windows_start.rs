//! A Windows worker started under `windows-sandbox`'s layers (ADR 5285), and the process it
//! gives back.
//!
//! The layers are the print worker's (ADRs 5078, 5157, 5159, 5221): the worker is created
//! suspended with win32k's system calls refused, in the `AppContainer` [`CONTAINER`] with no
//! capability, under a restricted token made one with the container's, and held in a job object
//! whose committed-memory ceiling is its profile's before its first instruction runs. The container
//! is asked for only where the program's own access-control list lets a container read and execute
//! it (ADR 5197): a program it may not run fails to start, so a worker beside a program nobody
//! granted starts without it, and its greeting says so — the shortfall a host prints, never a
//! decode that fails for a reason no sentence names.
//!
//! A process that is itself in a container can start no worker: it may make no pipe, the standard
//! library's and `CreatePipe`'s being named pipes. The print worker, the one such process, decodes
//! in itself instead (ADR 5289).
//!
//! What a layer did is never assumed here: the worker reads each back from inside
//! (`crate::lockdown_windows`) and greets with what the system answered.

use std::ffi::OsStr;
use std::io::{PipeReader, PipeWriter};
use std::os::windows::io::{AsHandle, BorrowedHandle, OwnedHandle};
use std::os::windows::process::ExitStatusExt as _;
use std::path::Path;
use std::process::{Command, ExitStatus};

use crate::SandboxError;
use crate::last_words::LastWords;
use crate::lockdown::Profile;

/// The `AppContainer` every decoder worker runs in: one profile, made once and found after (ADR
/// 5198), and the name a folder's grant may name instead of `ALL APPLICATION PACKAGES`.
pub const CONTAINER: &str = "quorra-sandbox-worker";

/// A started worker: its process, the job object that holds it, and its identifier.
#[derive(Debug)]
pub struct Child {
    process: OwnedHandle,
    /// Held for its handle: the job is made to end every process in it when the last one closes,
    /// so a worker never outlives the connection that started it.
    _job: windows_sandbox::Job,
    id: u32,
}

impl Child {
    /// The worker's process identifier.
    #[must_use]
    pub fn id(&self) -> u32 {
        self.id
    }

    /// Ends the worker and waits for it; a worker already ended is waited for alone.
    ///
    /// # Errors
    ///
    /// The system's, where the process could not be ended or waited for.
    pub fn kill(&mut self) -> std::io::Result<()> {
        windows_sandbox::exit(&self.process, true)
            .map(|_code| ())
            .map_err(std::io::Error::other)
    }

    /// Waits for the worker to end, and its exit code as a status.
    ///
    /// # Errors
    ///
    /// The system's, where the process could not be waited for.
    pub fn wait(&mut self) -> std::io::Result<ExitStatus> {
        windows_sandbox::exit(&self.process, false)
            .map(ExitStatus::from_raw)
            .map_err(std::io::Error::other)
    }

    /// Its exit code as a status where it has ended, `None` where it runs.
    ///
    /// # Errors
    ///
    /// The system's, where the process could not be asked.
    pub fn try_wait(&mut self) -> std::io::Result<Option<ExitStatus>> {
        windows_sandbox::exited(&self.process)
            .map(|code| code.map(ExitStatus::from_raw))
            .map_err(std::io::Error::other)
    }
}

/// The worker's process handle, lent for a host that writes a handle into the worker's table — a
/// stream's ring (ADR 5390). It is the creator's, so it carries `PROCESS_DUP_HANDLE`.
impl AsHandle for Child {
    fn as_handle(&self) -> BorrowedHandle<'_> {
        self.process.as_handle()
    }
}

/// A worker created under every layer it can be given, before anything reads its standard error:
/// the process, its standard input and output, and its standard error for its starter to keep.
#[derive(Debug)]
pub struct Layered {
    /// The process, held in its job object.
    pub process: Child,
    /// Its standard input.
    pub input: PipeWriter,
    /// Its standard output.
    pub output: PipeReader,
    /// Its standard error: a host that reports a worker's last words reads them here.
    pub errors: PipeReader,
}

/// The `AppContainer` each profile's worker runs in: the decoder's is [`CONTAINER`], and every
/// other profile has one of its own, so that no worker shares a container's objects with a worker
/// of another kind (ADR 5309). Each is made once and found after, as the decoder's is (ADR 5198).
#[must_use]
pub fn container_for(profile: Profile) -> &'static str {
    match profile {
        Profile::Decoder => CONTAINER,
        Profile::Interpreter => "quorra-interpreter-worker",
        Profile::Script => "quorra-script-worker",
        Profile::Media => "quorra-media-worker",
    }
}

/// Creates `program` with `arguments` under every layer `profile` can be given: win32k refused, a
/// restricted token, `profile`'s container where the program's folder grants one (ADR 5197), and a
/// job object whose committed-memory ceiling is `ceiling` bytes (ADR 5309).
///
/// # Errors
///
/// [`SandboxError::Spawn`] naming the call that refused, where the process was not created or was
/// not held — in the second case it was ended before its first instruction.
pub fn start_under(
    profile: Profile,
    program: &Path,
    arguments: &[&OsStr],
    ceiling: u64,
) -> Result<Layered, SandboxError> {
    let name = container_for(profile);
    let container = container_may_run(program, name).then_some(name);
    let windows_sandbox::Started {
        process,
        job,
        input,
        output,
        errors,
        profile: _,
    } = windows_sandbox::start(
        program.as_os_str(),
        arguments,
        windows_sandbox::Ceilings {
            memory: ceiling,
            // None of this crate's workers does one job of a known size: a page worker, a film, a
            // script and a mounted document work for as long as a person uses them (ADR 10610).
            processor_time: None,
        },
        windows_sandbox::Layers {
            refuse_win32k: true,
            restrict_token: true,
            container,
        },
    )
    .map_err(|refused| {
        SandboxError::Spawn(std::io::Error::other(match refused {
            windows_sandbox::NotStarted::Created(error) => {
                format!("the worker was not created: {error}")
            }
            windows_sandbox::NotStarted::Held(error) => {
                format!("the worker was not held in its job object, and was ended: {error}")
            }
        }))
    })?;
    let id = windows_sandbox::process_id(&process);
    Ok(Layered {
        process: Child {
            process,
            _job: job,
            id,
        },
        input,
        output,
        errors,
    })
}

/// The ceiling `profile`'s worker is held to, in bytes (`crate::lockdown`'s one number per
/// profile), for a starter outside this crate to give [`start_under`].
#[must_use]
pub fn ceiling_of(profile: Profile) -> u64 {
    crate::lockdown::ceiling(profile, None)
}

/// Starts the decoder worker `program` with the arguments `command` was given (ADR 5285): its
/// profile's ceiling, or the one `whole`'s sample budget states (ADR 1333), for its job object.
///
/// # Errors
///
/// As [`start_under`].
pub(crate) fn start_worker(
    program: &Path,
    command: &Command,
    whole: Option<u64>,
) -> Result<Layered, SandboxError> {
    let arguments: Vec<&OsStr> = command.get_args().collect();
    let ceiling = crate::lockdown::ceiling(
        Profile::Decoder,
        whole.map(crate::decode::address_space_for),
    );
    start_under(Profile::Decoder, program, &arguments, ceiling)
}

/// Runs `program` with `arguments` as a decoder worker is run — every layer it can be given, the
/// decoder's ceiling — with nothing on its standard input, and answers its exit code.
///
/// For a test that asks whether a layer refuses what it exists to refuse, in the shape of the unix
/// probes, which confine themselves: on Windows only the starter can lay the layers on, so the
/// probe is started by the function a worker is (ADR 5285).
///
/// # Errors
///
/// As [`run_under`].
pub fn run_as_a_worker(program: &Path, arguments: &[&OsStr]) -> Result<u32, SandboxError> {
    run_under(Profile::Decoder, program, arguments)
}

/// Runs `program` with `arguments` as `profile`'s worker is run — every layer, `profile`'s
/// container and ceiling — with nothing on its standard input, and answers its exit code: each
/// profile's probe pairs are started by this (ADR 5309).
///
/// # Errors
///
/// As the worker's start, and [`SandboxError::Connection`] where its output or its exit could not
/// be read.
pub fn run_under(
    profile: Profile,
    program: &Path,
    arguments: &[&OsStr],
) -> Result<u32, SandboxError> {
    let Layered {
        mut process,
        input,
        mut output,
        errors,
    } = start_under(profile, program, arguments, ceiling_of(profile))?;
    drop(input);
    let words = LastWords::listen("the probe", errors);
    std::io::copy(&mut output, &mut std::io::sink()).map_err(SandboxError::Connection)?;
    let status = process.wait().map_err(SandboxError::Connection)?;
    // Joined, so that everything the probe said is on this process's standard error by now.
    drop(words.and_then(LastWords::take));
    // The code as the system wrote it, a `NTSTATUS` past `i32::MAX` included.
    Ok(status.code().map_or(u32::MAX, i32::cast_unsigned))
}

/// Whether `container` may run `program`, by the program's own access-control list (ADR 5197); a
/// list that cannot be read is a container that is not asked for.
fn container_may_run(program: &Path, container: &str) -> bool {
    windows_sandbox::container_may_run(program.as_os_str(), container).unwrap_or(false)
}
