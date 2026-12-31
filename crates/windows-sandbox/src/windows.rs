//! A confined worker's Windows mechanisms (RFC 0017 section 4.4, ADR 5285): its process created
//! suspended with win32k's system calls refused from its first instruction (ADR 5157), the job
//! object its starter holds it in before it runs (ADR 5078), and the policy read back from inside
//! (ADR 5079). Written for the print worker and shared since with `pdf-sandbox`'s decoder.
//!
//! **The process** is created by `CreateProcessW` with an extended startup record
//! (`EXTENDED_STARTUPINFO_PRESENT`) whose attribute list carries two attributes
//! (<https://learn.microsoft.com/windows/win32/api/processthreadsapi/nf-processthreadsapi-updateprocthreadattribute>):
//! `PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY` with
//! `PROCESS_CREATION_MITIGATION_POLICY_WIN32K_SYSTEM_CALL_DISABLE_ALWAYS_ON`, which that page
//! describes as "The Win32k system call disable policy", and `PROC_THREAD_ATTRIBUTE_HANDLE_LIST`
//! naming the three pipe ends the worker is given, so it inherits those and no other handle this
//! process holds. It is created `CREATE_SUSPENDED`, assigned to its job object, and only then
//! resumed: no instruction of it runs outside the job or with win32k open.
//!
//! **The `AppContainer`** (<https://learn.microsoft.com/windows/win32/secauthz/appcontainer-isolation>,
//! ADR 5159) is the third attribute where the broker asks for one,
//! `PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES` naming the container's SID and no capability. That
//! page states what an `AppContainer` process is given without one: "Access to files, registry, and
//! other resources is restricted", and network access "can be granted by capabilities", so with
//! none it has neither; "Inter-process communication with other processes is restricted" too,
//! except through the handles it was given — here its three pipes. The container's profile is
//! made once, by `CreateAppContainerProfile` with no capabilities, and found by
//! `DeriveAppContainerSidFromAppContainerName` and its folder's lookup where it already exists (ADR
//! 5198), one process at a time (ADR 11174); it is left in place, so a later worker starts in the same one. A program the container
//! cannot read and execute it cannot start, so the broker reads the program's access-control list
//! first ([`container_may_run`], ADR 5197). The worker reads `TokenIsAppContainer` back from its own
//! token, as it reads the system-call policy. The policy set on a
//! running process instead (`SetProcessMitigationPolicy`) was refused on CI with
//! `ERROR_WRITE_PROTECT` once `user32.dll` was loaded, which is why the worker is a program of its
//! own that imports neither `user32.dll` nor `gdi32.dll` (ADR 5157).
//!
//! **The restricted token** (ADR 5221) is made from this process's own primary token by
//! `CreateRestrictedToken`
//! (<https://learn.microsoft.com/windows/win32/api/securitybaseapi/nf-securitybaseapi-createrestrictedtoken>)
//! with `DISABLE_MAX_PRIVILEGE`, which by that page disables every privilege of the new token but
//! `SeChangeNotifyPrivilege`, and `BUILTIN\Administrators` made
//! deny-only, and the worker is created with it by `CreateProcessAsUserW`
//! (<https://learn.microsoft.com/windows/win32/api/processthreadsapi/nf-processthreadsapi-createprocessasuserw>),
//! whose `hToken` may be a restricted version of the caller's own primary token without
//! `SE_ASSIGNPRIMARYTOKEN_NAME`. Where an `AppContainer` is asked for too, the same call carries the
//! security-capabilities attribute, and the system makes the container's token from the restricted
//! one: one token, restricted and in the container, rather than two layers that could be had
//! apart. The worker reads both back from its own token.
//!
//! **The job object** (<https://learn.microsoft.com/windows/win32/procthread/job-objects>) is
//! created by the broker, given `JOBOBJECT_EXTENDED_LIMIT_INFORMATION`'s `ProcessMemoryLimit`
//! under `JOB_OBJECT_LIMIT_PROCESS_MEMORY`, and the worker is assigned to it before the broker
//! writes the document to it. `AssignProcessToJobObject`'s documentation states the order this
//! relies on:
//!
//! > Memory operations performed by a process associated with a job that has a memory limit are
//! > subject to the memory limit.
//!
//! and that what the process did before it was associated is not examined, which is why nothing
//! untrusted reaches the worker until the assignment has succeeded. `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`
//! "\[c]auses all processes associated with the job to terminate when the last handle to the job is
//! closed", so a worker never outlives the broker that holds the handle. The processor time under
//! `JOB_OBJECT_LIMIT_PROCESS_TIME` is set only where the starter states one ([`Ceilings`], ADR 10610):
//! a worker that works for as long as a person uses it has none.
//!
//! **The worker is the job's only process** (ADR 9739): `ActiveProcessLimit` is one under
//! `JOB_OBJECT_LIMIT_ACTIVE_PROCESS`, because the memory ceiling above is each process's own and a
//! second process would have it again. No worker started here starts a program: each decodes in
//! itself (ADR 5289). The second layer is `PROC_THREAD_ATTRIBUTE_CHILD_PROCESS_POLICY` at creation,
//! with `PROCESS_CREATION_CHILD_PROCESS_RESTRICTED`, by which the system refuses the call that would
//! make one. The worker is created `DETACHED_PROCESS`, without a console: a console program started
//! by a program that has none is otherwise given one, whose host is a process of its own, and a
//! worker that shared this process's console could read what is typed there.
//!
//! **The system-call policy** is `PROCESS_MITIGATION_SYSTEM_CALL_DISABLE_POLICY`'s
//! `DisallowWin32kSystemCalls` (<https://learn.microsoft.com/windows/win32/api/winnt/ns-winnt-process_mitigation_system_call_disable_policy>):
//! "When set to 1, the process is not permitted to perform GUI system calls." It is given at
//! creation, as above, and the worker reads it back with `GetProcessMitigationPolicy`'s
//! `ProcessSystemCallDisablePolicy`, so a policy asked for and not applied is reported as not
//! installed rather than assumed (ADR 5079).

// The module is a sequence of foreign calls, each `unsafe fn` a step whose contract is written
// above it; a block inside each would restate that contract once per call.
#![allow(unsafe_op_in_unsafe_fn)]

use std::ffi::{OsStr, c_void};
use std::io::{PipeReader, PipeWriter};
use std::os::windows::ffi::OsStrExt as _;
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};

use windows::Win32::Foundation::{
    ERROR_NOT_ALL_ASSIGNED, FILETIME, FreeLibrary, GENERIC_ALL, GENERIC_EXECUTE, GENERIC_READ,
    GetLastError, HANDLE, HANDLE_FLAG_INHERIT, HLOCAL, HMODULE, LUID, LocalFree,
    SetHandleInformation, WAIT_ABANDONED, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, GetNamedSecurityInfoW, SE_FILE_OBJECT,
};
use windows::Win32::Security::Isolation::{
    CreateAppContainerProfile, DeriveAppContainerSidFromAppContainerName, GetAppContainerFolderPath,
};
use windows::Win32::Security::{
    ACCESS_ALLOWED_ACE, ACE_HEADER, ACL, ACL_SIZE_INFORMATION, AclSizeInformation,
    AdjustTokenPrivileges, CreateRestrictedToken, CreateWellKnownSid, DACL_SECURITY_INFORMATION,
    DISABLE_MAX_PRIVILEGE, EqualSid, FreeSid, GetAce, GetAclInformation, GetTokenInformation,
    INHERIT_ONLY_ACE, LUID_AND_ATTRIBUTES, PSECURITY_DESCRIPTOR, PSID, SE_PRIVILEGE_ENABLED,
    SECURITY_CAPABILITIES, SECURITY_MAX_SID_SIZE, SID_AND_ATTRIBUTES, TOKEN_ACCESS_MASK,
    TOKEN_ADJUST_PRIVILEGES, TOKEN_ASSIGN_PRIMARY, TOKEN_DUPLICATE, TOKEN_ELEVATION, TOKEN_GROUPS,
    TOKEN_INFORMATION_CLASS, TOKEN_PRIVILEGES, TOKEN_QUERY, TokenElevation, TokenGroups,
    TokenIsAppContainer, TokenPrivileges, WinBuiltinAdministratorsSid, WinBuiltinAnyPackageSid,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, IsProcessInJob, JOB_OBJECT_LIMIT_ACTIVE_PROCESS,
    JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOB_OBJECT_LIMIT_PROCESS_MEMORY, JOB_OBJECT_LIMIT_PROCESS_TIME,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    QueryInformationJobObject, SetInformationJobObject,
};
use windows::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    GetModuleFileNameW, GetModuleHandleExW, GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32,
    LoadLibraryExW,
};
use windows::Win32::System::SystemServices::{
    ACCESS_ALLOWED_ACE_TYPE, ACCESS_DENIED_ACE_TYPE, PROCESS_MITIGATION_SYSTEM_CALL_DISABLE_POLICY,
    SE_GROUP_ENABLED,
};
use windows::Win32::System::Threading::{
    CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT, CreateMutexW, CreateProcessAsUserW,
    CreateProcessW, DETACHED_PROCESS, DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT,
    GetCurrentProcess, GetExitCodeProcess, GetProcessId, GetProcessMitigationPolicy,
    GetProcessTimes, INFINITE, InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST,
    OpenProcessToken, PROC_THREAD_ATTRIBUTE_CHILD_PROCESS_POLICY,
    PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY,
    PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, PROCESS_INFORMATION,
    ProcessSystemCallDisablePolicy, ReleaseMutex, ResumeThread, STARTF_USESTDHANDLES,
    STARTUPINFOEXW, TerminateProcess, UpdateProcThreadAttribute, WaitForSingleObject,
};
use windows::Win32::System::WindowsProgramming::PROCESS_CREATION_CHILD_PROCESS_RESTRICTED;
use windows::core::{PCWSTR, PWSTR, s, w};

