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
//! the count is a reader's choice where the methods fail, so the name would answer. The character is
//! then lost, which [`Beside::lost`] says, unless the font can do without the encoding.
//!
//! **A producer's map this reader did not read whole is no reason to write none** (ADR 10514). Without a
//! map the encoding's names would speak for every code that map is not known to state. Where it goes on
//! past a bound of this reader's it stays, and what it is not known to say goes in beside it
//! ([`super::added`]). Where a part of it cannot be in the archive, an entry that is no entry or a base
//! that does not decode, the map written holds what was read. Either way a code shown that nothing read
//! names is U+FFFD, and [`Beside::unread`] says what of the font's map was not read.

use std::collections::{BTreeMap, BTreeSet};

use pdf_archive::survey::SelectedFont;
use pdf_archive::{Level, Target};
use pdf_font::{Code, LoadedFont};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Object};

use super::added::{beside_the_producers, holds_more};
use super::by_code::{Gathered, gathered, key};
use super::chain::Stated;
use super::said::{Said, Source};
use super::unknown::{UNKNOWN, UnknownCharacters, what_was_not_read};
use super::{characters_for, stream_object};

/// The map [`map_beside`] writes.
#[derive(Debug)]
pub(in super::super) struct Beside {
    /// The `/ToUnicode` stream.
    pub(in super::super) stream: Object,
    /// How many of the codes shown it says are unknown.
    pub(in super::super) unknown: usize,
    /// How many different codes are shown.
    pub(in super::super) shown: usize,
    /// The codes whose counted character the archive does not give; `None` where it gives each.
    pub(in super::super) lost: Option<UnknownCharacters>,
    /// Whether the encoding's name for a code is what loses one of them, and not the count alone.
    pub(in super::super) lost_to_a_name: bool,
    /// What this reader did not read of the producer's map, to stand after a line on the codes that
    /// read as unknown; empty where there is nothing to say of it.
    pub(in super::super) unread: String,
}

/// What stands in the font's `/ToUnicode` where [`map_beside`] writes none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum Otherwise {
    /// The producer's own map, or that map written as this reader read it (`Rewrite::FontMapsAsRead`).
    TheProducers {
        /// Whether the map is written as read, whose own line then names each entry that could not be.
        as_read: bool,
    },
    /// A map gathered from what this reader read, which holds nothing it did not.
    WhatWasRead,
}

/// The map that keeps `after`, the font with its new encoding, saying what `before`, the font as
/// the source states it, says of each code `used` shows; `None` where it says that already.
///
/// The map holds every code the source states a character for, shown or not, so that nothing a
/// `/ToUnicode` of the producer's says is lost by standing in its place.
pub(in super::super) fn map_beside(
    (document, target): (&Document, Target),
    dict: &Dictionary,
    (before, after): (&LoadedFont, &LoadedFont),
    used: &SelectedFont,
    otherwise: Otherwise,
) -> Option<Beside> {
    let producer = Stated::of(document, dict);
    let producer = producer.as_ref();
    // The archive is held to what a reader of this one's depth finds in it, and the source to all it says.
    let to_the_depth = producer.map(Stated::to_the_depth);
    // Each byte of a simple font's string is a code (ISO 32000-2 §9.6.1), and what is shown only under
    // an `/ActualText` is read by that (§14.9.4).
    let mut shown: BTreeMap<u8, bool> = BTreeMap::new();
    for (text, around) in &used.shown {
        for &code in text {
            *shown.entry(code).or_default() |= around.unreplaced;
        }
    }
    let source = Source::of((document, target), dict, before, producer);
    let archive = Source::of((document, target), dict, after, to_the_depth.as_ref());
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
    let kept = producer
        .filter(|map| matches!(otherwise, Otherwise::TheProducers { .. }) && holds_more(map))
        .and_then(|map| in_the_producers((document, dict, map), &said, is_unknown));
    let map_kept = kept.is_some();
    let written = match kept {
        Some(written) => written,
        None => Written::of(gathered(
            producer.map(Stated::read),
            &said,
            is_unknown,
            true,
        )?)?,
    };
    let lost: Vec<Code> = said
        .iter()
        .map(|(code, _)| *code)
        .filter(|code| written.lost.contains(&key(*code)))
        .filter(|code| u8::try_from(code.value()).is_ok_and(|code| shown.get(&code) == Some(&true)))
        .collect();
    let count = lost.len();
    let unknown = written
        .unknown
        .iter()
        .filter(|(_, value)| is_shown(*value))
        .count();
    // Without a code that reads as unknown there is one thing to say: what is in the archive no more.
    let base_gone = producer
        .and_then(Stated::unread_map)
        .filter(|_| unknown == 0 && !map_kept)
        .map(|why| {
            format!(
                "; part of the font's ToUnicode was not read, because {}, and is not in the archive",
                why.describe()
            )
        });
    let unread = base_gone.unwrap_or_else(|| {
        producer
            .filter(|_| unknown > 0)
            .map_or_else(String::new, |map| {
                let entries = match otherwise {
                    Otherwise::TheProducers { as_read: true } => 0,
                    _ => map.read().unread_count(),
                };
                what_was_not_read(map.read().truncated(), entries, map.unread_map())
            })
    });
    Some(Beside {
        stream: written.stream,
        unknown,
        shown: shown.len(),
        lost: (count > 0).then(|| {
            UnknownCharacters::of(
                document,
                (dict, &used.name),
                producer,
                (count, count, shown.len()),
            )
        }),
        lost_to_a_name: lost.into_iter().any(named_by_the_encoding),
        unread,
    })
}

/// What [`map_beside`] writes, before it is counted.
struct Written {
    stream: Object,
    /// The codes, by length and value, whose counted character it does not give.
    lost: BTreeSet<(u8, u32)>,
    /// The codes, by length and value, it says are unknown.
    unknown: BTreeSet<(u8, u32)>,
}

impl Written {
    /// A map gathered again; `None` where it states nothing.
    fn of(gathered: Gathered) -> Option<Self> {
        Some(Self {
            stream: stream_object(gathered.program?),
            lost: gathered.lost,
            unknown: gathered.unknown,
        })
    }
}

/// The producer's map with what `said` has and it is not known to state, U+FFFD for each code
/// `is_unknown` names that has no character; `None` where it does not take the entries.
///
/// Every count of the producer's stays with its map. One for a code `is_unknown` names is lost as it is
/// from a map gathered again: the encoding's name would answer before it.
fn in_the_producers(
    (document, dict, producer): (&Document, &Dictionary, &Stated),
    said: &[(Code, Said)],
    is_unknown: impl Fn(Code) -> bool,
) -> Option<Written> {
    let mut lost = BTreeSet::new();
    let said: Vec<(Code, Said)> = said
        .iter()
        .map(|(code, said)| {
            if said.stated().is_some() || !is_unknown(*code) {
                return (*code, said.clone());
            }
            if matches!(said, Said::Counted(_)) {
                lost.insert(key(*code));
            }
            (*code, Said::Stated(UNKNOWN.to_owned()))
        })
        .collect();
    let unknown = said
        .iter()
        .filter(|(_, said)| said.stated().is_some_and(|text| text.contains(UNKNOWN)))
        .map(|(code, _)| key(*code))
        .collect();
    Some(Written {
        stream: beside_the_producers(document, dict, producer.read(), &said)?,
        lost,
        unknown,
    })
}
