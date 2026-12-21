//! Fuzzes ISO 19162's Well Known Text, the string a `/WKT` entry of a coordinate system
//! dictionary carries (ISO 32000-2 §12.10.2, Table 266's `/WKT`).
//!
//! The string is a document's bytes read as text, and the reader nests tokens to a bound, parses
//! numbers and quoted text, and then turns the tree into a reference system. Beyond never
//! panicking, two properties are under test:
//!
//! - **The reading is a function of the string**: the same text gives the same tree, or the same
//!   error, twice.
//! - **A system is only read out of a string that is Well Known Text**: where `from_wkt` answers
//!   a system, `parse` read the same string as a tree.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pdf_model::geospatial::system::from_wkt;
use pdf_model::geospatial::wkt::parse;

fuzz_target!(|data: &[u8]| {
    // The entry is a PDF text string; what reaches the reader is the string it decodes to, so a
    // byte sequence that is no text is not an input to it.
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let tree = parse(text);
    assert_eq!(tree, parse(text), "the same string parsed two ways");
    if from_wkt(text).is_ok() {
        assert!(
            tree.is_ok(),
            "a system was read from a string `parse` refuses"
        );
    }
});
