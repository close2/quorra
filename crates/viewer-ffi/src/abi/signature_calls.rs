//! The strip beside the page and what is drawn over the page for the signatures, called from C (ADR 11471).
//!
//! The pointer contract and the one `unsafe` position are stated in [`super`] (ADR 2272).

use super::shared::{copy_floats, copy_out};
use crate::status::Status;
use crate::window::{Signatures, SignaturesLine, SignaturesLineKind, SignaturesTextKind, Window};
use core::ffi::{c_char, c_int};

/// The strip and what lies over the page as they are now, in the colours for a window that is `dark` or not.
///
/// # Safety
///
/// See the module documentation. `read` receives an owning handle to be freed with
/// [`quorra_signature_strip_free`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_signature_strip_read(
    window: *const Window,
    dark: bool,
    read: *mut *mut Signatures,
) -> c_int {
    let (Some(window), Some(read)) = (window.as_ref(), read.as_mut()) else {
        return Status::NullArgument.code();
    };
    super::shared::hand_over(Ok(window.signatures(dark)), read)
}

/// Releases what was read. A null pointer is ignored.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_signature_strip_free(read: *mut Signatures) {
    if !read.is_null() {
        drop(Box::from_raw(read));
    }
}

/// How wide the strip is in logical pixels, 0 where there is none; whether it has room for words; how many
/// plates it has; and how many lines lie over the page.
///
/// # Safety
///
/// See the module documentation. Each of the four is null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_signature_strip_shape(
    read: *const Signatures,
    width: *mut f32,
    words: *mut bool,
    plates: *mut usize,
    over: *mut usize,
) -> c_int {
    let Some(read) = read.as_ref() else {
        return Status::NullArgument.code();
    };
    let (wide, has_words) = read.width();
    let (count, lines) = read.counts();
    if let Some(width) = width.as_mut() {
        *width = wide;
    }
    if let Some(words) = words.as_mut() {
        *words = has_words;
    }
    if let Some(plates) = plates.as_mut() {
        *plates = count;
    }
    if let Some(over) = over.as_mut() {
        *over = lines;
    }
    Status::Ok.code()
}

/// While a card is up: how dark the page is, of 255, and the place left light, `quad`'s eight floats being
/// four corners in device pixels where `has_place` is true; `QUORRA_NO_ANSWER` while none is.
///
/// # Safety
///
/// See the module documentation. `dark` and `has_place` are null or writable, and `quad` is null or
/// writable for eight floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_signature_strip_shade(
    read: *const Signatures,
    dark: *mut u32,
    has_place: *mut bool,
    quad: *mut f32,
) -> c_int {
    let Some(read) = read.as_ref() else {
        return Status::NullArgument.code();
    };
    let Some((shade, light)) = read.shade() else {
        return Status::NoAnswer.code();
    };
    if let Some(dark) = dark.as_mut() {
        *dark = u32::from(shade);
    }
    if let Some(has_place) = has_place.as_mut() {
        *has_place = light.is_some();
    }
    if let Some(light) = light
        && !quad.is_null()
    {
        return copy_floats(&light, quad, light.len(), core::ptr::null_mut());
    }
    Status::Ok.code()
}

/// Where the plate at `index` stands in the strip, in logical pixels from its top, and how many lines the
/// shape on it has.
///
/// # Safety
///
/// See the module documentation. `top`, `height` and `lines` are null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_signature_strip_plate(
    read: *const Signatures,
    index: usize,
    top: *mut f32,
    height: *mut f32,
    lines: *mut usize,
) -> c_int {
    let Some(read) = read.as_ref() else {
        return Status::NullArgument.code();
    };
    let (plate, symbol) = match (read.plate(index), read.symbol_lines(index)) {
        (Ok(plate), Ok(symbol)) => (plate, symbol),
        (Err(status), _) | (_, Err(status)) => return status.code(),
    };
    if let Some(top) = top.as_mut() {
        *top = plate.top;
    }
    if let Some(height) = height.as_mut() {
        *height = plate.height;
    }
    if let Some(lines) = lines.as_mut() {
        *lines = symbol;
    }
    Status::Ok.code()
}

/// A text of the strip, `part` a `QUORRA_SIGNATURE_STRIP_*`; `index` is read for a plate's.
///
/// # Safety
///
/// See the module documentation. `out` is null or writable for `cap` bytes; `needed` is null or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_signature_strip_text(
    read: *const Signatures,
    part: u32,
    index: usize,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(read) = read.as_ref() else {
        return Status::NullArgument.code();
    };
    let Some(part) = SignaturesTextKind::from_code(part) else {
        return Status::WrongKind.code();
    };
    match read.text(part, index) {
        Ok(text) => copy_out(text, out, cap, needed),
        Err(status) => status.code(),
    }
}

/// A line to be drawn, `of` a `QUORRA_SIGNATURE_STRIP_LINES_*`: `index` is the plate, or the line over the page,
/// and `line` the line of a shape, 0 otherwise. `points` takes `drawn->points` pairs of floats, `x` and
/// `y`, where `cap` floats hold them.
///
/// # Safety
///
/// See the module documentation. `drawn` is null or writable, and `points` is null or writable for `cap`
/// floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_signature_strip_line_read(
    read: *const Signatures,
    of: u32,
    index: usize,
    line: usize,
    drawn: *mut SignaturesLine,
    points: *mut f32,
    cap: usize,
) -> c_int {
    let Some(read) = read.as_ref() else {
        return Status::NullArgument.code();
    };
    let Some(of) = SignaturesLineKind::from_code(of) else {
        return Status::WrongKind.code();
    };
    match read.line(of, index, line) {
        Ok((how, at)) => {
            if let Some(drawn) = drawn.as_mut() {
                *drawn = how;
            }
            if points.is_null() {
                return Status::Ok.code();
            }
            copy_floats(&at, points, cap, core::ptr::null_mut())
        }
        Err(status) => status.code(),
    }
}

/// The plate at `index` of `read` was pressed: its card comes, and its place into sight.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_window_signature_strip_press(
    window: *mut Window,
    read: *const Signatures,
    index: usize,
) -> c_int {
    let (Some(window), Some(read)) = (window.as_mut(), read.as_ref()) else {
        return Status::NullArgument.code();
    };
    match window.press_a_plate(read, index) {
        Ok(()) => Status::Ok.code(),
        Err(status) => status.code(),
    }
}
