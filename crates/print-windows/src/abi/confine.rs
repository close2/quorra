//! The confined worker's Windows mechanisms (RFC 0017 section 4.4), which are `windows-sandbox`'s
//! since the decoder's worker was confined by the same layers (ADR 5285): its process created
//! suspended with win32k's system calls refused (ADR 5157), in an `AppContainer` with no
//! capability (ADR 5159) under a restricted token (ADR 5221), held in a job object before it runs
//! (ADR 5078), and each layer read back from inside (ADR 5079). This module is their face in this
//! crate's error type, and makes no call of its own.

use std::ffi::OsStr;
use std::os::windows::io::OwnedHandle;

pub(crate) use windows_sandbox::{Ceilings, Job, Layers, NotStarted, Started, start};

use crate::Error;

/// Whether the file `program` lets `ALL APPLICATION PACKAGES` or the container `container` read and
/// execute it (ADR 5197).
pub(crate) fn container_may_run(program: &OsStr, container: &str) -> Result<bool, Error> {
    windows_sandbox::container_may_run(program, container).map_err(Error::from)
}

/// The most memory any process in the job has committed.
pub(crate) fn peak(job: &Job) -> Result<u64, Error> {
    windows_sandbox::peak(job).map_err(Error::from)
}

/// `job`'s worker held to `ceilings` from now on (ADR 10610).
pub(crate) fn allow_processor_time(job: &Job, ceilings: Ceilings) -> Result<(), Error> {
    windows_sandbox::allow_processor_time(job, ceilings).map_err(Error::from)
}

/// The processor time the worker has used in user mode, over all its threads.
pub(crate) fn processor_time(process: &OwnedHandle) -> Result<std::time::Duration, Error> {
    windows_sandbox::processor_time(process).map_err(Error::from)
}

/// The processor time this process has used in user mode, over all its threads.
pub(crate) fn own_processor_time() -> Result<std::time::Duration, Error> {
    windows_sandbox::own_processor_time().map_err(Error::from)
}

/// The worker's exit code, after it has ended; with `end`, it is terminated first.
pub(crate) fn exit(process: &OwnedHandle, end: bool) -> Result<u32, Error> {
    windows_sandbox::exit(process, end).map_err(Error::from)
}

/// Whether win32k's system calls are refused to this process.
pub(crate) fn win32k_refused() -> Result<(), Error> {
    windows_sandbox::win32k_refused().map_err(Error::from)
}

/// Whether this process's token is an `AppContainer`'s.
pub(crate) fn in_app_container() -> Result<bool, Error> {
    windows_sandbox::in_app_container().map_err(Error::from)
}

/// Whether this process's token holds no privilege but `SeChangeNotifyPrivilege` and no
/// `BUILTIN\Administrators` it may be granted by (ADR 5221).
pub(crate) fn token_is_restricted() -> Result<(), Error> {
    windows_sandbox::token_is_restricted().map_err(Error::from)
}

/// Whether this process may enable the privilege whose `winnt.h` value is `privilege`.
pub(crate) fn enables_privilege(privilege: u32) -> Result<(), Error> {
    windows_sandbox::enables_privilege(privilege).map_err(Error::from)
}

/// Full path of the executable or DLL holding this code.
pub(crate) fn module_path() -> Result<std::path::PathBuf, Error> {
    windows_sandbox::module_path().map_err(Error::from)
}

/// Whether this process may open a device context on `printer`.
pub(crate) fn opens_device_context(printer: &str) -> Result<(), Error> {
    windows_sandbox::opens_device_context("WINSPOOL", Some(printer)).map_err(Error::from)
}