use crate::CallError as Error;

mod carried;
mod console;
mod policy;
mod section;
#[cfg(test)]
mod started_together;

pub use carried::{FileIdentity, Guard, Guarded, file_identity, stream_names};
pub use console::QuietConsole;
pub use policy::{Policy, PolicyValue, machine_policy};
pub use section::{SharedSection, SharedView};

/// `DisallowWin32kSystemCalls`, the policy's first bit.
const DISALLOW_WIN32K: u32 = 1;

/// `PROCESS_CREATION_MITIGATION_POLICY_WIN32K_SYSTEM_CALL_DISABLE_ALWAYS_ON`, `winbase.h`'s
/// `(0x00000001ui64 << 28)`, which the `windows` crate does not carry.
const WIN32K_ALWAYS_ON: u64 = 1 << 28;

/// `HRESULT_FROM_WIN32(ERROR_ALREADY_EXISTS)`, which `CreateAppContainerProfile` answers for a
/// container that exists.
const ALREADY_EXISTS: u32 = 0x8007_00B7;

/// `winnt.h`'s `FILE_GENERIC_READ`, the rights `icacls`' `R` grants: the data, its attributes and
/// extended attributes, the security descriptor read, and the handle waited on.
const FILE_GENERIC_READ: u32 = 0x0012_0089;

/// `winnt.h`'s `FILE_GENERIC_EXECUTE`, the rights `icacls`' `X` grants: the file executed (an image
/// mapped for execution), its attributes read, and the handle waited on.
const FILE_GENERIC_EXECUTE: u32 = 0x0012_00A0;

/// What a container needs on a program to start it: both of the above, which `(RX)` grants.
const RUNS: u32 = FILE_GENERIC_READ | FILE_GENERIC_EXECUTE;

/// `winnt.h`'s `SE_CHANGE_NOTIFY_PRIVILEGE`, the one privilege `DISABLE_MAX_PRIVILEGE` leaves: it
/// bypasses the traverse check, which a container's start needs (ADR 5197).
const CHANGE_NOTIFY_PRIVILEGE: u32 = 23;

/// A job object this process created and holds; the last handle closed ends every process in it.
#[derive(Debug)]
pub struct Job(OwnedHandle);

/// A worker this process created, suspended until it was held, and the pipes it was given.
#[derive(Debug)]
pub struct Started {
    /// The worker's process.
    pub process: OwnedHandle,
    /// The job object that holds it.
    pub job: Job,
    /// Its standard input.
    pub input: PipeWriter,
    /// Its standard output.
    pub output: PipeReader,
    /// Its standard error.
    pub errors: PipeReader,
    /// How long the container's profile took to make or find (ADR 5198); zero where none was asked.
    pub profile: std::time::Duration,
}

/// Why a worker is not running.
#[derive(Debug)]
pub enum NotStarted {
    /// Its process was not created.
    Created(Error),
    /// It was created and not held in a job object, and it was ended before its first instruction.
    Held(Error),
}

/// What the job object holds a worker to: the starter's numbers, none of them this crate's.
///
/// The memory ceiling is the starter's profile's. The processor time is a budget only a starter
/// whose worker does one job of a known size can state, so there is none unless it is given: a
/// window's page worker, a film's decoder and a mounted document's server work for as long as a
/// person uses them (ADR 10610).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ceilings {
    /// The committed memory of its process, in bytes.
    pub memory: u64,
    /// The processor time its process may use in user mode, over all its threads together and over
    /// its whole life; no limit where `None`. [`allow_processor_time`] moves it.
    pub processor_time: Option<std::time::Duration>,
}

/// What a worker is created under besides its job object.
#[derive(Debug, Clone, Copy)]
pub struct Layers<'a> {
    /// Win32k's system calls refused from creation.
    pub refuse_win32k: bool,
    /// Created with a restricted token made from this process's (ADR 5221).
    pub restrict_token: bool,
    /// The `AppContainer` it runs in, with no capability, where one is named.
    pub container: Option<&'a str>,
}

/// `created`'s safe face: `program` started with `arguments`, its standard streams piped, held
/// in a job object at `ceilings` before it runs, and under each of `layers`.
///
/// # Errors
///
/// [`NotStarted::Created`] where the process was not created, and [`NotStarted::Held`] where it
/// was created and not held, having been ended before its first instruction.
pub fn start(
    program: &OsStr,
    arguments: &[&OsStr],
    ceilings: Ceilings,
    layers: Layers<'_>,
) -> Result<Started, NotStarted> {
    let Layers {
        refuse_win32k,
        restrict_token,
        container,
    } = layers;
    let line = command_line(program, arguments);
    let name: Vec<u16> = program.encode_wide().chain([0]).collect();
    let container: Option<Vec<u16>> =
        container.map(|container| container.encode_utf16().chain([0]).collect());
    // SAFETY: `name`, `line` and the container's name are NUL-terminated buffers that outlive the
    // call, `line` writable as `CreateProcessW` requires; `created` closes or owns every handle it
    // is given or makes, and frees the container's SID.
    unsafe {
        created(
            &name,
            line,
            ceilings,
            refuse_win32k,
            restrict_token,
            container.as_deref(),
        )
    }
}

/// `container_reads`' safe face: whether the file `program` grants `ALL APPLICATION PACKAGES`
/// (`S-1-15-2-1`) or the `AppContainer` named `container` read and execute (ADR 5197), as its own
/// access-control list states it.
///
/// # Errors
///
/// The [`CallError`](crate::CallError) of the call that failed.
pub fn container_may_run(program: &OsStr, container: &str) -> Result<bool, Error> {
    let name: Vec<u16> = program.encode_wide().chain([0]).collect();
    let container: Vec<u16> = container.encode_utf16().chain([0]).collect();
    // SAFETY: both names are NUL-terminated and outlive the call; `container_reads` frees the
    // security descriptor the system allocates and the container's SID it derives.
    unsafe { container_reads(&name, &container) }
}

/// `peak_memory`'s safe face: the most memory any process in the job has committed.
///
/// # Errors
///
/// The [`CallError`](crate::CallError) of the call that failed.
pub fn peak(job: &Job) -> Result<u64, Error> {
    // SAFETY: the job's handle is open while `job` lives; the record is written by its own size.
    unsafe { peak_memory(HANDLE(job.0.as_raw_handle())) }
}

