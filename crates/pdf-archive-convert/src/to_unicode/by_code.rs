//! A `/ToUnicode` `CMap` over codes of any length, and the codespace that splits a string into them.
//!
//! §9.10.3 gives the map a codespace of its own, and a composite font's strings hold codes of one
//! byte beside codes of two, so the ranges are read off the codes themselves.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use pdf_font::Code;
use pdf_font::tounicode::{Count, SourceCode, ToUnicode};

use super::super::fonts::embedded_cmap::RANGES_PER_BLOCK;
use super::said::{Said, counted_by};
use super::unknown::UNKNOWN;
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
    spelled(code.length(), code.value())
}

/// The spelling of `value` in `length` bytes.
fn spelled(length: u8, value: u32) -> String {
    let digits = usize::from(length).saturating_mul(2);
    format!("<{value:0digits$X}>")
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

/// A map written over what the source says of a set of codes ([`gathered`]).
pub(in super::super) struct Gathered {
    /// The `CMap`, or `None` where there is nothing to state and nothing to count on from.
    pub(in super::super) program: Option<Vec<u8>>,
    /// What it reads as.
    pub(in super::super) map: ToUnicode,
    /// The codes, by length and value, whose counted character it does not give a reader.
    pub(in super::super) lost: BTreeSet<(u8, u32)>,
    /// The codes, by length and value, whose counted character it states as a mapping of its own.
    pub(in super::super) counted: BTreeSet<(u8, u32)>,
    /// The codes, by length and value, it says are unknown: U+FFFD.
    pub(in super::super) unknown: BTreeSet<(u8, u32)>,
}

/// The one map every route writes that gathers a font's characters again: what the file states of each
/// of `codes`, U+FFFD for each other code `is_unknown` names, and for the rest the counts of
/// `producer`'s that this reader goes on with ([`counts_for`]). `None` where one codespace cannot hold
/// the codes.
///
/// **A character this reader counted on to is written where `writes` has it** ([`super::unknown::Counting`],
/// ADR 10626) and the code would otherwise be U+FFFD or lose its count. A count that is kept states
/// nothing the producer did not, so it comes first.
///
/// A count that cannot be kept otherwise is lost, and the caller says so. Where another count would then answer
/// for its code, or `lost_is_unknown`, the code is U+FFFD: a character the source does not give it is
/// worse than none (ADR 10302). So is a code the source says nothing of that a count kept for another
/// reaches (ADR 10391).
pub(in super::super) fn gathered(
    producer: Option<&ToUnicode>,
    codes: &[(Code, Said)],
    (is_unknown, lost_is_unknown): (impl Fn(Code) -> bool, bool),
    writes: impl Fn(Code, &str) -> bool,
) -> Option<Gathered> {
    let mut lengths = lengths_by_first_byte(codes.iter().map(|(code, _)| *code))?;
    let mut counted = BTreeSet::new();
    let mut mapped: BTreeMap<(u8, u32), String> = BTreeMap::new();
    for (code, said) in codes {
        let text = match said {
            Said::Stated(text) => text,
            Said::Counted(text) if is_unknown(*code) && writes(*code, text) => {
                counted.insert(key(*code));
                text
            }
            Said::Counted(_) | Said::Unknown if is_unknown(*code) => UNKNOWN,
            Said::Counted(_) | Said::Unknown => continue,
        };
        mapped.insert(key(*code), text.to_owned());
    }
    let counts = producer.map_or_else(Vec::new, |producer| {
        let open: Vec<Code> = codes
            .iter()
            .filter(|(code, said)| {
                matches!(said, Said::Counted(_)) && !mapped.contains_key(&key(*code))
            })
            .map(|(code, _)| *code)
            .collect();
        counts_for(producer, open, &mut lengths, &mut mapped)
    });
    let written = |mapped: &BTreeMap<(u8, u32), String>| {
        (!mapped.is_empty() || !counts.is_empty())
            .then(|| to_unicode_text(&lengths, mapped, &counts).into_bytes())
    };
    let read = |program: &Option<Vec<u8>>| {
        program
            .as_deref()
            .map_or_else(ToUnicode::default, ToUnicode::parse)
    };
    let mut program = written(&mapped);
    let mut map = read(&program);
    let mut lost = BTreeSet::new();
    let mut unknown = BTreeSet::new();
    let mut ours: BTreeMap<(u8, u32), String> = BTreeMap::new();
    for (code, said) in codes {
        let text = match said {
            Said::Stated(_) => continue,
            Said::Unknown => {
                if !mapped.contains_key(&key(*code)) && counted_by(&map, *code).is_some() {
                    unknown.insert(key(*code));
                }
                continue;
            }
            Said::Counted(text) => text,
        };
        if counted.contains(&key(*code)) {
            continue;
        }
        if mapped.contains_key(&key(*code)) {
            lost.insert(key(*code));
            continue;
        }
        let now = counted_by(&map, *code);
        if now.as_ref() == Some(text) {
            continue;
        }
        if writes(*code, text) {
            ours.insert(key(*code), text.clone());
            continue;
        }
        lost.insert(key(*code));
        if now.is_some() || lost_is_unknown {
            unknown.insert(key(*code));
        }
    }
    if !unknown.is_empty() || !ours.is_empty() {
        counted.extend(ours.keys().copied());
        mapped.extend(unknown.iter().map(|code| (*code, UNKNOWN.to_owned())));
        mapped.append(&mut ours);
        program = written(&mapped);
        map = read(&program);
    }
    unknown.extend(
        mapped
            .iter()
            .filter(|(_, text)| text.contains(UNKNOWN))
            .map(|(code, _)| *code),
    );
    Some(Gathered {
        program,
        map,
        lost,
        counted,
        unknown,
    })
}

/// A code by its length and value.
pub(in super::super) const fn key(code: Code) -> (u8, u32) {
    (code.length(), code.value())
}

/// What a map takes from `producer` so that a reader counts on for `open`, the codes it states nothing
/// of, as it does by the producer's own (ADRs 10218, 10278): each range that counts to one of them, from
/// the last code §9.10.3 defines of it to the last of them. `lengths`, the codespace's, gains the first
/// bytes these ranges need.
///
/// Such a range states its own first code. Where the producer's map gives that code another value, a
/// single mapping over it, that value goes into `mapped` and answers before the range, as it did there
/// (ADR 10303). Where the first code can be stated neither way, or the codespace has no room, the range
/// is left out.
fn counts_for(
    producer: &ToUnicode,
    open: impl IntoIterator<Item = Code>,
    lengths: &mut BTreeMap<u8, u8>,
    mapped: &mut BTreeMap<(u8, u32), String>,
) -> Vec<Count> {
    let mut out = Vec::new();
    for count in producer.counts_reaching(open) {
        if count.text.contains(UNUSABLE) {
            continue;
        }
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
        let at = (count.length, count.from);
        if let Entry::Vacant(free) = mapped.entry(at) {
            let from = SourceCode {
                value: count.from,
                length: Some(count.length),
            };
            let mut stated = String::new();
            if !producer.append(from, &mut stated)
                || stated.is_empty()
                || stated.contains(UNUSABLE)
                || (stated.contains(UNKNOWN) && !producer.is_the_files_word(from))
            {
                continue;
            }
            if stated != count.text {
                free.insert(stated);
            }
        }
        lengths.extend(needed.map(|byte| (byte, count.length)));
        out.push(count);
    }
    out
}

/// The `/ToUnicode` `CMap` stating each code's characters (§9.10.3), and then `counts`
/// ([`counts_for`]). `mapped` is by a code's length and value.
fn to_unicode_text(
    lengths: &BTreeMap<u8, u8>,
    mapped: &BTreeMap<(u8, u32), String>,
    counts: &[Count],
) -> String {
    let mut out = String::from(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
         /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
         /CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n",
    );
    codespace_text(&mut out, lengths);
    let mapped: Vec<_> = mapped.iter().collect();
    for block in mapped.chunks(BFCHAR_LIMIT) {
        let _ = writeln!(out, "{} beginbfchar", block.len());
        for ((length, value), text) in block {
            let _ = writeln!(out, "{} <{}>", spelled(*length, *value), utf16be(text));
        }
        out.push_str("endbfchar\n");
    }
    for block in counts.chunks(BFCHAR_LIMIT) {
        let _ = writeln!(out, "{} beginbfrange", block.len());
        for count in block {
            let _ = writeln!(
                out,
                "{} {} <{}>",
                spelled(count.length, count.from),
                spelled(count.length, count.high),
                utf16be(&count.text)
            );
        }
        out.push_str("endbfrange\n");
    }
    out.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    out
}
