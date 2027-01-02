//! The child, and the two things a host needs of it: the ability to end it, and its last words.

use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, ExitStatus};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use pdf_sandbox::last_words::LastWords;

/// What a host holds so that it can end a confined worker from another thread.
///
/// # Why a cancel is a kill, and not a message
///
/// **The confined process is running a hostile document; a cancel it has to agree to is a cancel
/// the document can decline.** A cooperative cancel — a flag the interpreter polls, a message a
/// second thread inside the confinement reads — bounds only the work that reaches a check. A
/// content stream that expands into a hundred million marks, a form nested to its depth limit and
/// branching at every level, a filter chain that inflates for a minute: each of those reaches the
/// next check when it reaches it, and "when it reaches it" is the number the attacker chooses. So
/// the only cancel worth the name is the one the kernel enforces, and that is `SIGKILL`.
///
/// What follows from that is a cost rather than a caveat: the worker's document and everything it
/// had derived go when it does, and a host that wants to carry on starts another worker.
///
/// # Shape
///
/// Cheap to clone, and every clone cancels the same worker. It may be made *before* the worker is,
/// because starting one blocks reading its greeting, and a blocking call whose canceller does not
/// exist yet is exactly the hole this closes.
#[derive(Debug, Clone)]
pub struct Canceller(Arc<Supervision>);

impl Canceller {
    /// A canceller for a worker that has not been started yet.
    ///
    /// Cancelling one that never gets a worker is not an error: it makes the start fail instead of
    /// spawning anything.
    #[must_use]
    pub fn new() -> Self {
        Self(Arc::new(Supervision {
            cancelled: AtomicBool::new(false),
            worker: Mutex::new(None),
            words: Mutex::new(None),
        }))
    }

    /// Ends the worker, now.
    ///
    /// Idempotent, callable from any thread, and it never blocks on the work being cancelled: the
    /// lock it takes is held only to signal, and a reap holds it only to take the child out.
    pub fn cancel(&self) {
        self.0.cancelled.store(true, Ordering::SeqCst);
        self.kill();
    }

