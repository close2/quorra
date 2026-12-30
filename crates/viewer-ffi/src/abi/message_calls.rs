//! The line above the page and the list of notices, called from C (ADR 11272).
//!
//! The pointer contract and the one `unsafe` position are stated in [`super`] (ADR 2272).

use super::shared::{copy_out, owned_text};
use crate::status::Status;
use crate::window::{MessageTextKind, NoticeTextKind, Notices, Window};
use core::ffi::{c_char, c_int};

/// The caller has a line above the page and it is `height` device pixels tall, or will be. Said before
/// the first `quorra_window_resize`, and again whenever a line was laid out.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_message_measured(window: *mut Window, height: u32) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    window.message_measured(height);
    Status::Ok.code()
}

/// The caller's bar of a task is `height` device pixels tall, or will be, and stands over the room above
/// the page. Said when the message line's is.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_bar_measured(window: *mut Window, height: u32) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    window.bar_measured(height);
    Status::Ok.code()
}

/// Asked after every call: whether other lines stand than at the last asking, how many there are, and
/// how far down the page's area is to begin in device pixels.
///
/// # Safety
///
/// See the module documentation. `moved`, `count` and `row` are null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_messages(
    window: *mut Window,
    moved: *mut bool,
    count: *mut usize,
    row: *mut u32,
) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    if let Some(moved) = moved.as_mut() {
        *moved = window.messages_moved();
    }
    if let Some(count) = count.as_mut() {
        *count = window.messages().len();
    }
    if let Some(row) = row.as_mut() {
        *row = window.message_row();
    }
    Status::Ok.code()
}

/// The line at `index`: the number it is known by, its `QUORRA_MESSAGE_KIND_*`, and how many things
/// there are to do about it.
///
/// # Safety
///
/// See the module documentation. `number`, `kind` and `acts` are null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_message(
    window: *const Window,
    index: usize,
    number: *mut u64,
    kind: *mut u32,
    acts: *mut usize,
) -> c_int {
    let Some(window) = window.as_ref() else {
        return Status::NullArgument.code();
    };
    match window.message(index) {
        Ok((known_by, is, things)) => {
            if let Some(number) = number.as_mut() {
                *number = known_by;
            }
            if let Some(kind) = kind.as_mut() {
                *kind = is as u32;
            }
            if let Some(acts) = acts.as_mut() {
                *acts = things;
            }
            Status::Ok.code()
        }
        Err(status) => status.code(),
    }
}

/// The words of the line at `index`, `part` a `QUORRA_MESSAGE_*`; `act` is read for a thing to do.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is writable, or
/// null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_message_text(
    window: *const Window,
    index: usize,
    part: u32,
    act: usize,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(window) = window.as_ref() else {
        return Status::NullArgument.code();
    };
    let Some(part) = MessageTextKind::from_code(part) else {
        return Status::WrongKind.code();
    };
    match window.message_text(index, part, act) {
        Ok(text) => copy_out(&text, out, cap, needed),
        Err(status) => status.code(),
    }
}

/// *Hide It*, for the line of this number; one that has gone since is no fault.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_message_hide(window: *mut Window, number: u64) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    window.message_hide(number);
    Status::Ok.code()
}

/// The pointer or the keyboard is on the line, or has left it.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_message_hold(window: *mut Window, held: bool) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    window.message_hold(held);
    Status::Ok.code()
}

/// The thing to do at `act` of the line of `number` was chosen; `*does` and `*by` are
/// `quorra_window_press`'s.
///
/// # Safety
///
/// See the module documentation. `does` and `by` are null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_message_act(
    window: *mut Window,
    number: u64,
    act: usize,
    does: *mut u32,
    by: *mut f32,
) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    let (kind, distance) = window.message_act(number, act);
    if let Some(does) = does.as_mut() {
        *does = kind.code();
    }
    if let Some(by) = by.as_mut() {
        *by = distance;
    }
    Status::Ok.code()
}

/// Everything the program said, as it stands now.
///
/// # Safety
///
/// See the module documentation. `notices` receives an owning handle to be freed with
/// [`quorra_notices_free`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_notices_read(notices: *mut *mut Notices) -> c_int {
    let Some(notices) = notices.as_mut() else {
        return Status::NullArgument.code();
    };
    *notices = Box::into_raw(Box::new(Notices::so_far()));
    Status::Ok.code()
}

/// Keeps words of the caller's own for the list, what went wrong inside its window among them.
///
/// # Safety
///
/// See the module documentation. `words` is a string of UTF-8 ending in a NUL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_notices_keep(words: *const c_char) -> c_int {
    match owned_text(words) {
        Ok(Some(words)) => {
            Notices::keep(&words);
            Status::Ok.code()
        }
        Ok(None) => Status::NullArgument.code(),
        Err(()) => Status::NotUtf8.code(),
    }
}

/// Releases the list. A null pointer is ignored.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_notices_free(notices: *mut Notices) {
    if !notices.is_null() {
        drop(Box::from_raw(notices));
    }
}

/// How many notices there are.
///
/// # Safety
///
/// See the module documentation. `count` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_notices_count(notices: *const Notices, count: *mut usize) -> c_int {
    let (Some(notices), Some(count)) = (notices.as_ref(), count.as_mut()) else {
        return Status::NullArgument.code();
    };
    *count = notices.len();
    Status::Ok.code()
}

/// When the notice at `index` was said, in seconds since 1970 or -1, and how many times in a row.
///
/// # Safety
///
/// See the module documentation. `at` and `times` are null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_notices_when(
    notices: *const Notices,
    index: usize,
    at: *mut i64,
    times: *mut u32,
) -> c_int {
    let Some(notices) = notices.as_ref() else {
        return Status::NullArgument.code();
    };
    let Some(said) = notices.get(index) else {
        return Status::OutOfRange.code();
    };
    if let Some(at) = at.as_mut() {
        *at = said.at;
    }
    if let Some(times) = times.as_mut() {
        *times = said.times;
    }
    Status::Ok.code()
}

/// The words of the notice at `index`, `part` a `QUORRA_NOTICE_*`.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is writable, or
/// null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_notices_text(
    notices: *const Notices,
    index: usize,
    part: u32,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(notices) = notices.as_ref() else {
        return Status::NullArgument.code();
    };
    let Some(part) = NoticeTextKind::from_code(part) else {
        return Status::WrongKind.code();
    };
    match notices.get(index) {
        Some(said) => copy_out(said.text(part), out, cap, needed),
        None => Status::OutOfRange.code(),
    }
}
