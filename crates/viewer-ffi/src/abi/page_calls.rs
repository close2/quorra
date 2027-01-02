//! Choosing pages in a list of them, its grid and its pictures, called from C (ADRs 11705, 11747 and 11748).
//!
//! The pointer contract and the one `unsafe` position are stated in [`super`] (ADR 2272).

use super::shared::{caller_array, caller_array_fits, copy_items, copy_out, finite, hand_over};
use crate::answers::Miniature;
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

/// The same with Alt held, which takes the chosen pages along with an arrow (ADR 11749).
///
/// # Safety
///
/// See the module documentation. `came` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_page_key_alt(
    window: *mut Window,
    key: u32,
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
    *came = window.alt_key_in_the_pages(key.key(), Rows { across, down }) as u32;
    Status::Ok.code()
}

/// The chosen pages are dragged, and would stand beside `page`, `behind` it or before it, if they were let go
/// now: `*many` of them.
///
/// # Safety
///
/// See the module documentation. `many` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_pages_drag(
    window: *mut Window,
    page: usize,
    behind: bool,
    many: *mut usize,
) -> c_int {
    let (Some(window), Some(many)) = (window.as_mut(), many.as_mut()) else {
        return Status::NullArgument.code();
    };
    *many = window.drag_the_pages(page, behind);
    Status::Ok.code()
}

/// How far the list, `height` high, scrolls on with pages held at `y` of it: less than nothing is up.
///
/// # Safety
///
/// See the module documentation. `by` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_pages_edge_scroll(y: f32, height: f32, by: *mut f32) -> c_int {
    let Some(by) = by.as_mut() else {
        return Status::NullArgument.code();
    };
    if !finite(&[y, height]) {
        return Status::OutOfRange.code();
    }
    *by = viewer_host::page_choice::edge_scroll(y, height);
    Status::Ok.code()
}

/// Whether `page` is cut and waits to be pasted.
///
/// # Safety
///
/// See the module documentation. `cut` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_page_is_cut(
    window: *const Window,
    page: usize,
    cut: *mut bool,
) -> c_int {
    let (Some(window), Some(cut)) = (window.as_ref(), cut.as_mut()) else {
        return Status::NullArgument.code();
    };
    answer(window.page_is_cut(page).map(|is| *cut = is))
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

/// The button went down on `page` for the second time at once, with these keys held. `*goes` where that closed
/// the grid and the page is shown.
///
/// # Safety
///
/// See the module documentation. `goes` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_page_press_twice(
    window: *mut Window,
    page: usize,
    shift: bool,
    ctrl: bool,
    goes: *mut bool,
) -> c_int {
    let (Some(window), Some(goes)) = (window.as_mut(), goes.as_mut()) else {
        return Status::NullArgument.code();
    };
    match window.press_a_page_twice(page, shift, ctrl) {
        Ok(is) => {
            *goes = is;
            Status::Ok.code()
        }
        Err(status) => status.code(),
    }
}

/// Whether the list of pages has the document's place, and how long the longer side of a page in it is now, in
/// logical pixels.
///
/// # Safety
///
/// See the module documentation. `open` and `side` are null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_grid(
    window: *const Window,
    open: *mut bool,
    side: *mut f32,
) -> c_int {
    let Some(window) = window.as_ref() else {
        return Status::NullArgument.code();
    };
    let (is_open, long) = window.grid();
    if let Some(open) = open.as_mut() {
        *open = is_open;
    }
    if let Some(side) = side.as_mut() {
        *side = long;
    }
    Status::Ok.code()
}

/// The list of pages has the document's place from now on, or the page has.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_grid_give(window: *mut Window, open: bool) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    window.give_the_grid(open);
    Status::Ok.code()
}

/// The pages of the grid are `side` logical pixels large from now on, and no smaller or larger than its slider
/// goes.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_grid_size(window: *mut Window, side: f32) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    if !finite(&[side]) {
        return Status::OutOfRange.code();
    }
    window.size_the_grid(side);
    Status::Ok.code()
}

/// What the slider of the grid is called, for its tip and for a screen reader.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_grid_size_name(
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    copy_out(
        viewer_host::page_grid::SIZE_OF_THE_PICTURES,
        out,
        cap,
        needed,
    )
}

/// The `count` pages from `first` on are in sight, on a screen with `scale` pixels to a logical one. `pages`
/// receives those of them of which there is another picture than was, `many` how many, and `again` after how
/// many milliseconds to call this again though nothing was scrolled, 0 for not at all.
///
/// # Safety
///
/// See the module documentation. `pages` is writable for `count` elements, or null where `count` is zero;
/// `many` and `again` are writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_pages_in_sight(
    window: *mut Window,
    first: usize,
    count: usize,
    scale: f32,
    pages: *mut usize,
    many: *mut usize,
    again: *mut u32,
) -> c_int {
    let (Some(window), Some(many), Some(again)) = (window.as_mut(), many.as_mut(), again.as_mut())
    else {
        return Status::NullArgument.code();
    };
    if pages.is_null() && count != 0 {
        return Status::NullArgument.code();
    }
    if !caller_array_fits::<usize>(count) {
        return Status::OutOfRange.code();
    }
    if !finite(&[scale]) {
        return Status::OutOfRange.code();
    }
    let (came, wait) = window.pages_in_sight(first, count, scale);
    *again = wait.map_or(0, |wait| {
        u32::try_from(wait.as_millis()).unwrap_or(u32::MAX)
    });
    // Each is one of the `count` in sight, and named once.
    copy_items(&came, pages, count, many);
    Status::Ok.code()
}

/// The small picture of `page` as it is now, as
/// [`quorra_thumbnail_read`](super::quorra_thumbnail_read) hands one over and released with
/// [`quorra_thumbnail_free`](super::quorra_thumbnail_free). `QUORRA_NO_ANSWER` while there is none.
///
/// # Safety
///
/// See the module documentation. `picture` receives an owning handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_page_picture(
    window: *const Window,
    page: usize,
    picture: *mut *mut Miniature,
) -> c_int {
    let (Some(window), Some(picture)) = (window.as_ref(), picture.as_mut()) else {
        return Status::NullArgument.code();
    };
    hand_over(window.page_picture(page), picture)
}
