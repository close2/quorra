//! A `/ToUnicode` `CMap` over codes of any length, and the codespace that splits a string into them.
//!
//! §9.10.3 gives the map a codespace of its own, and a composite font's strings hold codes of one
//! byte beside codes of two, so the ranges are read off the codes themselves.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use pdf_font::Code;
use pdf_font::tounicode::{Count, SourceCode, ToUnicode};

use super::super::fonts::embedded_cmap::RANGES_PER_BLOCK;
use super::{BFCHAR_LIMIT, UNUSABLE, utf16be};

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

/// What a map over the codes shown takes from `producer` so that a reader counts on for `unnamed`, the
/// codes no source names, as it does by the producer's own (ADRs 10218, 10278): each range that counts
/// to one of them, from the last code §9.10.3 defines of it to the last of them. `lengths`, the
/// codespace's, gains the first bytes these ranges need.
///
/// Such a range states its own first code. So one is taken only where the producer's map gives that
/// code this value, and a usable one, and where the codespace has room for it. A code left without is
/// for the caller to say ([`super::unknown::left_without`]).
pub(in super::super) fn counts_for(
    producer: &ToUnicode,
    unnamed: impl IntoIterator<Item = Code>,
    lengths: &mut BTreeMap<u8, u8>,
) -> Vec<Count> {
    let counted: Vec<(Code, String)> = unnamed
        .into_iter()
        .filter_map(|code| {
            let mut text = String::new();
            producer
                .append_carried(code, &mut text)
                .then_some((code, text))
        })
        .collect();
    if counted.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for mut count in producer.counts() {
        // Asked by what it gives the code and not by the length it is written in: a producer who
        // wrote a simple font's codes in two bytes is read by value (ADR 2972).
        let held = counted
            .iter()
            .filter(|(code, text)| gives(&count, *code, text));
        let Some(last) = held.map(|(code, _)| *code).max_by_key(|code| code.value()) else {
            continue;
        };
        count.length = last.length();
        let mut stated = String::new();
        let from = SourceCode {
            value: count.from,
            length: Some(count.length),
        };
        if !producer.append(from, &mut stated) || stated != count.text || stated.contains(UNUSABLE)
        {
            continue;
        }
        count.high = last.value();
        let first = |code: u32| {
            let shift = u32::from(count.length.saturating_sub(1)).saturating_mul(8);
            u8::try_from(code >> shift).unwrap_or(u8::MAX)
        };
        let needed = first(count.from)..=first(count.high);
        if needed
            .clone()
            .any(|byte| lengths.get(&byte).is_some_and(|of| *of != count.length))
        {
            continue;
        }
        lengths.extend(needed.map(|byte| (byte, count.length)));
        out.push(count);
    }
    out
}

/// Whether `count` reaches `text` at `code`.
fn gives(count: &Count, code: Code, text: &str) -> bool {
    let Some((at, begins)) = count.text.char_indices().next_back() else {
        return false;
    };
    (count.from..=count.high).contains(&code.value())
        && u32::from(begins)
            .checked_add(code.value().saturating_sub(count.from))
            .and_then(char::from_u32)
            .is_some_and(|reached| {
                text.strip_prefix(count.text.get(..at).unwrap_or_default())
                    .is_some_and(|rest| rest.chars().eq([reached]))
            })
}

/// The `/ToUnicode` `CMap` stating each code's characters (§9.10.3), and then `counts`
/// ([`counts_for`]).
pub(in super::super) fn to_unicode_text<'a>(
    lengths: &BTreeMap<u8, u8>,
    named: impl IntoIterator<Item = (Code, &'a str)>,
    counts: &[Count],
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
    for block in counts.chunks(BFCHAR_LIMIT) {
        let _ = writeln!(out, "{} beginbfrange", block.len());
        for count in block {
            let digits = usize::from(count.length).saturating_mul(2);
            let _ = writeln!(
                out,
                "<{:0digits$X}> <{:0digits$X}> <{}>",
                count.from,
                count.high,
                utf16be(&count.text)
            );
        }
        out.push_str("endbfrange\n");
    }
    out.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    out
}
