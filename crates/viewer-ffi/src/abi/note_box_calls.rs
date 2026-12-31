//! The box of a note and the bar at the marked words, called from C (ADR 11421).
//!
//! The pointer contract and the one `unsafe` position are stated in [`super`] (ADR 2272).

use super::shared::{copy_out, hand_over, owned_text};
use crate::status::Status;
use crate::window::{BoxButtonKind, BoxTextKind, NoteBox, Owing, Window};
use core::ffi::{c_char, c_int};

fn answered(done: Result<(), Status>) -> c_int {
    done.err().unwrap_or(Status::Ok).code()
}

/// A place written into the caller's two numbers, or why there is none.
fn placed(place: Result<(f32, f32), Status>, x: &mut f32, y: &mut f32) -> c_int {
    answered(place.map(|at| (*x, *y) = at))
}

/// What becomes of the bar at the marked words, a `QUORRA_MARKED_BAR_*`; `QUORRA_WRONG_KIND` for another
/// record.
///
/// # Safety
///
/// See the module documentation. `becomes` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_owed_marked_bar(
    owed: *const Owing,
    index: usize,
    becomes: *mut u32,
) -> c_int {
    let (Some(owed), Some(becomes)) = (owed.as_ref(), becomes.as_mut()) else {
        return Status::NullArgument.code();
    };
    answered(owed.marked_bar(index).map(|kind| *becomes = kind as u32))
}

/// The box of a note as it is now; `QUORRA_NO_ANSWER` while none is up.
///
/// # Safety
///
/// See the module documentation. `read` receives an owning handle to be freed with
/// [`quorra_note_box_free`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_note_box_read(
    window: *const Window,
    read: *mut *mut NoteBox,
) -> c_int {
    let (Some(window), Some(read)) = (window.as_ref(), read.as_mut()) else {
        return Status::NullArgument.code();
    };
    hand_over(window.note_box().ok_or(Status::NoAnswer), read)
}

/// Releases the box. A null pointer is ignored.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_note_box_free(read: *mut NoteBox) {
    if !read.is_null() {
        drop(Box::from_raw(read));
    }
}

/// Which field the box has, a `QUORRA_BOX_FIELD_*`, and how many answers and buttons.
///
/// # Safety
///
/// See the module documentation. `field`, `answers` and `buttons` are null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_note_box_shape(
    read: *const NoteBox,
    field: *mut u32,
    answers: *mut usize,
    buttons: *mut usize,
) -> c_int {
    let Some(read) = read.as_ref() else {
        return Status::NullArgument.code();
    };
    if let Some(field) = field.as_mut() {
        *field = read.field();
    }
    if let Some(answers) = answers.as_mut() {
        *answers = read.answers();
    }
    if let Some(buttons) = buttons.as_mut() {
        *buttons = read.buttons();
    }
    Status::Ok.code()
}

/// A text of the box, `part` a `QUORRA_BOX_*`; `index` is read for an answer's and a button's.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is null or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_note_box_text(
    read: *const NoteBox,
    part: u32,
    index: usize,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(read) = read.as_ref() else {
        return Status::NullArgument.code();
    };
    let Some(part) = BoxTextKind::from_code(part) else {
        return Status::WrongKind.code();
    };
    match read.text(part, index) {
        Ok(text) => copy_out(&text, out, cap, needed),
        Err(status) => status.code(),
    }
}

/// How far an answer stands in from the comment, 0 for an answer to the comment itself.
///
/// # Safety
///
/// See the module documentation. `depth` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_note_box_depth(
    read: *const NoteBox,
    index: usize,
    depth: *mut usize,
) -> c_int {
    let (Some(read), Some(depth)) = (read.as_ref(), depth.as_mut()) else {
        return Status::NullArgument.code();
    };
    answered(read.depth(index).map(|far| *depth = far))
}

/// A button of the box: which, a `QUORRA_BOX_BUTTON_*`, whether it can do something now, whether it is a
/// tick, and whether that is on.
///
/// # Safety
///
/// See the module documentation. `which` is writable; `enabled`, `ticks` and `on` are null or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_note_box_button(
    read: *const NoteBox,
    index: usize,
    which: *mut u32,
    enabled: *mut bool,
    ticks: *mut bool,
    on: *mut bool,
) -> c_int {
    let (Some(read), Some(which)) = (read.as_ref(), which.as_mut()) else {
        return Status::NullArgument.code();
    };
    match read.button(index) {
        Ok((kind, can, tick)) => {
            *which = kind as u32;
            if let Some(enabled) = enabled.as_mut() {
                *enabled = can;
            }
            if let Some(ticks) = ticks.as_mut() {
                *ticks = tick.is_some();
            }
            if let Some(on) = on.as_mut() {
                *on = tick == Some(true);
            }
            Status::Ok.code()
        }
        Err(status) => status.code(),
    }
}

