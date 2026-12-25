//! A `/ToUnicode` `CMap` over codes of any length, and the codespace that splits a string into them.
//!
//! §9.10.3 gives the map a codespace of its own, and a composite font's strings hold codes of one
//! byte beside codes of two, so the ranges are read off the codes themselves.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use pdf_font::Code;

use super::super::fonts::embedded_cmap::RANGES_PER_BLOCK;
use super::{BFCHAR_LIMIT, utf16be};

/// How many bytes the codes beginning with each byte take: what makes a codespace of ranges that
/// splits every shown string as the source's did.
///
/// §9.7.6.2 matches a string's next bytes against the codespace ranges, first byte first; with one
/// length for each first byte the match is decided by it.
///
/// `None` where one first byte begins codes of two lengths, or a code's length is none a `CMap`
/// spells: no codespace states that.
pub(in super::super) fn lengths_by_first_byte(
    codes: impl IntoIterator<Item = Code>,
) -> Option<BTreeMap<u8, u8>> {
    let mut lengths = BTreeMap::new();
    for code in codes {
        let length = code.length();
        if !(1..=4).contains(&length) {
            return None;
        }
        let first = first_byte(code);
        if *lengths.entry(first).or_insert(length) != length {
            return None;
        }
    }
    Some(lengths)
}

/// The first byte of a code's spelling.
fn first_byte(code: Code) -> u8 {
    let [a, b, c, d] = code.value().to_be_bytes();
    match code.length() {
        4 => a,
        3 => b,
        2 => c,
        _ => d,
    }
}

/// A code's spelling in a `CMap` file: its bytes in hexadecimal.
pub(in super::super) fn spelling(code: Code) -> String {
    let digits = usize::from(code.length()).saturating_mul(2);
    format!("<{:0digits$X}>", code.value())
}

/// The codespace ranges `lengths` asks for, each a run of first bytes whose codes are one length.
fn codespace(lengths: &BTreeMap<u8, u8>) -> Vec<(String, String)> {
    let mut runs: Vec<(u8, u8, u8)> = Vec::new();
    for (&byte, &length) in lengths {
        match runs.last_mut() {
            Some((_, high, of)) if *of == length && high.checked_add(1) == Some(byte) => {
                *high = byte;
            }
            _ => runs.push((byte, byte, length)),
        }
    }
    runs.into_iter()
        .map(|(low, high, length)| {
            let rest = usize::from(length.saturating_sub(1));
            (
                format!("<{low:02X}{}>", "00".repeat(rest)),
                format!("<{high:02X}{}>", "FF".repeat(rest)),
            )
        })
        .collect()
}

/// The `begincodespacerange` blocks both `CMap`s state.
pub(in super::super) fn codespace_text(out: &mut String, lengths: &BTreeMap<u8, u8>) {
    // Writing into a `String` cannot fail, so each `write!` result here is discarded deliberately.
    for block in codespace(lengths).chunks(RANGES_PER_BLOCK) {
        let _ = writeln!(out, "{} begincodespacerange", block.len());
        for (low, high) in block {
            let _ = writeln!(out, "{low} {high}");
        }
        out.push_str("endcodespacerange\n");
    }
}

/// The `/ToUnicode` `CMap` stating each code's characters (§9.10.3).
pub(in super::super) fn to_unicode_text<'a>(
    lengths: &BTreeMap<u8, u8>,
    named: impl IntoIterator<Item = (Code, &'a str)>,
) -> String {
    let mut out = String::from(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
         /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
         /CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n",
    );
    codespace_text(&mut out, lengths);
    let named: Vec<(Code, &str)> = named.into_iter().collect();
    for block in named.chunks(BFCHAR_LIMIT) {
        let _ = writeln!(out, "{} beginbfchar", block.len());
        for (code, text) in block {
            let _ = writeln!(out, "{} <{}>", spelling(*code), utf16be(text));
        }
        out.push_str("endbfchar\n");
    }
    out.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    out
}
