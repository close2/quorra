//! What an assistive technology is told of the pages in a window, called from C (ADR 11634).
//!
//! The pointer contract and the one `unsafe` position are stated in [`super`] (ADR 2272).

use super::shared::{copy_items, copy_out, hand_over};
use crate::status::Status;
use crate::window::{
    Accessible, AccessibleActKind, AccessibleElement, AccessibleTextKind, AccessibleUnitKind,
    Window,
};
use core::ffi::{c_char, c_int};

/// Everything there is to tell of the pages in the window now.
///
/// # Safety
///
/// See the module documentation. `read` receives an owning handle to be freed with
/// [`quorra_accessible_free`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_accessible_read(
    window: *const Window,
    read: *mut *mut Accessible,
) -> c_int {
    let (Some(window), Some(read)) = (window.as_ref(), read.as_mut()) else {
        return Status::NullArgument.code();
    };
    hand_over(window.accessible_as_answered(), read)
}

/// Releases what was read. A null pointer is ignored.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_accessible_free(read: *mut Accessible) {
    if !read.is_null() {
        drop(Box::from_raw(read));
    }
}

/// Whether what was read is still what there is to tell.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_accessible_stands(
    window: *const Window,
    read: *const Accessible,
    stands: *mut bool,
) -> c_int {
    let (Some(window), Some(read), Some(stands)) =
        (window.as_ref(), read.as_ref(), stands.as_mut())
    else {
        return Status::NullArgument.code();
    };
    *stands = window.still_tells(read);
    Status::Ok.code()
}

/// How many elements there are, and the one the page's own keyboard focus is on, `SIZE_MAX`
/// where it is on none.
///
/// # Safety
///
/// See the module documentation. `count` and `focus` are null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_accessible_count(
    read: *const Accessible,
    count: *mut usize,
    focus: *mut usize,
) -> c_int {
    let Some(read) = read.as_ref() else {
        return Status::NullArgument.code();
    };
    if let Some(count) = count.as_mut() {
        *count = read.told().elements().len();
    }
    if let Some(focus) = focus.as_mut() {
        *focus = read.told().focus().unwrap_or(Accessible::NONE);
    }
    Status::Ok.code()
}

/// The element at `index`: what it is, where, and what it stands in, which is before it.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_accessible_element_read(
    read: *const Accessible,
    index: usize,
    element: *mut AccessibleElement,
) -> c_int {
    let (Some(read), Some(element)) = (read.as_ref(), element.as_mut()) else {
        return Status::NullArgument.code();
    };
    match read.numbers(index) {
        Ok(numbers) => {
            *element = numbers;
            Status::Ok.code()
        }
        Err(status) => status.code(),
    }
}

/// A text of the element at `index`, `part` a `QUORRA_ACCESSIBLE_*`.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is null or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_accessible_text(
    read: *const Accessible,
    index: usize,
    part: u32,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(read) = read.as_ref() else {
        return Status::NullArgument.code();
    };
    let Some(part) = AccessibleTextKind::from_code(part) else {
        return Status::OutOfRange.code();
    };
    match read.text(index, part) {
        Ok(text) => copy_out(text, out, cap, needed),
        Err(status) => status.code(),
    }
}

/// The characters of the text of the page the element at `index` is on: how many bytes each is, and where
/// it stands, four floats in device pixels of the viewport.
///
/// # Safety
///
/// See the module documentation. `bytes` is null or writable for `cap` numbers and `places` is null or
/// writable for four times as many; `needed`, counted in characters, is null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_accessible_characters(
    read: *const Accessible,
    index: usize,
    bytes: *mut u32,
    places: *mut f32,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(read) = read.as_ref() else {
        return Status::NullArgument.code();
    };
    let characters = match read.page_text(index) {
        Ok(page) => &page.characters,
        Err(status) => return status.code(),
    };
    let long: Vec<u32> = characters
        .iter()
        .map(|character| u32::try_from(character.bytes).unwrap_or(u32::MAX))
        .collect();
    let status = copy_items(&long, bytes, cap, needed);
    if status != Status::Ok.code() {
        return status;
    }
    let stand: Vec<f32> = characters
        .iter()
        .flat_map(|character| character.bounds)
        .collect();
    copy_items(&stand, places, cap.saturating_mul(4), core::ptr::null_mut())
}

/// The characters each word, line or paragraph of that text begins at, `unit` a `QUORRA_ACCESSIBLE_BY_*`.
///
/// # Safety
///
/// See the module documentation. `starts` is null or writable for `cap` numbers; `needed` is null or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_accessible_starts(
    read: *const Accessible,
    index: usize,
    unit: u32,
    starts: *mut usize,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(read) = read.as_ref() else {
        return Status::NullArgument.code();
    };
    let Some(unit) = AccessibleUnitKind::from_code(unit) else {
        return Status::OutOfRange.code();
    };
    match read.starts(index, unit) {
        Ok(at) => copy_items(&at, starts, cap, needed),
        Err(status) => status.code(),
    }
}

/// Does what an assistive technology asks of the element at `index`, `act` a `QUORRA_ACCESSIBLE_ACT_*`.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_accessible_act(
    window: *mut Window,
    read: *const Accessible,
    index: usize,
    act: u32,
) -> c_int {
    let (Some(window), Some(read)) = (window.as_mut(), read.as_ref()) else {
        return Status::NullArgument.code();
    };
    let Some(act) = AccessibleActKind::from_code(act) else {
        return Status::OutOfRange.code();
    };
    match window.accessible_act(read, index, act) {
        Ok(()) => Status::Ok.code(),
        Err(status) => status.code(),
    }
}
