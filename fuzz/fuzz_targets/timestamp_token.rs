//! Fuzzes RFC 3161's time-stamp token as ISO 32000-2 §12.8.5 carries it: a CMS `SignedData` whose
//! encapsulated content is a `TSTInfo`, read whole by `pdf_signature::timestamp` (review 2366,
//! Z03).
//!
//! `cms` stops at `SignedData::timestamp_imprint`, which reads the token as far as its imprint and
//! no further; this is the rest of it — the policy, the serial number, the instant — read both
//! through the CMS object (`token_of`) and from the `TSTInfo`'s own bytes (`tst_info`), which is how
//! a document timestamp and a signature's unsigned attribute each reach it.
//!
//! Properties: no panic, and **nothing read outgrows its input** — the policy, the imprint and the
//! serial number each come back as a slice of the bytes given, which is the crate's copy-free
//! design and what keeps a stranger's token from being turned into allocation.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pdf_signature::{cms, timestamp};

/// Whether `part` lies inside `whole`, by address.
fn within(whole: &[u8], part: &[u8]) -> bool {
    let range = whole.as_ptr_range();
    let inside = part.as_ptr_range();
    part.is_empty() || (range.start <= inside.start && inside.end <= range.end)
}

/// The three slices a `TSTInfo` hands back, each a part of `whole`.
fn read_from(whole: &[u8], info: &timestamp::TstInfo<'_>) {
    for (name, part) in [
        ("policy", info.policy),
        ("imprint", info.imprint),
        ("serial number", info.serial_number),
    ] {
        assert!(
            within(whole, part),
            "the token's {name} is not a part of its input"
        );
    }
}

fuzz_target!(|data: &[u8]| {
    if let Ok(info) = timestamp::tst_info(data) {
        read_from(data, &info);
    }
    if let Ok(signed) = cms::signed_data(data) {
        let _ = signed.timestamp_imprint();
        if let Ok(info) = timestamp::token_of(&signed) {
            read_from(data, &info);
        }
    }
});
