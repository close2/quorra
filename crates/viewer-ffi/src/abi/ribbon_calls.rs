//! The ribbon called from C (ADR 11204).
//!
//! The pointer contract and the one `unsafe` position are stated in [`super`] (ADR 2272).

use super::shared::{caller_array, copy_file_out, copy_out};
use crate::ribbon::{self, RibbonKind, RibbonState, RibbonStep, RibbonTextKind};
use crate::status::Status;
use crate::window::Window;
use core::ffi::{c_char, c_int};

/// How many places a list has, `list` a `QUORRA_RIBBON_*`, `tab` and `group` the group it is of,
/// which the line and the *File* menu do not read.
///
/// # Safety
///
/// See the module documentation. `count` points to one writable `size_t`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_ribbon_count(
    list: u32,
    tab: u32,
    group: usize,
    count: *mut usize,
) -> c_int {
    let Some(count) = count.as_mut() else {
        return Status::NullArgument.code();
    };
    let Some(list) = RibbonKind::from_code(list) else {
        return Status::WrongKind.code();
    };
    let Some(places) = ribbon::places(list, tab, group) else {
        return Status::OutOfRange.code();
    };
    *count = places.len();
    Status::Ok.code()
}

/// What stands at `index` of a list, answered as `quorra_tools_place` does.
///
/// # Safety
///
/// See the module documentation. `kind` and `row` are null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_ribbon_place(
    list: u32,
    tab: u32,
    group: usize,
    index: usize,
    kind: *mut u32,
    row: *mut usize,
) -> c_int {
    let Some(list) = RibbonKind::from_code(list) else {
        return Status::WrongKind.code();
    };
    let place = ribbon::places(list, tab, group).and_then(|places| places.get(index).copied());
    let Some((holds, at)) = place else {
        return Status::OutOfRange.code();
    };
    if let Some(kind) = kind.as_mut() {
        *kind = holds as u32;
    }
    if let Some(row) = row.as_mut() {
        *row = at;
    }
    Status::Ok.code()
}

/// The words of the ribbon, `part` a `QUORRA_RIBBON_TEXT_*`. `QUORRA_OUT_OF_RANGE` past the last tab
/// or the last group of one, which is how their number is found.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is null or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_ribbon_text(
    part: u32,
    tab: u32,
    group: usize,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(part) = RibbonTextKind::from_code(part) else {
        return Status::WrongKind.code();
    };
    match part.at(tab, group) {
        Some(words) => copy_out(&words, out, cap, needed),
        None => Status::OutOfRange.code(),
    }
}

/// The letter at `index` among those of `tab`, a character of ASCII, with what it reaches: a
/// `QUORRA_REACH_*` and the row, or the group's place. `QUORRA_OUT_OF_RANGE` ends them.
///
/// # Safety
///
/// See the module documentation. `letter`, `reach` and `about` are null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_ribbon_letter(
    tab: u32,
    index: usize,
    letter: *mut u32,
    reach: *mut u32,
    about: *mut usize,
) -> c_int {
    let Some((given, kind, at)) = ribbon::letter(tab, index) else {
        return Status::OutOfRange.code();
    };
    if let Some(letter) = letter.as_mut() {
        *letter = u32::from(given);
    }
    if let Some(reach) = reach.as_mut() {
        *reach = kind as u32;
    }
    if let Some(about) = about.as_mut() {
        *about = at;
    }
    Status::Ok.code()
}

/// The `QUORRA_SHAPE_*` of each of `groups` groups in `room`, where `widths` holds three for each: as
/// large, as small, as one button; and the button *more* takes `more`.
///
/// # Safety
///
/// See the module documentation. `widths` is readable for three times `groups` elements, and
/// `shapes` is null or writable for `groups` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_ribbon_fit(
    widths: *const i32,
    groups: usize,
    room: i32,
    more: i32,
    shapes: *mut u8,
) -> c_int {
    let Some(count) = groups.checked_mul(3) else {
        return Status::OutOfRange.code();
    };
    let widths = match caller_array(widths, count) {
        Ok(widths) => widths,
        Err(status) => return status.code(),
    };
    if shapes.is_null() {
        return Status::NullArgument.code();
    }
    let fitted = ribbon::fit(widths, room, more);
    copy_file_out(&fitted, shapes, groups, core::ptr::null_mut())
}

/// Which places of the line stay in `room`, a byte of 0 or 1 for each, where the place at an index is
/// `widths[index]` wide; and in `*one` whether the tabs are one button, `one_tab` wide.
///
/// # Safety
///
/// See the module documentation. `widths` is readable for `count` elements, `one` is writable, and
/// `stays` is null or writable for `count` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_ribbon_fit_line(
    widths: *const i32,
    count: usize,
    one_tab: i32,
    room: i32,
    one: *mut bool,
    stays: *mut u8,
) -> c_int {
    let widths = match caller_array(widths, count) {
        Ok(widths) => widths,
        Err(status) => return status.code(),
    };
    let Some(one) = one.as_mut() else {
        return Status::NullArgument.code();
    };
    if stays.is_null() {
        return Status::NullArgument.code();
    }
    let (alone, stay) = ribbon::fit_line(widths, one_tab, room);
    if stay.len() != count {
        return Status::OutOfRange.code();
    }
    *one = alone;
    copy_file_out(&stay, stays, count, core::ptr::null_mut())
}

/// Which form the tools have and how the ribbon stands; for a null `window`, how one without a
/// document begins.
///
/// # Safety
///
/// See the module documentation. `ribbon` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_ribbon(
    window: *const Window,
    ribbon: *mut RibbonState,
) -> c_int {
    let Some(ribbon) = ribbon.as_mut() else {
        return Status::NullArgument.code();
    };
    *ribbon = match window.as_ref() {
        Some(window) => window.ribbon(),
        None => RibbonState::of(RibbonState::first()),
    };
    Status::Ok.code()
}

/// The ribbon takes a step, a `QUORRA_STEP_*`, `tab` the tab it is about where it is about one, and
/// `*ribbon` is how it stands after it. A null `window` has none of its own: the step is taken from
/// `*ribbon`, which `QUORRA_STEP_BEGIN` gives to a window.
///
/// # Safety
///
/// See the module documentation. `ribbon` is readable and writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_ribbon_step(
    window: *mut Window,
    ribbon: *mut RibbonState,
    step: u32,
    tab: u32,
) -> c_int {
    let Some(ribbon) = ribbon.as_mut() else {
        return Status::NullArgument.code();
    };
    let Some(step) = RibbonStep::from_code(step) else {
        return Status::WrongKind.code();
    };
    let taken = match window.as_mut() {
        Some(window) => window
            .step_the_ribbon(*ribbon, step, tab)
            .map(|()| window.ribbon()),
        None => ribbon::without_a_window(*ribbon, step, tab),
    };
    match taken {
        Ok(after) => {
            *ribbon = after;
            Status::Ok.code()
        }
        Err(status) => status.code(),
    }
}
