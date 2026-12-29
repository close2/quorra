//! The row of buttons, the bar of the task and the two fields, called from C (ADR 11173).
//!
//! The pointer contract and the one `unsafe` position are stated in [`super`] (ADR 2272).

use super::shared::{caller_array, copy_file_out, copy_out, owned_text};
use crate::status::Status;
use crate::tools::{self, FieldTextKind, ToolsKind, ToolsTextKind, WindowTools};
use crate::window::Window;
use core::ffi::{c_char, c_int};

/// How many places a list has, `list` a `QUORRA_TOOLS_*` and `task` the place of a task in the
/// choice, which the row and the foot do not read.
///
/// # Safety
///
/// See the module documentation. `count` points to one writable `size_t`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_tools_count(list: u32, task: u32, count: *mut usize) -> c_int {
    let Some(count) = count.as_mut() else {
        return Status::NullArgument.code();
    };
    let Some(list) = ToolsKind::from_code(list) else {
        return Status::WrongKind.code();
    };
    let Some(task) = tools::task(task) else {
        return Status::OutOfRange.code();
    };
    *count = tools::places(list, task).len();
    Status::Ok.code()
}

/// What stands at `index` of a list: `kind` a `QUORRA_PLACE_*`, and `row` the row of the menus a
/// command is, or the first of the submenu a menu button opens.
///
/// # Safety
///
/// See the module documentation. `kind` and `row` are null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_tools_place(
    list: u32,
    task: u32,
    index: usize,
    kind: *mut u32,
    row: *mut usize,
) -> c_int {
    let Some(list) = ToolsKind::from_code(list) else {
        return Status::WrongKind.code();
    };
    let place = tools::task(task).and_then(|task| tools::places(list, task).get(index).copied());
    let Some(place) = place else {
        return Status::OutOfRange.code();
    };
    let (holds, at) = tools::placed(place);
    if let Some(kind) = kind.as_mut() {
        *kind = holds as u32;
    }
    if let Some(row) = row.as_mut() {
        *row = at;
    }
    Status::Ok.code()
}

/// Which places of a list stay in sight in `room`, a byte of 0 or 1 for each, where the place at an
/// index is `widths[index]` wide and the button *more* takes `more`. `count` is the list's own.
///
/// # Safety
///
/// See the module documentation. `widths` is readable for `count` elements, and `shown` is null or
/// writable for `count` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_tools_fit(
    list: u32,
    task: u32,
    widths: *const i32,
    count: usize,
    room: i32,
    more: i32,
    shown: *mut u8,
) -> c_int {
    let Some(list) = ToolsKind::from_code(list) else {
        return Status::WrongKind.code();
    };
    let Some(places) = tools::task(task).map(|task| tools::places(list, task)) else {
        return Status::OutOfRange.code();
    };
    let widths = match caller_array(widths, count) {
        Ok(widths) => widths,
        Err(status) => return status.code(),
    };
    if widths.len() != places.len() || shown.is_null() {
        return if shown.is_null() {
            Status::NullArgument.code()
        } else {
            Status::OutOfRange.code()
        };
    }
    // What a place's width adds up to stays a number: a width is a distance on a screen.
    let widths: Vec<i32> = widths
        .iter()
        .map(|width| (*width).clamp(0, 1 << 16))
        .collect();
    let fitted = viewer_host::tools::fit(&places, &widths, room, more.clamp(0, 1 << 16));
    let fitted: Vec<u8> = fitted.into_iter().map(u8::from).collect();
    copy_file_out(&fitted, shown, count, core::ptr::null_mut())
}

/// The words of the tools that no window changes, `part` a `QUORRA_TOOLS_TEXT_*` and `index` the
/// place in its list, read for the names of the tasks and the sizes alone. `QUORRA_OUT_OF_RANGE`
/// past the end of one, which is how its length is found.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is null or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_tools_text(
    part: u32,
    index: usize,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(part) = ToolsTextKind::from_code(part) else {
        return Status::WrongKind.code();
    };
    match part.at(index) {
        Some(words) => copy_out(words, out, cap, needed),
        None => Status::OutOfRange.code(),
    }
}

/// Whether what the tools show is another thing than when this was last asked, `panel` stating
/// whether the caller shows the side panel. The calls that read it answer as this last looked.
///
/// # Safety
///
/// See the module documentation. `moved` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_tools_moved(
    window: *mut Window,
    panel: bool,
    moved: *mut bool,
) -> c_int {
    let (Some(window), Some(moved)) = (window.as_mut(), moved.as_mut()) else {
        return Status::NullArgument.code();
    };
    *moved = window.tools_moved(panel);
    Status::Ok.code()
}

/// The numbers of what the tools show. `QUORRA_NO_ANSWER` before [`quorra_window_tools_moved`].
///
/// # Safety
///
/// See the module documentation. `shown` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_tools_shown(
    window: *const Window,
    shown: *mut WindowTools,
) -> c_int {
    let (Some(window), Some(shown)) = (window.as_ref(), shown.as_mut()) else {
        return Status::NullArgument.code();
    };
    match &window.look {
        Some(look) => {
            *shown = tools::numbers(look);
            Status::Ok.code()
        }
        None => Status::NoAnswer.code(),
    }
}

/// What the fields show, `field` a `QUORRA_FIELD_*`.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is null or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_tools_text(
    window: *const Window,
    field: u32,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(window) = window.as_ref() else {
        return Status::NullArgument.code();
    };
    match FieldTextKind::from_code(field) {
        Some(field) => copy_out(window.field_text(field), out, cap, needed),
        None => Status::WrongKind.code(),
    }
}

/// A person chose the task at `task` of the choice, whose bar stands beneath the row from now on.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_choose_task(window: *mut Window, task: u32) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    match window.choose_task(task) {
        Ok(()) => Status::Ok.code(),
        Err(status) => status.code(),
    }
}

/// A person typed a page into its field: a number or the document's own name for it.
/// `QUORRA_NO_ANSWER` where there is none, with the reason owed as a sentence and read as
/// `QUORRA_FIELD_REFUSED`.
///
/// # Safety
///
/// See the module documentation. `typed` is NUL-terminated UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_type_page(
    window: *mut Window,
    typed: *const c_char,
) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    match owned_text(typed) {
        Ok(Some(typed)) if window.type_page(&typed) => Status::Ok.code(),
        Ok(Some(_)) => Status::NoAnswer.code(),
        Ok(None) => Status::NullArgument.code(),
        Err(()) => Status::NotUtf8.code(),
    }
}

/// The same for the size, typed or chosen from the list: per cent, or one of the list's words.
///
/// # Safety
///
/// See the module documentation. `typed` is NUL-terminated UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_type_size(
    window: *mut Window,
    typed: *const c_char,
) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    match owned_text(typed) {
        Ok(Some(typed)) if window.type_size(&typed) => Status::Ok.code(),
        Ok(Some(_)) => Status::NoAnswer.code(),
        Ok(None) => Status::NullArgument.code(),
        Err(()) => Status::NotUtf8.code(),
    }
}

/// The tool of the menus' row at `index` stays in the hand after each use: a double click on its
/// button.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_keep_tool(window: *mut Window, index: usize) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    match window.keep_tool(index) {
        Ok(()) => Status::Ok.code(),
        Err(status) => status.code(),
    }
}

/// Whatever tool is in the hand is put down.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_put_tool_down(window: *mut Window) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    window.put_tool_down();
    Status::Ok.code()
}