/// `exit_of`'s safe face: the worker's exit code, after it has ended; with `end`, it is
/// terminated first.
///
/// # Errors
///
/// The [`CallError`](crate::CallError) of the call that failed.
pub fn exit(process: &OwnedHandle, end: bool) -> Result<u32, Error> {
    // SAFETY: the process handle is open while the borrow lives.
    unsafe { exit_of(HANDLE(process.as_raw_handle()), end) }
}

/// `system_calls_refused`'s safe face: whether win32k's system calls are refused to this process.
///
/// # Errors
///
/// The [`CallError`](crate::CallError) of the call that failed.
pub fn win32k_refused() -> Result<(), Error> {
    // SAFETY: the policy record is a local of the size passed with it; the current process's
    // pseudo-handle needs no closing.
    unsafe { system_calls_refused() }
}

/// `token_in_container`'s safe face: whether this process's token is an `AppContainer`'s.
///
/// # Errors
///
/// The [`CallError`](crate::CallError) of the call that failed.
pub fn in_app_container() -> Result<bool, Error> {
    // SAFETY: the token's handle is owned and closed by the call; the answer is a local of the
    // size passed with it.
    unsafe { token_in_container() }
}

/// `token_elevated`'s safe face: whether this process runs with an administrator's full token,
/// which is what a change to Windows' own installed features asks for.
///
/// # Errors
///
/// The [`CallError`](crate::CallError) of the call that failed.
pub fn token_is_elevated() -> Result<bool, Error> {
    // SAFETY: the token's handle is owned and closed by the call; the answer is a local of the
    // size passed with it.
    unsafe { token_elevated() }
}

/// `token_restricted`'s safe face: whether this process's token holds no privilege but
/// `SeChangeNotifyPrivilege` and no `BUILTIN\Administrators` it may be granted by (ADR 5221).
///
/// # Errors
///
/// The [`CallError`](crate::CallError) of the call that failed.
pub fn token_is_restricted() -> Result<(), Error> {
    // SAFETY: the token's handle is owned and closed by the call; each record is read from a
    // buffer the system wrote, within the size it answered.
    unsafe { token_restricted() }
}

/// `privilege_enabled`'s safe face: whether this process may enable the privilege whose
/// `winnt.h` value is `privilege` on its own token — the probe's question (ADR 5221).
///
/// # Errors
///
/// The [`CallError`](crate::CallError) of the call that failed.
pub fn enables_privilege(privilege: u32) -> Result<(), Error> {
    // SAFETY: the token's handle is owned and closed by the call; the record is a local of the
    // size passed with it.
    unsafe { privilege_enabled(privilege) }
}

/// `device_context`'s safe face: whether this process may open a device context of `driver` on
/// `device` — `WINSPOOL` and a printer for the print worker's probe, `DISPLAY` and none for the
/// decoder's. A GUI call, so a process with win32k refused is refused it.
///
/// # Errors
///
/// The [`CallError`](crate::CallError) of the load, the lookup or `CreateDCW`.
pub fn opens_device_context(driver: &str, device: Option<&str>) -> Result<(), Error> {
    let driver: Vec<u16> = driver.encode_utf16().chain([0]).collect();
    let device: Option<Vec<u16>> = device.map(|device| device.encode_utf16().chain([0]).collect());
    // SAFETY: both names are NUL-terminated and outlive the call; the functions looked up are
    // called with the signatures `wingdi.h` gives them.
    unsafe { device_context(&driver, device.as_deref()) }
}

/// The command line `CreateProcessW` is given, NUL-terminated: each word quoted the way
/// `CommandLineToArgvW` reads it back
/// (<https://learn.microsoft.com/cpp/c-language/parsing-c-command-line-arguments>) — a word with a
/// space, a tab or a quotation mark, or none at all, in quotation marks, each run of backslashes
/// before a quotation mark doubled and the mark escaped.
fn command_line(program: &OsStr, arguments: &[&OsStr]) -> Vec<u16> {
    const QUOTE: u16 = 0x22;
    const BACKSLASH: u16 = 0x5C;
    const SPACE: u16 = 0x20;
    const TAB: u16 = 0x09;
    let mut line = Vec::new();
    for word in std::iter::once(program).chain(arguments.iter().copied()) {
        if !line.is_empty() {
            line.push(SPACE);
        }
        let units: Vec<u16> = word.encode_wide().collect();
        let plain = !units.is_empty()
            && !units
                .iter()
                .any(|&unit| matches!(unit, QUOTE | SPACE | TAB));
        if plain {
            line.extend_from_slice(&units);
            continue;
        }
        line.push(QUOTE);
        let mut backslashes = 0_usize;
        for &unit in &units {
            if unit == BACKSLASH {
                backslashes = backslashes.saturating_add(1);
                continue;
            }
            let doubled = if unit == QUOTE {
                backslashes.saturating_mul(2).saturating_add(1)
            } else {
                backslashes
            };
            line.extend(std::iter::repeat_n(BACKSLASH, doubled));
            backslashes = 0;
            line.push(unit);
        }
        line.extend(std::iter::repeat_n(
            BACKSLASH,
            backslashes.saturating_mul(2),
        ));
        line.push(QUOTE);
    }
    line.push(0);
    line
}

/// Three pipes, the worker's ends made inheritable, the attribute list built, the process created
/// suspended, held, and resumed.
unsafe fn created(
    name: &[u16],
    mut line: Vec<u16>,
    ceilings: Ceilings,
    refuse_win32k: bool,
    restrict_token: bool,
    container: Option<&[u16]>,
) -> Result<Started, NotStarted> {
    let token = if restrict_token {
        Some(restricted().map_err(NotStarted::Created)?)
    } else {
        None
    };
    let asked = std::time::Instant::now();
    let sid = match container {
        Some(container) => Some(container_sid(container).map_err(NotStarted::Created)?),
        None => None,
    };
    let profile = asked.elapsed();
    let started = attributed(
        name,
        &mut line,
        ceilings,
        refuse_win32k,
        token.as_ref(),
        sid,
    )
    .map(|started| Started { profile, ..started });
    if let Some(sid) = sid {
        FreeSid(sid);
    }
    started
}

/// The unit `PerProcessUserTimeLimit` counts in: a hundred nanoseconds.
const TICK_NANOSECONDS: u128 = 100;

/// Held while a worker's pipe ends are inheritable, and while [`spawn_apart`] starts a program.
///
/// `CreateProcess` with inheritance on and no handle list, which is the standard library's, gives
/// the new program every inheritable handle this process holds. One that took a worker's end of a
/// pipe would keep that pipe open after the worker had gone, and the reader would wait for the
/// program (ADR 9740).
static STARTING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// [`STARTING`], held; it guards no data, so a thread that panicked holding it left nothing wrong.
fn starting() -> std::sync::MutexGuard<'static, ()> {
    STARTING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// [`crate::spawn_apart`], on the platform it is about.
pub(crate) fn spawn_apart(
    command: &mut std::process::Command,
) -> std::io::Result<std::process::Child> {
    let _starting = starting();
    command.spawn()
}

/// How long a profile being made elsewhere is waited for. A make takes tens of milliseconds; a turn
/// that has not come by then is held by a process that hangs, and a worker is worth trying without.
const TURN_MILLISECONDS: u32 = 10_000;

/// A container's profile being found or made by this thread and by no other, of this process or of
/// another in the same session, until it is dropped.
struct Turn {
    mutex: OwnedHandle,
    held: bool,
}

impl Turn {
    /// The turn at `container`'s profile, waited for: a named mutex
    /// (<https://learn.microsoft.com/windows/win32/sync/using-named-objects>), which its owning
    /// thread alone holds and which the system gives on when that thread or its process ends.
    ///
    /// Nothing where the system refuses the mutex, as it does where a process at another integrity
    /// level made it: the profile is then looked for as if nobody else were at it, and
    /// [`container_sid`]'s second look is what is left.
    unsafe fn at(container: &[u16]) -> Option<Self> {
        let name: Vec<u16> = r"Local\quorra-container-"
            .encode_utf16()
            .chain(container.iter().copied())
            .collect();
        let mutex = CreateMutexW(None, false, PCWSTR(name.as_ptr())).ok()?;
        let mutex = OwnedHandle::from_raw_handle(mutex.0);
        let answer = WaitForSingleObject(HANDLE(mutex.as_raw_handle()), TURN_MILLISECONDS);
        // Abandoned is held too: whoever had it ended, and what they left is looked at afresh.
        let held = answer == WAIT_OBJECT_0 || answer == WAIT_ABANDONED;
        Some(Self { mutex, held })
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        if self.held {
            // SAFETY: the handle is this value's own and open, and the thread that waited for it is
            // the one that drops it: the value is made and dropped inside `container_sid`.
            // A refusal leaves the mutex to the system, which gives it on when the thread ends.
            let _ = unsafe { ReleaseMutex(HANDLE(self.mutex.as_raw_handle())) };
        }
    }
}

