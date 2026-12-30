//! The two dialogues that are a list, called from C (ADRs 11330, 11332 and 11389).
//!
//! The pointer contract and the one `unsafe` position are stated in [`super`] (ADR 2272).

use super::shared::{caller_array, copy_out};
use crate::keyboard::ActKind;
use crate::status::Status;
use crate::window::{AskedList, ListTextKind, Window};
use core::ffi::{c_char, c_int};

/// The list that `act` asks for, `QUORRA_ACT_CLEAN_COPY` or `QUORRA_ACT_EARLIER_STATES`.
///
/// # Safety
///
/// See the module documentation. `list` receives an owning handle to be freed with
/// [`quorra_list_free`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_list_read(
    window: *const Window,
    act: u32,
    list: *mut *mut AskedList,
) -> c_int {
    let (Some(window), Some(list)) = (window.as_ref(), list.as_mut()) else {
        return Status::NullArgument.code();
    };
    let Some(act) = ActKind::from_code(act) else {
        return Status::WrongKind.code();
    };
    match window.list_of(act) {
        Ok(read) => {
            *list = Box::into_raw(Box::new(read));
            Status::Ok.code()
        }
        Err(status) => status.code(),
    }
}

/// Releases the list. A null pointer is ignored.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_list_free(list: *mut AskedList) {
    if !list.is_null() {
        drop(Box::from_raw(list));
    }
}

/// How many rows the list has; none for a null pointer.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_list_len(list: *const AskedList) -> usize {
    list.as_ref().map_or(0, AskedList::len)
}

/// Whether the row is a tick, and whether it starts ticked.
///
/// # Safety
///
/// See the module documentation. `is_tick` and `ticked` are null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_list_tick(
    list: *const AskedList,
    row: usize,
    is_tick: *mut bool,
    ticked: *mut bool,
) -> c_int {
    let Some(list) = list.as_ref() else {
        return Status::NullArgument.code();
    };
    match list.tick(row) {
        Ok((ticks, on)) => {
            if let Some(is_tick) = is_tick.as_mut() {
                *is_tick = ticks;
            }
            if let Some(ticked) = ticked.as_mut() {
                *ticked = on;
            }
            Status::Ok.code()
        }
        Err(status) => status.code(),
    }
}

/// The words of `part`, a `QUORRA_LIST_*`; `row` is read for the two that are a row's.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is null or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_list_text(
    list: *const AskedList,
    part: u32,
    row: usize,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(list) = list.as_ref() else {
        return Status::NullArgument.code();
    };
    let Some(part) = ListTextKind::from_code(part) else {
        return Status::WrongKind.code();
    };
    match list.text(part, row) {
        Ok(words) => copy_out(&words, out, cap, needed),
        Err(status) => status.code(),
    }
}

/// The list was answered: `count` ticks at `ticked`, a byte each and 0 for no, or the `row` chosen in a
/// list without ticks. `act` is what the caller does next.
///
/// # Safety
///
/// See the module documentation. `ticked` is readable for `count` bytes, or null with a count of 0;
/// `act` is null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_list_answer(
    window: *mut Window,
    list: *const AskedList,
    ticked: *const u8,
    count: usize,
    row: usize,
    act: *mut u32,
) -> c_int {
    let (Some(window), Some(list)) = (window.as_mut(), list.as_ref()) else {
        return Status::NullArgument.code();
    };
    let ticked = match caller_array(ticked, count) {
        Ok(ticked) => ticked.iter().map(|tick| *tick != 0).collect(),
        Err(status) => return status.code(),
    };
    match window.list_answered(list, ticked, row) {
        Ok(next) => {
            if let Some(act) = act.as_mut() {
                *act = next.code();
            }
            Status::Ok.code()
        }
        Err(status) => status.code(),
    }
}