    /// Whether [`Self::cancel`] has been called.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.0.cancelled.load(Ordering::SeqCst)
    }

    /// Signals the worker, if one is still held here.
    pub fn kill(&self) {
        if let Some(child) = self.0.worker().as_mut() {
            // A worker that has already gone is the outcome asked for, so a failure here is not
            // one: `kill` on a child that has exited is `ESRCH` and means the same thing.
            let _ = child.kill();
        }
    }

    /// Ends the worker, waits for it and says how it ended, leaving nothing behind to wait for
    /// twice.
    ///
    /// Called where the worker's output has closed or it has been signalled. **It is killed
    /// before the wait**, because a closed output is the worker's to choose: a worker that closes
    /// its standard output and keeps running would otherwise hold this wait, and with it the
    /// host, for as long as it liked. A worker that closed its output on the way out is already
    /// exiting, and the kernel keeps the status it is exiting with, so the kill changes no answer
    /// — and the wait is the moment it takes a dead process to be reaped.
    ///
    /// **The child leaves the lock before the wait**, so that a [`Self::cancel`] or a
    /// [`Self::kill`] from another thread never waits behind it (review 2317's C02, ADR 3943).
    ///
    /// **What the worker said comes after the wait and after the listening thread has ended**, and
    /// both orders matter: a diagnostic written on the way out is still in the pipe while the
    /// process is dying, and reading the tail before the thread has seen the end of it would
    /// report whatever had arrived by then.
    pub fn reap(&self) -> String {
        let taken = self.0.worker().take();
        let ended = match taken {
            Some(mut child) => {
                // A worker that has already gone is the outcome asked for: `kill` on a child that
                // has exited is `ESRCH` and means the same thing.
                let _ = child.kill();
                match child.wait() {
                    Ok(status) => describe_exit(status),
                    Err(error) => format!("and its status could not be read: {error}"),
                }
            }
            None => "and it had already been waited for".to_owned(),
        };
        // Taken after the wait, which is what makes the tail whole rather than partial.
        let words = self
            .0
            .words
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        match words.and_then(LastWords::take) {
            Some(said) => format!("{ended}, saying: {said}"),
            None => ended,
        }
    }

    /// The worker's process id while it is held, for a host that reads the worker's processor time
    /// from outside it (`pdf_sandbox::Allowance`, ADR 3133); `None` once it has been reaped.
    #[must_use]
    pub fn process_id(&self) -> Option<u32> {
        self.0.worker().as_ref().map(Worker::id)
    }

    /// Whether the worker has ended, without waiting for it to.
    #[must_use]
    pub fn ended(&self) -> Option<String> {
        let mut worker = self.0.worker();
        let child = worker.as_mut()?;
        match child.try_wait() {
            Ok(Some(status)) => Some(describe_exit(status)),
            Ok(None) => None,
            Err(error) => Some(format!("and its status could not be read: {error}")),
        }
    }

    /// Starts collecting the child's diagnostics, and takes ownership of the child.
    ///
    /// The listening thread is what makes [`Self::reap`]'s answer a sentence rather than a signal
    /// number; a host that cannot start one still gets a worker, and is told what it has lost.
    pub(crate) fn adopt(&self, program: &str, mut child: Child) {
        let stderr = child.stderr.take();
        self.adopt_worker(program, Worker::Spawned(child), stderr);
    }

    /// As [`Self::adopt`], for a worker created under Windows' layers (ADR 5309), whose standard
    /// error arrives beside it rather than inside it.
    #[cfg(windows)]
    pub(crate) fn adopt_layered(
        &self,
        program: &str,
        process: pdf_sandbox::lockdown::LayeredProcess,
        errors: std::io::PipeReader,
    ) {
        self.adopt_worker(program, Worker::Layered(process), Some(errors));
    }

    /// Writes a handle to `section` into the worker's handle table and answers its value there, for
    /// a stream's ring (ADR 5390); `None` where no worker is held.
    #[cfg(windows)]
    pub(crate) fn give_section(
        &self,
        section: &windows_sandbox::SharedSection,
    ) -> Option<Result<u64, windows_sandbox::CallError>> {
        use std::os::windows::io::AsHandle as _;
        let worker = self.0.worker();
        Some(match worker.as_ref()? {
            Worker::Spawned(child) => section.give_to(child.as_handle()),
            Worker::Layered(process) => section.give_to(process.as_handle()),
        })
    }

    fn adopt_worker(
        &self,
        program: &str,
        worker: Worker,
        stderr: Option<impl Read + Send + 'static>,
    ) {
        if let Some(stderr) = stderr {
            *self.0.words.lock().unwrap_or_else(PoisonError::into_inner) =
                LastWords::listen(program, stderr);
        }
        *self.0.worker() = Some(worker);
    }
}

/// The worker's process, as it was started: spawned by the standard library, or created under
/// Windows' layers by `pdf-sandbox` (ADR 5309), which hands back a process the standard library
/// cannot hold.
#[derive(Debug)]
enum Worker {
    /// Spawned by [`std::process::Command`].
    Spawned(Child),
    /// Created suspended under Windows' layers and held in its job object.
    #[cfg(windows)]
    Layered(pdf_sandbox::lockdown::LayeredProcess),
}

impl Worker {
    fn id(&self) -> u32 {
        match self {
            Self::Spawned(child) => child.id(),
            #[cfg(windows)]
            Self::Layered(process) => process.id(),
        }
    }

    fn kill(&mut self) -> std::io::Result<()> {
        match self {
            Self::Spawned(child) => child.kill(),
            #[cfg(windows)]
            Self::Layered(process) => process.kill(),
        }
    }

    fn wait(&mut self) -> std::io::Result<ExitStatus> {
        match self {
            Self::Spawned(child) => child.wait(),
            #[cfg(windows)]
            Self::Layered(process) => process.wait(),
        }
    }

    fn try_wait(&mut self) -> std::io::Result<Option<ExitStatus>> {
        match self {
            Self::Spawned(child) => child.try_wait(),
            #[cfg(windows)]
            Self::Layered(process) => process.try_wait(),
        }
    }
}

impl Default for Canceller {
    fn default() -> Self {
        Self::new()
    }
}

