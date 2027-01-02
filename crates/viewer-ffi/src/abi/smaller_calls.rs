//! *Make Smaller…* and the three steps of an archive copy, called from C (ADRs 11588, 11667).
//!
//! The pointer contract and the one `unsafe` position are stated in [`super`] (ADR 2272).

use super::shared::{copy_file_out, copy_out, hand_over, owned_text};
use crate::status::Status;
use crate::window::{Smaller, SmallerTextKind, Window};
use core::ffi::{c_char, c_int};

fn answered(done: Result<(), Status>) -> c_int {
    done.err().unwrap_or(Status::Ok).code()
}

/// `QUORRA_ACT_MAKE_SMALLER`'s answer: the dialogue is put up over the document in front.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_smaller_open(window: *mut Window) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    window.smaller_open();
    Status::Ok.code()
}

/// The three steps of an archive copy put up over the document in front, in the same dialogue.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_archive_steps_open(window: *mut Window) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    window.archive_steps_open();
    Status::Ok.code()
}

/// Whether the button that goes on asks for the place, and not for the next step.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_smaller_asks_where(read: *const Smaller, asks: *mut bool) -> c_int {
    let (Some(read), Some(asks)) = (read.as_ref(), asks.as_mut()) else {
        return Status::NullArgument.code();
    };
    *asks = read.asks_where();
    Status::Ok.code()
}

/// Which row has the keyboard first, by its `id`.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_smaller_first(read: *const Smaller, id: *mut u32) -> c_int {
    let (Some(read), Some(id)) = (read.as_ref(), id.as_mut()) else {
        return Status::NullArgument.code();
    };
    *id = read.first();
    Status::Ok.code()
}

/// The dialogue as it is now.
///
/// # Safety
///
/// See the module documentation. `read` receives an owning handle to be freed with
/// [`quorra_smaller_free`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_smaller_read(
    window: *const Window,
    read: *mut *mut Smaller,
) -> c_int {
    let (Some(window), Some(read)) = (window.as_ref(), read.as_mut()) else {
        return Status::NullArgument.code();
    };
    hand_over(window.smaller(), read)
}

/// Releases what was read. A null pointer is ignored.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_smaller_free(read: *mut Smaller) {
    if !read.is_null() {
        drop(Box::from_raw(read));
    }
}

/// How many rows there are, whether there is a file to save, and whether something is being worked out.
///
/// # Safety
///
/// See the module documentation. `rows`, `good` and `works` are null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_smaller_stands(
    read: *const Smaller,
    rows: *mut usize,
    good: *mut bool,
    works: *mut bool,
) -> c_int {
    let Some(read) = read.as_ref() else {
        return Status::NullArgument.code();
    };
    let (ready, working) = read.stands();
    if let Some(rows) = rows.as_mut() {
        *rows = read.len();
    }
    if let Some(good) = good.as_mut() {
        *good = ready;
    }
    if let Some(works) = works.as_mut() {
        *works = working;
    }
    Status::Ok.code()
}

/// What the row at `row` is.
///
/// # Safety
///
/// See the module documentation. `id`, `kind`, `on`, `of` and `slices` are null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_smaller_row(
    read: *const Smaller,
    row: usize,
    id: *mut u32,
    kind: *mut u32,
    on: *mut bool,
    of: *mut u32,
    slices: *mut usize,
) -> c_int {
    let Some(read) = read.as_ref() else {
        return Status::NullArgument.code();
    };
    let stands = match read.row(row) {
        Ok(stands) => stands,
        Err(status) => return status.code(),
    };
    if let Some(id) = id.as_mut() {
        *id = stands.id;
    }
    if let Some(kind) = kind.as_mut() {
        *kind = stands.kind;
    }
    if let Some(on) = on.as_mut() {
        *on = stands.on;
    }
    if let Some(of) = of.as_mut() {
        *of = stands.of;
    }
    if let Some(slices) = slices.as_mut() {
        *slices = stands.slices;
    }
    Status::Ok.code()
}

/// One part of the bar, or the colour of a share: how `wide` it is, of a thousand, and its `colour`,
/// `0xRRGGBB`.
///
/// # Safety
///
/// See the module documentation. `wide` and `colour` are null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_smaller_slice(
    read: *const Smaller,
    row: usize,
    at: usize,
    wide: *mut u32,
    colour: *mut u32,
) -> c_int {
    let Some(read) = read.as_ref() else {
        return Status::NullArgument.code();
    };
    match read.slice(row, at) {
        Ok((across, shade)) => {
            if let Some(wide) = wide.as_mut() {
                *wide = across;
            }
            if let Some(colour) = colour.as_mut() {
                *colour = shade;
            }
            Status::Ok.code()
        }
        Err(status) => status.code(),
    }
}

/// The words of `part`, a `QUORRA_SMALLER_*`; `row` is read for those that are a row's.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is null or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_smaller_text(
    read: *const Smaller,
    part: u32,
    row: usize,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(read) = read.as_ref() else {
        return Status::NullArgument.code();
    };
    let Some(part) = SmallerTextKind::from_code(part) else {
        return Status::WrongKind.code();
    };
    match read.text(part, row) {
        Ok(words) => copy_out(&words, out, cap, needed),
        Err(status) => status.code(),
    }
}

/// A person pressed the row whose number is `id`, or set it.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_smaller_press(window: *mut Window, id: u32) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    answered(window.smaller_pressed(id))
}

/// `typed` stands in the line of the row whose number is `id`. A null pointer is an empty line.
///
/// # Safety
///
/// See the module documentation. `typed` is null or NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_smaller_type(
    window: *mut Window,
    id: u32,
    typed: *const c_char,
) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    let Ok(typed) = owned_text(typed) else {
        return Status::NotUtf8.code();
    };
    answered(window.smaller_typed(id, typed.unwrap_or_default()))
}

/// What is being worked out is not wanted.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_smaller_stop(window: *mut Window) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    answered(window.smaller_stopped())
}

/// The person closed the dialogue.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_smaller_close(window: *mut Window) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    window.smaller_closed();
    Status::Ok.code()
}

/// The file that is chosen is to be saved: `quorra_window_copy_name` and `quorra_window_save_copy` are then
/// about it.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_smaller_goes(window: *mut Window) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    answered(window.smaller_goes())
}

/// The page a row shows, as it is in sight: which drawing it is, its size in dots, and the dots.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_smaller_picture(
    read: *const Smaller,
    row: usize,
    drawing: *mut u64,
    width: *mut u32,
    height: *mut u32,
    out: *mut u8,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let (Some(read), Some(drawing), Some(width), Some(height)) = (
        read.as_ref(),
        drawing.as_mut(),
        width.as_mut(),
        height.as_mut(),
    ) else {
        return Status::NullArgument.code();
    };
    match read.picture(row) {
        Ok((number, wide, high, dots)) => {
            (*drawing, *width, *height) = (number, wide, high);
            copy_file_out(dots, out, cap, needed)
        }
        Err(status) => status.code(),
    }
}

/// The space bar or the pointer went down on the page a row shows, or was let go.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_smaller_hold(
    window: *mut Window,
    id: u32,
    held: bool,
) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    answered(window.smaller_held(id, held))
}

/// Escape: back from a page that is looked at to the rows, where one is.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_smaller_back(window: *mut Window, went: *mut bool) -> c_int {
    let (Some(window), Some(went)) = (window.as_mut(), went.as_mut()) else {
        return Status::NullArgument.code();
    };
    match window.smaller_back() {
        Ok(back) => {
            *went = back;
            Status::Ok.code()
        }
        Err(status) => status.code(),
    }
}
