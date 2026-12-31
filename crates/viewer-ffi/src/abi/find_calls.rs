//! The list of every find and the switches of the find bar, called from C (ADR 11513).
//!
//! The pointer contract and the one `unsafe` position are stated in [`super`] (ADR 2272).

use super::shared::{copy_out, hand_over};
use crate::status::Status;
use crate::window::{FindBarTextKind, FindTextKind, Finds, FindsTextKind, FoundRow, Window};
use core::ffi::{c_char, c_int};

/// A name or a tip in the find bar, `part` a `QUORRA_FIND_BAR_*`.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is null or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_find_bar_text(
    part: u32,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    match FindBarTextKind::from_code(part) {
        Some(part) => copy_out(part.text(), out, cap, needed),
        None => Status::WrongKind.code(),
    }
}

/// Whether each of the two switches is on.
///
/// # Safety
///
/// See the module documentation. `whole_words` and `same_capitals` are null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_find_switches(
    window: *const Window,
    whole_words: *mut bool,
    same_capitals: *mut bool,
) -> c_int {
    let Some(window) = window.as_ref() else {
        return Status::NullArgument.code();
    };
    let now = window.find_switches();
    for (out, on) in [
        (whole_words, now.whole_words),
        (same_capitals, now.same_capitals),
    ] {
        if let Some(out) = out.as_mut() {
            *out = on;
        }
    }
    Status::Ok.code()
}

/// The two switches set.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_find_switch(
    window: *mut Window,
    whole_words: bool,
    same_capitals: bool,
) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    window.find_switch(viewer_core::Matching {
        whole_words,
        same_capitals,
    });
    Status::Ok.code()
}

/// The list is on the caller's screen, or is no longer.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_finds_in_sight(
    window: *mut Window,
    in_sight: bool,
) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    window.finds_in_sight(in_sight);
    Status::Ok.code()
}

/// The list as it is now, and what moved of its rows since it was last read.
///
/// # Safety
///
/// See the module documentation. `read` receives an owning handle to be freed with
/// [`quorra_finds_free`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_finds_read(
    window: *mut Window,
    anew: bool,
    read: *mut *mut Finds,
) -> c_int {
    let (Some(window), Some(read)) = (window.as_mut(), read.as_mut()) else {
        return Status::NullArgument.code();
    };
    hand_over(Ok(window.finds(anew)), read)
}

/// Releases the list. A null pointer is ignored.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_finds_free(read: *mut Finds) {
    if !read.is_null() {
        drop(Box::from_raw(read));
    }
}

/// How many rows there are, whether the caller takes them all anew, how many changes there are, and the row
/// of the current find and the one to bring into sight now, each -1 for none.
///
/// # Safety
///
/// See the module documentation. Every pointer but `read` is null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_finds_shape(
    read: *const Finds,
    rows: *mut usize,
    anew: *mut bool,
    changes: *mut usize,
    current: *mut i64,
    top: *mut i64,
) -> c_int {
    let Some(read) = read.as_ref() else {
        return Status::NullArgument.code();
    };
    for (out, count) in [(rows, read.rows), (changes, read.changes.len())] {
        if let Some(out) = out.as_mut() {
            *out = count;
        }
    }
    if let Some(anew) = anew.as_mut() {
        *anew = read.anew;
    }
    for (out, row) in [(current, read.current), (top, read.top)] {
        if let Some(out) = out.as_mut() {
            *out = row.and_then(|row| i64::try_from(row).ok()).unwrap_or(-1);
        }
    }
    Status::Ok.code()
}

/// A change of the caller's rows: at `at`, `removed` go and `added` come.
///
/// # Safety
///
/// See the module documentation. `at`, `removed` and `added` are writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_finds_change(
    read: *const Finds,
    index: usize,
    at: *mut usize,
    removed: *mut usize,
    added: *mut usize,
) -> c_int {
    let (Some(read), Some(at), Some(removed), Some(added)) =
        (read.as_ref(), at.as_mut(), removed.as_mut(), added.as_mut())
    else {
        return Status::NullArgument.code();
    };
    let Some(change) = read.changes.get(index) else {
        return Status::OutOfRange.code();
    };
    *at = change.at;
    *removed = change.removed;
    *added = change.added;
    Status::Ok.code()
}

/// A text of the list, `part` a `QUORRA_FINDS_*`.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is null or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_finds_text(
    read: *const Finds,
    part: u32,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(read) = read.as_ref() else {
        return Status::NullArgument.code();
    };
    match FindsTextKind::from_code(part) {
        Some(part) => copy_out(read.text(part), out, cap, needed),
        None => Status::WrongKind.code(),
    }
}

/// The row at `row`; `QUORRA_OUT_OF_RANGE` past them.
///
/// # Safety
///
/// See the module documentation. `read` receives an owning handle to be freed with
/// [`quorra_find_free`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_find_read(
    window: *const Window,
    row: usize,
    read: *mut *mut FoundRow,
) -> c_int {
    let (Some(window), Some(read)) = (window.as_ref(), read.as_mut()) else {
        return Status::NullArgument.code();
    };
    hand_over(window.found_row(row), read)
}

/// Releases a row. A null pointer is ignored.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_find_free(read: *mut FoundRow) {
    if !read.is_null() {
        drop(Box::from_raw(read));
    }
}

/// Whether the row is a page's name.
///
/// # Safety
///
/// See the module documentation. `heading` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_find_shape(read: *const FoundRow, heading: *mut bool) -> c_int {
    let (Some(read), Some(heading)) = (read.as_ref(), heading.as_mut()) else {
        return Status::NullArgument.code();
    };
    *heading = read.is_heading();
    Status::Ok.code()
}

/// A text of the row, `part` a `QUORRA_FIND_*`.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is null or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_find_text(
    read: *const FoundRow,
    part: u32,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(read) = read.as_ref() else {
        return Status::NullArgument.code();
    };
    match FindTextKind::from_code(part) {
        Some(part) => copy_out(read.text(part), out, cap, needed),
        None => Status::WrongKind.code(),
    }
}

/// The page goes to the find in this row and marks it. A row that is none does nothing.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_finds_choose(window: *mut Window, row: usize) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    window.finds_choose(row);
    Status::Ok.code()
}

/// The keyboard goes `by` finds on, and `row` is where it is then; `QUORRA_NO_ANSWER` in a list without a
/// find.
///
/// # Safety
///
/// See the module documentation. `row` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_finds_step(
    window: *mut Window,
    by: i32,
    row: *mut usize,
) -> c_int {
    let (Some(window), Some(row)) = (window.as_mut(), row.as_mut()) else {
        return Status::NullArgument.code();
    };
    match window.finds_step(by) {
        Some(at) => {
            *row = at;
            Status::Ok.code()
        }
        None => Status::NoAnswer.code(),
    }
}
