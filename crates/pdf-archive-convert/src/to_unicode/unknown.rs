//! The map of a font whose strings show codes the file states no character for.
//!
//! ISO 19005-2 section 6.2.11.7.2 asks a value for every code shown at Levels U and A, and
//! ISO 32000-2 §9.10.2 has methods that find none for some codes: a subsetter's `g37` drawn by
//! index says which glyph is painted and not which character it stands for. Every character the
//! file does state is written, from its dictionary or the program it embeds
//! ([`super::said`], ADR 10302), and each code it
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
//! keeps the count ([`super::by_code::gathered`], ADR 10278). Where it cannot, the archive reads
//! as less than the source did, and [`left_without`] finds the codes for the same loss (ADR 10279).
//!
//! **A counted character is written where the profile accepts it** ([`Counting`], ADR 10626): it is
//! this reader's and not the file's word, so it is the loss [`Loss::CountedCharacter`], and U+FFFD is
//! what stands there only where that loss is refused and `unknown-character` taken.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use pdf_archive::survey::SelectedFont;
use pdf_archive::{Level, Part, Target};
use pdf_font::Code;
use pdf_font::tounicode::{MapUnread, ToUnicode};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Object};

use super::super::decision::{Authorisations, Loss, Losses, STANDARD_ENCODING};
use super::by_code::{gathered, key};
use super::chain::Stated;
use super::said::{Said, ShownCode, counted_by, every_shown_code};
use super::stream_object;

/// The three requirements a `/ToUnicode` map answers, each of which may take the loss.
pub(in super::super) const UNICODE_REQUIREMENTS: [&str; 3] = [
    "fonts/to-unicode-present",
    "fonts/to-unicode-values-are-usable",
    "fonts/to-unicode-maps-every-shown-code",
];

/// What a code is mapped to where the file states no character for it.
pub(in super::super) const UNKNOWN: &str = "\u{FFFD}";

/// What becomes of a code whose character this reader counted on to, past the last one ISO 32000-2
/// §9.10.3 defines of a range, where the archive has to state one or cannot keep the count.
///
/// Every way a font's text goes into an archive asks this one question ([`Self::writes`]): the map
/// written again, the map beside an encoding, the map of a font drawn again, the text laid under a
/// picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) struct Counting {
    /// Whether the character is written, at [`Loss::CountedCharacter`].
    written: bool,
    /// The target, whose Level A asks a replacement of a private value ([`asks_for_a_replacement`]).
    target: Target,
}

impl Counting {
    /// What `accepted` has become of such a code at `target`.
    ///
    /// Where neither loss is accepted the character is written all the same, so that the loss the
    /// document is refused for is the one that keeps the more.
    pub(in super::super) const fn under(accepted: Authorisations, target: Target) -> Self {
        Self {
            written: accepted.grants(Loss::CountedCharacter)
                || !accepted.grants(Loss::UnknownCharacter),
            target,
        }
    }

    /// The same for text laid under a picture, which may leave the code out where nobody accepts either
    /// loss: written only at [`Loss::CountedCharacter`].
    pub(in super::super) const fn under_a_picture(
        accepted: Authorisations,
        target: Target,
    ) -> Self {
        Self {
            written: accepted.grants(Loss::CountedCharacter),
            target,
        }
    }

    /// Whether `text`, counted on to for a code, is written as the code's character, `read_back` being
    /// whether some showing of it is read through the map and not through an `/ActualText`.
    pub(in super::super) fn writes(self, text: &str, read_back: bool) -> bool {
        self.written && !(read_back && asks_for_a_replacement(self.target, text))
    }
}

