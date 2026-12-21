//! Fuzzes the reader of ISO 8601's date and time representations, which holds a document's date
//! strings (ISO 32000-2 §7.9.4, a PDF date; §14.3's `/CreationDate`, `/ModDate`) to the forms
//! ISO 19005's validator admits.
//!
//! A date is a text string a producer wrote, and the reader walks its digits, separators, fraction
//! and zone designator by the grammar of the working draft's clause 4. Beyond never panicking,
//! two properties are under test:
//!
//! - **The reading is a function of the text**: the same string gives the same form, or the same
//!   refusal, twice.
//! - **A form describes the text it was read from**: printing an admitted form states a
//!   representation no longer than a bounded notation, and the zone, read on its own, is one the
//!   expressions format answers for or declines by name.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pdf_archive::iso_8601::{read, zone_in_the_expressions_format};

/// The longest notation a form prints: `YYYY-MM-DDThh:mm:ss.ffffffffffffffffZ`-sized, with room
/// for a long fraction, which the form describes by its length rather than its digits.
const LONGEST_NOTATION: usize = 4096;

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let form = read(text);
    assert_eq!(form, read(text), "the same text read two ways");
    if let Ok(form) = form {
        let printed = form.to_string();
        assert!(
            !printed.is_empty() && printed.len() <= LONGEST_NOTATION,
            "a form prints as {} bytes",
            printed.len()
        );
    }
    assert_eq!(
        zone_in_the_expressions_format(text),
        zone_in_the_expressions_format(text),
        "the same zone read two ways"
    );
});
