//! What holds a confined print worker on Windows, each layer tried by a worker that does what the
//! layer exists to refuse (RFC 0017 section 4.4, ADRs 5078, 5079 and 5157). CI's `print-windows`
//! job runs it on `windows-latest`; it exits 1 naming every layer that did not hold.
//!
//! ```text
//! confinement_probe            the broker: starts each probe as a worker and reads its report
//! confinement_worker PROBE     a worker, its own program (started by the broker, never by hand)
//! ```
//!
//! The worker is a program of its own, as `quorra-print-worker` is, because a process created with
//! win32k refused cannot start with `user32.dll` among its imports, and this program's broker half
//! imports it through the crate's print system.
//!
//! - `memory`: in a job object of 256 MiB, a worker asks for 512 MiB of committed memory, and is
//!   refused; then for 16 MiB, written, and is given it.
//! - `device`: created with win32k refused, a worker asks GDI for a device context on "Microsoft
//!   Print to PDF" (`CreateDCW`, looked up at run time by the crate's `opens_device_context`), and
//!   is refused by name.
//! - `device-control`: the same worker without the policy, which is given one — so the refusal
//!   above is the policy's and not the queue's.
//!
//! - `file` and `socket`: in an `AppContainer` with no capability (ADR 5159), a worker reads a file
//!   the broker wrote in this user's temporary directory, and connects to a listener the broker
//!   opened on the loopback address; each is refused by name. `file-control` and
//!   `socket-control` are the same workers in no container, which are given both.
//! - `privilege`: in the same `AppContainer`, created with the restricted token (ADR 5221) — the
//!   two made as one token — a worker asks to enable `SeIncreaseWorkingSetPrivilege`, the one
//!   privilege a container's token keeps, and is refused by name; `privilege-control` is the same
//!   worker in the same container with the broker's own token, which is given it.
//! - `administrators`: the same, reading a file the broker made readable by `BUILTIN\Administrators`
//!   and `ALL APPLICATION PACKAGES` only, its whole list written and read back (ADR 5239) — a
//!   container's access check asks both — and is refused;
//!   `administrators-control`, with the broker's own token, is given it where this account's
//!   administrators group is enabled (an elevated administrator, as CI's runner is). Where the
//!   control is refused too, the account has no such group to lose, and the pair is reported and
//!   not judged.
//!
//! - `processor-time`: a worker given one second of processor time (ADR 10610) and looping past it is
//!   ended, and the broker says it was the time and not the memory.
//! - `processor-time-grown`: a worker given one second as well, which says that it begins a page, as
//!   the job does before each it reads, and then uses three seconds. It reports, so the job object
//!   holds it to the raised limit and not to the one it was started under.
//!
//! Every other probe runs with the broker's own token, so that its layer is the one it reads.
#![expect(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "a probe whose output is its report"
)]

use std::process::Command;
use std::time::Duration;

use print_windows::confined::{
    APP_CONTAINER, Asked, Confined, Finished, Policy, ProcessorTime, Start, TokenAtStart,
    Win32kAtStart,
};

/// The job object's ceiling the memory probe runs under.
const CEILING: u64 = 256 << 20;

/// The processor time the `processor-time` probes' workers are started with, and use in a loop.
const ONE_SECOND: Duration = Duration::from_secs(1);

fn main() {
    std::process::exit(broker());
}

/// Each probe started as a worker, its report printed, and each expectation checked.
fn broker() -> i32 {
    if !cfg!(windows) {
        println!("not Windows: no job object and no win32k policy to probe");
        return 0;
    }
    let mut failed = Vec::new();
    let mut unjudged = false;
    for (probe, expected) in [
        ("memory", "512 MiB refused; 16 MiB given"),
        ("device", "device context refused"),
        ("device-control", "device context given"),
        ("file", "file refused"),
        ("file-control", "file given"),
        ("socket", "socket refused"),
        ("socket-control", "socket given"),
        ("privilege", "privilege refused"),
        ("privilege-control", "privilege given"),
        ("administrators-control", "file given"),
        ("administrators", "file refused"),
        ("processor-time-grown", "three seconds used"),
    ] {
        let said = match probed(probe) {
            Ok(said) => said,
            Err(error) => {
                println!("{probe}: the worker did not report: {error}");
                failed.push(probe);
                continue;
            }
        };
        for line in &said.lines {
            println!("{probe}: {line}");
        }
        let held = said.lines.iter().any(|line| line == expected);
        if probe == "administrators-control" && !held {
            println!("{probe}: this account's administrators group is not enabled; not judged");
            unjudged = true;
            continue;
        }
        if probe == "administrators" && unjudged {
            println!("{probe}: not judged, as its control");
            continue;
        }
        println!("{probe}: {}", if held { "held" } else { "DID NOT HOLD" });
        if !held {
            failed.push(probe);
        }
    }
    // This probe's worker reports nothing: what holds is that it is ended, and for its own reason.
    match probed("processor-time") {
        Err(said) if said.contains("all the processor time it was given, 1 s") => {
            println!("processor-time: {said}");
            println!("processor-time: held");
        }
        other => {
            println!("processor-time: {other:?}");
            println!("processor-time: DID NOT HOLD");
            failed.push("processor-time");
        }
    }
    if failed.is_empty() {
        0
    } else {
        eprintln!("confinement_probe: did not hold: {}", failed.join(", "));
        1
    }
}