/// The container's SID: found where its profile exists, else its profile made with no capability.
///
/// Found first (ADR 5198): `CreateAppContainerProfile` asked of a profile that exists answers
/// `ERROR_ALREADY_EXISTS` only after about 16 ms on a two-core Windows 11 notebook, every job,
/// while the SID is a hash of the name and the profile's folder is one lookup.
///
/// **Found and made by one at a time** ([`Turn`], ADRs 5391, 11174). Two calls making the same
/// profile at once do not both answer success or `ERROR_ALREADY_EXISTS`, and a profile found while
/// another call is still making it is not yet one a process can be created in: where no profile
/// existed, workers started together were refused by `CreateAppContainerProfile` with `E_UNEXPECTED`
/// or "The environment is incorrect", and by `CreateProcessAsUserW` with "The system cannot find the
/// file specified". The turn is taken before the look, since what it keeps out is a profile seen
/// half made, and is one for every process of the session, since two print jobs are two processes.
/// A make that fails is followed by one more look, for the process no turn could be had with.
unsafe fn container_sid(container: &[u16]) -> Result<PSID, Error> {
    let name = PCWSTR(container.as_ptr());
    let found = || -> Result<Option<PSID>, Error> {
        let derived = DeriveAppContainerSidFromAppContainerName(name)
            .map_err(failed("DeriveAppContainerSidFromAppContainerName"))?;
        if profile_exists(derived) {
            return Ok(Some(derived));
        }
        FreeSid(derived);
        Ok(None)
    };
    let _turn = Turn::at(container);
    if let Some(sid) = found()? {
        return Ok(sid);
    }
    match CreateAppContainerProfile(name, name, name, None) {
        Ok(sid) => Ok(sid),
        Err(error) if error.code().0.cast_unsigned() == ALREADY_EXISTS => {
            DeriveAppContainerSidFromAppContainerName(name)
                .map_err(failed("DeriveAppContainerSidFromAppContainerName"))
        }
        Err(error) => found()?.ok_or_else(|| failed("CreateAppContainerProfile")(error)),
    }
}

/// Whether the profile of the container whose SID is `sid` exists: `GetAppContainerFolderPath`
/// answers its folder only once `CreateAppContainerProfile` has made it. Any failure here, of the
/// lookup or of the SID's text, answers false, and the caller then takes the full route, which
/// makes the profile or finds it and reports its own failure.
unsafe fn profile_exists(sid: PSID) -> bool {
    let mut text = PWSTR::null();
    if ConvertSidToStringSidW(sid, &raw mut text).is_err() {
        return false;
    }
    let found = GetAppContainerFolderPath(PCWSTR(text.0));
    // The SID's text was allocated by the call for this process to free; see `container_reads`
    // for why `LocalFree`'s answer is not read.
    let _ = LocalFree(Some(HLOCAL(text.0.cast())));
    match found {
        Ok(folder) => {
            CoTaskMemFree(Some(folder.0.cast_const().cast()));
            true
        }
        Err(_) => false,
    }
}

/// This process's primary token restricted (ADR 5221): every privilege but
/// `SeChangeNotifyPrivilege` removed, and `BUILTIN\Administrators` deny-only — the system ignores a
/// SID to disable that the token does not hold, so an account that is no administrator, or one
/// whose administrators group is already deny-only under User Account Control, loses nothing more.
/// No restricting SID is added: a restricting list would have to grant the system's own DLLs
/// that the container's check already decides.
unsafe fn restricted() -> Result<OwnedHandle, Error> {
    let own = own_token(TOKEN_DUPLICATE | TOKEN_ASSIGN_PRIMARY | TOKEN_QUERY)?;
    let mut administrators = [0_u8; SECURITY_MAX_SID_SIZE as usize];
    let mut size = SECURITY_MAX_SID_SIZE;
    let administrators = PSID(administrators.as_mut_ptr().cast());
    CreateWellKnownSid(
        WinBuiltinAdministratorsSid,
        None,
        Some(administrators),
        &raw mut size,
    )
    .map_err(failed("CreateWellKnownSid"))?;
    let disabled = [SID_AND_ATTRIBUTES {
        Sid: administrators,
        Attributes: 0,
    }];
    let mut token = HANDLE::default();
    CreateRestrictedToken(
        HANDLE(own.as_raw_handle()),
        DISABLE_MAX_PRIVILEGE,
        Some(&disabled),
        None,
        None,
        &raw mut token,
    )
    .map_err(failed("CreateRestrictedToken"))?;
    Ok(OwnedHandle::from_raw_handle(token.0))
}

/// This process's primary token, opened for `access`.
unsafe fn own_token(access: TOKEN_ACCESS_MASK) -> Result<OwnedHandle, Error> {
    let mut token = HANDLE::default();
    OpenProcessToken(GetCurrentProcess(), access, &raw mut token)
        .map_err(failed("OpenProcessToken"))?;
    Ok(OwnedHandle::from_raw_handle(token.0))
}

/// [`created`] once the container's SID, where there is one, and the restricted token, where one
/// is asked for, are in hand.
unsafe fn attributed(
    name: &[u16],
    line: &mut [u16],
    ceilings: Ceilings,
    refuse_win32k: bool,
    token: Option<&OwnedHandle>,
    sid: Option<PSID>,
) -> Result<Started, NotStarted> {
    let (input, output, errors, given) = piped()?;
    let handles = given
        .each_ref()
        .map(|handle| HANDLE(handle.as_raw_handle()));
    let policy: u64 = if refuse_win32k { WIN32K_ALWAYS_ON } else { 0 };
    let capabilities = SECURITY_CAPABILITIES {
        AppContainerSid: sid.unwrap_or_default(),
        ..SECURITY_CAPABILITIES::default()
    };
    let count = u32::from(refuse_win32k)
        .saturating_add(u32::from(sid.is_some()))
        .saturating_add(2);
    let mut size = 0_usize;
    // The first call answers the size and fails with ERROR_INSUFFICIENT_BUFFER, as documented.
    drop(InitializeProcThreadAttributeList(
        None,
        count,
        None,
        &raw mut size,
    ));
    let mut storage = vec![0_u64; size.div_ceil(8)];
    let list = LPPROC_THREAD_ATTRIBUTE_LIST(storage.as_mut_ptr().cast());
    InitializeProcThreadAttributeList(Some(list), count, None, &raw mut size)
        .map_err(failed("InitializeProcThreadAttributeList"))
        .map_err(NotStarted::Created)?;
    let mut created = UpdateProcThreadAttribute(
        list,
        0,
        PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
        Some(handles.as_ptr().cast()),
        size_of_val(&handles),
        None,
        None,
    )
    .map_err(failed("UpdateProcThreadAttribute"));
    let children = PROCESS_CREATION_CHILD_PROCESS_RESTRICTED;
    if created.is_ok() {
        created = UpdateProcThreadAttribute(
            list,
            0,
            PROC_THREAD_ATTRIBUTE_CHILD_PROCESS_POLICY as usize,
            Some((&raw const children).cast()),
            size_of::<u32>(),
            None,
            None,
        )
        .map_err(failed("UpdateProcThreadAttribute"));
    }
    if created.is_ok() && refuse_win32k {
        created = UpdateProcThreadAttribute(
            list,
            0,
            PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY as usize,
            Some((&raw const policy).cast()),
            size_of::<u64>(),
            None,
            None,
        )
        .map_err(failed("UpdateProcThreadAttribute"));
    }
    if created.is_ok() && sid.is_some() {
        created = UpdateProcThreadAttribute(
            list,
            0,
            PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES as usize,
            Some((&raw const capabilities).cast()),
            size_of::<SECURITY_CAPABILITIES>(),
            None,
            None,
        )
        .map_err(failed("UpdateProcThreadAttribute"));
    }
    let mut startup = STARTUPINFOEXW::default();
    startup.StartupInfo.cb = u32::try_from(size_of::<STARTUPINFOEXW>()).unwrap_or(u32::MAX);
    startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
    startup.StartupInfo.hStdInput = handles[0];
    startup.StartupInfo.hStdOutput = handles[1];
    startup.StartupInfo.hStdError = handles[2];
    startup.lpAttributeList = list;
    let mut information = PROCESS_INFORMATION::default();
    {
        let _starting = starting();
        if created.is_ok() {
            created = inheritable(&given);
        }
        if created.is_ok() {
            created = process_created(token, sid.is_some(), name, line, &startup, &mut information);
        }
        // The worker holds its own copies now; this process's are closed before another thread may
        // start a program.
        drop(given);
    }
    DeleteProcThreadAttributeList(list);
    created.map_err(NotStarted::Created)?;
    let (process, job) = resumed(&information, ceilings)?;
    Ok(Started {
        process,
        job,
        input,
        output,
        errors,
        profile: std::time::Duration::ZERO,
    })
}

