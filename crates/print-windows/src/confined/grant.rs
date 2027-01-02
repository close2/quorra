//! Read and execute granted to every `AppContainer` on a worker's own file (ADRs 5197 and 11759): what
//! a folder under Program Files has from the start and one a person unpacked has not.
//!
//! Made by Windows' own `icacls`, from the system directory and never from `PATH`. The file is the
//! person's own, so no elevation is asked for, and nothing else in its folder is changed.

use std::path::Path;
use std::process::Command;

use super::{ANY_PACKAGE, APP_CONTAINER, container_may_run};

/// Grants it on `worker` alone, with no inheritance flags.
///
/// # Errors
///
/// Why it was not granted, as a report's line.
pub fn grant(worker: &Path) -> Result<(), String> {
    let Some(root) = std::env::var_os("SystemRoot") else {
        return Err(format!(
            "{} was not granted: SystemRoot is not set, so Windows' icacls cannot be found",
            worker.display()
        ));
    };
    let icacls = Path::new(&root).join("System32").join("icacls.exe");
    let output = without_a_console(
        Command::new(&icacls)
            .arg(worker)
            .arg("/grant")
            .arg(format!("*{ANY_PACKAGE}:(RX)")),
    )
    .output()
    .map_err(|error| {
        format!(
            "{} was not granted: {} did not run: {error}",
            worker.display(),
            icacls.display()
        )
    })?;
    if output.status.success() {
        return Ok(());
    }
    Err(format!(
        "{} refused the grant on {} ({}): {}",
        icacls.display(),
        worker.display(),
        output.status,
        String::from_utf8_lossy(&output.stderr).trim()
    ))
}

/// The print's worker, which ships beside this module, granted where it is not already: what a
/// window does before its first print, whose person was told of no step to take (ADR 11759).
///
/// Nothing is answered: a worker that still may not run is refused as it is started, with the
/// reason ([`super::stepped::granted`]).
pub fn grant_the_print_worker() {
    if cfg!(windows)
        && let Ok(worker) = super::stepped::beside_this_module(super::WORKER_PROGRAM)
    {
        grant_where_missing(&worker, APP_CONTAINER);
    }
}

/// `worker` granted where `container` may not run it yet, for a worker that ships beside a window
/// somebody unpacked (ADRs 11759, 11810). Nothing is done on a system without containers, and nothing
/// is answered: a worker without the grant says so when it is asked what confines it.
pub fn grant_where_missing(worker: &Path, container: &str) {
    if matches!(container_may_run(worker, container), Ok(false)) {
        let _ = grant(worker);
    }
}

/// A window's own process has no console, and Windows would show one for the program it starts.
fn without_a_console(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        /// Win32's flag for a console program run without a window of its own.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}