/// A font whose map holds `UNKNOWN`, or leaves out codes this reader read a character for, or holds
/// characters this reader counted on to, and what of its own map this reader did not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownCharacters {
    /// The font's `/BaseFont`, or its resource name where it states none.
    pub font: String,
    /// How many of the codes shown in it no character was found for.
    pub unknown: usize,
    /// How many of those this reader counted on to a character for, past the last code a range of the
    /// font's own map defines (ISO 32000-2 §9.10.3): it had one, and the archive does not.
    pub counted: usize,
    /// How many more codes hold the character this reader counted on to: [`Loss::CountedCharacter`].
    pub written: usize,
    /// How many different codes are shown in it.
    pub codes: usize,
    /// Whether the map leaves the codes out, as part 4 lets it, and holds no U+FFFD for them: each is
    /// one of [`Self::counted`].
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
    /// The entry of the font `dict`, selected as `name`, whose own `/ToUnicode` reads as `producer`:
    /// `unknown` of its `codes` have no character, `counted` of them one this reader counted on to, and
    /// its map holds [`UNKNOWN`] for each.
    pub(super) fn of(
        document: &Document,
        (dict, name): (&Dictionary, &str),
        producer: Option<&Stated>,
        (unknown, counted, codes): (usize, usize, usize),
    ) -> Self {
        Self {
            font: font_name(document, dict, name),
            unknown,
            counted,
            written: 0,
            codes,
            left_out: false,
            map_cut_by: producer.and_then(|map| map.read().truncated()),
            map_entries_unread: producer.map_or(0, |map| map.read().unread_count()),
            map_unread: producer.and_then(Stated::unread_map),
        }
    }

    /// The same, with `written` codes besides whose counted character the map holds.
    pub(super) const fn with_written(mut self, written: usize) -> Self {
        self.written = written;
        self
    }

    /// The same font with every code this says is unknown given the character counted on to instead.
    pub(super) const fn all_written(mut self) -> Self {
        self.written = self.unknown;
        self.unknown = 0;
        self.counted = 0;
        self.left_out = false;
        self
    }

    /// What the font's text loses.
    #[must_use]
    pub fn losses(&self) -> Losses {
        let mut losses = Losses::default();
        if self.unknown > 0 {
            losses = losses.with(Loss::UnknownCharacter);
        }
        if self.written > 0 {
            losses = losses.with(Loss::CountedCharacter);
        }
        losses
    }

    /// The font, the count and whose silence it is, as the report and the statement page say them.
    #[must_use]
    pub fn describe(&self) -> String {
        match (self.unknown, self.written) {
            (_, 0) => self.describe_unknown(),
            (0, _) => format!("{}: {}", self.font, self.describe_written()),
            _ => format!("{}; {}", self.describe_unknown(), self.describe_written()),
        }
    }

    /// The codes whose counted character the map holds.
    fn describe_written(&self) -> String {
        format!(
            "{} of the {} codes shown in it past the last one a range of its ToUnicode map defines: the \
             character written for each is the one this reader counted on to, and not the producer's \
             word",
            self.written, self.codes
        )
    }

    /// The codes with no character: "the file states none" is said only of a map this reader read whole.
    fn describe_unknown(&self) -> String {
        let mut out = format!(
            "{}: {} of the {} codes shown in it",
            self.font, self.unknown, self.codes
        );
        // Writing into a `String` cannot fail.
        if self.counted > 0 {
            let which = if self.counted == self.unknown {
                String::new()
            } else {
                format!("{} of them ", self.counted)
            };
            let _ = write!(
                out,
                ", {which}past the last one a range of its ToUnicode map defines: this reader \
                 counted on to a character for each, and {}",
                if self.left_out {
                    "the map written holds nothing to count on from"
                } else {
                    "the map written says that it is unknown"
                }
            );
        }
        out.push_str(&what_was_not_read(
            self.map_cut_by,
            self.map_entries_unread,
            self.map_unread,
        ));
        let silent = self.unknown.saturating_sub(self.counted);
        if silent > 0
            && self.map_cut_by.is_none()
            && self.map_entries_unread == 0
            && self.map_unread.is_none()
        {
            if self.counted == 0 {
                out.push_str(", for which the file states no character");
            } else {
                let _ = write!(out, "; for the other {silent} the file states no character");
            }
        }
        out
    }
}

/// What this reader did not read of a font's own `/ToUnicode`, each part with whose silence it is, to
/// stand after a line on codes written as unknown; empty where it read it whole.
pub(super) fn what_was_not_read(
    cut_by: Option<&str>,
    entries: usize,
    map: Option<MapUnread>,
) -> String {
    let mut out = String::new();
    // Writing into a `String` cannot fail.
    if let Some(bound) = cut_by {
        let _ = write!(
            out,
            "; this reader stopped reading the font's ToUnicode map at a bound of its own \
             ({bound}), and the rest of that map may name them"
        );
    }
    if entries > 0 {
        let _ = write!(
            out,
            "; {entries} entries of the font's ToUnicode map could not be read, and may have been \
             meant for them"
        );
    }
    if let Some(why) = map {
        let _ = write!(
            out,
            "; part of the font's ToUnicode was not read, because {}, and may name them",
            why.describe()
        );
    }
    out
}

/// What the text of `fonts` loses together.
pub(in super::super) fn losses_of<'a>(
    fonts: impl IntoIterator<Item = &'a UnknownCharacters>,
) -> Losses {
    fonts
        .into_iter()
        .fold(Losses::default(), |losses, font| losses.and(font.losses()))
}

/// The fonts with a code of no character, by what wrote their maps: each row's entry on the statement
/// page names its own.
#[derive(Debug, Clone, Default)]
pub(crate) struct UnknownByRow {
    /// Those whose map a row about `/ToUnicode` asked for.
    pub(crate) by_their_maps: Vec<UnknownCharacters>,
    /// Those given an encoding ([`super::beside_encoding`]).
    pub(crate) beside_an_encoding: Vec<UnknownCharacters>,
    /// Those given an embedded face whose glyphs are selected by names this reader chose.
    pub(crate) beside_a_face: Vec<UnknownCharacters>,
    /// Those written as `Type1`, whose encoding's names are the program's.
    pub(crate) beside_type1_names: Vec<UnknownCharacters>,
}

