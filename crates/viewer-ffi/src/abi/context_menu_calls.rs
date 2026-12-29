//! The menu under the pointer, called from C (ADR 11232).
//!
//! The pointer contract and the one `unsafe` position are stated in [`super`] (ADR 2272).

use super::shared::copy_out;
use crate::status::Status;
use crate::window::{AskedKind, Window};
use core::ffi::{c_char, c_int};

/// Opens the menu a person asked for, a `QUORRA_ASKED_*`, in place of one that is open. `x` and `y`,
/// device pixels of the viewport, are read for a point and `tab` for a tab.
///
/// # Safety
///
/// See the module documentation. `groups` and `pictured` are null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_context_menu(
    window: *mut Window,
    asked: u32,
    x: f32,
    y: f32,
    tab: usize,
    groups: *mut usize,
    pictured: *mut usize,
) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    let Some(asked) = AskedKind::from_code(asked) else {
        return Status::WrongKind.code();
    };
    match window.open_the_menu(asked.asked((x, y), tab)) {
        Ok((all, as_pictures)) => {
            if let Some(groups) = groups.as_mut() {
                *groups = all;
            }
            if let Some(pictured) = pictured.as_mut() {
                *pictured = as_pictures;
            }
            Status::Ok.code()
        }
        Err(status) => status.code(),
    }
}

/// How many lines a group of the open menu has.
///
/// # Safety
///
/// See the module documentation. `count` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_context_menu_count(
    window: *const Window,
    group: usize,
    count: *mut usize,
) -> c_int {
    let (Some(window), Some(count)) = (window.as_ref(), count.as_mut()) else {
        return Status::NullArgument.code();
    };
    match window.menu_lines(group) {
        Ok(lines) => {
            *count = lines.len();
            Status::Ok.code()
        }
        Err(status) => status.code(),
    }
}

/// The row of the menus a line of the open menu is.
///
/// # Safety
///
/// See the module documentation. `row` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_context_menu_line(
    window: *const Window,
    group: usize,
    index: usize,
    row: *mut usize,
) -> c_int {
    let (Some(window), Some(row)) = (window.as_ref(), row.as_mut()) else {
        return Status::NullArgument.code();
    };
    let line = window
        .menu_lines(group)
        .and_then(|lines| lines.get(index).copied().ok_or(Status::OutOfRange));
    match line {
        Ok(line) => {
            *row = line;
            Status::Ok.code()
        }
        Err(status) => status.code(),
    }
}

/// What a screen reader calls the open menu.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is null or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_context_menu_name(
    window: *const Window,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(window) = window.as_ref() else {
        return Status::NullArgument.code();
    };
    match window.menu_open() {
        Ok(opened) => copy_out(opened.offer.thing.name(), out, cap, needed),
        Err(status) => status.code(),
    }
}

/// The quadrilateral the open menu stands beside, `quad` eight numbers in device pixels of the
/// viewport; `QUORRA_NO_ANSWER` for one opened at a point, or with the keyboard on nothing.
///
/// # Safety
///
/// See the module documentation. `quad` is writable for eight numbers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_context_menu_beside(
    window: *const Window,
    quad: *mut f32,
) -> c_int {
    let (Some(window), Some(quad)) = (window.as_ref(), quad.cast::<[f32; 8]>().as_mut()) else {
        return Status::NullArgument.code();
    };
    match window.menu_open().map(|opened| opened.beside) {
        Ok(Some(beside)) => {
            *quad = beside;
            Status::Ok.code()
        }
        Ok(None) => Status::NoAnswer.code(),
        Err(status) => status.code(),
    }
}

/// The line of the row at `row` was chosen in the open menu, which is over with that. `act` and `by` are
/// [`super::quorra_window_press`]'s.
///
/// # Safety
///
/// See the module documentation. `act` is writable and `by` null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_context_menu_choose(
    window: *mut Window,
    row: usize,
    act: *mut u32,
    by: *mut f32,
) -> c_int {
    let (Some(window), Some(act)) = (window.as_mut(), act.as_mut()) else {
        return Status::NullArgument.code();
    };
    match window.choose_in_the_menu(row) {
        Ok((kind, distance)) => {
            *act = kind.code();
            if let Some(by) = by.as_mut() {
                *by = distance;
            }
            Status::Ok.code()
        }
        Err(status) => status.code(),
    }
}

/// The words that are looked for now, which the find bar shows when `QUORRA_ACT_FIND` came from the menu
/// at marked words.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is null or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_find_needle(
    window: *const Window,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(window) = window.as_ref() else {
        return Status::NullArgument.code();
    };
    copy_out(window.needle(), out, cap, needed)
}
