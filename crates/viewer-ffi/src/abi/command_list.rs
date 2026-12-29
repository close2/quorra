//! The list of *Find a Command…*, called from C (ADR 11205).
//!
//! The pointer contract and the one `unsafe` position are stated in [`super`] (ADR 2272).

use super::shared::{copy_out, owned_text};
use crate::commands::{CommandsTextKind, FoundCommands};
use crate::status::Status;
use crate::window::Window;
use core::ffi::{c_char, c_int};

/// The commands `typed` may mean, the likeliest first, and all of them for nothing typed. A null
/// `window` is one that has no document. The caller frees the list with [`quorra_commands_free`].
///
/// # Safety
///
/// See the module documentation. `typed` is NUL-terminated UTF-8, and `found` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_commands_find(
    window: *const Window,
    typed: *const c_char,
    found: *mut *mut FoundCommands,
) -> c_int {
    let Some(found) = found.as_mut() else {
        return Status::NullArgument.code();
    };
    match owned_text(typed) {
        Ok(Some(typed)) => {
            *found = Box::into_raw(Box::new(FoundCommands::look(window.as_ref(), typed)));
            Status::Ok.code()
        }
        Ok(None) => Status::NullArgument.code(),
        Err(()) => Status::NotUtf8.code(),
    }
}

/// Frees a list. Null is nothing to free.
///
/// # Safety
///
/// `found` is null or came from [`quorra_commands_find`] and is not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_commands_free(found: *mut FoundCommands) {
    if !found.is_null() {
        drop(Box::from_raw(found));
    }
}

/// How many commands were found.
///
/// # Safety
///
/// See the module documentation. `count` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_commands_count(
    found: *const FoundCommands,
    count: *mut usize,
) -> c_int {
    let (Some(found), Some(count)) = (found.as_ref(), count.as_mut()) else {
        return Status::NullArgument.code();
    };
    *count = found.len();
    Status::Ok.code()
}

/// The row of the menus the line at `index` is about, and whether it can do nothing now.
///
/// # Safety
///
/// See the module documentation. `row` and `dimmed` are null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_commands_row(
    found: *const FoundCommands,
    index: usize,
    row: *mut usize,
    dimmed: *mut bool,
) -> c_int {
    let Some(found) = found.as_ref() else {
        return Status::NullArgument.code();
    };
    let Some((at, idle)) = found.row(index) else {
        return Status::OutOfRange.code();
    };
    if let Some(row) = row.as_mut() {
        *row = at;
    }
    if let Some(dimmed) = dimmed.as_mut() {
        *dimmed = idle;
    }
    Status::Ok.code()
}

/// The words of the list, `part` a `QUORRA_COMMANDS_*` and `index` the line, which
/// `QUORRA_COMMANDS_BENEATH` alone reads.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is null or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_commands_text(
    found: *const FoundCommands,
    part: u32,
    index: usize,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(found) = found.as_ref() else {
        return Status::NullArgument.code();
    };
    let Some(part) = CommandsTextKind::from_code(part) else {
        return Status::WrongKind.code();
    };
    match found.text(part, index) {
        Some(words) => copy_out(&words, out, cap, needed),
        None => Status::OutOfRange.code(),
    }
}

/// The command of a row of the menus was chosen from the list: it stands at the head of the next one
/// that is asked for with nothing typed. The caller then does it with `quorra_window_menu_choose`.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_command_used(window: *mut Window, row: usize) -> c_int {
    let Some(window) = window.as_mut() else {
        return Status::NullArgument.code();
    };
    match window.command_used(row) {
        Ok(()) => Status::Ok.code(),
        Err(status) => status.code(),
    }
}
