//! Who reads the documents: the folder the workers are in, a viewer and a window over workers, and what
//! confines them (ADRs 11806, 11807, 11808).
//!
//! The pointer contract and the one `unsafe` position are stated in [`super`] (ADR 2272).

use super::shared::{copy_out, hand_over, owned_text};
use crate::events::Events;
use crate::session::Session;
use crate::settings::Stated;
use crate::status::Status;
use crate::window::Window;
use core::ffi::{c_char, c_int};
use std::time::Duration;

/// The caller's milliseconds.
const fn patience(millis: u32) -> Duration {
    Duration::from_millis(millis as u64)
}

/// Writes the line that says what confines the reading, or answers why there is none.
///
/// # Safety
///
/// `out` is null or writable for `cap` bytes; `needed` is null or writable.
unsafe fn say_the_line(
    line: Result<String, Status>,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    match line {
        Ok(line) => copy_out(&line, out, cap, needed),
        Err(status) => status.code(),
    }
}

/// Every worker of this process is looked for in `folder` and nowhere else, or beside this program again
/// where it is null. Workers that run already go on.
///
/// `QUORRA_NO_WORKER` where `folder` has no worker that reads documents, and then what was said before
/// stands.
///
/// # Safety
///
/// See the module documentation. `folder` is null or NUL-terminated UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_workers_in(folder: *const c_char) -> c_int {
    let Ok(folder) = owned_text(folder) else {
        return Status::NotUtf8.code();
    };
    match crate::confining::workers_in(folder.map(Into::into)) {
        Ok(()) => Status::Ok.code(),
        Err(status) => status.code(),
    }
}

/// [`quorra_viewer_new`](super::quorra_viewer_new) of a viewer whose documents are each read by a
/// confined worker, which is lent the faces of this machine where `machine_faces` says so. Each command
/// waits up to `wait_ms` milliseconds for what comes of it, and [`quorra_viewer_hear`] has the rest.
///
/// `QUORRA_NO_WORKER` where the worker is not there; nothing is read in this process instead.
///
/// # Safety
///
/// See the module documentation. `viewer` receives an owning handle to be freed with
/// [`quorra_viewer_free`](super::quorra_viewer_free).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_viewer_new_confined(
    width: u32,
    height: u32,
    scale: f32,
    machine_faces: bool,
    wait_ms: u32,
    viewer: *mut *mut Session,
) -> c_int {
    let Some(viewer) = viewer.as_mut() else {
        return Status::NullArgument.code();
    };
    let confined = Session::confined((width, height), scale, machine_faces, patience(wait_ms));
    hand_over(confined, viewer)
}

/// What the worker has said since the last call, waiting up to `wait_ms` milliseconds for it to have
/// answered everything. An empty batch, at once, of a viewer that reads in this process.
///
/// # Safety
///
/// See the module documentation. `events` receives an owning handle, or is null for a caller that wants
/// none.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_viewer_hear(
    viewer: *mut Session,
    wait_ms: u32,
    events: *mut *mut Events,
) -> c_int {
    let Some(viewer) = viewer.as_mut() else {
        return Status::NullArgument.code();
    };
    let heard = viewer.hear(patience(wait_ms));
    if let Some(events) = events.as_mut() {
        *events = Box::into_raw(Box::new(heard));
    }
    Status::Ok.code()
}

/// Whether the worker has still to answer something, which [`quorra_viewer_hear`] brings.
///
/// # Safety
///
/// See the module documentation. `waits` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_viewer_waits(viewer: *const Session, waits: *mut bool) -> c_int {
    let (Some(viewer), Some(waits)) = (viewer.as_ref(), waits.as_mut()) else {
        return Status::NullArgument.code();
    };
    *waits = viewer.waits();
    Status::Ok.code()
}

/// What confines whoever reads the document in front, as UTF-8 with a trailing NUL: each layer that holds
/// and each that does not, or the sentence for one read in this process.
///
/// `QUORRA_NO_ANSWER` before a document is opened, `QUORRA_NOT_YET` until its worker has started, and
/// `QUORRA_NO_WORKER` or `QUORRA_WORKER_ENDED` where it is missing or gone.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is writable, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_viewer_confinement(
    viewer: *const Session,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(viewer) = viewer.as_ref() else {
        return Status::NullArgument.code();
    };
    say_the_line(viewer.confinement(), out, cap, needed)
}

/// A window opened under `settings` has each of its documents read by a confined worker, with
/// `machine_faces` and `wait_ms` as [`quorra_viewer_new_confined`] has them; with `workers` false it is
/// read in this process, as in a new handle.
///
/// # Safety
///
/// See the module documentation. `settings` is a handle from
/// [`quorra_settings_new`](super::quorra_settings_new).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_settings_confined(
    settings: *mut Stated,
    workers: bool,
    machine_faces: bool,
    wait_ms: u32,
) -> c_int {
    let Some(settings) = settings.as_mut() else {
        return Status::NullArgument.code();
    };
    settings.confined(workers, machine_faces, patience(wait_ms));
    Status::Ok.code()
}

/// [`quorra_viewer_confinement`] of a window.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is writable, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_confinement(
    window: *const Window,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(window) = window.as_ref() else {
        return Status::NullArgument.code();
    };
    say_the_line(window.confinement(), out, cap, needed)
}
