//! The helpers every entry point shares. Each is `unsafe fn` or a small plain helper, none exported.
//!
//! The pointer contract and the one `unsafe` position are stated in [`super`] (ADR 2272).

use crate::kinds::{AlertButtonKind, ScriptAnswerKind};
use crate::status::Status;
use core::ffi::{CStr, c_char, c_int};

/// A script's answer from `QUORRA_SCRIPT_ANSWER_*`, a `QUORRA_ALERT_BUTTON_*` and the typed text
/// as read — `quorra_answer_script`'s and `quorra_window_answer_script`'s one reading.
pub(super) fn script_answer(
    how: u32,
    button: u32,
    text: Result<Option<String>, ()>,
) -> Result<viewer_core::ScriptAnswer, Status> {
    match ScriptAnswerKind::from_code(how) {
        Some(ScriptAnswerKind::Pressed) => AlertButtonKind::from_code(button)
            .map(|button| viewer_core::ScriptAnswer::Pressed(button.button()))
            .ok_or(Status::WrongKind),
        Some(ScriptAnswerKind::Typed) => text
            .map(viewer_core::ScriptAnswer::Typed)
            .map_err(|()| Status::NotUtf8),
        Some(ScriptAnswerKind::Unanswerable) => Ok(viewer_core::ScriptAnswer::Unanswerable),
        None => Err(Status::WrongKind),
    }
}

/// A script question's numbers written into whichever of the five out-parameters the caller gave,
/// what does not apply as 0 — `quorra_event_script_question`'s and `quorra_owed_script_question`'s
/// one shape.
pub(super) fn write_script_question(
    question: crate::ScriptQuestionNumbers,
    kind: Option<&mut u32>,
    icon: Option<&mut u32>,
    buttons: Option<&mut u32>,
    dismissed: Option<&mut u32>,
    password: Option<&mut bool>,
) {
    if let Some(kind) = kind {
        *kind = question.kind as u32;
    }
    if let Some(icon) = icon {
        *icon = question.icon.map_or(0, |icon| icon as u32);
    }
    if let Some(buttons) = buttons {
        *buttons = question.buttons.map_or(0, |buttons| buttons as u32);
    }
    if let Some(dismissed) = dismissed {
        *dismissed = question.dismissed.map_or(0, |button| button as u32);
    }
    if let Some(password) = password {
        *password = question.password;
    }
}

/// Writes what a read answered into the caller's out-parameter as an owning handle, or answers
/// the status that says why there is none; the out-parameter is written only on `QUORRA_OK`.
pub(super) fn hand_over<T>(read: Result<T, Status>, out: &mut *mut T) -> c_int {
    match read {
        Ok(value) => {
            *out = Box::into_raw(Box::new(value));
            Status::Ok.code()
        }
        Err(status) => status.code(),
    }
}

/// Whether `count` elements of `T` can be one array a caller holds: no allocation is larger
/// than `isize::MAX` bytes, which is the precondition a raw pointer's `add` and `from_raw_parts`
/// state, so a count past it names no array and is answered `QUORRA_OUT_OF_RANGE` before
/// anything is read or reserved (review 2501's I09, ADR 8829).
pub(super) fn caller_array_fits<T>(count: usize) -> bool {
    count
        .checked_mul(size_of::<T>())
        .is_some_and(|bytes| isize::try_from(bytes).is_ok())
}

/// The `count` elements at `values`: the one place a caller's array becomes a slice.
///
/// No elements are the empty slice, whatever the pointer; some behind a null pointer are
/// `QUORRA_NULL_ARGUMENT`; and a count no array can have is `QUORRA_OUT_OF_RANGE`
/// ([`caller_array_fits`]) before anything is read, because building the slice is undefined
/// behaviour whether or not it is read (`core::slice::from_raw_parts`).
///
/// # Safety
///
/// Where it is not null, `values` is readable for `count` elements, or `count` is past what one
/// array can hold; what is answered lives no longer than the caller's array.
pub(super) unsafe fn caller_array<'a, T>(
    values: *const T,
    count: usize,
) -> Result<&'a [T], Status> {
    if count == 0 {
        return Ok(&[]);
    }
    if values.is_null() {
        return Err(Status::NullArgument);
    }
    if !caller_array_fits::<T>(count) {
        return Err(Status::OutOfRange);
    }
    Ok(core::slice::from_raw_parts(values, count))
}

