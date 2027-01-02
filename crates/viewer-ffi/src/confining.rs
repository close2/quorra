//! Who reads the documents of a C caller's viewers and windows: this process, or a confined worker for
//! each (ADRs 11806, 11807, 11808).
//!
//! A caller that asked for workers has them or is told that it has not: nothing here falls back to
//! reading in this process.

use pdf_sandbox::lockdown::{Confinement, LandlockLevel, SystemCalls};
use viewer_confined::ConfinedError;
use viewer_seat::Seat;

use crate::printing::READ_IN_THIS_PROCESS;
use crate::status::Status;

/// Whether the worker that reads documents is where it will be looked for.
///
/// # Errors
///
/// [`Status::NoWorker`] where it is not.
pub(crate) fn worker_is_there() -> Result<(), Status> {
    viewer_confined::worker_is_there()
        .map(drop)
        .map_err(|_| Status::NoWorker)
}

/// [`worker_is_there`], and it may run in its container where this system has one: a folder somebody
/// unpacked grants that to nobody (ADR 11810).
pub(crate) fn a_worker_to_start() -> Result<(), Status> {
    let worker = viewer_confined::worker_is_there().map_err(|_| Status::NoWorker)?;
    #[cfg(windows)]
    print_windows::confined::grant_where_missing(
        &worker,
        pdf_sandbox::lockdown::container_for(pdf_sandbox::lockdown::Profile::Interpreter),
    );
    #[cfg(not(windows))]
    drop(worker);
    Ok(())
}

/// Every worker of this process is looked for in `folder` and nowhere else, or with `None` beside this
/// program again.
///
/// # Errors
///
/// [`Status::NoWorker`] where `folder` has no worker that reads documents; what was said before stands.
pub fn workers_in(folder: Option<std::path::PathBuf>) -> Result<(), Status> {
    let before = pdf_sandbox::beside::named_folder();
    let named = folder.is_some();
    pdf_sandbox::beside::workers_in(folder);
    if named && let Err(status) = worker_is_there() {
        pdf_sandbox::beside::workers_in(before);
        return Err(status);
    }
    Ok(())
}

/// The line that says what confines the reading of the document in front of `viewer`: each layer that
/// this system enforces and each it does not.
///
/// # Errors
///
/// [`Status::NoAnswer`] where no document has been opened, [`Status::NotYet`] until its worker has
/// started, and [`Status::NoWorker`] or [`Status::WorkerEnded`] where it is missing or gone.
pub(crate) fn line(viewer: &Seat) -> Result<String, Status> {
    if !viewer.answers_later() {
        return Ok(READ_IN_THIS_PROCESS.to_owned());
    }
    match (viewer.confinement(), viewer.ended()) {
        (Some(confinement), None) => Ok(sentence(confinement)),
        (_, Some(ConfinedError::WorkerMissing { .. })) => Err(Status::NoWorker),
        (_, Some(_)) => Err(Status::WorkerEnded),
        (None, None) if viewer.waits() => Err(Status::NotYet),
        (None, None) => Err(Status::NoAnswer),
    }
}

/// Every layer that holds, then every one that does not, named.
fn sentence(confinement: Confinement) -> String {
    let mut held: Vec<String> = Vec::new();
    let mut open: Vec<&str> = Vec::new();
    let mut layer = |holds: bool, yes: &str, no: &'static str| {
        if holds {
            held.push(yes.to_owned());
        } else {
            open.push(no);
        }
    };
    match confinement.system_calls {
        SystemCalls::Filtered => layer(true, "a system-call filter is in force", ""),
        SystemCalls::Seatbelt => layer(true, "a Seatbelt profile is in force", ""),
        SystemCalls::Unfiltered => layer(
            false,
            "",
            "no system-call filter closes its file system and network",
        ),
        SystemCalls::Windows(layers) => {
            layer(
                layers.app_container,
                "an AppContainer with no capability closes its file system and network to it",
                "it is in no AppContainer, so its file system and network are not closed",
            );
            layer(
                layers.win32k_refused,
                "win32k's system calls are refused to it",
                "win32k is not refused to it",
            );
            layer(
                layers.restricted_token,
                "its token is restricted",
                "its token is not restricted",
            );
            layer(
                layers.sole_process,
                "its job object admits no other process",
                "its job object admits other processes",
            );
        }
    }
    if cfg!(target_os = "linux") {
        layer(
            confinement.landlock != LandlockLevel::Unavailable,
            "Landlock holds its file system",
            "Landlock does not hold its file system",
        );
    }
    match confinement.address_space_limit {
        0 => open.push("nothing bounds its memory"),
        bytes => held.push(format!(
            "its {} is {bytes} bytes",
            confinement.ceiling_name()
        )),
    }
    let mut said = format!(
        "the document is read in a process of its own: {}",
        held.join(", ")
    );
    if !open.is_empty() {
        said.push_str("; not held: ");
        said.push_str(&open.join(", "));
    }
    said
}
