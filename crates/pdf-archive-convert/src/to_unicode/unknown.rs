//! The map of a font whose strings show codes the file states no character for.
//!
//! ISO 19005-2 section 6.2.11.7.2 asks a value for every code shown at Levels U and A, and
//! ISO 32000-2 §9.10.2 has methods that find none for some codes: a subsetter's `g37` drawn by
//! index says which glyph is painted and not which character it stands for. Every character the
//! file does state is written, from its dictionary or the program it embeds, and each code it
//! states none for is mapped to U+FFFD, the character Unicode defines for a value that is unknown.
//! That value is greater than zero and neither of the two the clause refuses, and it is a
//! placeholder all the same, which is what the clause's own note says a map should not hold: so it
//! is written only at the loss [`super::super::Loss::UnknownCharacter`], and no character is
//! guessed (ADR 10021).

use std::collections::BTreeMap;

use pdf_archive::survey::SelectedFont;
use pdf_archive::{Level, Part, Target};
use pdf_font::{Code, LoadedFont};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Object};

use super::super::shown_fonts::distinct_codes;
use super::by_code::{lengths_by_first_byte, to_unicode_text};
use super::{UNUSABLE, characters_for, producer_map, stream_object, subtype_is, usable};

/// The three requirements a `/ToUnicode` map answers, each of which may take the loss.
pub(in super::super) const UNICODE_REQUIREMENTS: [&str; 3] = [
    "fonts/to-unicode-present",
    "fonts/to-unicode-values-are-usable",
    "fonts/to-unicode-maps-every-shown-code",
];

/// What a code is mapped to where the file states no character for it.
pub(in super::super) const UNKNOWN: &str = "\u{FFFD}";

/// A font whose map holds `UNKNOWN`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownCharacters {
    /// The font's `/BaseFont`, or its resource name where it states none.
    pub font: String,
    /// How many of the codes shown in it the file states no character for.
    pub unknown: usize,
    /// How many different codes are shown in it.
    pub codes: usize,
}

impl UnknownCharacters {
    /// The font and the count, as the report, the history and the statement page say them.
    #[must_use]
    pub fn describe(&self) -> String {
        format!(
            "{}: {} of the {} codes shown in it",
            self.font, self.unknown, self.codes
        )
    }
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
) -> Option<(Object, Option<UnknownCharacters>)> {
    let characters = characters(document, used, target)?;
    let codes = characters.len();
    let unknown = characters.iter().filter(|(_, text)| text.is_none()).count();
    let lengths = lengths_by_first_byte(characters.iter().map(|(code, _)| *code))?;
    let placeholder = (target.part() == Part::Two).then_some(UNKNOWN);
    let named: Vec<(Code, &str)> = characters
        .iter()
        .filter_map(|(code, text)| Some((*code, text.as_deref().or(placeholder)?)))
        .collect();
    if named.is_empty() {
        return None;
    }
    let stream = stream_object(to_unicode_text(&lengths, named).into_bytes());
    let left = (unknown > 0 && placeholder.is_some()).then(|| UnknownCharacters {
        font: font_name(document, &used.dict, &used.name),
        unknown,
        codes,
    });
    Some((stream, left))
}

/// Each code `used` shows, once, with the characters the file states for it.
fn characters(
    document: &Document,
    used: &SelectedFont,
    target: Target,
) -> Option<Vec<(Code, Option<String>)>> {
    let producer = producer_map(document, &used.dict);
    let kept = |code: Code| {
        producer
            .as_ref()
            .and_then(|stated| usable(stated, code.value()))
    };
    if subtype_is(document, &used.dict, b"Type3") {
        // §9.6.4's font has no program to ask: its `/Differences` names each glyph procedure.
        let names: BTreeMap<i64, String> = pdf_archive::type3_encoding(document, &used.dict)
            .into_iter()
            .collect();
        let mut shown: Vec<u8> = used.shown.keys().flatten().copied().collect();
        shown.sort_unstable();
        shown.dedup();
        return Some(
            shown
                .into_iter()
                .map(|byte| {
                    let code = Code::single_byte(byte);
                    let characters = || {
                        names
                            .get(&i64::from(byte))
                            .and_then(|name| characters_for(name))
                    };
                    (code, kept(code).or_else(characters))
                })
                .collect(),
        );
    }
    let font = LoadedFont::load(document, &used.dict, &used.name).ok()?;
    let mut codes = distinct_codes(&font, used);
    codes.sort_by_key(|code| (code.length(), code.value()));
    codes.dedup_by_key(|code| (code.length(), code.value()));
    Some(
        codes
            .into_iter()
            .map(|code| {
                let read = || {
                    let mut text = String::new();
                    let stated = font.stated_text(code, &mut text);
                    let private = target == Target::Two(Level::A) && text.contains(is_private);
                    (stated && !text.is_empty() && !text.contains(UNUSABLE) && !private)
                        .then_some(text)
                };
                (code, kept(code).or_else(read))
            })
            .collect(),
    )
}

/// Whether `character` is in one of Unicode's Private Use Areas, whose values are nobody's
/// characters but by agreement.
///
/// ISO 19005-2 section 6.2.11.7.3 has Level A state what such a value stands for in an
/// `/ActualText`, so one read out of a program there would put a requirement on the page that
/// nothing answers.
fn is_private(character: char) -> bool {
    matches!(character, '\u{E000}'..='\u{F8FF}' | '\u{F0000}'..='\u{FFFFD}' | '\u{100000}'..='\u{10FFFD}')
}

/// How a report names the font.
fn font_name(document: &Document, font: &Dictionary, resource: &str) -> String {
    document.get_key(font, "BaseFont").as_name().map_or_else(
        || resource.to_owned(),
        |name| String::from_utf8_lossy(name.as_bytes()).into_owned(),
    )
}