/// A NUL-terminated argument as an owned `String`, or `None` for a null pointer.
///
/// Owned rather than borrowed because what it becomes is a [`viewer_core::Command`] field, which
/// the viewer keeps: a borrow would tie the command's lifetime to a buffer the caller is free to
/// reuse the moment the call returns.
///
/// # Errors
///
/// The bytes were not UTF-8, which is refused rather than repaired — see the module
/// documentation on why an invented replacement character in a password is worse than a refusal.
///
/// # Safety
///
/// `text` is null or points at a NUL-terminated sequence of bytes.
pub(super) unsafe fn owned_text(text: *const c_char) -> Result<Option<String>, ()> {
    if text.is_null() {
        return Ok(None);
    }
    // Every caller answers `Status::NotUtf8`, a C enumeration with a fixed sentence, so the
    // `Utf8Error` has nowhere to cross to.
    CStr::from_ptr(text)
        .to_str()
        .map(|text| Some(text.to_owned()))
        .map_err(|_| ())
}

/// A caller's string, not null, as owned text, or `None` where its bytes are not UTF-8.
///
/// Refused rather than repaired, for [`owned_text`]'s reason: a name matched against the
/// document's own (an audience's against §8.11.4.4's usage names) or shown as whose word a
/// verdict rests on would otherwise be matched or shown after U+FFFD stood in for what the caller
/// wrote (review 2501-I11, review 2470-V09).
///
/// # Safety
///
/// `text` points at a NUL-terminated sequence of bytes.
pub(super) unsafe fn utf8(text: *const c_char) -> Option<String> {
    CStr::from_ptr(text).to_str().ok().map(str::to_owned)
}

/// Whether every number a caller passed is finite.
///
/// The session's entry points refuse a NaN or an infinity with `QUORRA_NUMBER_OUT_OF_RANGE`, as
/// the `quorra_window_*` ones do, because no position, distance, magnification or colour is one
/// of them and the arithmetic they reach would carry it into the view (review 2501-I10).
pub(super) fn finite(numbers: &[f32]) -> bool {
    numbers.iter().all(|number| number.is_finite())
}

/// The two-call idiom over numbers, [`copy_out`]'s shape: `needed` is how many there are, and
/// `out` takes them when `cap` holds that many.
///
/// # Safety
///
/// `out` is null or writable for `cap` of them; `needed` is null or writable.
pub(super) unsafe fn copy_items<T: Copy>(
    values: &[T],
    out: *mut T,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    if let Some(needed) = needed.as_mut() {
        *needed = values.len();
    }
    if values.is_empty() {
        return Status::Ok.code();
    }
    if out.is_null() || cap < values.len() {
        return Status::BufferTooSmall.code();
    }
    core::slice::from_raw_parts_mut(out, values.len()).copy_from_slice(values);
    Status::Ok.code()
}

/// The two-call idiom over a file's bytes, which end in no terminator: `needed` is how many there
/// are, and `out` takes them when `cap` holds that many.
///
/// A file of no bytes is [`Status::Ok`] whatever `out` is: a caller that allocates what it was
/// told is given null by some `malloc(0)`, and a refusal would be the same one at every call after
/// it (ADR 10549).
///
/// # Safety
///
/// `out` is null or writable for `cap` bytes; `needed` is null or writable.
pub(super) unsafe fn copy_file_out(
    bytes: &[u8],
    out: *mut u8,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    if let Some(needed) = needed.as_mut() {
        *needed = bytes.len();
    }
    if bytes.is_empty() {
        return Status::Ok.code();
    }
    if out.is_null() || cap < bytes.len() {
        return Status::BufferTooSmall.code();
    }
    core::slice::from_raw_parts_mut(out, bytes.len()).copy_from_slice(bytes);
    Status::Ok.code()
}

/// Copies pixels or file bytes into a caller's buffer of `cap` bytes, and `*written` the count
/// where that is not null.
///
/// The slice over the caller's memory is built at `bytes.len()` once `cap` is known to hold it,
/// never at the whole claimed `cap`: a capacity the caller overstates — past what it allocated, or
/// past `isize::MAX` — then reaches no slice at all (review 2313's S11). Nothing is written, and
/// `*written` is left, where the buffer is short.
///
/// # Safety
///
/// `into` is not null and is writable for `cap` bytes; `written` is null or writable.
pub(super) unsafe fn copy_bytes_into(
    bytes: &[u8],
    into: *mut u8,
    cap: usize,
    written: *mut usize,
) -> c_int {
    if cap < bytes.len() {
        return Status::BufferTooSmall.code();
    }
    core::slice::from_raw_parts_mut(into, bytes.len()).copy_from_slice(bytes);
    if let Some(written) = written.as_mut() {
        *written = bytes.len();
    }
    Status::Ok.code()
}

