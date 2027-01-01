//! Errands without a document on the screen, called from C (ADR 11659).
//!
//! The pointer contract and the one `unsafe` position are stated in [`super`] (ADR 2272).

use super::shared::copy_out;
use crate::status::Status;
use crate::window::errands::{ErrandTextKind, at, menu_row};
use crate::window::{Owing, Window};
use core::ffi::{c_char, c_int};

/// How many errands there are, each a tile of a window without a document.
#[unsafe(no_mangle)]
pub extern "C" fn quorra_errand_count() -> usize {
    viewer_host::errand::Errand::ALL.len()
}

/// The row of the menus that is the errand's command, whose name and picture are its own, and whether it is
/// done on the document's pages.
///
/// # Safety
///
/// See the module documentation. Both out-parameters are writable, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_errand_read(
    errand: usize,
    row: *mut usize,
    on_the_pages: *mut bool,
) -> c_int {
    let read = at(errand).and_then(|errand| Ok((menu_row(errand)?, errand.needs_the_pages())));
    match read {
        Ok((stands, pages)) => {
            if let Some(row) = row.as_mut() {
                *row = stands;
            }
            if let Some(on_the_pages) = on_the_pages.as_mut() {
                *on_the_pages = pages;
            }
            Status::Ok.code()
        }
        Err(status) => status.code(),
    }
}

/// Words of an errand: `part` is a `QUORRA_ERRAND_*`. Two-call idiom.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_errand_text(
    errand: usize,
    part: u32,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(part) = ErrandTextKind::from_code(part) else {
        return Status::WrongKind.code();
    };
    match at(errand) {
        Ok(errand) => copy_out(part.of(errand), out, cap, needed),
        Err(status) => status.code(),
    }
}

/// What the caller's program does with a file that was written, as `QUORRA_HAND_*` bits.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_hands(window: *mut Window, hands: u32) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    window.hands(hands).err().unwrap_or(Status::Ok).code()
}

/// An errand begins with the file the window was opened on, before the window has a size.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_begin(window: *mut Window, errand: usize) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    let begun = at(errand).and_then(|errand| window.begin(errand));
    begun.err().unwrap_or(Status::Ok).code()
}

/// What the window is making, as a `QUORRA_WORK_*`.
///
/// # Safety
///
/// See the module documentation. `work` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_work(window: *const Window, work: *mut u32) -> c_int {
    let (Some(window), Some(work)) = (window.as_ref(), work.as_mut()) else {
        return Status::NullArgument.code();
    };
    *work = window.work() as u32;
    Status::Ok.code()
}

/// Which errand a `BEGIN_ERRAND` record begins.
///
/// # Safety
///
/// See the module documentation. `errand` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_owed_errand(
    owed: *const Owing,
    index: usize,
    errand: *mut usize,
) -> c_int {
    let (Some(owed), Some(errand)) = (owed.as_ref(), errand.as_mut()) else {
        return Status::NullArgument.code();
    };
    match owed.errand(index) {
        Ok(which) => {
            *errand = which;
            Status::Ok.code()
        }
        Err(status) => status.code(),
    }
}