/// One probe's worker, started and held as `quorra-print --confined` holds its own.
fn probed(probe: &str) -> Result<Finished, String> {
    let program = std::env::current_exe()
        .map_err(|error| error.to_string())?
        .with_file_name(format!(
            "confinement_worker{}",
            std::env::consts::EXE_SUFFIX
        ));
    let win32k = if probe == "device-control" {
        Win32kAtStart::Open
    } else {
        Win32kAtStart::Refused
    };
    // The file and socket probes and their controls differ only in the container; the others
    // run in none, so that their layer is the one they read.
    let container = (matches!(probe, "file" | "socket")
        || probe.starts_with("privilege")
        || probe.starts_with("administrators"))
    .then_some(APP_CONTAINER);
    let token = if matches!(probe, "privilege" | "administrators") {
        TokenAtStart::Restricted
    } else {
        TokenAtStart::Full
    };
    let mut command = Command::new(program);
    command.arg(probe);
    // Kept alive until the worker has reported: the file it reads and the listener it reaches.
    let file = std::env::temp_dir().join("quorra-confinement-probe.txt");
    let listener = std::net::TcpListener::bind("127.0.0.1:0").map_err(|error| error.to_string())?;
    if probe.starts_with("file") {
        std::fs::write(&file, b"the broker's file").map_err(|error| error.to_string())?;
        command.arg(&file);
    } else if probe.starts_with("administrators") {
        command.arg(administrators_only()?);
    } else if probe.starts_with("socket") {
        command.arg(
            listener
                .local_addr()
                .map_err(|error| error.to_string())?
                .to_string(),
        );
    }
    let worker = Confined::start(
        &mut command,
        CEILING,
        match probe {
            "processor-time" => ProcessorTime::of(Some(ONE_SECOND)),
            "processor-time-grown" => ProcessorTime::growing_from(ONE_SECOND),
            _ => ProcessorTime::of(None),
        },
        win32k,
        token,
        container,
    )
    .map_err(|error| error.to_string())?;
    let confinement = worker.installed().sentence();
    println!("{probe}: {confinement}");
    let start = Start {
        path: String::new(),
        name: probe.to_owned(),
        arguments: Vec::new(),
        password: None,
        confinement,
        steps: false,
    };
    // A page is begun in a step that reads one; no other probe asks its broker for anything.
    let mut policy = if probe == "processor-time-grown" {
        Policy::whole(Asked::default(), false)
    } else {
        Policy::default()
    };
    worker
        .serve_with(
            &start,
            b"",
            &mut print_windows::system::ThisProcess,
            &mut policy,
        )
        .map_err(|error| error.to_string())
}

/// A file in this user's temporary directory that grants read to `BUILTIN\Administrators`
/// (`S-1-5-32-544`) and `ALL APPLICATION PACKAGES` (`S-1-15-2-1`) and to no one else.
///
/// Its whole access list is written, protected, from one SDDL string by the system's PowerShell,
/// then read back and checked to be exactly those two entries (ADR 5239). Removing inheritance is
/// not enough: where the temporary directory gives a new file nothing to inherit, as on CI's
/// runner, the file's list is its creator's default, written as explicit entries that `icacls
/// /inheritance:r` keeps — among them the logon session's SID, which every token of the session
/// carries, the restricted one included. It is made anew each run: the one before is deleted
/// through the directory's own grant to this user, which the file's list does not name.
fn administrators_only() -> Result<std::path::PathBuf, String> {
    const ONLY_THE_TWO: &str = "D:P(A;;FR;;;BA)(A;;FR;;;AC)";
    let file = std::env::temp_dir().join("quorra-confinement-administrators.txt");
    match std::fs::remove_file(&file) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            return Err(format!("{}: {error}", file.display()));
        }
        _ => {}
    }
    std::fs::write(&file, b"the administrators' file")
        .map_err(|error| format!("{}: {error}", file.display()))?;
    let system = std::env::var_os("SystemRoot").ok_or("SystemRoot is not set")?;
    // The path and the list reach the script as variables, never spliced into its text.
    let script = "$list = New-Object System.Security.AccessControl.FileSecurity; \
                  $list.SetSecurityDescriptorSddlForm($env:QUORRA_PROBE_LIST); \
                  Set-Acl -LiteralPath $env:QUORRA_PROBE_FILE -AclObject $list; \
                  (Get-Acl -LiteralPath $env:QUORRA_PROBE_FILE).Sddl";
    let output = Command::new(
        std::path::Path::new(&system)
            .join("System32")
            .join("WindowsPowerShell")
            .join("v1.0")
            .join("powershell.exe"),
    )
    .args(["-NoProfile", "-NonInteractive", "-Command", script])
    // Windows PowerShell builds its own module path where none is inherited (ADR 5255). Started
    // from PowerShell 7, as CI's `pwsh` steps start this probe, it would inherit 7's, and its own
    // `Microsoft.PowerShell.Security` — `Set-Acl` and `Get-Acl` — would not load.
    .env_remove("PSModulePath")
    .env("QUORRA_PROBE_FILE", &file)
    .env("QUORRA_PROBE_LIST", ONLY_THE_TWO)
    .output()
    .map_err(|error| format!("powershell: {error}"))?;
    let read_back = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    // The list as read back: `D:` then its flags (`P`, and `AI` where the system adds it), then
    // exactly the two entries and nothing after them.
    let dacl = read_back.split_once("D:").map_or("", |(_, dacl)| dacl);
    let entries = dacl.trim_start_matches(|flag: char| flag.is_ascii_uppercase());
    let protected = dacl.starts_with('P');
    if output.status.success() && protected && entries == "(A;;FR;;;BA)(A;;FR;;;AC)" {
        println!("administrators: the file's list is {read_back}");
        Ok(file)
    } else {
        Err(format!(
            "the file's list was not made {ONLY_THE_TWO}: powershell exited {}, read back {read_back:?}, said {:?}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}
