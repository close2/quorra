//! What the archive may say a code of a font means: the one place it is decided (ADR 10302).
//!
//! Several routes write a `/ToUnicode`: one for a font that owes a map, one beside an encoding this
//! conversion writes, one for a font whose encoding goes, one for a font drawn again. Each has its own
//! codes to write and its own shape of map. What a code *means* is asked here by all of them, and there
//! are three answers ([`Said`]):
//!
//! - **the file states a character**: its `/ToUnicode`, a glyph's name or the program it embeds, in
//!   the order `pdf_font::LoadedFont::stated_text` states (ADR 10098);
//! - **this reader counts on to one**, past the last code ISO 32000-2 §9.10.3 defines of a range (ADR
//!   10218). The file does not state it: a map keeps it by holding the count
//!   ([`super::by_code::gathered`], ADR 10278), and where it cannot, or the target asks a character of
//!   the code, the character is written as this reader's or lost ([`super::unknown::Counting`], ADR 10626);
//! - **nothing says**, and a character this reader assumes there is not the file's (ADR 10001).

use std::collections::{BTreeMap, BTreeSet};

use pdf_archive::Target;
use pdf_archive::survey::SelectedFont;
use pdf_font::tounicode::ToUnicode;
use pdf_font::{Code, LoadedFont};
use pdf_syntax::Document;
use pdf_syntax::object::Dictionary;

use super::super::shown_fonts::distinct_codes;
use super::chain::Stated;
use super::unknown::{UNKNOWN, asks_for_a_replacement};
use super::{UNUSABLE, characters_for, from_stated_encoding, subtype_is};

/// What the archive may say of one code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in super::super) enum Said {
    /// The characters the file states; U+FFFD where that is the file's own word for it.
    Stated(String),
    /// The characters this reader reads by counting on past what a range defines, where nothing in the
    /// file states any. Written as a mapping only at a loss of its own ([`super::unknown::Counting`]).
    Counted(String),
    /// Nothing: no source names the code, and what a reader shows for it is that reader's guess.
    Unknown,
}

impl Said {
    /// The characters the file states.
    pub(in super::super) fn stated(&self) -> Option<&str> {
        match self {
            Self::Stated(text) => Some(text),
            Self::Counted(_) | Self::Unknown => None,
        }
    }
}

/// Where a font's characters are read beside its `/ToUnicode`.
enum By<'a> {
    /// The font as this reader loads it, whose own order is the one kept.
    Font(&'a LoadedFont),
    /// The glyph names of a Type 3 font, which has no program to load: §9.6.4 has its `/Differences`
    /// name each glyph procedure.
    Names(BTreeMap<i64, String>),
}

/// One font of the source, asked what its codes mean.
pub(in super::super) struct Source<'a> {
    document: &'a Document,
    dict: &'a Dictionary,
    /// The target whose rule about private-use values binds, where a showing of the code is asked about.
    target: Option<Target>,
    /// What the font's own `/ToUnicode` maps with its whole chain, where it states one.
    producer: Option<&'a Stated>,
    by: By<'a>,
}