impl UnknownByRow {
    /// None of any.
    pub(crate) const NONE: &'static Self = &Self {
        by_their_maps: Vec::new(),
        beside_an_encoding: Vec::new(),
        beside_a_face: Vec::new(),
        beside_type1_names: Vec::new(),
    };

    /// The fonts the row `site` asks about.
    pub(crate) fn at(&self, site: &str) -> &[UnknownCharacters] {
        if site == STANDARD_ENCODING {
            &self.beside_an_encoding
        } else if UNICODE_REQUIREMENTS.contains(&site) {
            &self.by_their_maps
        } else if site == crate::fonts::EMBEDDED_PROGRAMS {
            &self.beside_a_face
        } else if site == crate::font_files::REQUIREMENT {
            &self.beside_type1_names
        } else {
            &[]
        }
    }
}

impl Default for &UnknownByRow {
    fn default() -> Self {
        UnknownByRow::NONE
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
    counting: Counting,
) -> Option<Read> {
    let producer = Stated::of(document, &used.dict);
    let shown = every_shown_code(document, used, producer.as_ref(), target)?;
    let codes = shown.len();
    let named: BTreeSet<u32> = shown
        .iter()
        .filter(|shown| shown.said.stated().is_some())
        .map(|shown| shown.code.value())
        .collect();
    let lacking = |shown: &&ShownCode| shown.read_back && shown.said.stated().is_none();
    let lacking: Vec<(Code, bool)> = shown
        .iter()
        .filter(lacking)
        .map(|shown| (shown.code, matches!(shown.said, Said::Counted(_))))
        .collect();
    let placeholder = target.part() == Part::Two;
    let read_back: BTreeSet<(u8, u32)> = shown
        .iter()
        .filter(|shown| shown.read_back)
        .map(|shown| key(shown.code))
        .collect();
    let said: Vec<(Code, Said)> = shown
        .into_iter()
        .map(|shown| (shown.code, shown.said))
        .collect();
    let writes = |code, text: &str| counting.writes(text, read_back.contains(&key(code)));
    let written = gathered(
        producer.as_ref().map(Stated::read),
        &said,
        (|_| placeholder, false),
        writes,
    )?;
    let is_written = |code: &Code| written.counted.contains(&key(*code));
    let of_ours = lacking.iter().filter(|(code, _)| is_written(code)).count();
    let left: Vec<bool> = lacking
        .iter()
        .filter(|(code, _)| placeholder && !is_written(code))
        .map(|(_, counted)| *counted)
        .collect();
    let counted = left.iter().filter(|counted| **counted).count();
    let unknown = (!left.is_empty() || of_ours > 0).then(|| {
        UnknownCharacters::of(
            document,
            (&used.dict, &used.name),
            producer.as_ref(),
            (left.len(), counted, codes),
        )
        .with_written(of_ours)
    });
    Some(Read {
        stream: stream_object(written.program?),
        map: written.map,
        named,
        unknown,
    })
}

/// The codes `used` shows that this reader reads a character for by the font's own `/ToUnicode` and not
/// by `written`, the map that stands in its place at part 4, with that character, and how many codes are
/// shown; `None` where there are none.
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
) -> Option<LeftWithout> {
    let producer = Stated::of(document, &used.dict)?;
    if producer.read().counts_not_in(written).is_empty() {
        return None;
    }
    let shown = every_shown_code(document, used, Some(&producer), target)?;
    let codes = shown.len();
    let counted: Vec<(Code, String)> = shown
        .into_iter()
        .filter(|shown| shown.read_back && !written.states(shown.code))
        .filter_map(|shown| match shown.said {
            Said::Counted(text) if counted_by(written, shown.code).as_ref() != Some(&text) => {
                Some((shown.code, text))
            }
            Said::Counted(_) | Said::Stated(_) | Said::Unknown => None,
        })
        .collect();
    (!counted.is_empty()).then(|| {
        let lost = counted.len();
        LeftWithout {
            font: UnknownCharacters {
                left_out: true,
                ..UnknownCharacters::of(
                    document,
                    (&used.dict, &used.name),
                    Some(&producer),
                    (lost, lost, codes),
                )
            },
            counted,
        }
    })
}

/// What [`left_without`] found.
pub(super) struct LeftWithout {
    /// The font, each code left out.
    pub(super) font: UnknownCharacters,
    /// The codes, with the character this reader counted on to for each.
    pub(super) counted: Vec<(Code, String)>,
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
