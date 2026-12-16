//! Fuzzes `print_job::xps::read`, the reader of RFC 0017's XPS packages (ADR 4428 point 1).
//!
//! A package is bytes: an OPC ZIP of XML parts and PNG and JPEG images, and the reader inflates,
//! tokenizes and decodes them, a JPEG part as far as its markers. Beyond never panicking, two
//! properties are under test:
//!
//! - **The budget holds.** The reader is given small limits, so a deflate or PNG bomb is refused
//!   by the count and not by the process running out of memory.
//! - **A package that reads draws.** Every list the reader returns is one `render-cpu` would be
//!   handed, so its clip and mask tables are consistent: each command names entries the list holds.
//!
//! The corpus is best seeded with packages `print_job::xps::write` made, which reach the page
//! markup instead of stopping at the container.

#![no_main]

use libfuzzer_sys::fuzz_target;
use print_job::xps::{Limits, read};

fuzz_target!(|bytes: &[u8]| {
    let limits = Limits {
        package_bytes: 1 << 22,
        image_bytes: 1 << 22,
        elements: 20_000,
        depth: 64,
        // A JPEG part is read as far as its markers: decoding it would start `pdf-sandbox`'s
        // worker for every input, and the decoder is that crate's to fuzz.
        decode_jpeg: false,
    };
    let Ok(lists) = read(bytes, &limits) else {
        return;
    };
    for list in &lists {
        for command in list.commands() {
            if let Some(clip) = command.clip() {
                assert!(list.clip(clip).is_some(), "a clip the list does not hold");
            }
            if let Some(mask) = command.mask() {
                assert!(
                    list.soft_mask(mask).is_some(),
                    "a mask the list does not hold"
                );
            }
        }
    }
});
