//! Printing what a `quorra_window` shows, called from C (ADR 11757): the document handed over as it
//! stands, what it asks of the dialogue, and this machine's printers.
//!
//! The pointer contract and the one `unsafe` position are stated in [`super`] (ADR 2272).

use core::ffi::{c_char, c_int};

use print_windows::job::{PrintJob, Status as Exit};

use super::layouts::QUORRA_DUPLEX_INHERIT;
use super::shared::{copy_out, owned_text};
use crate::status::Status;
use crate::window::{PrintDocument, Window, pages_named};

/// The document the print a `PRINT` record let through is of, with everything done to it since it
/// was opened and nothing of it saved. `QUORRA_NO_ANSWER` where no print is standing;
/// `QUORRA_UNREADABLE` where a change cannot be written into it, which the window says. Free it with
/// `quorra_print_document_free`.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_print_document(
    window: *mut Window,
    document: *mut *mut PrintDocument,
) -> c_int {
    let (Some(window), Some(document)) = (window.as_mut(), document.as_mut()) else {
        return Status::NullArgument.code();
    };
    match window.print_document() {
        Ok(made) => {
            *document = Box::into_raw(Box::new(made));
            Status::Ok.code()
        }
        Err(status) => status.code(),
    }
}

/// Its job, as `quorra_print_job_open` opens one, asking nothing the window asked already. It may be
/// opened, driven and freed on a thread that is not the window's, one thread at a time.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_document_job(
    document: *const PrintDocument,
    job: *mut *mut PrintJob,
) -> c_int {
    let (Some(document), Some(job)) = (document.as_ref(), job.as_mut()) else {
        return Status::NullArgument.code();
    };
    *job = Box::into_raw(Box::new(document.job()));
    Status::Ok.code()
}

/// Frees it; a job opened from it stands on its own. Null is nothing to free.
///
/// # Safety
///
/// See the module documentation. `document` is not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_document_free(document: *mut PrintDocument) {
    if !document.is_null() {
        drop(Box::from_raw(document));
    }
}

/// What a print dialogue opens with: the page on the screen, from one and 0 where there is none; and
/// what the document in front asks for (§12.2, Table 147), the copies, 0
/// for no number; the sides, a `QUORRA_DUPLEX_*` or `QUORRA_DUPLEX_INHERIT`; the scaling, a
/// `QUORRA_PRINT_SCALING_*`; and the pages as `quorra_print_job_set_pages` reads them, empty for
/// all.
///
/// # Safety
///
/// See the module documentation. `pages` is writable for `cap` bytes, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_print_wishes(
    window: *const Window,
    at: *mut usize,
    copies: *mut u32,
    sides: *mut u32,
    scaling: *mut u32,
    pages: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let (Some(window), Some(at), Some(copies), Some(sides), Some(scaling)) = (
        window.as_ref(),
        at.as_mut(),
        copies.as_mut(),
        sides.as_mut(),
        scaling.as_mut(),
    ) else {
        return Status::NullArgument.code();
    };
    let wishes = window.print_wishes();
    *at = wishes.at;
    *copies = wishes.copies;
    *sides = wishes
        .sides
        .map_or(QUORRA_DUPLEX_INHERIT, |sides| sides as u32);
    *scaling = wishes.scaling as u32;
    copy_out(&wishes.pages, pages, cap, needed)
}

/// How many pages of a document of `count` the words name, as `quorra_print_job_set_pages` reads
/// them; 0 where they are of another form or name none, so that a dialogue says so as they are typed.
///
/// # Safety
///
/// See the module documentation. `words` is NUL-terminated UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_pages_named(
    words: *const c_char,
    count: usize,
    named: *mut usize,
) -> c_int {
    let Some(named) = named.as_mut() else {
        return Status::NullArgument.code();
    };
    match owned_text(words) {
        Ok(Some(words)) => {
            *named = pages_named(&words, count).unwrap_or(0);
            Status::Ok.code()
        }
        Ok(None) => Status::NullArgument.code(),
        Err(()) => Status::NotUtf8.code(),
    }
}

/// This machine's printers as UTF-8 with a trailing NUL, one a line, the default one first. It can
/// wait for a print server, so it is not for the thread that draws.
///
/// `exit_status` is 0 with the list, which is empty where there is no printer, or RFC 0017 section
/// 4.2's 7 where Windows does not say — every system but Windows among them — and the text is then
/// the sentence saying why. It is written with the text, as `quorra_print_job_trays`' is.
///
/// # Safety
///
/// See the module documentation. `out` is writable for `cap` bytes, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_printers(
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
    exit_status: *mut i32,
) -> c_int {
    let Some(exit_status) = exit_status.as_mut() else {
        return Status::NullArgument.code();
    };
    let (status, text) = match printers() {
        Ok(names) => (Exit::Printed, names.join("\n")),
        Err(error) => (Exit::Unsent, error.to_string()),
    };
    let copied = copy_out(&text, out, cap, needed);
    if copied == Status::Ok.code() {
        *exit_status = status.code();
    }
    copied
}

/// The printers' names, the default one first where the machine has one. A machine that lists its
/// printers and will not say which is the default is one with a list.
fn printers() -> Result<Vec<String>, print_windows::Error> {
    let mut names = print_windows::printers()?;
    if let Ok(Some(default)) = print_windows::default_printer()
        && let Some(at) = names.iter().position(|name| *name == default)
    {
        names[..=at].rotate_right(1);
    }
    Ok(names)
}
