//! The dialogues that are a list, called from C (ADRs 11330, 11332, 11389, 11419 and 11442).
//!
//! The pointer contract and the one `unsafe` position are stated in [`super`] (ADR 2272).

use super::shared::{caller_array, copy_out, hand_over, owned_text};
use crate::keyboard::ActKind;
use crate::settings::Stated;
use crate::status::Status;
use crate::window::{AskedList, ListTextKind, Window};
use core::ffi::{c_char, c_int};

fn answered(done: Result<(), Status>) -> c_int {
    done.err().unwrap_or(Status::Ok).code()
}

/// The list that `act` asks for: `QUORRA_ACT_CLEAN_COPY`, `QUORRA_ACT_EARLIER_STATES`,
/// `QUORRA_ACT_LOCKED_COPY`, `QUORRA_ACT_UNLOCKED_COPY`, `QUORRA_ACT_OPEN_RECENT`,
/// `QUORRA_ACT_TAKE_OUT`, `QUORRA_ACT_PREFERENCES` or `QUORRA_ACT_RESTRICTIONS`.
///
/// # Safety
///
/// See the module documentation. `list` receives an owning handle to be freed with
/// [`quorra_list_free`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_list_read(
    window: *mut Window,
    act: u32,
    list: *mut *mut AskedList,
) -> c_int {
    let (Some(window), Some(list)) = (window.as_mut(), list.as_mut()) else {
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

/// What the row at `row` is: `kind` a `QUORRA_LISTED_*`, the `page` it stands on, whether it is
/// `further`, what it holds as a number, and how many words it chooses from.
///
/// # Safety
///
/// See the module documentation. `kind`, `page`, `further`, `held` and `words` are null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_list_row(
    list: *const AskedList,
    row: usize,
    kind: *mut u32,
    page: *mut usize,
    further: *mut bool,
    held: *mut usize,
    words: *mut usize,
) -> c_int {
    let Some(list) = list.as_ref() else {
        return Status::NullArgument.code();
    };
    let listed = match list.listed(row) {
        Ok(listed) => listed,
        Err(status) => return status.code(),
    };
    if let Some(kind) = kind.as_mut() {
        *kind = listed.kind as u32;
    }
    if let Some(page) = page.as_mut() {
        *page = listed.page;
    }
    if let Some(further) = further.as_mut() {
        *further = listed.further;
    }
    if let Some(held) = held.as_mut() {
        *held = listed.held;
    }
    if let Some(words) = words.as_mut() {
        *words = listed.words;
    }
    Status::Ok.code()
}

/// The word at `word` of those the row at `row` chooses from.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is null or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_list_word(
    list: *const AskedList,
    row: usize,
    word: usize,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(list) = list.as_ref() else {
        return Status::NullArgument.code();
    };
    match list.word(row, word) {
        Ok(word) => copy_out(word, out, cap, needed),
        Err(status) => status.code(),
    }
}

/// The list the button of `QUORRA_LIST_LEADS` leads to, by the act that asks for it, and the page.
///
/// # Safety
///
/// See the module documentation. `act` and `page` are null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_list_leads(
    list: *const AskedList,
    act: *mut u32,
    page: *mut usize,
) -> c_int {
    let Some(list) = list.as_ref() else {
        return Status::NullArgument.code();
    };
    match list.leads() {
        Ok((to, at)) => {
            if let Some(act) = act.as_mut() {
                *act = to.code();
            }
            if let Some(page) = page.as_mut() {
                *page = at;
            }
            Status::Ok.code()
        }
        Err(status) => status.code(),
    }
}

/// The rows of a list of settings as they are now.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_list_again(
    window: *mut Window,
    list: *mut AskedList,
) -> c_int {
    let (Some(window), Some(list)) = (window.as_mut(), list.as_mut()) else {
        return Status::NullArgument.code();
    };
    answered(window.list_again(list))
}

/// A person changed the row at `row` of a list of settings, to `held` or, in a row of text, to
/// `typed`.
///
/// # Safety
///
/// See the module documentation. `typed` is null or NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_list_give(
    window: *mut Window,
    list: *mut AskedList,
    row: usize,
    held: usize,
    typed: *const c_char,
) -> c_int {
    let (Some(window), Some(list)) = (window.as_mut(), list.as_mut()) else {
        return Status::NullArgument.code();
    };
    let Ok(typed) = owned_text(typed) else {
        return Status::NotUtf8.code();
    };
    answered(window.list_given(list, row, held, typed.as_deref()))
}