impl<'a> Source<'a> {
    /// `dict`, which this reader loads as `font` and whose `/ToUnicode` reads as `producer`.
    pub(in super::super) const fn of(
        (document, target): (&'a Document, Target),
        dict: &'a Dictionary,
        font: &'a LoadedFont,
        producer: Option<&'a Stated>,
    ) -> Self {
        Self {
            document,
            dict,
            target: Some(target),
            producer,
            by: By::Font(font),
        }
    }

    /// The Type 3 font `dict`.
    pub(super) fn of_type3(
        (document, target): (&'a Document, Target),
        dict: &'a Dictionary,
        producer: Option<&'a Stated>,
    ) -> Self {
        Self {
            document,
            dict,
            target: Some(target),
            producer,
            by: By::Names(
                pdf_archive::type3_encoding(document, dict)
                    .into_iter()
                    .collect(),
            ),
        }
    }

    /// What the archive may say of `code`, `read_back` being whether some showing of it is read through
    /// the map and not through an `/ActualText` around it (§14.9.4).
    ///
    /// A private-use value of the producer's map is the producer's. One this conversion would add asks
    /// more of the page than the page states at Level A (ADR 10220), so there it is no answer.
    pub(in super::super) fn says(&self, code: Code, read_back: bool) -> Said {
        if let Some(kept) = self.producer.and_then(|map| map.usable(code)) {
            return Said::Stated(kept);
        }
        let private = |text: &str| self.asks_for_a_replacement(text, read_back);
        let stated = match &self.by {
            By::Font(font) => {
                let mut text = String::new();
                (font.stated_text(code, &mut text)
                    && !text.is_empty()
                    && !text.contains(UNUSABLE)
                    && !private(&text))
                .then_some(text)
            }
            By::Names(_) => self.by_name(code).filter(|text| !private(text)),
        };
        stated
            // The file's own word that it is unknown, which any other source answers before.
            .or_else(|| self.producer?.said_unknown(code))
            .map(Said::Stated)
            .or_else(|| self.counted(code).map(Said::Counted))
            .unwrap_or(Said::Unknown)
    }

    /// Whether `text`, for a code `read_back` through the map, asks more of the page than it states.
    fn asks_for_a_replacement(&self, text: &str, read_back: bool) -> bool {
        read_back
            && self
                .target
                .is_some_and(|target| asks_for_a_replacement(target, text))
    }

    /// The characters of the name a Type 3 font's encoding gives `code`.
    fn by_name(&self, code: Code) -> Option<String> {
        match &self.by {
            By::Font(_) => None,
            By::Names(names) => characters_for(
                self.document,
                self.dict,
                names.get(&i64::from(code.value()))?,
            ),
        }
    }

    /// The characters this reader reads for `code` by counting on: only where it does, since a name it
    /// assumed or the program's own word is read before the count (`pdf_font::LoadedFont::text`). One a
    /// count gives as U+FFFD is no character.
    fn counted(&self, code: Code) -> Option<String> {
        let counted =
            counted_by(self.producer?.read(), code).filter(|text| !text.contains(UNKNOWN))?;
        let read = match &self.by {
            By::Font(font) => {
                let mut read = String::new();
                font.counted_text(code, &mut read) && read == counted
            }
            By::Names(_) => !self.producer?.read().states(code) && self.by_name(code).is_none(),
        };
        read.then_some(counted)
    }
}

/// What the archive may say of each code of the simple font `dict`, which this reader loads as `font`
/// and whose `/ToUnicode` reads as `producer`, once its `/Encoding` goes: what the font says while it
/// has the encoding, and where it says nothing the name the encoding gives. A code whose map says that
/// it is unknown stays so: the map answers before the encoding, and goes on answering.
///
/// `target` and the codes `shown` bind a private-use value as [`Source::says`] has it.
pub(super) fn before_the_encoding_goes(
    (document, target): (&Document, Option<Target>),
    dict: &Dictionary,
    font: &LoadedFont,
    producer: Option<&Stated>,
    shown: &BTreeSet<u8>,
) -> Vec<(Code, Said)> {
    let source = Source {
        document,
        dict,
        target,
        producer,
        by: By::Font(font),
    };
    let named = from_stated_encoding(document, dict).unwrap_or_default();
    (0..=u8::MAX)
        .map(|byte| {
            let (code, read_back) = (Code::single_byte(byte), shown.contains(&byte));
            if let Some(unknown) = producer.and_then(|map| map.said_unknown(code)) {
                return (code, Said::Stated(unknown));
            }
            let said = match source.says(code, read_back) {
                Said::Unknown => named
                    .get(&byte)
                    .filter(|text| !source.asks_for_a_replacement(text, read_back))
                    .map_or(Said::Unknown, |text| Said::Stated(text.clone())),
                said => said,
            };
            (code, said)
        })
        .collect()
}

/// The characters `map` counts on to for `code`, where they are ones an archive may read.
pub(super) fn counted_by(map: &ToUnicode, code: Code) -> Option<String> {
    let mut text = String::new();
    (map.append_carried(code, &mut text) && !text.contains(UNUSABLE)).then_some(text)
}

/// One code a font shows.
pub(super) struct ShownCode {
    /// The code.
    pub(super) code: Code,
    /// What the archive may say of it.
    pub(super) said: Said,
    /// Whether some showing of it is read back through the map, and not through an `/ActualText`
    /// around it (§14.9.4).
    pub(super) read_back: bool,
}

/// Each code `used` shows, once, with what the archive may say of it, `producer` being what the font's
/// own `/ToUnicode` maps; `None` where the font does not load.
pub(super) fn every_shown_code(
    document: &Document,
    used: &SelectedFont,
    producer: Option<&Stated>,
    target: Target,
) -> Option<Vec<ShownCode>> {
    let read_back = || {
        let strings = used.shown.iter();
        strings.filter_map(|(text, around)| around.unreplaced.then_some(text))
    };
    if subtype_is(document, &used.dict, b"Type3") {
        let source = Source::of_type3((document, target), &used.dict, producer);
        let shown: BTreeSet<u8> = used.shown.keys().flatten().copied().collect();
        let read_back: BTreeSet<u8> = read_back().flatten().copied().collect();
        return Some(
            shown
                .into_iter()
                .map(|byte| {
                    let code = Code::single_byte(byte);
                    let read_back = read_back.contains(&byte);
                    ShownCode {
                        code,
                        said: source.says(code, read_back),
                        read_back,
                    }
                })
                .collect(),
        );
    }
    let font = LoadedFont::load(document, &used.dict, &used.name).ok()?;
    let source = Source::of((document, target), &used.dict, &font, producer);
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
                let read_back = read_back.contains(&(code.length(), code.value()));
                ShownCode {
                    code,
                    said: source.says(code, read_back),
                    read_back,
                }
            })
            .collect(),
    )
}
