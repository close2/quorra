//! A float that is not finite and a string that is not UTF-8 are refused by status at the session
//! entry points, as the `quorra_window_*` ones refuse them (review 2501's I10 and I11, ADR 9053).

use viewer_ffi::{Events, Session, Status};

/// A viewer with nothing open, freed by the caller with [`release`].
fn viewer() -> *mut Session {
    viewer_ffi::abi::quorra_viewer_new(300, 200, 1.0)
}

/// Frees the viewer and what a call allocated, if it allocated anything.
fn release(viewer: *mut Session, events: *mut Events) {
    // SAFETY: each is null or what this file's calls allocated, freed once here.
    unsafe {
        viewer_ffi::abi::quorra_events_free(events);
        viewer_ffi::abi::quorra_viewer_free(viewer);
    }
}

/// Scroll, zoom, resize and pointer with a NaN or an infinity answer
/// `QUORRA_NUMBER_OUT_OF_RANGE` and hand back no events; finite numbers are taken.
#[test]
fn a_number_that_is_not_finite_is_refused() {
    let session = viewer();
    let mut events: *mut Events = std::ptr::null_mut();
    let refused = Status::OutOfRange64.code();
    // SAFETY: `session` and `events` are live and writable for every call.
    let answers = unsafe {
        [
            viewer_ffi::abi::quorra_scroll(session, f32::NAN, 0.0, &raw mut events),
            viewer_ffi::abi::quorra_scroll(session, 0.0, f32::INFINITY, &raw mut events),
            viewer_ffi::abi::quorra_zoom(session, 3, f32::NAN, &raw mut events),
            viewer_ffi::abi::quorra_resize(session, 300, 200, f32::NEG_INFINITY, &raw mut events),
            viewer_ffi::abi::quorra_pointer(session, f32::NAN, 1.0, 0, &raw mut events),
        ]
    };
    assert_eq!(answers, [refused; 5]);
    assert!(events.is_null(), "a refusal hands back nothing");
    // SAFETY: as above.
    let taken = unsafe { viewer_ffi::abi::quorra_scroll(session, 0.0, 10.0, &raw mut events) };
    assert_eq!(taken, Status::Ok.code());
    release(session, events);
}

/// A trust anchor's name, a trusted list's source, an audience's name and its language tag that
/// are not UTF-8 answer `QUORRA_NOT_UTF8` rather than being read with U+FFFD in their place.
#[test]
fn a_string_that_is_not_utf8_is_refused() {
    let session = viewer();
    let mut events: *mut Events = std::ptr::null_mut();
    let bad = c"\xff".as_ptr();
    let good = c"anchor".as_ptr();
    let certificate = [0x30_u8, 0x00];
    let pointers = [certificate.as_ptr()];
    let lengths = [certificate.len()];
    let names = [bad];
    let not_utf8 = Status::NotUtf8.code();
    // SAFETY: every array is live for its count, every string NUL-terminated, `events` writable.
    let answers = unsafe {
        [
            viewer_ffi::abi::quorra_trust_anchors(
                session,
                pointers.as_ptr(),
                lengths.as_ptr(),
                names.as_ptr(),
                1,
                std::ptr::null(),
                0,
                0,
                &raw mut events,
            ),
            viewer_ffi::abi::quorra_trust_anchors(
                session,
                pointers.as_ptr(),
                lengths.as_ptr(),
                [good].as_ptr(),
                1,
                bad,
                0,
                0,
                &raw mut events,
            ),
            viewer_ffi::abi::quorra_audience(
                session,
                names.as_ptr(),
                1,
                std::ptr::null(),
                0,
                std::ptr::null(),
                0,
                std::ptr::null(),
                &raw mut events,
            ),
            viewer_ffi::abi::quorra_audience(
                session,
                std::ptr::null(),
                0,
                std::ptr::null(),
                0,
                std::ptr::null(),
                0,
                bad,
                &raw mut events,
            ),
        ]
    };
    assert_eq!(answers, [not_utf8; 4]);
    assert!(events.is_null(), "a refusal hands back nothing");
    release(session, events);
}

/// A sheet's corner that is not finite, and a scale that is not finite and positive, answer
/// `QUORRA_NUMBER_OUT_OF_RANGE` at both print calls, before the document is asked anything.
#[test]
fn a_sheet_no_printer_has_is_refused_as_a_number_out_of_range() {
    let session = viewer();
    let mut events: *mut Events = std::ptr::null_mut();
    let refused = Status::OutOfRange64.code();
    let sheet = [0.0_f32, 0.0, 612.0, 792.0];
    let endless = [0.0_f32, 0.0, f32::INFINITY, 792.0];
    // SAFETY: `session` and `events` are live and writable, and each sheet is four floats.
    let answers = unsafe {
        [
            viewer_ffi::abi::quorra_print(session, sheet.as_ptr(), f32::NAN, &raw mut events),
            viewer_ffi::abi::quorra_print(session, sheet.as_ptr(), 0.0, &raw mut events),
            viewer_ffi::abi::quorra_print(session, endless.as_ptr(), 1.0, &raw mut events),
            viewer_ffi::abi::quorra_print_placed(
                session,
                sheet.as_ptr(),
                1.0,
                0.0,
                &raw mut events,
            ),
            viewer_ffi::abi::quorra_print_placed(
                session,
                endless.as_ptr(),
                1.0,
                1.0,
                &raw mut events,
            ),
        ]
    };
    assert_eq!(answers, [refused; 5]);
    assert!(events.is_null(), "a refusal hands back nothing");
    release(session, events);
}
