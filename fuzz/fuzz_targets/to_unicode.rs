//! Fuzzes ISO 32000-2 §9.10.3's `/ToUnicode` `CMap` reader, a parser of its own beside the
//! composite font's `CMap` that `cmap` fuzzes: `bfchar`, `bfrange` with array destinations, UTF-16
//! surrogates and a `usecmap` base chain (review 2366, Z01).
//!
//! The stream is the document's, so its bytes are as untrusted as any other, and text extraction
//! asks the map once per character a page shows. Three properties:
//!
//! - **Parsing terminates and never panics**, on its own and on a base, since Table 118's
//!   referencing `CMap` states only its differences and a lookup falls through to the base.
//! - **Every lookup returns**, for every one-byte code and every two-byte code the input's own
//!   byte pairs spell, unknown length and stated, and a lookup that finds text is one the map
//!   says it states. Every two-byte code would be 65 536 lookups an execution, most of them of
//!   codes no `CMap` in the input can name.
//! - **No code's text outgrows the stream by more than UTF-8 can**: a destination is written out in
//!   the stream and read as UTF-16BE, so two of its bytes become at most three of UTF-8 and a lone
//!   one at most U+FFFD's three. A literal string's destination is its bytes themselves, so the
//!   bound is three bytes of text for each byte of stream; a longer text would be invented by the
//!   reader. (An unterminated `(` running to the end of the stream is the case that drew the line
//!   here rather than at the stream's own length.)

#![no_main]

use libfuzzer_sys::fuzz_target;
use pdf_font::tounicode::{SourceCode, ToUnicode};

fuzz_target!(|data: &[u8]| {
    let base = ToUnicode::parse(data);
    let _ = base.resident_bytes();
    let _ = base.mappings().count();
    let map = ToUnicode::parse_on(data, Some(base));
    let _ = map.truncated();
    let _ = map.damaged();

    let mut text = String::new();
    let pairs = data
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u32::from(u16::from_be_bytes(*pair)));
    for value in (0..=0xFF_u32).chain(pairs) {
        for length in [None, Some(1), Some(2)] {
            let code = SourceCode { value, length };
            text.clear();
            let found = map.append(code, &mut text);
            assert!(
                text.len() <= data.len().saturating_mul(3),
                "code {value:#x} maps to {} bytes of text from a {}-byte stream",
                text.len(),
                data.len()
            );
            assert!(
                !found || map.states(code),
                "code {value:#x} found text it does not state"
            );
            let _ = map.char_for(code);
        }
    }
});
