//! The person's own settings, called from C (ADR 11275).
//!
//! The pointer contract and the one `unsafe` position are stated in [`super`] (ADR 2272).

use super::shared::copy_out;
use crate::ribbon::RibbonState;
use crate::settings::Stated;
use crate::status::Status;
use crate::window::Window;
use core::ffi::{c_char, c_int};

/// The levels and words as the person's own file of settings has them, for a window that keeps there what
/// they change. `width` and `height` are the inside of the window as delivered, in points. With
/// `as_delivered` the file is neither read nor written.
///
/// # Safety
///
/// See the module documentation. `settings` receives an owning handle to be freed with
/// [`quorra_settings_free`](super::quorra_settings_free).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_settings_kept(
    as_delivered: bool,
    width: u32,
    height: u32,
    settings: *mut *mut Stated,
) -> c_int {
    let Some(settings) = settings.as_mut() else {
        return Status::NullArgument.code();
    };
    *settings = Box::into_raw(Box::new(Stated::kept(as_delivered, (width, height))));
    Status::Ok.code()
}

/// Each setting, its value and where that is from, a line each. `QUORRA_NO_ANSWER` for a handle that is
/// not [`quorra_settings_kept`]'s.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is writable, or
/// null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_settings_list(
    settings: *const Stated,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(settings) = settings.as_ref() else {
        return Status::NullArgument.code();
    };
    match settings.list() {
        Ok(list) => copy_out(&list, out, cap, needed),
        Err(status) => status.code(),
    }
}

/// The size to make the window at, in points; `QUORRA_NO_ANSWER` where the person left and stated none.
///
/// # Safety
///
/// See the module documentation. `width` and `height` are writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_settings_window_size(
    settings: *const Stated,
    width: *mut u32,
    height: *mut u32,
) -> c_int {
    let (Some(settings), Some(width), Some(height)) =
        (settings.as_ref(), width.as_mut(), height.as_mut())
    else {
        return Status::NullArgument.code();
    };
    let Some(size) = settings.window_size() else {
        return Status::NoAnswer.code();
    };
    (*width, *height) = size;
    Status::Ok.code()
}

/// How the ribbon stands in a window opened under `settings` that has no document yet.
///
/// # Safety
///
/// See the module documentation. `ribbon` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_settings_ribbon(
    settings: *const Stated,
    ribbon: *mut RibbonState,
) -> c_int {
    let (Some(settings), Some(ribbon)) = (settings.as_ref(), ribbon.as_mut()) else {
        return Status::NullArgument.code();
    };
    *ribbon = settings.ribbon();
    Status::Ok.code()
}

/// The inside of the caller's window is this large now, in points, neither full screen nor maximised.
/// `window` is null for one without a document, which says only the size it came up at.
///
/// # Safety
///
/// See the module documentation. `window` is null or a live window.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_settings_takes_size(
    settings: *mut Stated,
    window: *mut Window,
    width: u32,
    height: u32,
) -> c_int {
    let Some(settings) = settings.as_mut() else {
        return Status::NullArgument.code();
    };
    match window.as_mut() {
        Some(window) => window.takes_size((width, height)),
        None => settings.sized((width, height)),
    }
    Status::Ok.code()
}

/// The caller's window closes with its inside this large, in points, as it is when neither full screen
/// nor maximised: kept where the person made it so. What is written is why it was not kept, or nothing;
/// a second call to fetch a longer sentence keeps the same size again.
///
/// # Safety
///
/// See the module documentation. `window` is null or a live window; `out` is null or writable for `cap`
/// bytes; `needed` is writable, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_settings_closes_at(
    settings: *const Stated,
    window: *const Window,
    width: u32,
    height: u32,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(settings) = settings.as_ref() else {
        return Status::NullArgument.code();
    };
    let said = match window.as_ref() {
        Some(window) => window.closes_at((width, height)),
        None => settings.closes_at((width, height)),
    };
    copy_out(&said.unwrap_or_default(), out, cap, needed)
}
