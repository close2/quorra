//! The map written beside an `/Encoding` this conversion gives a font.
//!
//! ISO 19005-2 section 6.2.11.6 asks one of two predefined encodings of a nonsymbolic `TrueType`
//! font. Where the producer stated none, the one written is chosen by the glyphs: each code still
//! reaches the glyph it reached. But an encoding also names a character for each code, and §9.10.2
//! reads a font's text by those names where it has no `/ToUnicode`. A subset numbered from 0x21
//! reaches its glyphs by the codes alone, and would read as `!`, `"` and `#`, which nobody stated.
//!
//! So a map goes beside such an encoding. §9.10.2 has it answer before the encoding, and it says
//! what the source says of each code ([`super::said`]), which leaves three kinds of code (ADRs 10272,
//! 10302):
//!
//! - one the file states a character for has that character, whether a page shows it or not;
//! - one a page shows, which the encoding names and the file does not, is U+FFFD;
//! - one neither names is left out, and where this reader counts on for it in the source, the map holds
//!   the count.
//!
//! **A counted code the encoding names has no count left**: the name is a method of the clause's and
//! the count is a reader's choice where the methods fail, so the name would answer. The map then states
//! the character as this reader's, or U+FFFD ([`Counting`]), which [`Beside::lost`] says, unless the font
//! can do without the encoding.

use std::collections::BTreeMap;

use pdf_archive::survey::SelectedFont;
use pdf_archive::{Level, Target};
use pdf_font::tounicode::ToUnicode;
use pdf_font::{Code, LoadedFont};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Object};

use super::by_code::{gathered, key};
use super::said::{Said, Source};
use super::unknown::{Counting, UnknownCharacters};
use super::{characters_for, producer_map, stream_object};

/// The map [`map_beside`] writes.
#[derive(Debug)]
pub(in super::super) struct Beside {
    /// The `/ToUnicode` stream.
    pub(in super::super) stream: Object,
    /// How many of the codes shown it says are unknown.
    pub(in super::super) unknown: usize,
    /// How many different codes are shown.
    pub(in super::super) shown: usize,
    /// The codes whose counted character the archive does not give, or states as this reader's; `None`
    /// where the count itself is kept for each.
    pub(in super::super) lost: Option<UnknownCharacters>,
    /// Whether the encoding's name for a code is what loses one of them, and not the count alone.
    pub(in super::super) lost_to_a_name: bool,
}

/// What stands in the font's `/ToUnicode` where [`map_beside`] writes none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum Otherwise {
    /// The producer's own map, or that map written as this reader read it (`Rewrite::FontMapsAsRead`).
    TheProducers {
        /// Whether what this reader could not read of it goes.
        as_read: bool,
    },
    /// A map gathered from what this reader read, which holds nothing it did not.
    WhatWasRead,
}

impl Otherwise {
    /// Whether the archive keeps an entry of `map` this reader did not read, which may name a code.
    fn keeps_what_was_not_read(self, map: &ToUnicode) -> bool {
        match self {
            Self::WhatWasRead => false,
            Self::TheProducers { as_read } => {
                map.truncated().is_some()
                    || map.unread_map().is_some()
                    || (map.unread_count() > 0 && !as_read)
            }
        }
    }
}

/// The map that keeps `after`, the font with its new encoding, saying what `before`, the font as
/// the source states it, says of each code `used` shows; `None` where it says that already.
///
/// The map holds every code the source states a character for, shown or not, so that nothing a
/// `/ToUnicode` of the producer's says is lost by standing in its place. Where the archive keeps an
/// entry this reader did not read there is none to write: that entry may name the code.
pub(in super::super) fn map_beside(
    (document, target, counting): (&Document, Target, Counting),
    dict: &Dictionary,
    (before, after): (&LoadedFont, &LoadedFont),
    used: &SelectedFont,
    otherwise: Otherwise,
) -> Option<Beside> {
    let producer = producer_map(document, dict);
    let producer = producer.as_ref();
    if producer.is_some_and(|map| otherwise.keeps_what_was_not_read(map)) {
        return None;
    }
    // Each byte of a simple font's string is a code (ISO 32000-2 §9.6.1), and what is shown only under
    // an `/ActualText` is read by that (§14.9.4).
    let mut shown: BTreeMap<u8, bool> = BTreeMap::new();
    for (text, around) in &used.shown {
        for &code in text {
            *shown.entry(code).or_default() |= around.unreplaced;
        }
    }
    let of = |font| Source::of((document, target), dict, font, producer);
    let (source, archive) = (of(before), of(after));
    let says = |source: &Source<'_>, code: u8| {
        let read_back = shown.get(&code).copied().unwrap_or_default();
        source.says(Code::single_byte(code), read_back)
    };
    if shown
        .keys()
        .all(|&code| says(&source, code) == says(&archive, code))
    {
        return None;
    }
    let said: Vec<(Code, Said)> = (0..=u8::MAX)
        .map(|code| (Code::single_byte(code), says(&source, code)))
        .collect();
    let named_by_the_encoding = |code: Code| {
        after
            .selected_glyph_name(code)
            .is_some_and(|name| characters_for(document, dict, name).is_some())
    };
    let is_shown = |value: u32| u8::try_from(value).is_ok_and(|code| shown.contains_key(&code));
    // A shown code the encoding leaves without a glyph has the font made symbolic by the next round
    // (ISO 19005-2 section 6.2.11.6), and a symbolic font owes a character for it at Levels U and A.
    let owes_a_character = matches!(target, Target::Two(Level::U | Level::A));
    let is_unknown = |code: Code| {
        is_shown(code.value())
            && (named_by_the_encoding(code)
                || (owes_a_character && after.glyph_needed_a_reader_chosen_mapping(code)))
    };
    let read_back =
        |code: Code| u8::try_from(code.value()).is_ok_and(|code| shown.get(&code) == Some(&true));
    let written = gathered(producer, &said, (is_unknown, true), |code, text| {
        counting.writes(text, read_back(code))
    })?;
    let not_kept: Vec<Code> = said
        .iter()
        .map(|(code, _)| *code)
        .filter(|code| written.lost.contains(&key(*code)) || written.counted.contains(&key(*code)))
        .filter(|code| read_back(*code))
        .collect();
    let ours = not_kept
        .iter()
        .filter(|code| written.counted.contains(&key(**code)))
        .count();
    let lost = not_kept.len().saturating_sub(ours);
    Some(Beside {
        stream: stream_object(written.program?),
        unknown: written
            .unknown
            .iter()
            .filter(|(_, value)| is_shown(*value))
            .count(),
        shown: shown.len(),
        lost: (!not_kept.is_empty()).then(|| {
            UnknownCharacters::of(
                document,
                (dict, &used.name),
                producer,
                (lost, lost, shown.len()),
            )
            .with_written(ours)
        }),
        lost_to_a_name: not_kept.into_iter().any(named_by_the_encoding),
    })
}