/// Whether two are the same box in the same stage saying the same, the field's text left out; false for a
/// null pointer.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_note_box_stands_as(
    read: *const NoteBox,
    other: *const NoteBox,
) -> bool {
    match (read.as_ref(), other.as_ref()) {
        (Some(read), Some(other)) => read.stands_as(other),
        _ => false,
    }
}

/// Where a box of this size stands in `room`, the left, the top, the width and the height of the part of the
/// page nothing of the caller's lies over; device pixels of the viewport throughout. `QUORRA_NO_ANSWER`
/// while no box is up.
///
/// # Safety
///
/// See the module documentation. `room` is readable for four numbers, `x` and `y` are writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_note_box_place(
    window: *const Window,
    wide: f32,
    tall: f32,
    room: *const f32,
    x: *mut f32,
    y: *mut f32,
) -> c_int {
    let (Some(window), Some(room), Some(x), Some(y)) = (
        window.as_ref(),
        room.cast::<[f32; 4]>().as_ref(),
        x.as_mut(),
        y.as_mut(),
    ) else {
        return Status::NullArgument.code();
    };
    placed(window.note_box_place((wide, tall), (*room).into()), x, y)
}

/// The box's field says this now, told after every key.
///
/// # Safety
///
/// See the module documentation. `text` is a string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_note_box_typed(
    window: *mut Window,
    text: *const c_char,
) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    match owned_text(text) {
        Ok(Some(text)) => {
            window.note_box_typed(&text);
            Status::Ok.code()
        }
        Ok(None) => Status::NullArgument.code(),
        Err(()) => Status::NotUtf8.code(),
    }
}

/// A button of the box was pressed, a `QUORRA_BOX_BUTTON_*`.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_note_box_press(window: *mut Window, which: u32) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    let Some(which) = BoxButtonKind::from_code(which) else {
        return Status::WrongKind.code();
    };
    window.note_box_press(which);
    Status::Ok.code()
}

/// Escape in the box: an answer that is being written is left first, then the box, and nothing is written.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_note_box_leave(window: *mut Window) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    window.note_box_leave();
    Status::Ok.code()
}

/// The window of a comment was pressed, named by its popup: the box comes in its place.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_open_note(
    window: *mut Window,
    number: u32,
    generation: u16,
) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    window.open_note(pdf_syntax::ObjectId::new(number, generation));
    Status::Ok.code()
}

/// How many commands the bar at the marked words has now.
///
/// # Safety
///
/// See the module documentation. `count` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_marked_bar_count(
    window: *const Window,
    count: *mut usize,
) -> c_int {
    let (Some(window), Some(count)) = (window.as_ref(), count.as_mut()) else {
        return Status::NullArgument.code();
    };
    *count = window.marked_bar().0.len();
    Status::Ok.code()
}

/// The row of the menus a command of the bar is.
///
/// # Safety
///
/// See the module documentation. `row` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_marked_bar_line(
    window: *const Window,
    index: usize,
    row: *mut usize,
) -> c_int {
    let (Some(window), Some(row)) = (window.as_ref(), row.as_mut()) else {
        return Status::NullArgument.code();
    };
    let line = window.marked_bar().0.get(index).copied();
    answered(line.ok_or(Status::OutOfRange).map(|line| *row = line))
}

/// What a screen reader calls the bar.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is null or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_marked_bar_name(
    window: *const Window,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(window) = window.as_ref() else {
        return Status::NullArgument.code();
    };
    copy_out(window.marked_bar().1, out, cap, needed)
}

/// Where a bar of this size stands beside what was marked, as [`quorra_window_note_box_place`] says a box's.
/// `QUORRA_NO_ANSWER` where it would have to cover a marked word, and then it is not shown.
///
/// # Safety
///
/// See the module documentation. `room` is readable for four numbers, `x` and `y` are writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_marked_bar_place(
    window: *mut Window,
    wide: f32,
    tall: f32,
    room: *const f32,
    x: *mut f32,
    y: *mut f32,
) -> c_int {
    let (Some(window), Some(room), Some(x), Some(y)) = (
        window.as_mut(),
        room.cast::<[f32; 4]>().as_ref(),
        x.as_mut(),
        y.as_mut(),
    ) else {
        return Status::NullArgument.code();
    };
    placed(window.marked_bar_place((wide, tall), (*room).into()), x, y)
}

/// Escape in the bar: it goes.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_marked_bar_leave(window: *mut Window) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    window.marked_bar_leave();
    Status::Ok.code()
}
