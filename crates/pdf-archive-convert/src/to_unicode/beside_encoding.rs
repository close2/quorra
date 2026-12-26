//! The map written beside an `/Encoding` this conversion gives a font.
//!
//! ISO 19005-2 section 6.2.11.6 asks one of two predefined encodings of a nonsymbolic `TrueType`
//! font. Where the producer stated none, the one written is chosen by the glyphs: each code still
//! reaches the glyph it reached. But an encoding also names a character for each code, and §9.10.2
//! reads a font's text by those names where it has no `/ToUnicode`. A subset numbered from 0x21
//! reaches its glyphs by the codes alone, and would read as `!`, `"` and `#`, which nobody stated.
//!
//! So a map goes beside such an encoding. §9.10.2 has it answer before the encoding, and it says
//! what the source says: the characters its own map, names and program state, and U+FFFD for a
//! shown code none of them names (ADR 10272).

use std::collections::{BTreeMap, BTreeSet};

use pdf_archive::Target;
use pdf_font::{Code, LoadedFont};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Object};

use super::unknown::{UNKNOWN, asks_for_a_replacement};
use super::{UNUSABLE, cmap_stream, producer_map, usable};

/// The map [`map_beside`] writes.
pub(in super::super) struct Beside {
    /// The `/ToUnicode` stream.
    pub(in super::super) stream: Object,
    /// How many of the codes shown the source states no character for.
    pub(in super::super) unknown: usize,
    /// How many different codes are shown.
    pub(in super::super) shown: usize,
}

/// The map that keeps `after`, the font with its new encoding, saying what `before`, the font as
/// the source states it, says of each code in `shown`; `None` where it says that already.
///
/// The map holds every code the source states a character for, shown or not, so that nothing a
/// `/ToUnicode` of the producer's says is lost by standing in its place. Where this reader did not
/// read that one whole there is none to write: what it did not read may name the code.
pub(in super::super) fn map_beside(
    (document, target): (&Document, Target),
    dict: &Dictionary,
    (before, after): (&LoadedFont, &LoadedFont),
    shown: &[Vec<u8>],
) -> Option<Beside> {
    let producer = producer_map(document, dict);
    if producer.as_ref().is_some_and(|map| {
        map.truncated().is_some() || map.unread_count() > 0 || map.unread_map().is_some()
    }) {
        return None;
    }
    let shown: BTreeSet<u8> = shown.iter().flatten().copied().collect();
    if shown
        .iter()
        .all(|&code| stated(before, code) == stated(after, code))
    {
        return None;
    }
    let mut mapping: BTreeMap<u8, String> = (0..=u8::MAX)
        .filter_map(|code| Some((code, stated(before, code)?)))
        .collect();
    let mut unknown = 0_usize;
    for &code in &shown {
        let text = mapping.entry(code).or_insert_with(|| UNKNOWN.to_owned());
        // A private-use value this conversion would add asks more of the page than the page states.
        let is_the_producers = producer
            .as_ref()
            .is_some_and(|map| usable(map, Code::single_byte(code)).is_some());
        if !is_the_producers && asks_for_a_replacement(target, text) {
            UNKNOWN.clone_into(text);
        }
        if text.contains(UNKNOWN) {
            unknown = unknown.saturating_add(1);
        }
    }
    Some(Beside {
        stream: cmap_stream(&mapping),
        unknown,
        shown: shown.len(),
    })
}

/// What the file states `code` means in `font`, a value no reader may take for a character left out.
fn stated(font: &LoadedFont, code: u8) -> Option<String> {
    let mut text = String::new();
    (font.stated_text(Code::single_byte(code), &mut text)
        && !text.is_empty()
        && !text.contains(UNUSABLE))
    .then_some(text)
}
