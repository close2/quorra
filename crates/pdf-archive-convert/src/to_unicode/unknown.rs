//! The map of a font whose strings show codes the file states no character for.
//!
//! ISO 19005-2 section 6.2.11.7.2 asks a value for every code shown at Levels U and A, and
//! ISO 32000-2 §9.10.2 has methods that find none for some codes: a subsetter's `g37` drawn by
//! index says which glyph is painted and not which character it stands for. Every character the
//! file does state is written, from its dictionary or the program it embeds, in the order
//! `pdf_font::LoadedFont::stated_text` states (ADR 10098), and each code it
//! states none for is mapped to U+FFFD, the character Unicode defines for a value that is unknown.
//! That value is greater than zero and neither of the two the clause refuses, and it is a
//! placeholder all the same, which is what the clause's own note says a map should not hold: so it
//! is written only at the loss [`super::super::Loss::UnknownCharacter`], and no character is
//! guessed (ADR 10021).
//!
//! **A code shown only under an `/ActualText` loses nothing.** ISO 32000-2 §14.9.4 has that entry
//! stand in the place of what its sequence shows, so whoever reads the text back meets the
//! replacement and never the map's value; the code is mapped to U+FFFD, because the clause asks a
//! value of it, and is not counted as unknown (ADR 10150).
//!
//! **Where this reader did not read the font's own map whole, the file may state the character**
//! past this reader's bound, in an entry it could not read or in a base it did not read, and
//! [`UnknownCharacters`] says that (ADR 10100).
//!
//! **At part 4 no code is mapped to U+FFFD**, since that part only recommends a mapping, and a code
//! the file states no character for loses none by being left out. One kind does: a code past the last
//! one §9.10.3 defines of a range, for which this reader counts on (ADR 10218). A map written again
//! keeps the count ([`super::by_code::counts_for`], ADR 10278). Where it cannot, the archive reads
//! as less than the source did, and [`left_without`] finds the codes for the same loss (ADR 10279).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use pdf_archive::survey::SelectedFont;
use pdf_archive::{Level, Part, Target};
use pdf_font::tounicode::{MapUnread, ToUnicode};
use pdf_font::{Code, LoadedFont};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Object};

use super::super::shown_fonts::distinct_codes;
use super::by_code::{counts_for, lengths_by_first_byte, to_unicode_text};
use super::{
    UNUSABLE, characters_for, producer_map, said_unknown, stream_object, subtype_is, usable,
};

/// The three requirements a `/ToUnicode` map answers, each of which may take the loss.
pub(in super::super) const UNICODE_REQUIREMENTS: [&str; 3] = [
    "fonts/to-unicode-present",
    "fonts/to-unicode-values-are-usable",
    "fonts/to-unicode-maps-every-shown-code",
];

/// What a code is mapped to where the file states no character for it.
pub(in super::super) const UNKNOWN: &str = "\u{FFFD}";

/// A font whose map holds `UNKNOWN`, or leaves out codes this reader read a character for, and what of
/// its own map this reader did not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownCharacters {
    /// The font's `/BaseFont`, or its resource name where it states none.
    pub font: String,
    /// How many of the codes shown in it no character was found for.
    pub unknown: usize,
    /// How many different codes are shown in it.
    pub codes: usize,
    /// Whether the map leaves the codes out, as part 4 lets it, and holds no U+FFFD for them: each is
    /// one this reader counted on to a character for, past the last code a range defines.
    pub left_out: bool,
    /// The bound of this reader's that stopped it reading the font's own `/ToUnicode`, which may
    /// map some of those codes past it.
    pub map_cut_by: Option<&'static str>,
    /// How many entries of the font's own `/ToUnicode` this reader could not read.
    pub map_entries_unread: usize,
    /// Why this reader did not read one of the maps the font's `/ToUnicode` is, or is based on.
    pub map_unread: Option<MapUnread>,
}

impl UnknownCharacters {
    /// The entry of the font `used`, whose own `/ToUnicode` reads as `producer`: `unknown` of its
    /// `codes` have no character, and its map holds [`UNKNOWN`] for each.
    fn of(
        document: &Document,
        used: &SelectedFont,
        producer: Option<&ToUnicode>,
        (unknown, codes): (usize, usize),
    ) -> Self {
        Self {
            font: font_name(document, &used.dict, &used.name),
            unknown,
            codes,
            left_out: false,
            map_cut_by: producer.and_then(ToUnicode::truncated),
            map_entries_unread: producer.map_or(0, ToUnicode::unread_count),
            map_unread: producer.and_then(ToUnicode::unread_map),
        }
    }

