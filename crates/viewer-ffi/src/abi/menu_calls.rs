//! The menus, the find bar's words and the place of a copy, called from C (ADR 11172).
//!
//! The pointer contract and the one `unsafe` position are stated in [`super`] (ADR 2272).

use super::shared::{copy_file_out, copy_out, owned_text};
use crate::keyboard::KeyKind;
use crate::menu::{self, MenuTextKind};
use crate::status::Status;
use crate::window::Window;
use core::ffi::{c_char, c_int};

/// How many rows the menus have, heading by heading: the same for as long as the library is loaded.
#[unsafe(no_mangle)]
pub extern "C" fn quorra_menu_count() -> usize {
    menu::rows().len()
}

/// The words of the row at `index`, `part` a `QUORRA_MENU_*`; empty where the row has none.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is null or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_menu_text(
    index: usize,
    part: u32,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(part) = MenuTextKind::from_code(part) else {
        return Status::WrongKind.code();
    };
    match menu::rows().get(index) {
        Some(entry) => copy_out(&part.of(entry), out, cap, needed),
        None => Status::OutOfRange.code(),
    }
}

/// The letter that opens the row's heading with Alt, as a character, and the row's
/// shape: `QUORRA_MENU_LINE`, `_SWITCH`, `_WORDS`, `_TOOL` and `_HOLDS`.
///
/// # Safety
///
/// See the module documentation. `letter` and `flags` are null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_menu_entry(
    index: usize,
    letter: *mut u32,
    flags: *mut u32,
) -> c_int {
    let Some(entry) = menu::rows().get(index) else {
        return Status::OutOfRange.code();
    };
    let (opens, shape) = menu::shape(entry);
    if let Some(letter) = letter.as_mut() {
        *letter = opens;
    }
    if let Some(flags) = flags.as_mut() {
        *flags = shape;
    }
    Status::Ok.code()
}

/// What every row shows now, a byte for each in their order: `QUORRA_MENU_DIMMED`, `_TICKED` and
/// `_LIT`. `window` is null while there is none, and then only what opens one can be used.
///
/// # Safety
///
/// See the module documentation. `window` is null or a handle; `states` is null or writable for
/// `cap` bytes, and `needed` null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_menu_states(
    window: *const Window,
    states: *mut u8,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    copy_file_out(&menu::states(window.as_ref()), states, cap, needed)
}

/// Why the row at `index` can do nothing now, and `QUORRA_NO_ANSWER` where it can. `window` is null
/// while there is none.
///
/// # Safety
///
/// See the module documentation. `window` is null or a handle; `out` is null or writable for `cap`
/// bytes, and `needed` null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_menu_reason(
    window: *const Window,
    index: usize,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(entry) = menu::rows().get(index) else {
        return Status::OutOfRange.code();
    };
    match menu::reason(window.as_ref(), entry) {
        Some(reason) => copy_out(reason, out, cap, needed),
        None => Status::NoAnswer.code(),
    }
}

/// A person chose the row at `index`, or pressed its button. `act` and `by` are
/// [`super::quorra_window_press`]'s. `window` is null while there is none, and `QUORRA_NO_ANSWER` is
/// then a row that needs a document.
///
/// # Safety
///
/// See the module documentation. `window` is null or a handle; `act` is writable and `by` null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_menu_choose(
    window: *mut Window,
    index: usize,
    act: *mut u32,
    by: *mut f32,
) -> c_int {
    let Some(act) = act.as_mut() else {
        return Status::NullArgument.code();
    };
    let chosen = match window.as_mut() {
        Some(window) => window.choose(index),
        None => menu::chosen_without_a_document(index).map(|kind| (kind, 0.0)),
    };
    match chosen {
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

/// [`super::quorra_window_press`] with Alt beside Shift and the command modifier. `taken` is false
/// where the window left the press to the system, which only one with Alt can be, or any where
/// `window` is null and the press opens no document.
///
/// # Safety
///
/// See the module documentation. `window` is null or a handle; `act` and `taken` are writable and `by` null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_press_held(
    window: *mut Window,
    key: u32,
    shift: bool,
    command: bool,
    alt: bool,
    act: *mut u32,
    by: *mut f32,
    taken: *mut bool,
) -> c_int {
    let (Some(act), Some(taken)) = (act.as_mut(), taken.as_mut()) else {
        return Status::NullArgument.code();
    };
    let Some(key) = KeyKind::from_code(key) else {
        return Status::WrongKind.code();
    };
    let held = viewer_host::Modifiers {
        shift,
        ctrl: command,
        alt,
    };
    let (kind, distance, took) = match window.as_mut() {
        Some(window) => window.press_held(key.key(), held),
        None => match menu::pressed_without_a_document(key.key(), held) {
            Some(kind) => (kind, 0.0, true),
            None => (crate::keyboard::ActKind::Nothing, 0.0, false),
        },
    };
    *act = kind.code();
    *taken = took;
    if let Some(by) = by.as_mut() {
        *by = distance;
    }
    Status::Ok.code()
}

/// The document that was `shown` as the dialogue opened ([`super::quorra_window_document_shown`]),
/// saved with its edits as another file at `path`, where the person said. The file it was opened
/// from stays as it is. A null `path` is a dialogue closed without a place, after which nothing of a copy
/// that was to be made is kept.
///
/// # Safety
///
/// See the module documentation. `path` is null or NUL-terminated UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_save_copy(
    window: *mut Window,
    shown: u64,
    path: *const c_char,
) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    match owned_text(path) {
        Ok(Some(path)) => {
            window.save_copy(shown, std::path::Path::new(&path));
            Status::Ok.code()
        }
        Ok(None) => {
            window.no_copy();
            Status::Ok.code()
        }
        Err(()) => Status::NotUtf8.code(),
    }
}

/// The name a dialogue starts with for that copy.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is null or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_copy_name(
    window: *const Window,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(window) = window.as_ref() else {
        return Status::NullArgument.code();
    };
    copy_out(&window.copy_name(), out, cap, needed)
}

/// The notices this program is distributed under, which `QUORRA_ACT_NOTICES` asks to be shown.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is null or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_notices(out: *mut c_char, cap: usize, needed: *mut usize) -> c_int {
    copy_out(viewer_host::NOTICE, out, cap, needed)
}

/// The find bar's words as they are typed: the places on the page shown are marked and no search
/// begins.
///
/// # Safety
///
/// See the module documentation. `needle` is NUL-terminated UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_find_words(
    window: *mut Window,
    needle: *const c_char,
) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    match owned_text(needle) {
        Ok(Some(needle)) => {
            window.find_words(&needle);
            Status::Ok.code()
        }
        Ok(None) => Status::NullArgument.code(),
        Err(()) => Status::NotUtf8.code(),
    }
}

/// What a find bar says beside its words: how many places on the page hold them, which of those is
/// marked, or that there is none.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is null or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_find_standing(
    window: *const Window,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(window) = window.as_ref() else {
        return Status::NullArgument.code();
    };
    copy_out(&window.find_standing(), out, cap, needed)
}