/// What every worker this crate starts is given in place of its starter's environment and working
/// directory: `SystemRoot` and `WINDIR`, and `LOCALAPPDATA` where it is to be `contained`, as a
/// double-NUL-terminated UTF-16 block in the names' order, and the system's own directory (ADRs
/// 10614 and 10690).
///
/// A starter's variables hold whatever its person's session put there, and its directory may be the
/// document's or a share's; a worker reads none of either. The two that are given name where Windows
/// is, which the system's own libraries read. The third is read by the system itself while it creates
/// a process in an `AppContainer`, which it gives the container's own folder under that name; where
/// the block has none, the call fails with `ERROR_ENVVAR_NOT_FOUND` and no worker starts.
fn worker_environment(contained: bool) -> (Vec<u16>, Option<Vec<u16>>) {
    let system_root =
        std::env::var_os("SystemRoot").unwrap_or_else(|| std::ffi::OsString::from(r"C:\Windows"));
    let windir = std::env::var_os("WINDIR").unwrap_or_else(|| system_root.clone());
    let local = contained
        .then(|| std::env::var_os("LOCALAPPDATA"))
        .flatten();
    let named = local.iter().map(|local| ("LOCALAPPDATA", local));
    let mut env = Vec::new();
    for (key, value) in named.chain([("SystemRoot", &system_root), ("WINDIR", &windir)]) {
        env.extend(key.encode_utf16());
        env.push(u16::from(b'='));
        env.extend(value.encode_wide());
        env.push(0);
    }
    env.push(0);
    let system32 = std::path::Path::new(&system_root).join("System32");
    let cwd = system32.is_dir().then(|| {
        let mut wide: Vec<u16> = system32.as_os_str().encode_wide().collect();
        wide.push(0);
        wide
    });
    (env, cwd)
}

/// `CreateProcessAsUserW` with the restricted token where there is one, else `CreateProcessW`,
/// each with the extended startup record, created suspended, with no console, and with a minimal
/// environment and safe working directory; `contained` where the record's attributes put it in an
/// `AppContainer`.
unsafe fn process_created(
    token: Option<&OwnedHandle>,
    contained: bool,
    name: &[u16],
    line: &mut [u16],
    startup: &STARTUPINFOEXW,
    information: &mut PROCESS_INFORMATION,
) -> Result<(), Error> {
    let flags = EXTENDED_STARTUPINFO_PRESENT
        | CREATE_SUSPENDED
        | DETACHED_PROCESS
        | CREATE_UNICODE_ENVIRONMENT;
    let (environment, cwd) = worker_environment(contained);
    let cwd_ptr = cwd
        .as_deref()
        .map_or(PCWSTR::null(), |wide| PCWSTR(wide.as_ptr()));
    match token {
        // The security-capabilities attribute, where it is in the list, makes the container's
        // token from this one: the two are one token (ADR 5221).
        Some(token) => CreateProcessAsUserW(
            Some(HANDLE(token.as_raw_handle())),
            PCWSTR(name.as_ptr()),
            Some(PWSTR(line.as_mut_ptr())),
            None,
            None,
            true,
            flags,
            Some(environment.as_ptr().cast()),
            cwd_ptr,
            (&raw const *startup).cast(),
            information,
        )
        .map_err(failed("CreateProcessAsUserW")),
        None => CreateProcessW(
            PCWSTR(name.as_ptr()),
            Some(PWSTR(line.as_mut_ptr())),
            None,
            None,
            true,
            flags,
            Some(environment.as_ptr().cast()),
            cwd_ptr,
            (&raw const *startup).cast(),
            information,
        )
        .map_err(failed("CreateProcessW")),
    }
}

/// The pipes a worker is given — this process's ends, then the worker's three, which nothing
/// inherits until [`inheritable`] says so.
unsafe fn piped() -> Result<(PipeWriter, PipeReader, PipeReader, [OwnedHandle; 3]), NotStarted> {
    let pipe =
        |error: std::io::Error| NotStarted::Created(refused("CreatePipe", error.to_string()));
    let (their_input, input) = std::io::pipe().map_err(pipe)?;
    let (output, their_output) = std::io::pipe().map_err(pipe)?;
    let (errors, their_errors) = std::io::pipe().map_err(pipe)?;
    let given = [
        OwnedHandle::from(their_input),
        OwnedHandle::from(their_output),
        OwnedHandle::from(their_errors),
    ];
    Ok((input, output, errors, given))
}

/// Makes the worker's three pipe ends inheritable, which the handle list it is created with
/// requires of them. For a caller that holds [`STARTING`] until it has dropped them.
unsafe fn inheritable(given: &[OwnedHandle; 3]) -> Result<(), Error> {
    for handle in given {
        SetHandleInformation(
            HANDLE(handle.as_raw_handle()),
            HANDLE_FLAG_INHERIT.0,
            HANDLE_FLAG_INHERIT,
        )
        .map_err(failed("SetHandleInformation"))?;
    }
    Ok(())
}

/// The suspended worker's handles taken, the worker put in its job object, and resumed; ended
/// where either fails, having run nothing.
unsafe fn resumed(
    information: &PROCESS_INFORMATION,
    ceilings: Ceilings,
) -> Result<(OwnedHandle, Job), NotStarted> {
    let process = OwnedHandle::from_raw_handle(information.hProcess.0);
    let thread = OwnedHandle::from_raw_handle(information.hThread.0);
    let job = match held(information.hProcess, ceilings) {
        Ok(job) => job,
        Err(error) => {
            drop(TerminateProcess(information.hProcess, 1));
            return Err(NotStarted::Held(error));
        }
    };
    if ResumeThread(HANDLE(thread.as_raw_handle())) == u32::MAX {
        let error = last_error("ResumeThread");
        drop(TerminateProcess(information.hProcess, 1));
        return Err(NotStarted::Created(error));
    }
    Ok((process, job))
}

/// A job object with the ceilings, one process, kill-on-close and death on an unhandled exception,
/// and `process` in it.
unsafe fn held(process: HANDLE, ceilings: Ceilings) -> Result<Job, Error> {
    let job = CreateJobObjectW(None, PCWSTR::null()).map_err(failed("CreateJobObjectW"))?;
    let job = Job(OwnedHandle::from_raw_handle(job.0));
    let handle = HANDLE(job.0.as_raw_handle());
    limited(handle, ceilings)?;
    AssignProcessToJobObject(handle, process).map_err(failed("AssignProcessToJobObject"))?;
    Ok(job)
}