    /// The font, the count and whose silence it is, as the report and the statement page say them:
    /// "the file states none" is said only of a map this reader read whole.
    #[must_use]
    pub fn describe(&self) -> String {
        let mut out = format!(
            "{}: {} of the {} codes shown in it",
            self.font, self.unknown, self.codes
        );
        if self.left_out {
            out.push_str(
                ", past the last one a range of its ToUnicode map defines: this reader counted on \
                 to a character for each, and the map written holds nothing to count on from",
            );
        }
        // Writing into a `String` cannot fail.
        if let Some(bound) = self.map_cut_by {
            let _ = write!(
                out,
                "; this reader stopped reading the font's ToUnicode map at a bound of its own \
                 ({bound}), and the rest of that map may name them"
            );
        }
        if self.map_entries_unread > 0 {
            let _ = write!(
                out,
                "; {} entries of the font's ToUnicode map could not be read, and may have been \
                 meant for them",
                self.map_entries_unread
            );
        }
        if let Some(why) = self.map_unread {
            let _ = write!(
                out,
                "; part of the font's ToUnicode was not read, because {}, and may name them",
                why.describe()
            );
        }
        if !self.left_out
            && self.map_cut_by.is_none()
            && self.map_entries_unread == 0
            && self.map_unread.is_none()
        {
            out.push_str(", for which the file states no character");
        }
        out
    }
}

/// The map [`map_of_every_code`] writes.
pub(super) struct Read {
    /// The `/ToUnicode` stream.
    pub(super) stream: Object,
    /// What the stream's program reads as.
    pub(super) map: ToUnicode,
    /// The codes the file states a character for.
    pub(super) named: BTreeSet<u32>,
    /// What the map holds [`UNKNOWN`] for.
    pub(super) unknown: Option<UnknownCharacters>,
}

/// The map over every code `used` shows, and what it holds [`UNKNOWN`] for; `None` where the font
/// cannot be read or its codes have no codespace.
///
/// ISO 19005-4 section 6.2.10.7 states its mapping as a `should`, so a part 4 map leaves out the
/// codes nothing is stated for and holds no placeholder.
pub(super) fn map_of_every_code(
    document: &Document,
    used: &SelectedFont,
    target: Target,
) -> Option<Read> {
    let producer = producer_map(document, &used.dict);
    let characters = characters(document, used, producer.as_ref(), target)?;
    let codes = characters.len();
    let named: BTreeSet<u32> = characters
        .iter()
        .filter(|shown| shown.text.is_some())
        .map(|shown| shown.code.value())
        .collect();
    let unknown = characters
        .iter()
        .filter(|shown| shown.text.is_none() && shown.read_back)
        .count();
    let mut lengths = lengths_by_first_byte(characters.iter().map(|shown| shown.code))?;
    let placeholder = (target.part() == Part::Two).then_some(UNKNOWN);
    let mapped: Vec<(Code, &str)> = characters
        .iter()
        .filter_map(|shown| Some((shown.code, shown.text.as_deref().or(placeholder)?)))
        .collect();
    let counts = producer
        .as_ref()
        .filter(|_| placeholder.is_none())
        .map_or_else(Vec::new, |producer| {
            let unnamed = characters.iter().filter(|shown| shown.text.is_none());
            counts_for(producer, unnamed.map(|shown| shown.code), &mut lengths)
        });
    if mapped.is_empty() && counts.is_empty() {
        return None;
    }
    let program = to_unicode_text(&lengths, mapped, &counts).into_bytes();
    let map = ToUnicode::parse(&program);
    let stream = stream_object(program);
    let unknown = (unknown > 0 && placeholder.is_some())
        .then(|| UnknownCharacters::of(document, used, producer.as_ref(), (unknown, codes)));
    Some(Read {
        stream,
        map,
        named,
        unknown,
    })
}

/// The codes `used` shows that this reader reads a character for by the font's own `/ToUnicode` and not
/// by `written`, the map that stands in its place at part 4; `None` where there are none.
///
/// Every character the file states is in both, which is proved where the map is written. So these are
/// codes past the last one §9.10.3 defines of a range, whose count `written` does not hold, and which
/// neither a glyph's name nor the program names. A code shown only under an `/ActualText` loses nothing,
/// as in the module comment.
pub(super) fn left_without(
    document: &Document,
    used: &SelectedFont,
    target: Target,
    written: &ToUnicode,
) -> Option<UnknownCharacters> {
    let producer = producer_map(document, &used.dict)?;
    if producer.counts_not_in(written).is_empty() {
        return None;
    }
    let counted = |map: &ToUnicode, code: Code| {
        let mut text = String::new();
        (map.append_carried(code, &mut text) && !text.contains(UNUSABLE)).then_some(text)
    };
    let characters = characters(document, used, Some(&producer), target)?;
    let unknown = characters
        .iter()
        .filter(|shown| shown.text.is_none() && shown.read_back)
        .filter(|shown| {
            let read = counted(&producer, shown.code);
            read.is_some() && read != counted(written, shown.code)
        })
        .count();
    (unknown > 0).then(|| UnknownCharacters {
        left_out: true,
        ..UnknownCharacters::of(document, used, Some(&producer), (unknown, characters.len()))
    })
}

