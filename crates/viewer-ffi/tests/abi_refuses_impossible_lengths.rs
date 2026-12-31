//! A length no array can have is refused before the array is read: `SIZE_MAX` is what a C host
//! passes where `ftell` answered -1, and a slice of that length is undefined behaviour to build
//! (`core::slice::from_raw_parts`' condition that the total size be no larger than `isize::MAX`).

use std::ffi::{CStr, c_int};
use std::ptr::null;

use viewer_ffi::{Events, Session, Status, Window, abi};

/// A length that is `-1` read as a `size_t`.
const NEVER: usize = usize::MAX;

/// The text argument of every call that takes one.
const NAME: &CStr = c"named";

/// Each entry point of a viewer that takes a caller's array, called with [`NEVER`] elements.
#[test]
fn a_viewer_refuses_a_length_no_array_can_have() {
    let viewer: *mut Session = abi::quorra_viewer_new(300, 200, 1.0);
    let mut batch: *mut Events = std::ptr::null_mut();
    // SAFETY: `viewer` is live and `batch` writable; the batch is what the next calls read.
    let made = unsafe { abi::quorra_scroll(viewer, 0.0, 0.0, &raw mut batch) };
    assert_eq!(made, Status::Ok.code());

    let mut events: *mut Events = std::ptr::null_mut();
    let (bytes, counts, floats) = ([0_u8; 4], [0_usize; 4], [0.0_f32; 4]);
    let (bytes, counts, floats) = (bytes.as_ptr(), counts.as_ptr(), floats.as_ptr());
    let name = NAME.as_ptr();
    let out = &raw mut events;
    let mut verdict = 0_u32;
    // SAFETY: every handle is live and every out-parameter writable. The lengths are the point: a
    // refusal reads nothing through the pointer beside one.
    let answers: Vec<(&str, c_int)> = unsafe {
        vec![
            (
                "quorra_open",
                abi::quorra_open(viewer, 1, bytes, NEVER, null(), null(), out),
            ),
            (
                "quorra_recipient_key, the certificate",
                abi::quorra_recipient_key(viewer, bytes, NEVER, bytes, 4, out),
            ),
            (
                "quorra_recipient_key, the key",
                abi::quorra_recipient_key(viewer, bytes, 4, bytes, NEVER, out),
            ),
            (
                "quorra_respond",
                abi::quorra_respond(viewer, 1, 0, name, 0, bytes, NEVER, out),
            ),
            (
                "quorra_policy_copy",
                abi::quorra_policy_copy(viewer, batch, 0, 0, bytes, NEVER, out),
            ),
            (
                "quorra_revocation_material",
                abi::quorra_revocation_material(viewer, 1, name, bytes, NEVER, out),
            ),
            (
                "quorra_supply",
                abi::quorra_supply(viewer, 0, bytes, NEVER, out),
            ),
            (
                "quorra_set_field_options",
                abi::quorra_set_field_options(viewer, name, counts, NEVER, out),
            ),
            (
                "quorra_attach",
                abi::quorra_attach(viewer, bytes, NEVER, name, null(), null(), 0, 0.0, 0.0, out),
            ),
            (
                "quorra_print_hold",
                abi::quorra_print_hold(viewer, counts, NEVER, 0, &raw mut verdict),
            ),
            (
                "quorra_measure",
                abi::quorra_measure(
                    viewer,
                    floats,
                    NEVER / 8,
                    0,
                    std::ptr::null_mut(),
                    0,
                    std::ptr::null_mut(),
                ),
            ),
            (
                "quorra_event_policy_bind",
                abi::quorra_event_policy_bind(
                    batch,
                    0,
                    0,
                    bytes,
                    NEVER,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    0,
                    std::ptr::null_mut(),
                ),
            ),
        ]
    };
    for (call, answer) in answers {
        assert_eq!(answer, Status::OutOfRange.code(), "{call}");
    }
    assert!(events.is_null(), "a refusal hands back nothing");
    // SAFETY: both came from this file's calls and are freed once.
    unsafe {
        abi::quorra_events_free(batch);
        abi::quorra_viewer_free(viewer);
    }
}

/// The two ways a print job is opened.
#[test]
fn a_print_job_refuses_a_length_no_array_can_have() {
    let mut job = std::ptr::null_mut();
    let bytes = [0_u8; 4];
    let (bytes, name, out) = (bytes.as_ptr(), NAME.as_ptr(), &raw mut job);
    // SAFETY: `job` is writable; a refusal reads nothing through `bytes`.
    let answers = unsafe {
        [
            abi::quorra_print_job_open(bytes, NEVER, name, null(), out),
            abi::quorra_print_job_open_in(bytes, NEVER, name, null(), null(), out),
        ]
    };
    assert_eq!(answers, [Status::OutOfRange.code(); 2]);
    assert!(job.is_null());
}

/// The calls of a window that take an array.
#[test]
fn a_window_refuses_a_length_no_array_can_have() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc/PDF20_AN001-BPC.pdf")
        .to_string_lossy()
        .into_owned();
    let path = std::ffi::CString::new(path).unwrap_or_default();
    let mut window: *mut Window = std::ptr::null_mut();
    // SAFETY: `path` is NUL-terminated and `window` writable.
    let opened = unsafe { abi::quorra_window_open(path.as_ptr(), null(), &raw mut window) };
    assert_eq!(opened, Status::Ok.code());
    let (sizes, options, lines) = ([0_i32; 4], [0_usize; 4], [0_u32; 4]);
    let (mut changed, mut again) = (false, 0_u32);
    // SAFETY: `window` is live; a refusal reads nothing through the arrays.
    let answers = unsafe {
        [
            abi::quorra_window_controls_measured(
                window,
                sizes.as_ptr(),
                NEVER / 8,
                std::ptr::null_mut(),
            ),
            abi::quorra_window_set_field_options(window, NAME.as_ptr(), options.as_ptr(), NEVER),
            abi::quorra_window_steps_in_sight(
                window,
                lines.as_ptr(),
                lines.as_ptr(),
                NEVER,
                1.0,
                &raw mut changed,
                &raw mut again,
            ),
        ]
    };
    assert_eq!(answers, [Status::OutOfRange.code(); 3]);
    // SAFETY: the window came from the call above and is freed once.
    unsafe { abi::quorra_window_free(window) };
}