/// Every limit of a worker's job object, written whole: `SetInformationJobObject` replaces the
/// record, so a later change of one number states the others again.
unsafe fn limited(job: HANDLE, ceilings: Ceilings) -> Result<(), Error> {
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    // Death on an unhandled exception ends the worker at once rather than holding it for the
    // system's error reporting, so the broker reads its death while the job is still its own.
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_PROCESS_MEMORY
        | JOB_OBJECT_LIMIT_ACTIVE_PROCESS
        | JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
    limits.BasicLimitInformation.ActiveProcessLimit = 1;
    limits.ProcessMemoryLimit = usize::try_from(ceilings.memory).unwrap_or(usize::MAX);
    if let Some(time) = ceilings.processor_time {
        limits.BasicLimitInformation.LimitFlags |= JOB_OBJECT_LIMIT_PROCESS_TIME;
        limits.BasicLimitInformation.PerProcessUserTimeLimit =
            i64::try_from(time.as_nanos() / TICK_NANOSECONDS).unwrap_or(i64::MAX);
    }
    let size = u32::try_from(size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>())
        .map_err(|_| refused("SetInformationJobObject", "the limit record is past 4 GiB"))?;
    SetInformationJobObject(
        job,
        JobObjectExtendedLimitInformation,
        (&raw const limits).cast(),
        size,
    )
    .map_err(failed("SetInformationJobObject"))
}

/// `limited`'s safe face for a job already running: its worker held to `ceilings` from now on, the
/// processor time counted from the process's start and not from this call.
///
/// # Errors
///
/// The [`CallError`](crate::CallError) of the call that failed; the worker is then held to what it
/// was held to before.
pub fn allow_processor_time(job: &Job, ceilings: Ceilings) -> Result<(), Error> {
    // SAFETY: the job's handle is open while `job` lives; the record is a local of the size passed
    // with it.
    unsafe { limited(HANDLE(job.0.as_raw_handle()), ceilings) }
}

/// `user_time`'s safe face: the processor time `process` has used in user mode over all its
/// threads, which is what [`Ceilings::processor_time`] is held against; read after its end as well.
///
/// # Errors
///
/// The [`CallError`](crate::CallError) of `GetProcessTimes`.
pub fn processor_time(process: &OwnedHandle) -> Result<std::time::Duration, Error> {
    // SAFETY: the process handle is open while the borrow lives.
    unsafe { user_time(HANDLE(process.as_raw_handle())) }
}

/// The processor time this process has used in user mode over all its threads: [`processor_time`]
/// asked by a worker of itself, which is how a probe uses a known amount of it.
///
/// # Errors
///
/// The [`CallError`](crate::CallError) of `GetProcessTimes`.
pub fn own_processor_time() -> Result<std::time::Duration, Error> {
    // SAFETY: `GetCurrentProcess` answers a handle that is always this process's and is not closed.
    unsafe { user_time(GetCurrentProcess()) }
}