/// Every row on the page at `page` of a list of settings as it was before anybody changed it.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_list_back(
    window: *mut Window,
    list: *mut AskedList,
    page: usize,
) -> c_int {
    let (Some(window), Some(list)) = (window.as_mut(), list.as_mut()) else {
        return Status::NullArgument.code();
    };
    answered(window.list_back(list, page))
}

/// The folder the person's settings are kept in, which the caller watches; `QUORRA_NO_ANSWER` for a
/// window that keeps none.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is null or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_settings_folder(
    window: *const Window,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(window) = window.as_ref() else {
        return Status::NullArgument.code();
    };
    match window.settings_folder() {
        Some(folder) => copy_out(&folder, out, cap, needed),
        None => Status::NoAnswer.code(),
    }
}

/// A file in that folder was written, put in place or taken away.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_settings_heard(window: *mut Window) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    window.hear_the_settings();
    Status::Ok.code()
}

/// What stands in the line at `row`, in which a password is typed. A null pointer is an empty line.
///
/// # Safety
///
/// See the module documentation. `typed` is null or NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_list_type(
    list: *mut AskedList,
    row: usize,
    typed: *const c_char,
) -> c_int {
    let Some(list) = list.as_mut() else {
        return Status::NullArgument.code();
    };
    let Ok(typed) = owned_text(typed) else {
        return Status::NotUtf8.code();
    };
    answered(list.type_in(row, typed.unwrap_or_default().into()))
}

/// What is said under the lines of the answer as it stands, and in `good` whether the button takes it.
///
/// # Safety
///
/// See the module documentation. `ticked` is readable for `count` bytes, or null with a count of 0;
/// `good` is null or writable; `out` is null or writable for `cap` bytes; `needed` is null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_list_judged(
    list: *const AskedList,
    ticked: *const u8,
    count: usize,
    good: *mut bool,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(list) = list.as_ref() else {
        return Status::NullArgument.code();
    };
    let ticked = match caller_array(ticked, count) {
        Ok(ticked) => ticked.iter().map(|tick| *tick != 0).collect(),
        Err(status) => return status.code(),
    };
    match list.judged(ticked) {
        Ok(judged) => {
            if let Some(good) = good.as_mut() {
                *good = judged.good;
            }
            copy_out(&judged.says, out, cap, needed)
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

/// The second button of a list whose rows one is chosen from was pressed, `QUORRA_LIST_OTHER`, on `row`.
/// `QUORRA_WRONG_KIND` for a list without one.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_list_other(
    window: *mut Window,
    list: *const AskedList,
    row: usize,
) -> c_int {
    let (Some(window), Some(list)) = (window.as_mut(), list.as_ref()) else {
        return Status::NullArgument.code();
    };
    answered(window.list_other(list, row))
}

/// *Settings…* while there is no document, of what `settings` states: a list as
/// `QUORRA_ACT_PREFERENCES`' is.
///
/// # Safety
///
/// See the module documentation. `list` receives an owning handle to be freed with
/// [`quorra_list_free`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_settings_list_read(
    settings: *mut Stated,
    list: *mut *mut AskedList,
) -> c_int {
    let (Some(settings), Some(list)) = (settings.as_mut(), list.as_mut()) else {
        return Status::NullArgument.code();
    };
    hand_over(settings.rows(), list)
}

/// [`quorra_window_list_give`] of such a list.
///
/// # Safety
///
/// See the module documentation. `typed` is null or NUL-terminated.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_settings_list_give(
    settings: *mut Stated,
    list: *mut AskedList,
    row: usize,
    held: usize,
    typed: *const c_char,
) -> c_int {
    let (Some(settings), Some(list)) = (settings.as_mut(), list.as_mut()) else {
        return Status::NullArgument.code();
    };
    let Ok(typed) = owned_text(typed) else {
        return Status::NotUtf8.code();
    };
    answered(settings.row_given(list, row, held, typed.as_deref()))
}

/// [`quorra_window_list_back`] of such a list.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_settings_list_back(
    settings: *mut Stated,
    list: *mut AskedList,
    page: usize,
) -> c_int {
    let (Some(settings), Some(list)) = (settings.as_mut(), list.as_mut()) else {
        return Status::NullArgument.code();
    };
    answered(settings.rows_back(list, page))
}