/// What a U+0000 inside document text is written as when it crosses to C: U+001A SUBSTITUTE,
/// the control character Unicode keeps for a character that cannot be represented.
///
/// The header promises NUL-terminated strings, so a U+0000 copied verbatim would end the string a
/// C host reads at that point while `needed` counted the rest. One byte for one byte, so `needed`
/// and every byte offset the header hands out into the same text — a search hit, a readback span
/// — stay true; U+FFFD would have cost three bytes and moved them (ADR 9030).
const SUBSTITUTE: u8 = viewer_host::c_text::SUBSTITUTE_BYTE;

/// Replaces each zero byte of UTF-8 text already in a caller's buffer with [`SUBSTITUTE`]. In
/// UTF-8 a zero byte is only ever U+0000 itself, never part of another character's encoding, so
/// the bytes stay UTF-8.
fn substitute_nul(text: &mut [u8]) {
    for byte in text.iter_mut().filter(|byte| **byte == 0) {
        *byte = SUBSTITUTE;
    }
}

/// Writes §12.7.4.2's fully qualified name and its terminating NUL into a caller's buffer, as
/// [`copy_out`] writes a string, each partial name copied from the field tree's link straight into
/// the buffer.
///
/// `needed` is the name's length, which the link holds, so a caller asking how much room a name
/// takes is answered without the name being made; on review 2496's B01 chain one name is 256 MiB,
/// and the text is written only into room the caller gave for it (ADR 4933).
///
/// # Safety
///
/// `out` is null or writable for `cap` bytes; `needed` is null or writable.
pub(super) unsafe fn copy_name_out(
    name: &pdf_model::view::QualifiedName,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let wanted = name.len().saturating_add(1);
    if let Some(needed) = needed.as_mut() {
        *needed = wanted;
    }
    if out.is_null() || cap < wanted {
        return Status::BufferTooSmall.code();
    }
    let room = core::slice::from_raw_parts_mut(out.cast::<u8>(), wanted);
    let mut at = 0_usize;
    for (index, partial) in name.partials().into_iter().enumerate() {
        let separator: &[u8] = if index == 0 { b"" } else { b"." };
        for piece in [separator, partial.as_bytes()] {
            let end = at.saturating_add(piece.len());
            let Some(place) = room.get_mut(at..end) else {
                // Unreachable: the partial names and their separators are `name.len()` bytes,
                // one fewer than `wanted`. A refusal rather than an index, as in `copy_out`.
                return Status::BufferTooSmall.code();
            };
            place.copy_from_slice(piece);
            substitute_nul(place);
            at = end;
        }
    }
    if let Some(last) = room.last_mut() {
        *last = 0;
    }
    Status::Ok.code()
}

/// Writes a string and its terminating NUL into a caller's buffer.
///
/// The second half of C's two-call idiom, in one place so that every string-valued entry point
/// spells it the same way. `needed` counts the NUL, so a caller that allocates exactly that many
/// bytes succeeds on the second call. **Nothing is written unless the whole string fits**, which
/// is what keeps a truncated title from looking like a short one.
///
/// A U+0000 inside the text — which a UTF-16BE or UTF-8 text string, or a `/ToUnicode` entry,
/// can carry — is written as [`SUBSTITUTE`], so the C string a host reads with `strlen` is the
/// whole text and `needed` stays its length plus one (review 2313's S10, ADR 9030).
///
/// # Safety
///
/// `out` is null or writable for `cap` bytes; `needed` is null or writable.
pub(super) unsafe fn copy_out(
    text: &str,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let wanted = text.len().saturating_add(1);
    if let Some(needed) = needed.as_mut() {
        *needed = wanted;
    }
    if out.is_null() || cap < wanted {
        return Status::BufferTooSmall.code();
    }
    let room = core::slice::from_raw_parts_mut(out.cast::<u8>(), wanted);
    let Some(body) = room.get_mut(..text.len()) else {
        // Unreachable: `wanted` is one more than `text.len()`. Written as a refusal rather than
        // an index so that the slice above is the only place a length is trusted.
        return Status::BufferTooSmall.code();
    };
    body.copy_from_slice(text.as_bytes());
    substitute_nul(body);
    if let Some(last) = room.last_mut() {
        *last = 0;
    }
    Status::Ok.code()
}

#[cfg(test)]
mod tests {
    use super::{SUBSTITUTE, substitute_nul};

    /// ADR 9030: each zero byte of the text becomes U+001A, one byte for one, so the length — and
    /// with it `needed` and every byte offset into the same text — is unchanged.
    #[test]
    fn a_zero_byte_becomes_the_substitute_and_the_length_stays() {
        let mut text = *b"a\0b";
        substitute_nul(&mut text);
        assert_eq!(&text, b"a\x1Ab");
        assert_eq!(SUBSTITUTE, 0x1A);
    }
}