/// The worker handle and the cancelled flag, shared by a host and its cancellers.
///
/// The child lives here rather than in the host for one reason: `Child::kill` needs `&mut`, and
/// the thread that would call it is not the thread that owns the host — it is the one that is
/// *not* blocked in a read. A mutex is what lets both reach it without this crate reaching for a
/// raw process identifier and a signal, which would cost the `unsafe` it forbids.
#[derive(Debug)]
struct Supervision {
    /// Set once by [`Canceller::cancel`] and never cleared.
    cancelled: AtomicBool,
    /// The worker, from the moment it is spawned until it has been waited for.
    worker: Mutex<Option<Worker>>,
    /// What the worker says on its standard error, from the moment it is adopted until it is
    /// reaped.
    words: Mutex<Option<LastWords>>,
}

impl Supervision {
    /// Takes the lock, recovering it from a panic rather than propagating one.
    ///
    /// Nothing under this lock can panic — it holds a `Child` and calls `kill` and `try_wait` on
    /// it, and never `wait`, which [`Canceller::reap`] calls once the child is out of it — so a
    /// poisoned lock would mean a panic somewhere that cannot poison it.
    /// Recovering the guard is therefore the honest reading, and it is spelled out rather than
    /// hidden behind an `unwrap` this workspace forbids.
    fn worker(&self) -> std::sync::MutexGuard<'_, Option<Worker>> {
        self.worker.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Describes how a worker ended, naming the signal where the platform has one.
///
/// `SIGSYS` is the interesting one and it is the seccomp filter firing: the confined process
/// attempted something no page and no generated file needs. A platform with no filter cannot
/// produce that diagnosis and does not pretend to.
///
/// **A number is not a diagnosis, which is why [`LastWords`] is reported beside this.** The two ways a
/// confinement ends a worker that are not the filter both arrive here as numbers that name the
/// mechanism rather than the cause: `SIGABRT` for an allocation `RLIMIT_AS` refused, and —
/// before the worker's standard error became a pipe — `SIGXFSZ` for the worker's attempt to *say*
/// so.
#[must_use]
pub fn describe_exit(status: ExitStatus) -> String {
    #[cfg(unix)]
    if let Some(signal) = {
        use std::os::unix::process::ExitStatusExt as _;
        status.signal()
    } {
        // 31 is `SIGSYS` on every Linux architecture this builds for, and naming it costs no
        // dependency; a platform whose numbering differs simply reports the number.
        let name = if cfg!(target_os = "linux") && signal == 31 {
            " (SIGSYS: a system call the confinement forbids)"
        } else {
            ""
        };
        return format!("killed by signal {signal}{name}");
    }
    match status.code() {
        Some(code) => format!("exited with status {code}"),
        None => "stopped for an unknown reason".to_owned(),
    }
}

/// Finds a worker program by name.
///
/// The environment variable named by `variable` first; then the folder a host named
/// (`pdf_sandbox::beside::workers_in`); and where none was named, `pdf_sandbox::beside::program`'s
/// search — beside the running executable, one directory up, and the Cargo profile directory a
/// test executable sits under in either of Cargo's layouts (ADR 2914).
///
/// # Errors
///
/// The executable whose directory was searched, where the program is in none of those places —
/// so that a caller can name its own build command in the sentence it prints.
pub fn program_beside_executable(program: &str, variable: &str) -> Result<PathBuf, ProgramMissing> {
    if let Some(named) = std::env::var_os(variable) {
        return Ok(PathBuf::from(named));
    }

    let executable = std::env::current_exe().map_err(ProgramMissing::Unlocatable)?;
    let name = format!("{program}{}", std::env::consts::EXE_SUFFIX);
    pdf_sandbox::beside::worker(executable, &name)
        .map_err(|executable| ProgramMissing::NotBeside { executable })
}

/// Why a worker program could not be located.
#[derive(Debug, thiserror::Error)]
pub enum ProgramMissing {
    /// It is in none of the places `pdf_sandbox::beside::search_places` lists.
    #[error("not found in the folder of {}", executable.display())]
    NotBeside {
        /// The path whose folder was searched: this process's own program, or the worker's in the
        /// folder that was named.
        executable: PathBuf,
    },
    /// This process cannot say where it is, so there is nowhere to search.
    #[error("this process cannot say where it is: {0}")]
    Unlocatable(#[source] std::io::Error),
}