/// `GetProcessTimes`' user time.
unsafe fn user_time(process: HANDLE) -> Result<std::time::Duration, Error> {
    let (mut created, mut ended, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    GetProcessTimes(
        process,
        &raw mut created,
        &raw mut ended,
        &raw mut kernel,
        &raw mut user,
    )
    .map_err(failed("GetProcessTimes"))?;
    let ticks = (u64::from(user.dwHighDateTime) << 32) | u64::from(user.dwLowDateTime);
    // A tick is a hundred nanoseconds, so ten million of them are a second.
    let seconds = ticks / 10_000_000;
    let rest = u32::try_from(ticks % 10_000_000).unwrap_or(0);
    Ok(std::time::Duration::new(seconds, rest.saturating_mul(100)))
}

/// `JOBOBJECT_EXTENDED_LIMIT_INFORMATION`'s `PeakProcessMemoryUsed`.
unsafe fn peak_memory(job: HANDLE) -> Result<u64, Error> {
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    let size = u32::try_from(size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>()).map_err(|_| {
        refused(
            "QueryInformationJobObject",
            "the limit record is past 4 GiB",
        )
    })?;
    QueryInformationJobObject(
        Some(job),
        JobObjectExtendedLimitInformation,
        (&raw mut limits).cast(),
        size,
        None,
    )
    .map_err(failed("QueryInformationJobObject"))?;
    Ok(u64::try_from(limits.PeakProcessMemoryUsed).unwrap_or(u64::MAX))
}

/// `TerminateProcess` where `end` asks, then the wait for the process and `GetExitCodeProcess`.
unsafe fn exit_of(process: HANDLE, end: bool) -> Result<u32, Error> {
    if end {
        // A process already ended refuses to be terminated; its exit code is read either way.
        drop(TerminateProcess(process, 1));
    }
    if WaitForSingleObject(process, INFINITE) != WAIT_OBJECT_0 {
        return Err(last_error("WaitForSingleObject"));
    }
    let mut code = 0_u32;
    GetExitCodeProcess(process, &raw mut code).map_err(failed("GetExitCodeProcess"))?;
    Ok(code)
}

/// `ProcessSystemCallDisablePolicy` read with `GetProcessMitigationPolicy`.
unsafe fn system_calls_refused() -> Result<(), Error> {
    let mut read = PROCESS_MITIGATION_SYSTEM_CALL_DISABLE_POLICY::default();
    GetProcessMitigationPolicy(
        GetCurrentProcess(),
        ProcessSystemCallDisablePolicy,
        (&raw mut read).cast(),
        size_of::<PROCESS_MITIGATION_SYSTEM_CALL_DISABLE_POLICY>(),
    )
    .map_err(failed("GetProcessMitigationPolicy"))?;
    if read.Anonymous.Flags & DISALLOW_WIN32K == 0 {
        return Err(refused(
            "GetProcessMitigationPolicy",
            "DisallowWin32kSystemCalls does not read back set",
        ));
    }
    Ok(())
}

/// `TokenIsAppContainer` read from this process's own token.
unsafe fn token_in_container() -> Result<bool, Error> {
    let token = own_token(TOKEN_QUERY)?;
    let mut answer = 0_u32;
    let mut written = 0_u32;
    GetTokenInformation(
        HANDLE(token.as_raw_handle()),
        TokenIsAppContainer,
        Some((&raw mut answer).cast()),
        u32::try_from(size_of::<u32>()).unwrap_or(u32::MAX),
        &raw mut written,
    )
    .map_err(failed("GetTokenInformation"))?;
    Ok(answer != 0)
}

/// `TokenElevation` read from this process's own token.
unsafe fn token_elevated() -> Result<bool, Error> {
    let token = own_token(TOKEN_QUERY)?;
    let mut answer = TOKEN_ELEVATION::default();
    let mut written = 0_u32;
    GetTokenInformation(
        HANDLE(token.as_raw_handle()),
        TokenElevation,
        Some((&raw mut answer).cast()),
        u32::try_from(size_of::<TOKEN_ELEVATION>()).unwrap_or(u32::MAX),
        &raw mut written,
    )
    .map_err(failed("GetTokenInformation"))?;
    Ok(answer.TokenIsElevated != 0)
}

/// One class of this process's token information, in a buffer aligned for the records it holds.
unsafe fn token_information(
    token: &OwnedHandle,
    class: TOKEN_INFORMATION_CLASS,
) -> Result<Vec<u64>, Error> {
    let handle = HANDLE(token.as_raw_handle());
    let mut size = 0_u32;
    // The first call answers the size and fails with ERROR_INSUFFICIENT_BUFFER, as documented.
    drop(GetTokenInformation(handle, class, None, 0, &raw mut size));
    let mut buffer = aligned(size);
    GetTokenInformation(
        handle,
        class,
        Some(buffer.as_mut_ptr().cast()),
        size,
        &raw mut size,
    )
    .map_err(failed("GetTokenInformation"))?;
    Ok(buffer)
}

/// The token read for what [`restricted`] removes: every privilege but `SeChangeNotifyPrivilege`,
/// and `BUILTIN\Administrators` enabled. Each one found is the refusal's reason.
unsafe fn token_restricted() -> Result<(), Error> {
    let token = own_token(TOKEN_QUERY)?;
    let buffer = token_information(&token, TokenPrivileges)?;
    let record = buffer.as_ptr().cast::<TOKEN_PRIVILEGES>();
    let first = (&raw const (*record).Privileges).cast::<LUID_AND_ATTRIBUTES>();
    let count = usize::try_from((*record).PrivilegeCount).unwrap_or(0);
    let held: Vec<String> = (0..count)
        .map(|index| (*first.add(index)).Luid)
        .filter(|luid| {
            *luid
                != LUID {
                    LowPart: CHANGE_NOTIFY_PRIVILEGE,
                    HighPart: 0,
                }
        })
        .map(|luid| format!("{}", luid.LowPart))
        .collect();
    if !held.is_empty() {
        return Err(refused(
            "GetTokenInformation(TokenPrivileges)",
            format!(
                "its token holds privileges besides SeChangeNotifyPrivilege (winnt.h's {})",
                held.join(", ")
            ),
        ));
    }
    let mut administrators = [0_u8; SECURITY_MAX_SID_SIZE as usize];
    let mut size = SECURITY_MAX_SID_SIZE;
    let administrators = PSID(administrators.as_mut_ptr().cast());
    CreateWellKnownSid(
        WinBuiltinAdministratorsSid,
        None,
        Some(administrators),
        &raw mut size,
    )
    .map_err(failed("CreateWellKnownSid"))?;
    let buffer = token_information(&token, TokenGroups)?;
    let record = buffer.as_ptr().cast::<TOKEN_GROUPS>();
    let first = (&raw const (*record).Groups).cast::<SID_AND_ATTRIBUTES>();
    let count = usize::try_from((*record).GroupCount).unwrap_or(0);
    let enabled = SE_GROUP_ENABLED.cast_unsigned();
    let grants = (0..count).map(|index| *first.add(index)).any(|group| {
        group.Attributes & enabled != 0 && EqualSid(group.Sid, administrators).is_ok()
    });
    if grants {
        return Err(refused(
            "GetTokenInformation(TokenGroups)",
            "its token is granted access as BUILTIN\\Administrators",
        ));
    }
    Ok(())
}

/// `AdjustTokenPrivileges` asked to enable `privilege` on this process's token. The call answers
/// success where it enabled none of them, and says so in the last-error value,
/// `ERROR_NOT_ALL_ASSIGNED`, which is read as the refusal.
unsafe fn privilege_enabled(privilege: u32) -> Result<(), Error> {
    let token = own_token(TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY)?;
    let asked = TOKEN_PRIVILEGES {
        PrivilegeCount: 1,
        Privileges: [LUID_AND_ATTRIBUTES {
            Luid: LUID {
                LowPart: privilege,
                HighPart: 0,
            },
            Attributes: SE_PRIVILEGE_ENABLED,
        }],
    };
    AdjustTokenPrivileges(
        HANDLE(token.as_raw_handle()),
        false,
        Some(&raw const asked),
        0,
        None,
        None,
    )
    .map_err(failed("AdjustTokenPrivileges"))?;
    if GetLastError() == ERROR_NOT_ALL_ASSIGNED {
        return Err(refused(
            "AdjustTokenPrivileges",
            format!("the token does not hold privilege {privilege} (ERROR_NOT_ALL_ASSIGNED)"),
        ));
    }
    Ok(())
}

/// `wingdi.h`'s `CreateDCW`, looked up at run time.
type CreateDc = unsafe extern "system" fn(PCWSTR, PCWSTR, PCWSTR, *const c_void) -> isize;

/// `wingdi.h`'s `DeleteDC`, looked up at run time.
type DeleteDc = unsafe extern "system" fn(isize) -> i32;

/// `gdi32.dll` loaded from the system directory, `CreateDCW` called on `driver` and `device` and the context
/// deleted. It is looked up rather than imported so that a process this is asked in does not need
/// `gdi32.dll` to start: under win32k's refusal the load or the call is refused, and said so.
unsafe fn device_context(driver: &[u16], device: Option<&[u16]>) -> Result<(), Error> {
    let library: HMODULE = LoadLibraryExW(w!("gdi32.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)
        .map_err(failed("LoadLibraryExW(gdi32.dll)"))?;
    let (Some(create), Some(delete)) = (
        GetProcAddress(library, s!("CreateDCW")),
        GetProcAddress(library, s!("DeleteDC")),
    ) else {
        let error = last_error("GetProcAddress");
        drop(FreeLibrary(library));
        return Err(error);
    };
    let create: CreateDc = std::mem::transmute(create);
    let delete: DeleteDc = std::mem::transmute(delete);
    let context = create(
        PCWSTR(driver.as_ptr()),
        device.map_or(PCWSTR::null(), |device| PCWSTR(device.as_ptr())),
        PCWSTR::null(),
        std::ptr::null(),
    );
    let answer = if context == 0 {
        Err(last_error("CreateDCW"))
    } else {
        delete(context);
        Ok(())
    };
    drop(FreeLibrary(library));
    answer
}

/// The file's discretionary access-control list read, and the rights it gives the two SIDs an
/// `AppContainer` with no capability is matched by: `ALL APPLICATION PACKAGES` and its own.
/// A file with no list (a null DACL) grants every access to everyone.
unsafe fn container_reads(name: &[u16], container: &[u16]) -> Result<bool, Error> {
    let mut list: *mut ACL = std::ptr::null_mut();
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    GetNamedSecurityInfoW(
        PCWSTR(name.as_ptr()),
        SE_FILE_OBJECT,
        DACL_SECURITY_INFORMATION,
        None,
        None,
        Some(&raw mut list),
        None,
        &raw mut descriptor,
    )
    .ok()
    .map_err(failed("GetNamedSecurityInfoW"))?;
    let rights = if list.is_null() {
        Ok(RUNS)
    } else {
        match DeriveAppContainerSidFromAppContainerName(PCWSTR(container.as_ptr())) {
            Ok(own) => {
                let rights = rights_of(list, own);
                FreeSid(own);
                rights
            }
            Err(error) => Err(failed("DeriveAppContainerSidFromAppContainerName")(error)),
        }
    };
    // The list points into the descriptor, which the call allocated for this process to free.
    // `LocalFree` answers the block back only where it was not freed: a few hundred bytes of this
    // process's own memory, which nothing here could free better, so the answer is not read.
    let _ = LocalFree(Some(HLOCAL(descriptor.0)));
    rights.map(|rights| rights & RUNS == RUNS)
}

/// The rights `list` gives `ALL APPLICATION PACKAGES` and `own`, read the way the system reads a
/// list in its canonical order: each right is decided by the first entry naming it, an allowing
/// entry grants what no earlier entry denied, and a denying one denies what none granted
/// (<https://learn.microsoft.com/windows/win32/secauthz/how-dacls-control-access-to-an-object>).
/// An entry that is only inherited by children (`INHERIT_ONLY_ACE`) does not apply to the file.
/// Entries for any other SID are not read: a container is matched by no group but these, so a
/// grant to `Everyone` or to the user does not reach it.
unsafe fn rights_of(list: *const ACL, own: PSID) -> Result<u32, Error> {
    let mut any = [0_u8; SECURITY_MAX_SID_SIZE as usize];
    let mut size = SECURITY_MAX_SID_SIZE;
    let any = PSID(any.as_mut_ptr().cast());
    CreateWellKnownSid(WinBuiltinAnyPackageSid, None, Some(any), &raw mut size)
        .map_err(failed("CreateWellKnownSid"))?;
    let mut information = ACL_SIZE_INFORMATION::default();
    GetAclInformation(
        list,
        (&raw mut information).cast(),
        u32::try_from(size_of::<ACL_SIZE_INFORMATION>()).unwrap_or(u32::MAX),
        AclSizeInformation,
    )
    .map_err(failed("GetAclInformation"))?;
    let (mut allowed, mut denied) = (0_u32, 0_u32);
    for index in 0..information.AceCount {
        let mut entry: *mut c_void = std::ptr::null_mut();
        GetAce(list, index, &raw mut entry).map_err(failed("GetAce"))?;
        let header = entry.cast::<ACE_HEADER>().read_unaligned();
        let kind = u32::from(header.AceType);
        if u32::from(header.AceFlags) & INHERIT_ONLY_ACE.0 != 0
            || (kind != ACCESS_ALLOWED_ACE_TYPE && kind != ACCESS_DENIED_ACE_TYPE)
        {
            continue;
        }
        // An allowing and a denying entry are laid out alike: the header, the mask, the SID.
        let allowing = entry.cast::<ACCESS_ALLOWED_ACE>();
        let sid = PSID((&raw mut (*allowing).SidStart).cast());
        if EqualSid(sid, any).is_err() && EqualSid(sid, own).is_err() {
            continue;
        }
        let mask = mapped((&raw const (*allowing).Mask).read_unaligned());
        if kind == ACCESS_ALLOWED_ACE_TYPE {
            allowed |= mask & !denied;
        } else {
            denied |= mask & !allowed;
        }
    }
    Ok(allowed)
}

/// A mask's generic rights mapped to a file's, as `winnt.h`'s generic mapping for files does.
fn mapped(mask: u32) -> u32 {
    let mut rights = mask & !(GENERIC_READ.0 | GENERIC_EXECUTE.0 | GENERIC_ALL.0);
    if mask & (GENERIC_READ.0 | GENERIC_ALL.0) != 0 {
        rights |= FILE_GENERIC_READ;
    }
    if mask & (GENERIC_EXECUTE.0 | GENERIC_ALL.0) != 0 {
        rights |= FILE_GENERIC_EXECUTE;
    }
    rights
}

/// [`GetProcessId`]'s safe face: the identifier of the process `process` holds open.
#[must_use]
pub fn process_id(process: &OwnedHandle) -> u32 {
    // SAFETY: the process handle is open while the borrow lives; the call reads it and nothing else.
    unsafe { GetProcessId(HANDLE(process.as_raw_handle())) }
}

/// `exit_now`'s safe face: the process's exit code where it has ended, `None` where it runs.
///
/// # Errors
///
/// The [`CallError`](crate::CallError) of the wait or of `GetExitCodeProcess`.
pub fn exited(process: &OwnedHandle) -> Result<Option<u32>, Error> {
    // SAFETY: the process handle is open while the borrow lives.
    unsafe { exit_now(HANDLE(process.as_raw_handle())) }
}

/// `own_job_ceiling`'s safe face: the committed-memory ceiling of the job object this process is
/// in, read from inside it (ADR 5285) — `None` where the process is in no job, or in one that
/// sets no per-process ceiling.
///
/// # Errors
///
/// The [`CallError`](crate::CallError) of `IsProcessInJob` or `QueryInformationJobObject`.
pub fn job_memory_ceiling() -> Result<Option<u64>, Error> {
    // SAFETY: the current process's pseudo-handle needs no closing; the record is a local of the
    // size passed with it.
    let limits = unsafe { own_job_limits() }?;
    Ok(limits
        .filter(|limits| {
            limits
                .BasicLimitInformation
                .LimitFlags
                .contains(JOB_OBJECT_LIMIT_PROCESS_MEMORY)
        })
        .map(|limits| u64::try_from(limits.ProcessMemoryLimit).unwrap_or(u64::MAX)))
}

/// The processor time this process's job object holds it to, read from inside it (ADR 10610):
/// `None` where the process is in no job, or in one that states none.
///
/// # Errors
///
/// The [`CallError`](crate::CallError) of `IsProcessInJob` or `QueryInformationJobObject`.
pub fn job_processor_time() -> Result<Option<std::time::Duration>, Error> {
    // SAFETY: as `job_memory_ceiling`'s.
    let limits = unsafe { own_job_limits() }?;
    Ok(limits
        .filter(|limits| {
            limits
                .BasicLimitInformation
                .LimitFlags
                .contains(JOB_OBJECT_LIMIT_PROCESS_TIME)
        })
        .and_then(|limits| u64::try_from(limits.BasicLimitInformation.PerProcessUserTimeLimit).ok())
        .map(|ticks| std::time::Duration::from_micros(ticks / 10)))
}

/// Whether this process is the only one its job object admits: `ActiveProcessLimit` read as one
/// (ADR 9739). `false` where this process is in no job, or in one with no such limit.
///
/// # Errors
///
/// The [`CallError`](crate::CallError) of `IsProcessInJob` or `QueryInformationJobObject`.
pub fn job_admits_no_other_process() -> Result<bool, Error> {
    // SAFETY: as `job_memory_ceiling`'s.
    let limits = unsafe { own_job_limits() }?;
    Ok(limits.is_some_and(|limits| {
        limits
            .BasicLimitInformation
            .LimitFlags
            .contains(JOB_OBJECT_LIMIT_ACTIVE_PROCESS)
            && limits.BasicLimitInformation.ActiveProcessLimit == 1
    }))
}

/// `WaitForSingleObject` with no wait, then `GetExitCodeProcess` where the process has ended.
unsafe fn exit_now(process: HANDLE) -> Result<Option<u32>, Error> {
    let waited = WaitForSingleObject(process, 0);
    if waited == WAIT_TIMEOUT {
        return Ok(None);
    }
    if waited != WAIT_OBJECT_0 {
        return Err(last_error("WaitForSingleObject"));
    }
    let mut code = 0_u32;
    GetExitCodeProcess(process, &raw mut code).map_err(failed("GetExitCodeProcess"))?;
    Ok(Some(code))
}

/// `IsProcessInJob`, then `QueryInformationJobObject` with no handle, which its documentation
/// answers with "the job associated with the calling process" and, for nested jobs, "the
/// immediate job of the calling process". `None` where this process is in no job.
unsafe fn own_job_limits() -> Result<Option<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>, Error> {
    let mut in_job = windows::core::BOOL(0);
    IsProcessInJob(GetCurrentProcess(), None, &raw mut in_job).map_err(failed("IsProcessInJob"))?;
    if !in_job.as_bool() {
        return Ok(None);
    }
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    let size = u32::try_from(size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>()).map_err(|_| {
        refused(
            "QueryInformationJobObject",
            "the limit record is past 4 GiB",
        )
    })?;
    QueryInformationJobObject(
        None,
        JobObjectExtendedLimitInformation,
        (&raw mut limits).cast(),
        size,
        None,
    )
    .map_err(failed("QueryInformationJobObject"))?;
    Ok(Some(limits))
}

/// The error a failed call of the `windows` crate carries, named for the call.
fn failed(call: &'static str) -> impl FnOnce(windows::core::Error) -> Error {
    move |error| Error {
        call,
        code: error.code().0.cast_unsigned(),
        message: error.message(),
    }
}

/// The error the calling thread's last-error value names, for a call that reports failure by a
/// return value and leaves the reason there.
fn last_error(call: &'static str) -> Error {
    failed(call)(windows::core::Error::from_thread())
}

/// An error this module states itself, for a call that succeeded with an answer it cannot use.
fn refused(call: &'static str, message: impl Into<String>) -> Error {
    Error {
        call,
        code: 0,
        message: message.into(),
    }
}

/// Full path of the executable or DLL containing this crate's code.
///
/// # Errors
///
/// [`Error`] where `GetModuleHandleExW` or `GetModuleFileNameW` fails, or the path exceeds 64 KiB.
pub fn module_path() -> Result<std::path::PathBuf, Error> {
    // SAFETY: `this_module_path` passes a code address inside this module with
    // `GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT` and grows the output buffer until
    // `GetModuleFileNameW` terminates inside it.
    unsafe { this_module_path() }
}

/// `GetModuleHandleExW` and a growing `GetModuleFileNameW` buffer for this module.
unsafe fn this_module_path() -> Result<std::path::PathBuf, Error> {
    use std::os::windows::ffi::OsStringExt as _;

    let mut module = HMODULE::default();
    let address: *const () = this_module_path as *const ();
    GetModuleHandleExW(
        GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
        PCWSTR(address.cast()),
        &raw mut module,
    )
    .map_err(failed("GetModuleHandleExW"))?;
    let mut capacity = 260_usize;
    loop {
        let mut buffer = vec![0_u16; capacity];
        let written =
            usize::try_from(GetModuleFileNameW(Some(module), &mut buffer)).unwrap_or(buffer.len());
        if written == 0 {
            return Err(last_error("GetModuleFileNameW"));
        }
        if written < buffer.len() {
            return Ok(std::path::PathBuf::from(std::ffi::OsString::from_wide(
                &buffer[..written],
            )));
        }
        capacity = capacity
            .checked_mul(2)
            .filter(|&size| size <= 65_536)
            .ok_or_else(|| refused("GetModuleFileNameW", "the module path is past 64 KiB"))?;
    }
}

/// A buffer of `bytes` bytes aligned for the pointer-holding records the system writes into one.
fn aligned(bytes: u32) -> Vec<u64> {
    vec![0; usize::try_from(bytes.div_ceil(8)).unwrap_or(usize::MAX)]
}
