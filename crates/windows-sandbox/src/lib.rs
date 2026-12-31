//! The Windows calls that crates which forbid `unsafe` need and cannot make themselves, each
//! behind a safe function (ADR 5285): a confined worker's, those of a document's replacement, and the machine's policies.
//!
//! **Why a crate of its own.** `pdf-sandbox` decodes untrusted images and is
//! `#![forbid(unsafe_code)]`, which `CLAUDE.md`'s third principle makes a compiler fact for every
//! crate that touches PDF bytes; on Linux the calls its confinement needs are wrapped by crates
//! written for the purpose — `landlock`, `seccompiler`, `rustix` — and on macOS by
//! `darwin-sandbox`. Windows has no such crate for the layers here, and the print worker's
//! were bound inside `print-windows`, which `pdf-sandbox` cannot depend on: `print-windows` reads
//! a document through `pdf-model`, which depends on `pdf-sandbox`. So the layers moved here, and
//! both starters call the same functions: `print-windows`' broker for `quorra-print-worker`, and
//! `pdf-sandbox` for `pdf-sandbox-worker`. This crate reads no PDF byte and holds no
//! state but the lock two starts take.
//!
//! - `start`: a program created suspended — win32k's system calls refused from creation, in an
//!   `AppContainer` with no capability, under a restricted token made one with the container's —
//!   held in a job object at the starter's `Ceilings`, and only then resumed, with the system's
//!   directory and two variables in place of its starter's own, and a third where it is in a container
//!   (ADRs 10614 and 10690).
//! - The read-backs a started process asks of itself: `win32k_refused`, `in_app_container`,
//!   `token_is_restricted`, `job_memory_ceiling` and `job_processor_time`, so that a layer asked for and not applied
//!   is reported as missing rather than assumed (ADR 5079).
//! - The probes a test asks of a started process: `enables_privilege` and
//!   `opens_device_context`.
//! - `token_is_elevated`: whether this process holds an administrator's full token, which a
//!   one-time install step that turns on a Windows feature asks before it asks Windows (ADR 6790).
//! - `container_may_run`: whether a program's own access-control list lets a container run it
//!   (ADR 5197).
//! - `SharedSection` and `SharedView`: a stream's ring on Windows, an unnamed section the host
//!   makes and reads and hands the worker with the rights to map it and no other (ADR 5390).
//!
//! - `Guarded` and `stream_names`: what a file carries besides its bytes, and `create_like`,
//!   `carry_guards` and `carry_streams`, which give it to the file that replaces a document, for
//!   `pdf-vfs` and for a save into the open file (ADRs 10486, 11320).
//! - `QuietConsole`: a console that shows nothing while a password is typed (ADR 11374).
//! - `machine_policy`: the values of one key among the machine's policies, for an organisation's settings
//!   (ADR 11537).
//! - `file_identity`: which file a handle leads to and how many names it has.
//! - [`spawn_apart`]: an ordinary program started while no worker's pipe ends are inheritable (ADR
//!   9740).
//!
//! On every other platform the crate is empty but for [`CallError`] and [`spawn_apart`], which there
//! starts the program and nothing more.

// Denied here and admitted only in `windows`, so that `unsafe` cannot spread past the calls
// without a second `expect` saying why.
#![deny(unsafe_code)]

#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "each Windows call is an `unsafe fn` of the `windows` crate; this module is the only \
              place they are made, and each is behind a safe function (ADR 5285)"
)]
mod windows;

#[cfg(windows)]
mod replacing;

#[cfg(windows)]
pub use replacing::{NotCarried, carry_guards, carry_streams, create_like};

#[cfg(windows)]
pub use windows::{
    Ceilings, FileIdentity, Guard, Guarded, Job, Layers, NotStarted, Policy, PolicyValue,
    QuietConsole, SharedSection, SharedView, Started, allow_processor_time, container_may_run,
    enables_privilege, exit, exited, file_identity, in_app_container, job_admits_no_other_process,
    job_memory_ceiling, job_processor_time, machine_policy, module_path, opens_device_context,
    own_processor_time, peak, process_id, processor_time, start, stream_names, token_is_elevated,
    token_is_restricted, win32k_refused,
};

/// Starts `command`'s program, at a moment when it can inherit nothing of a worker's.
///
/// What a program that may outlive a worker is started with, in a process that starts workers: on
/// Windows the standard library's start gives a program every inheritable handle of this process,
/// and a worker's pipe ends are inheritable for as long as its creation takes. Elsewhere a
/// descriptor is close-on-exec from the call that makes it, and this is [`Command::spawn`].
///
/// # Errors
///
/// As [`Command::spawn`]'s.
///
/// [`Command::spawn`]: std::process::Command::spawn
pub fn spawn_apart(command: &mut std::process::Command) -> std::io::Result<std::process::Child> {
    #[cfg(windows)]
    {
        windows::spawn_apart(command)
    }
    #[cfg(not(windows))]
    {
        command.spawn()
    }
}

/// A Windows call that failed, with its `HRESULT` and the system's message for it, or a call
/// that succeeded with an answer this crate cannot use, worded here with a code of zero.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{call} failed: {message} (HRESULT {code:#010x})")]
pub struct CallError {
    /// The Windows function that failed.
    pub call: &'static str,
    /// Its `HRESULT`, as the bits Windows returns; zero where this crate states the refusal.
    pub code: u32,
    /// The system's message for it.
    pub message: String,
}
