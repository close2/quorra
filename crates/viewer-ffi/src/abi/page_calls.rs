//! Choosing pages in a list of them, called from C (ADR 11705).
//!
//! The pointer contract and the one `unsafe` position are stated in [`super`] (ADR 2272).

use super::shared::{caller_array, copy_out};
use crate::status::Status;
use crate::window::Window;
use core::ffi::{c_char, c_int};
use viewer_host::page_choice::Rows;

fn answer(done: Result<(), Status>) -> c_int {
    done.err().unwrap_or(Status::Ok).code()
}

/// The button went down on `page` with these keys held.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_page_press(
    window: *mut Window,
    page: usize,
    shift: bool,
    ctrl: bool,
) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    answer(window.press_a_page(page, shift, ctrl))
}

/// It came up; `dragged` where it had moved away meanwhile.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_page_release(window: *mut Window, dragged: bool) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    window.release_the_page(dragged);
    Status::Ok.code()
}

/// A rectangle touches the `count` pages at `pages` now, and is finished where it `ends`.
///
/// # Safety
///
/// See the module documentation. `pages` is readable for `count` elements, or null where `count` is zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_pages_round(
    window: *mut Window,
    pages: *const usize,
    count: usize,
    shift: bool,
    ctrl: bool,
    ends: bool,
) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    answer(
        caller_array(pages, count)
            .and_then(|pages| window.round_the_pages(pages, shift, ctrl, ends)),
    )
}

/// `key`, a `QUORRA_KEY_*`, went down in the list, whose pages stand `across` beside one another with `down`
/// whole rows in sight. `*came` is one of `QUORRA_CAME_*`.
///
/// # Safety
///
/// See the module documentation. `came` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_page_key(
    window: *mut Window,
    key: u32,
    shift: bool,
    ctrl: bool,
    across: usize,
    down: usize,
    came: *mut u32,
) -> c_int {
    let (Some(window), Some(came)) = (window.as_mut(), came.as_mut()) else {
        return Status::NullArgument.code();
    };
    let Some(key) = crate::keyboard::KeyKind::from_code(key) else {
        return Status::WrongKind.code();
    };
    *came = window.key_in_the_pages(key.key(), shift, ctrl, Rows { across, down }) as u32;
    Status::Ok.code()
}

/// The list came on the screen, or went from it.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_pages_seen(window: *mut Window, seen: bool) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    window.pages_seen(seen);
    Status::Ok.code()
}

/// Whether `page` is chosen.
///
/// # Safety
///
/// See the module documentation. `chosen` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_page_is_chosen(
    window: *const Window,
    page: usize,
    chosen: *mut bool,
) -> c_int {
    let (Some(window), Some(chosen)) = (window.as_ref(), chosen.as_mut()) else {
        return Status::NullArgument.code();
    };
    match window.page_is_chosen(page) {
        Ok(is) => {
            *chosen = is;
            Status::Ok.code()
        }
        Err(status) => status.code(),
    }
}

/// How many pages are chosen, the page the keyboard is on, and a number that is another one whenever
/// what is to be drawn of the choice is. `QUORRA_NO_ANSWER` where there is no page.
///
/// # Safety
///
/// See the module documentation. The three are null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_pages_chosen(
    window: *mut Window,
    count: *mut usize,
    at: *mut usize,
    times: *mut u64,
) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    let chosen = window.pages_chosen();
    let Some(on) = chosen.at else {
        return Status::NoAnswer.code();
    };
    if let Some(count) = count.as_mut() {
        *count = chosen.count;
    }
    if let Some(at) = at.as_mut() {
        *at = on;
    }
    if let Some(times) = times.as_mut() {
        *times = chosen.times;
    }
    Status::Ok.code()
}

/// What stands under the list: how many of the pages are chosen. `QUORRA_NO_ANSWER` where that is one or none.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_pages_say(
    window: *const Window,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(window) = window.as_ref() else {
        return Status::NullArgument.code();
    };
    match window.pages_say() {
        Some(says) => copy_out(&says, out, cap, needed),
        None => Status::NoAnswer.code(),
    }
}