/// One code a font shows.
struct ShownCode {
    /// The code.
    code: Code,
    /// The characters the file states for it.
    text: Option<String>,
    /// Whether some showing of it is read back through the map, and not through an `/ActualText`
    /// around it (§14.9.4).
    read_back: bool,
}

/// Each code `used` shows, once, with the characters the file states for it, `producer` being what
/// its own `/ToUnicode` maps.
fn characters(
    document: &Document,
    used: &SelectedFont,
    producer: Option<&ToUnicode>,
    target: Target,
) -> Option<Vec<ShownCode>> {
    let read_back = || {
        let strings = used.shown.iter();
        strings.filter_map(|(text, around)| around.unreplaced.then_some(text))
    };
    let kept = |code: Code| producer.and_then(|stated| usable(stated, code));
    if subtype_is(document, &used.dict, b"Type3") {
        // §9.6.4's font has no program to ask: its `/Differences` names each glyph procedure, and
        // what is left of `LoadedFont::stated_text`'s order is the map and then that name.
        let names: BTreeMap<i64, String> = pdf_archive::type3_encoding(document, &used.dict)
            .into_iter()
            .collect();
        let shown: BTreeSet<u8> = used.shown.keys().flatten().copied().collect();
        let read_back: BTreeSet<u8> = read_back().flatten().copied().collect();
        return Some(
            shown
                .into_iter()
                .map(|byte| {
                    let code = Code::single_byte(byte);
                    let read_back = read_back.contains(&byte);
                    let by_name = || {
                        characters_for(document, &used.dict, names.get(&i64::from(byte))?)
                            .filter(|text| !(read_back && asks_for_a_replacement(target, text)))
                    };
                    ShownCode {
                        code,
                        text: kept(code)
                            .or_else(by_name)
                            .or_else(|| said_unknown(producer?, code)),
                        read_back,
                    }
                })
                .collect(),
        );
    }
    let font = LoadedFont::load(document, &used.dict, &used.name).ok()?;
    let mut codes = distinct_codes(&font, used);
    codes.sort_by_key(|code| (code.length(), code.value()));
    codes.dedup_by_key(|code| (code.length(), code.value()));
    let read_back: BTreeSet<(u8, u32)> = read_back()
        .flat_map(|text| font.decode(text))
        .map(|code| (code.length(), code.value()))
        .collect();
    Some(
        codes
            .into_iter()
            .map(|code| {
                // Asked apart from the producer's map only for the private-use test below, which
                // is about what this conversion would be adding to the file.
                let read_back = read_back.contains(&(code.length(), code.value()));
                let read = || {
                    let mut text = String::new();
                    let stated = font.stated_text(code, &mut text);
                    let private = read_back && asks_for_a_replacement(target, &text);
                    (stated && !text.is_empty() && !private).then_some(text)
                };
                ShownCode {
                    code,
                    text: kept(code).or_else(read),
                    read_back,
                }
            })
            .collect(),
    )
}

/// Whether `text`, which this conversion would add to the file, puts a requirement on every page
/// that shows its code with no `/ActualText` around it.
///
/// ISO 19005-2 section 6.2.11.7.3 has Level A state what a private-use value stands for in an
/// `/ActualText`, and nothing here can say what that is. So such a value is written there only for
/// a code every showing of which has one already, wherever the value was read: in a glyph's name
/// or in a program (ADR 10220).
pub(super) fn asks_for_a_replacement(target: Target, text: &str) -> bool {
    target == Target::Two(Level::A) && text.contains(is_private)
}

/// Whether `character` is in one of Unicode's Private Use Areas, whose values are nobody's
/// characters but by agreement.
fn is_private(character: char) -> bool {
    matches!(character, '\u{E000}'..='\u{F8FF}' | '\u{F0000}'..='\u{FFFFD}' | '\u{100000}'..='\u{10FFFD}')
}

/// How a report names the font.
pub(crate) fn font_name(document: &Document, font: &Dictionary, resource: &str) -> String {
    document.get_key(font, "BaseFont").as_name().map_or_else(
        || resource.to_owned(),
        |name| String::from_utf8_lossy(name.as_bytes()).into_owned(),
    )
}
