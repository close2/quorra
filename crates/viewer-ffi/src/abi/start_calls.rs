//! What a window without a document shows, called from C (ADR 11443).
//!
//! The pointer contract and the one `unsafe` position are stated in [`super`] (ADR 2272).

use super::shared::{copy_out, hand_over, owned_text};
use crate::answers::Miniature;
use crate::settings::Stated;
use crate::start::{StartTextKind, Starting};
use crate::status::Status;
use crate::window::Window;
use core::ffi::{c_char, c_int};

/// The last files and the words of a window without a document. `QUORRA_NO_ANSWER` for a handle that is
/// not [`quorra_settings_kept`](super::quorra_settings_kept)'s.
///
/// # Safety
///
/// See the module documentation. `start` receives an owning handle to be freed with
/// [`quorra_start_free`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_start_read(
    settings: *mut Stated,
    start: *mut *mut Starting,
) -> c_int {
    let (Some(settings), Some(start)) = (settings.as_mut(), start.as_mut()) else {
        return Status::NullArgument.code();
    };
    hand_over(settings.starting(), start)
}

/// Releases it. A null pointer is ignored.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_start_free(start: *mut Starting) {
    if !start.is_null() {
        drop(Box::from_raw(start));
    }
}

/// How many files it lists; none for a null pointer.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_start_len(start: *const Starting) -> usize {
    start.as_ref().map_or(0, Starting::len)
}

/// Whether the file in `row` is gone.
///
/// # Safety
///
/// See the module documentation. `gone` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_start_gone(
    start: *const Starting,
    row: usize,
    gone: *mut bool,
) -> c_int {
    let (Some(start), Some(gone)) = (start.as_ref(), gone.as_mut()) else {
        return Status::NullArgument.code();
    };
    match start.is_gone(row) {
        Ok(is) => {
            *gone = is;
            Status::Ok.code()
        }
        Err(status) => status.code(),
    }
}

/// The small picture of the first page of the file in `row`, as
/// [`quorra_thumbnail_read`](super::quorra_thumbnail_read) hands one over and released with
/// [`quorra_thumbnail_free`](super::quorra_thumbnail_free). `QUORRA_NO_ANSWER` where there is none.
///
/// # Safety
///
/// See the module documentation. `picture` receives an owning handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_start_picture(
    start: *const Starting,
    row: usize,
    picture: *mut *mut Miniature,
) -> c_int {
    let (Some(start), Some(picture)) = (start.as_ref(), picture.as_mut()) else {
        return Status::NullArgument.code();
    };
    hand_over(start.picture(row), picture)
}

/// The words of `part`, a `QUORRA_START_*`; `row` is read for those that are a row's.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is null or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_start_text(
    start: *const Starting,
    part: u32,
    row: usize,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(start) = start.as_ref() else {
        return Status::NullArgument.code();
    };
    let Some(part) = StartTextKind::from_code(part) else {
        return Status::WrongKind.code();
    };
    match start.text(part, row) {
        Ok(words) => copy_out(&words, out, cap, needed),
        Err(status) => status.code(),
    }
}

/// The file in `row` is forgotten, which `QUORRA_START_SAID` says.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_start_forget(start: *mut Starting, row: usize) -> c_int {
    let Some(start) = start.as_mut() else {
        return Status::NullArgument.code();
    };
    start.forget(row).err().unwrap_or(Status::Ok).code()
}

/// Every file is.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_start_forget_all(start: *mut Starting) -> c_int {
    let Some(start) = start.as_mut() else {
        return Status::NullArgument.code();
    };
    start.forget_all();
    Status::Ok.code()
}

/// No more files are remembered, which `QUORRA_START_SAID` says.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_start_do_not_remember(start: *mut Starting) -> c_int {
    let Some(start) = start.as_mut() else {
        return Status::NullArgument.code();
    };
    start.do_not_remember();
    Status::Ok.code()
}

/// Only the files are listed that have every word of `typed` in their name or folder; a null pointer and an
/// empty text list all.
///
/// # Safety
///
/// See the module documentation. `typed` is a NUL-terminated UTF-8 string or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_start_search(start: *mut Starting, typed: *const c_char) -> c_int {
    let Some(start) = start.as_mut() else {
        return Status::NullArgument.code();
    };
    let Ok(typed) = owned_text(typed) else {
        return Status::NotUtf8.code();
    };
    start.search(typed.as_deref().unwrap_or_default());
    Status::Ok.code()
}

/// The file in `row` opened, as `quorra_window_open_under` opens one.
///
/// # Safety
///
/// See the module documentation. `window` receives an owning handle to be freed with
/// [`quorra_window_free`](super::quorra_window_free).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_start_open(
    start: *mut Starting,
    settings: *const Stated,
    row: usize,
    window: *mut *mut Window,
) -> c_int {
    let (Some(start), Some(settings), Some(window)) =
        (start.as_mut(), settings.as_ref(), window.as_mut())
    else {
        return Status::NullArgument.code();
    };
    hand_over(start.open_file(settings, row), window)
}

/// What was open the last time opened, one in front and the others behind it.
///
/// # Safety
///
/// See the module documentation. `window` receives an owning handle to be freed with
/// [`quorra_window_free`](super::quorra_window_free).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_start_open_last_time(
    start: *mut Starting,
    settings: *const Stated,
    window: *mut *mut Window,
) -> c_int {
    let (Some(start), Some(settings), Some(window)) =
        (start.as_mut(), settings.as_ref(), window.as_mut())
    else {
        return Status::NullArgument.code();
    };
    hand_over(start.open_last_time(settings), window)
}
