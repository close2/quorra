//! Reading a font's `/ToUnicode` `CMap`.
//!
//! A content stream shows text as character codes, whose meaning is font-specific and
//! frequently arbitrary — a subset font may put `A` at code 3. `/ToUnicode` is the
//! producer's own statement of what those codes *mean*, and it is the only source that is
//! reliable for every font, because it does not depend on glyph names existing or on the
//! encoding being a standard one.
//!
//! This is what makes text extraction possible, and it is also how a *composite* font gets
//! substituted: a CID has no meaning outside the font that defined it, so the only route
//! from a code to a substitute font's glyph runs through the character the code represents.
//!
//! # Shape of the data
//!
//! Two forms appear, and they are stored differently on purpose. `beginbfchar` lists codes
//! one at a time and is kept as a map. `beginbfrange` gives a contiguous span of codes
//! mapping to consecutive characters, and is kept *as a range* — expanding it would let a
//! single `<0000> <FFFF>` line allocate sixty-five thousand strings, which is a decoding
//! bomb rather than a font.
//!
//! # A `CMap` built on another
//!
//! §9.10.3 states it as the one dictionary entry that means anything here: `/UseCMap` "may be
//! used if the `CMap` is based on another `ToUnicode` `CMap`", and Table 118 says the
//! referencing `CMap` "shall specify only the character mappings that differ from the referenced
//! `CMap`". So
//! a map carries an optional base, consulted after its own mappings and never before them.

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::{Lexer, Token};

use crate::cmap::first_to_hold;

/// One statement a `/ToUnicode` `CMap` makes, in the shape the file made it.
///
/// [`ToUnicode::append`] answers *per code*, which is what extraction wants. This is the same
/// content read the other way round — what the `CMap` **says**, rather than what it answers —
/// which is what a caller reasoning about the map's whole value set needs, and which asking it
/// code by code can only approximate: a code is one to four bytes (ISO 32000-2 §9.7.6.2), so
/// the space to ask about is four billion wide and any bound on it silently omits the tail.
///
/// The two forms stay apart rather than being flattened into one entry per code, for the reason
/// the module keeps them apart in storage: a single `<0000> <FFFF>` line would otherwise become
/// sixty-five thousand entries, and a four-byte one considerably worse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mapping<'a> {
    /// One code and the text it stands for.
    ///
    /// A `beginbfchar` entry, or a `beginbfrange` destination that could not be incremented —
    /// the two are the same statement about one code, and §9.10.3 lets the destination be a
    /// sequence rather than a single character.
    Single {
        /// The character code.
        code: u32,
        /// How many bytes the code was written in (§9.7.6.2: `<01>` and `<0001>` are two codes).
        length: u8,
        /// The text the code stands for.
        text: &'a str,
    },
    /// A span of codes standing for consecutive scalar values: one `beginbfrange` entry.
    Span {
        /// The lowest code the span covers.
        low: u32,
        /// The highest code it covers, inclusive.
        high: u32,
        /// The scalar value `low` stands for; each later code stands for the next one.
        first: u32,
        /// How many bytes the span's codes were written in.
        length: u8,
    },
}

/// Bounds the entries one `/ToUnicode` `CMap` may contribute individually.
///
/// A `beginbfchar` entry and a `beginbfrange` whose destination is not a single scalar both
/// land here. The largest file this binary carries states 17 387 of them — `Adobe-Japan1-UCS2`,
/// which §9.10.2's third method reads for the whole Adobe-Japan1 collection — so the bound is
/// a little under four times the population it has to admit.
/// `no_carried_unicode_cmap_is_cut_by_these_bounds` is that measurement.
const MAX_SINGLES: usize = 1 << 16;

/// How many bytes a source code may be written in, shortest first ([`code_of`]).
const CODE_LENGTHS: std::ops::RangeInclusive<u8> = 1..=4;

/// Bounds the ranges, which are cheap individually but not unbounded.
///
/// **The population this has to admit is not hypothetical**, and it is the reason this constant
/// carries a census the way [`crate::cmap`]'s does. §9.10.3 lets a producer's `/ToUnicode`
/// name another `CMap` in `/UseCMap`, and the ones it can name without carrying them are
/// Adobe's published files — 240 of which this binary compiles in (`data/cmaps/`). The largest
/// of those, read through this parser, states **13 291** `bfrange` entries (`UCS2-ETen-B5`),
/// which is 81% of this bound. Nothing is cut today; what would happen if a later edition of
/// those files crossed it is now said rather than silent (ADR 0971).
const MAX_RANGES: usize = 1 << 14;

/// The longest destination a `/ToUnicode` entry may state, in bytes: ISO 32000-2 §9.10.3's own
/// figure, printed for both operators.
///
/// > dstString may be a string of up to 512 bytes.
///
/// The clause says nothing of a longer one, and reading that silence is a choice (A1720): such a
/// destination is refused whole and named in [`ToUnicode::unread`], so the code is left to
/// §9.10.2's next method. Keeping its first 512 bytes would present cut text as whole, and
/// keeping all of it would let one map hold whatever a stream decodes to, which a sequence range
/// then copies once per code (ADR 4435).
pub const MAX_DESTINATION_BYTES: usize = 512;

/// Bounds the descriptions [`ToUnicode::unread`] keeps of the entries a map read past.
///
/// A report names the entries a restatement drops, and a map whose every entry is damaged would
/// otherwise make the report as long as the map; the count past the bound is kept whole.
pub const MAX_UNREAD_KEPT: usize = 64;

/// What [`ToUnicode::truncated`] answers when `MAX_SINGLES` dropped a mapping.
///
/// These three are the words a report carries, so they are spelled as the bound a reader would
/// grep for rather than as prose — the vocabulary [`crate::cmap::CUT_BY_SINGLES`] established.
pub const CUT_BY_SINGLES: &str = "max_tounicode_singles";

/// What [`ToUnicode::truncated`] answers when `MAX_RANGES` dropped a `bfrange` entry.
pub const CUT_BY_RANGES: &str = "max_tounicode_ranges";

/// What [`ToUnicode::truncated`] answers when one section's operands outran the buffer.
pub const CUT_BY_OPERANDS: &str = "max_tounicode_operands";

/// Why a map of a `/ToUnicode` chain (ISO 32000-2 §9.10.3's `/UseCMap`) was not read at all, so that
/// the codes it maps are not known here (ADR 10100).
///
/// Each is told apart from a file that states nothing, because the file named a map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapUnread {
    /// It stands past the depth this reader follows a chain to, a bound of its own.
    PastTheDepth,
    /// Its data does not decode, or stops short of what its filters describe: a filter's refusal, a
    /// decryption's, or the decode budget's.
    NotDecoded,
    /// It is named, and is none of the published `CMap`s this program carries.
    NotCarried,
}

impl MapUnread {
    /// The word a machine-readable report says it with.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::PastTheDepth => "past-the-depth",
            Self::NotDecoded => "not-decoded",
            Self::NotCarried => "not-carried",
        }
    }

    /// The clause a report says it with, its subject being the font's `/ToUnicode`.
    #[must_use]
    pub const fn describe(self) -> &'static str {
        match self {
            Self::PastTheDepth => {
                "it is a chain of maps based on each other, longer than this reader follows"
            }
            Self::NotDecoded => "the data of one of its maps could not be decoded whole",
            Self::NotCarried => "it is based on a map it names and this program does not carry",
        }
    }
}

/// The cut [`ToUnicode::truncated`]'s answer is, for a map read at `at` (ADR 9630).
pub(crate) fn cut(bound: &'static str, at: pdf_syntax::Site) -> pdf_syntax::Cut {
    let (class, limit) = match bound {
        CUT_BY_SINGLES => (&crate::repair::TO_UNICODE_SINGLES, MAX_SINGLES),
        CUT_BY_RANGES => (&crate::repair::TO_UNICODE_RANGES, MAX_RANGES),
        _ => (
            &crate::repair::TO_UNICODE_OPERANDS,
            MAX_SINGLES.saturating_mul(4),
        ),
    };
    crate::repair::one_past(class, limit, at)
}

/// A source code as a lookup asks for it: its value, and the number of bytes it occupied where
/// the caller knows it.
///
/// ISO 32000-2 §9.7.6.2 matches a code against the codespace ranges byte by byte, so `<01>` and
/// `<0001>` are two codes of one value, and a `CMap` that maps both has said two things (ADR
/// 2972). A caller holding a [`crate::Code`] knows the length and passes it; one holding only a
/// value — a simple font's one-byte code read elsewhere — asks by value, and is answered by the
/// shortest code of that value the map states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceCode {
    /// The code's value, its bytes read most significant first.
    pub value: u32,
    /// How many bytes it occupied, where known.
    pub length: Option<u8>,
}

impl From<u32> for SourceCode {
    fn from(value: u32) -> Self {
        Self {
            value,
            length: None,
        }
    }
}

impl From<crate::Code> for SourceCode {
    fn from(code: crate::Code) -> Self {
        Self {
            value: code.value(),
            length: Some(code.length()),
        }
    }
}

/// One `beginbfrange` entry whose destination is a single scalar value.
///
/// ISO 32000-2 §9.10.3 states the range by the destination's *last byte*, not by its scalar
/// value:
///
/// > In this case, the last byte of the string shall be incremented for each consecutive
/// > code in the source code range.
///
/// and bounds it: "This ensures that the last byte of the string shall not be incremented past
/// 255; otherwise, the result of mapping is undefined." Adding `code - low` to the scalar is the
/// same arithmetic only while the last byte does not carry, so a span is stored with `high` cut
/// to the last code whose byte stays at or below 255 ([`Span::defined_high`]) — the treatment
/// [`ToUnicode::take_sequence_range`] gives a sequence destination (ADR 2972), so one sentence
/// has one answer whatever the destination holds (ADR 8799). `<00> <02> <00FE>` therefore maps
/// codes 0 and 1 and leaves code 2 unmapped rather than giving it U+0100. The codes cut off are kept
/// apart, as a [`Carried`].
#[derive(Debug, Clone, Copy)]
struct Span {
    /// The lowest code the span covers.
    low: u32,
    /// The highest code it covers, inclusive.
    high: u32,
    /// The scalar value `low` stands for.
    first: u32,
    /// How many bytes the span's source codes were written in.
    length: u8,
}

impl Span {
    /// The highest code of `low..=high` whose destination's last byte §9.10.3 defines: the last
    /// byte of `target` plus `code - low` may not pass 255.
    ///
    /// Never below `low`, because a byte is at most 255. The codes cut off are the ones the clause
    /// calls undefined, so leaving them unmapped is its answer rather than a repair.
    fn defined_high(low: u32, high: u32, target: &[u8]) -> u32 {
        // A scalar destination is never empty, so the `high` of an empty one is never asked.
        target.last().map_or(high, |&last| {
            high.min(low.saturating_add(u32::from(u8::MAX.saturating_sub(last))))
        })
    }
}

/// The codes of one `beginbfrange` entry past the last byte 255 of its destination.
///
/// §9.10.3 calls the result of mapping them "undefined", so the map states nothing about them and
/// every question about what it *states* passes them over (ADR 8799). What the producer meant is
/// still plain: a range `<251E> <25C6> <B2C8>` over Hangul counts on past U+B2FF. A reader of text
/// may take that as its own choice where nothing else names the code ([`ToUnicode::append_carried`],
/// ADR 10218).
#[derive(Debug, Clone)]
struct Carried {
    /// The codes, and the character the count reaches at the first of them.
    span: Span,
    /// The last code the entry defines, which the count goes on from.
    from: u32,
    /// The entry's place among the map's entries with such codes.
    place: usize,
    /// What a destination of several characters holds before the one that is counted up.
    before: Box<str>,
}

impl Carried {
    /// These codes as an entry of their own; `None` where the entry's last defined code has no
    /// character to begin from.
    fn count(&self) -> Option<Count> {
        let span = &self.span;
        let character = span
            .first
            .checked_sub(span.low.saturating_sub(self.from))
            .and_then(char::from_u32)?;
        Some(Count {
            from: self.from,
            high: span.high,
            length: span.length,
            text: format!("{}{character}", self.before),
        })
    }
}

/// The count of one `beginbfrange` entry past the last code §9.10.3 defines of it, in the words a map
/// written again says it with: a `beginbfrange` of `from`, `high` and `text`.
///
/// The last byte of `text` is 255. Such an entry therefore defines `from` alone, as the producer's
/// entry did, leaves every code after it undefined, as that entry did, and gives a reader that may
/// choose the same count to go on with (ADR 10278).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Count {
    /// The last code the entry defines.
    pub from: u32,
    /// The last code the count is asked for.
    pub high: u32,
    /// How many bytes the entry's codes were written in.
    pub length: u8,
    /// What the entry gives `from`.
    pub text: String,
}

/// Maps character codes to the text they represent.
#[derive(Debug, Default, Clone)]
pub struct ToUnicode {
    /// Codes given a mapping individually, including every multi-character one, keyed by value
    /// and then by the number of bytes the code was written in.
    singles: BTreeMap<(u32, u8), Box<str>>,
    /// Spans of codes mapping to consecutive characters.
    ranges: Vec<Span>,
    /// The spans a lookup bisects, sorted by code length and then by code and disjoint within a
    /// length, each code answered by the first range in file order that holds it — empty where
    /// `ranges` is in that order as written, which is how producers write it and which then costs
    /// no second copy. A walk of the ranges was up to [`MAX_RANGES`] comparisons for every code a
    /// page shows (ADR 9714). Built once, by [`Self::index_ranges`]; `ranges` stays as written for
    /// [`Self::mappings`].
    by_code: Vec<Span>,
    /// What the ranges leave undefined, sorted and disjoint as [`Self::by_code`] is.
    carried: Vec<Carried>,
    /// Which code lengths this map's own statements were written in: bit `n` for `n` bytes.
    ///
    /// A lookup that knows its code's length matches only statements of that length where the
    /// map writes any, and by value where it writes none — the second is the producer who
    /// wrote a simple font's one-byte codes as two, against §9.10.3's requirement that a simple
    /// font's codes be written as one byte, whose every code would otherwise be lost (ADR 2972).
    lengths: u8,
    /// The `CMap` this one only states its *differences* from (§9.10.3, Table 118).
    ///
    /// Boxed because the type is otherwise recursive, and owned rather than shared because a
    /// chain is at most a handful of maps deep and each is read once per font.
    base: Option<Box<ToUnicode>>,
    /// Whether this is one of Adobe's published `CMap`s, read from the copy this program carries.
    published: bool,
    /// Which bound discarded a mapping the file stated, in the vocabulary of
    /// [`ToUnicode::truncated`]. The first bound to cut is kept, because a report names one
    /// limit.
    truncated: Option<&'static str>,
    /// Why a map of the chain was not read at all. There is one at most, because the chain is
    /// followed no further than it.
    unread_map: Option<MapUnread>,
    /// Whether the map departs from §9.10.3's grammar: a section left open at the end of the
    /// stream, or an entry whose operands do not read (ADR 3565).
    damaged: bool,
    /// What [`Self::damaged`] read past, one description per entry, the first
    /// [`MAX_UNREAD_KEPT`] of them; [`Self::unread_count`] counts them all.
    unread: Vec<Box<str>>,
    /// How many entries this map and its base read past.
    unread_count: usize,
    /// [`Self::resident_bytes`], counted the first time it is asked: no public method changes a
    /// table once [`Self::parse_on`] has returned it, and a page asks at every `Tf`.
    resident: std::sync::OnceLock<usize>,
}

impl ToUnicode {
    /// What this table holds, in bytes, estimated from its lengths: each single mapping's key and
    /// text, each range, each unread line, and the table it extends (ADR 4487).
    ///
    /// Reported for a caller that keeps fonts and charges what they hold — `pdf_model`'s font
    /// cache and its page's resident account (the project owner's `doc/questions/A1719`); this
    /// crate never holds that account.
    #[must_use]
    pub fn resident_bytes(&self) -> usize {
        *self.resident.get_or_init(|| self.count_resident_bytes())
    }

    /// [`Self::resident_bytes`], counted.
    fn count_resident_bytes(&self) -> usize {
        let singles = self.singles.values().fold(0_usize, |total, text| {
            total
                .saturating_add(size_of::<((u32, u8), Box<str>)>())
                .saturating_add(text.len())
        });
        let unread = self.unread.iter().fold(0_usize, |total, line| {
            total
                .saturating_add(size_of::<Box<str>>())
                .saturating_add(line.len())
        });
        let carried = self.carried.iter().fold(0_usize, |total, carried| {
            total
                .saturating_add(size_of::<Carried>())
                .saturating_add(carried.before.len())
        });
        singles
            .saturating_add(carried)
            .saturating_add(
                self.ranges
                    .len()
                    .saturating_add(self.by_code.len())
                    .saturating_mul(size_of::<Span>()),
            )
            .saturating_add(unread)
            .saturating_add(self.base.as_deref().map_or(0, |base| {
                size_of::<Self>().saturating_add(base.resident_bytes())
            }))
    }

    /// Parses a `/ToUnicode` `CMap` stream that builds on nothing.
    ///
    /// A malformed `CMap` yields whatever was understood before the damage rather than
    /// nothing: text extraction degrades to missing characters, which is visible, instead
    /// of to silence.
    #[must_use]
    pub fn parse(bytes: &[u8]) -> Self {
        Self::parse_on(bytes, None)
    }

    /// This map, marked as one of Adobe's published `CMap`s.
    pub(crate) fn into_published(mut self) -> Self {
        self.published = true;
        self
    }

    /// This map, marked as one whose chain holds a map that was not read, for the reason given.
    pub(crate) fn with_a_map_unread(mut self, why: MapUnread) -> Self {
        self.unread_map.get_or_insert(why);
        self
    }

    /// Why a map this one is based on, or this one itself, was not read, or `None` where every map
    /// of the chain was: with [`Self::truncated`] and [`Self::unread_count`], what this reader does
    /// not know of what the file states.
    #[must_use]
    pub fn unread_map(&self) -> Option<MapUnread> {
        self.unread_map
    }

    /// Whether this map is one of Adobe's published `CMap`s, which a file names and does not hold.
    #[must_use]
    pub fn is_published(&self) -> bool {
        self.published
    }

    /// Parses a `/ToUnicode` `CMap` stream that states only its differences from `base`.
    ///
    /// The base is what §9.10.3's `/UseCMap` — or the `usecmap` operator §9.7.5.4 a) requires
    /// that entry to agree with — names, resolved by the caller, which is the only party able
    /// to fetch a stream or a file.
    #[must_use]
    pub fn parse_on(bytes: &[u8], base: Option<Self>) -> Self {
        /// Which kind of section the operands currently belong to.
        #[derive(Clone, Copy, PartialEq, Eq)]
        enum Section {
            Chars,
            Ranges,
        }

        let mut map = Self {
            base: base.map(Box::new),
            ..Self::default()
        };
        let mut lexer = Lexer::new(bytes);
        // Operands seen since the last keyword. A CMap section is introduced by a count
        // followed by a keyword, and the count is not trustworthy — the terminating
        // keyword is what actually ends a section — so operands are simply buffered.
        let mut operands: Vec<Token<'_>> = Vec::new();
        let mut section: Option<Section> = None;

        while let Some(token) = lexer.next_token() {
            match token {
                Token::Keyword(word) => {
                    match word {
                        b"beginbfchar" => section = Some(Section::Chars),
                        b"beginbfrange" => section = Some(Section::Ranges),
                        b"endbfchar" => {
                            map.take_chars(&operands);
                            section = None;
                        }
                        b"endbfrange" => {
                            map.take_ranges(&operands);
                            section = None;
                        }
                        _ => section = None,
                    }
                    operands.clear();
                }
                // An array only appears as a `bfrange` destination list, and is kept
                // inline so the section handler sees it in order.
                other => {
                    if operands.len() < MAX_SINGLES.saturating_mul(4) {
                        operands.push(other);
                    } else {
                        map.cut_by(CUT_BY_OPERANDS);
                    }
                }
            }
        }

        // A stream that ends mid-section — truncated, or damaged — still described every
        // mapping before the damage, and those are worth keeping. Extraction then loses
        // characters, which shows, rather than losing the font's meaning entirely.
        match section {
            Some(Section::Chars) => map.take_chars(&operands),
            Some(Section::Ranges) => map.take_ranges(&operands),
            None => {}
        }
        // A section the stream ends inside was never closed, which §9.10.3's `CMap` syntax
        // requires; the entries before the end are read all the same.
        if section.is_some() {
            map.read_past(|| "a section the stream ends inside".to_owned());
        }

        // A `CMap` inherits what the one it builds on lost as well as what it holds: Table 118
        // makes the pair one statement in two files and [`Self::append`] reads it as one, so an
        // answer missing from either is missing. Absorbed after the parse rather than before it
        // so that a file which cut on its own bound reports its own — [`Self::cut_by`] keeps the
        // first — which is the one a reader of *this* stream can act on.
        map.damaged |= map.base.as_ref().is_some_and(|base| base.damaged);
        map.unread_map = map.base.as_ref().and_then(|base| base.unread_map);
        if let Some(base) = map.base.as_deref() {
            let room = MAX_UNREAD_KEPT.saturating_sub(map.unread.len());
            let inherited: Vec<Box<str>> = base.unread.iter().take(room).cloned().collect();
            map.unread.extend(inherited);
            map.unread_count = map.unread_count.saturating_add(base.unread_count);
        }
        if let Some(bound) = map.base.as_ref().and_then(|base| base.truncated) {
            map.cut_by(bound);
        }

        map.ranges.shrink_to_fit();
        map.index_ranges();
        map.index_carried();
        map
    }

    /// Builds [`Self::by_code`] where the ranges are not already in its order.
    ///
    /// ISO 32000-2 §9.10.3 does not say what two ranges holding one code mean; the first the file
    /// states is taken, as [`crate::cmap`] takes it.
    fn index_ranges(&mut self) {
        let in_order = self
            .ranges
            .is_sorted_by(|one, next| (one.length, one.high) < (next.length, next.low));
        if in_order {
            return;
        }
        for length in CODE_LENGTHS {
            let written: Vec<Span> = self
                .ranges
                .iter()
                .filter(|span| span.length == length)
                .copied()
                .collect();
            let runs = first_to_hold(written.iter().map(|span| (span.low, span.high)));
            self.by_code.extend(runs.into_iter().filter_map(|run| {
                written.get(run.range).map(|span| Span {
                    low: run.low,
                    high: run.high,
                    first: span.first.saturating_add(run.low.saturating_sub(span.low)),
                    length,
                })
            }));
        }
        self.by_code.shrink_to_fit();
    }

    /// Puts [`Self::carried`] in the order a lookup bisects, the first range in the file to hold a
    /// code answering it, as in [`Self::index_ranges`].
    fn index_carried(&mut self) {
        let written = std::mem::take(&mut self.carried);
        for length in CODE_LENGTHS {
            let of_length: Vec<&Carried> = written
                .iter()
                .filter(|carried| carried.span.length == length)
                .collect();
            let runs = first_to_hold(
                of_length
                    .iter()
                    .map(|carried| (carried.span.low, carried.span.high)),
            );
            self.carried.extend(runs.into_iter().filter_map(|run| {
                of_length.get(run.range).map(|carried| Carried {
                    span: Span {
                        low: run.low,
                        high: run.high,
                        first: carried
                            .span
                            .first
                            .saturating_add(run.low.saturating_sub(carried.span.low)),
                        length,
                    },
                    from: carried.from,
                    place: carried.place,
                    before: carried.before.clone(),
                })
            }));
        }
        self.carried.shrink_to_fit();
    }

    /// Keeps the codes of `low..=high` past `defined`, the last one §9.10.3 defines, where `first`
    /// is the character `low` counts from and `before` what the destination holds ahead of it.
    fn keep_carried(
        &mut self,
        (low, high, length): (u32, u32, u8),
        defined: u32,
        first: u32,
        before: &str,
    ) {
        let Some(from) = defined.checked_add(1).filter(|from| *from <= high) else {
            return;
        };
        if self.carried.len() >= MAX_RANGES {
            self.cut_by(CUT_BY_RANGES);
            return;
        }
        self.carried.push(Carried {
            span: Span {
                low: from,
                high,
                first: first.saturating_add(from.saturating_sub(low)),
                length,
            },
            from: defined,
            place: self.carried.len(),
            before: before.into(),
        });
    }

    /// The span of this map's own that answers `value` written in `length` bytes.
    fn span_of(&self, length: u8, value: u32) -> Option<&Span> {
        let spans = if self.by_code.is_empty() {
            &self.ranges
        } else {
            &self.by_code
        };
        // Disjoint and sorted within a length, so the one that can hold the code is the first
        // whose last code is not below it.
        let at = spans.partition_point(|span| {
            #[cfg(test)]
            SPANS_COMPARED.with(|compared| compared.set(compared.get().saturating_add(1)));
            (span.length, span.high) < (length, value)
        });
        spans
            .get(at)
            .filter(|span| span.length == length && span.low <= value)
    }

    /// Records that a bound discarded a mapping, keeping the first bound to do so.
    ///
    /// Called with the entry already in hand and nowhere to put it, never on reaching a count:
    /// the difference is a file whose last entry lands exactly on the bound, which lost nothing
    /// and has nothing to report (`doc/traps/instruments-and-reports.md` trap 11). The same
    /// property [`crate::cmap::CMap`]'s own `cut_by` has, for the same reason.
    fn cut_by(&mut self, bound: &'static str) {
        self.truncated.get_or_insert(bound);
    }

    /// Which bound discarded a mapping this `CMap` stated, or `None` for one read whole.
    ///
    /// `Some` names the bound in [`CUT_BY_SINGLES`]'s vocabulary and means the map answers
    /// nothing for codes the producer mapped. That is not only a text-extraction loss: a
    /// composite font whose program the document did not embed reaches its substitute's glyphs
    /// *through* this map (§9.7.4.2: "CIDs shall not participate in glyph selection"), so a
    /// mapping lost here is a glyph not drawn.
    #[must_use]
    pub fn truncated(&self) -> Option<&'static str> {
        self.truncated
    }

    /// Whether this map departs from §9.10.3's grammar — a section the stream ends inside, an
    /// entry whose source or destination does not read, a range whose high code is below its
    /// low — so that what it maps is what was readable around the damage (ADR 3565).
    #[must_use]
    pub fn damaged(&self) -> bool {
        self.damaged
    }

    /// The entries [`Self::damaged`] read past, each as the file wrote it, the base's after this
    /// map's own: the first [`MAX_UNREAD_KEPT`], for a report to name.
    #[must_use]
    pub fn unread(&self) -> &[Box<str>] {
        &self.unread
    }

    /// How many entries this map and its base read past, the ones [`Self::unread`] names and
    /// those past its bound.
    #[must_use]
    pub fn unread_count(&self) -> usize {
        self.unread_count
    }

    /// Marks the map damaged by one entry it read past, keeping the entry's description while
    /// there is room for it.
    fn read_past(&mut self, entry: impl FnOnce() -> String) {
        self.damaged = true;
        self.unread_count = self.unread_count.saturating_add(1);
        if self.unread.len() < MAX_UNREAD_KEPT {
            self.unread.push(entry().into_boxed_str());
        }
    }

    /// Reads a `beginbfchar` section: pairs of source code and destination text.
    fn take_chars(&mut self, operands: &[Token<'_>]) {
        let mut index = 0usize;
        while index.saturating_add(1) < operands.len() {
            let (Some(Token::String(source)), Some(Token::String(target))) =
                (operands.get(index), operands.get(index.saturating_add(1)))
            else {
                self.read_past(|| "a beginbfchar operand that is not a string".to_owned());
                index = index.saturating_add(1);
                continue;
            };
            if target.len() > MAX_DESTINATION_BYTES {
                self.read_past(|| refused("beginbfchar", source, target));
            } else if let (Some(code), Some(text)) = (code_of(source), text_of(target)) {
                self.insert_single(code, text);
            } else {
                self.read_past(|| format!("beginbfchar {} {}", hex(source), hex(target)));
            }
            index = index.saturating_add(2);
        }
    }

    /// Puts one code's text in the map, or records that [`MAX_SINGLES`] would not let it.
    ///
    /// The bound is asked *about this entry* rather than at the top of the loop, so a code the
    /// map already holds is still overwritten — §9.10.3 lets a later section restate a code, and
    /// a restatement discards nothing — and a section whose last entry lands exactly on the
    /// bound reports nothing.
    fn insert_single(&mut self, code: (u32, u8), text: String) {
        if self.singles.len() < MAX_SINGLES || self.singles.contains_key(&code) {
            self.lengths |= 1 << code.1;
            self.singles.insert(code, text.into_boxed_str());
        } else {
            self.cut_by(CUT_BY_SINGLES);
        }
    }

    /// Reads a `beginbfrange` section: a low code, a high code, and a destination.
    fn take_ranges(&mut self, operands: &[Token<'_>]) {
        let mut index = 0usize;
        while index.saturating_add(2) < operands.len() {
            let (Some(Token::String(low_bytes)), Some(Token::String(high_bytes))) =
                (operands.get(index), operands.get(index.saturating_add(1)))
            else {
                self.read_past(|| "a beginbfrange operand that is not a string".to_owned());
                index = index.saturating_add(1);
                continue;
            };
            let source = || format!("beginbfrange {} {}", hex(low_bytes), hex(high_bytes));
            let (Some((low, length)), Some((high, _))) = (code_of(low_bytes), code_of(high_bytes))
            else {
                self.read_past(|| format!("{}: a code not one to four bytes", source()));
                index = index.saturating_add(2);
                continue;
            };

            match operands.get(index.saturating_add(2)) {
                // `<lo> <hi> <dst>`: consecutive characters from `dst`.
                Some(Token::String(target)) if target.len() > MAX_DESTINATION_BYTES => {
                    self.read_past(|| format!("{}{}", source(), refused("", &[], target)));
                    index = index.saturating_add(3);
                }
                Some(Token::String(target)) => {
                    if let Some(first) = scalar_of(target) {
                        // A `<hi>` below its `<lo>` states no span at all, which is the file
                        // being malformed rather than a bound of ours discarding anything —
                        // so it is dropped without a report, and only the bound reports.
                        if low > high {
                            self.read_past(|| {
                                format!("{} {}: high below low", source(), hex(target))
                            });
                        } else if self.ranges.len() < MAX_RANGES {
                            let defined = Span::defined_high(low, high, target);
                            self.lengths |= 1 << length;
                            self.ranges.push(Span {
                                low,
                                high: defined,
                                first,
                                length,
                            });
                            self.keep_carried((low, high, length), defined, first, "");
                        } else {
                            self.cut_by(CUT_BY_RANGES);
                        }
                    } else {
                        self.take_sequence_range((low, high, length), &source(), target);
                    }
                    index = index.saturating_add(3);
                }
                // `<lo> <hi> [<d0> <d1> ...]`: one destination per code.
                Some(Token::ArrayOpen) => {
                    index = self.take_array_range(
                        (low, high, length),
                        source,
                        operands,
                        index.saturating_add(3),
                    );
                }
                _ => {
                    self.read_past(|| format!("{}: no destination", source()));
                    index = index.saturating_add(3);
                }
            }
        }
    }

    /// The array of a `<lo> <hi> [<d0> <d1> ...]` entry, one destination per code, from the operand
    /// `at` after its opening bracket; answers where the operands after it begin.
    ///
    /// Read to the bracket that closes it whatever it holds: what is left of an array is not the
    /// next range's codes (ADR 9802). `source` writes the entry's source codes, for
    /// [`Self::read_past`].
    fn take_array_range(
        &mut self,
        (low, high, length): (u32, u32, u8),
        source: impl Fn() -> String,
        operands: &[Token<'_>],
        mut at: usize,
    ) -> usize {
        let mut code = low;
        let mut depth = 1_usize;
        while let Some(token) = operands.get(at) {
            at = at.saturating_add(1);
            match token {
                // An array within the array is one element, and no string.
                Token::ArrayOpen => {
                    if depth == 1 && code <= high {
                        self.read_past(|| format!("{} [at {code:X}]: not a string", source()));
                        code = code.saturating_add(1);
                    }
                    depth = depth.saturating_add(1);
                }
                Token::ArrayClose => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        break;
                    }
                }
                // An array longer than the span it belongs to has said nothing about
                // the codes past `high`, so passing over them discards nothing of the
                // producer's; the bound below does.
                _ if depth > 1 || code > high => {}
                Token::String(target) => {
                    if target.len() > MAX_DESTINATION_BYTES {
                        self.read_past(|| {
                            format!("{} [at {code:X}]{}", source(), refused("", &[], target))
                        });
                    } else if let Some(text) = text_of(target) {
                        self.insert_single((code, length), text);
                    } else {
                        self.read_past(|| format!("{} [{} at {code:X}]", source(), hex(target)));
                    }
                    code = code.saturating_add(1);
                }
                _ => {
                    self.read_past(|| format!("{} [at {code:X}]: not a string", source()));
                    code = code.saturating_add(1);
                }
            }
        }
        if depth > 0 {
            self.read_past(|| format!("{}: an array never closed", source()));
        }
        at
    }

    /// One `<lo> <hi> <dst>` entry whose destination is a sequence rather than one scalar value.
    ///
    /// §9.10.3 states what the range means whatever the destination holds:
    ///
    /// > In this case, the last byte of the string shall be incremented for each consecutive
    /// > code in the source code range.
    ///
    /// So `<0001> <0003> <00660061>` is `fa`, `fb`, `fc`, one entry per code (ADR 2972). The
    /// clause bounds the last byte by "255 - ( srcCode2 - srcCode1 )" and calls a range past it
    /// undefined; the codes before the byte would pass 255 are mapped and the rest are not
    /// ([`Carried`]), so a range states at most 256 entries however wide its source codes are.
    /// `source` is the entry's source codes as written, for [`Self::read_past`].
    fn take_sequence_range(&mut self, codes: (u32, u32, u8), source: &str, target: &[u8]) {
        let (low, high, length) = codes;
        let Some((&last, head)) = target.split_last() else {
            return;
        };
        if let Some(text) = text_of(target)
            && let Some((at, counted)) = text.char_indices().next_back()
        {
            let defined = Span::defined_high(low, high, target);
            // not a repair: `at` is where the last character of `text` begins.
            let before = text.get(..at).unwrap_or_default();
            self.keep_carried(codes, defined, u32::from(counted), before);
        }
        let mut destination = head.to_vec();
        destination.push(last);
        let mut code = low;
        let mut byte = last;
        loop {
            if let Some(slot) = destination.last_mut() {
                *slot = byte;
            }
            if let Some(text) = text_of(&destination) {
                self.insert_single((code, length), text);
            } else {
                self.read_past(|| {
                    format!(
                        "{source} {}: {} at {code:X}",
                        hex(target),
                        hex(&destination)
                    )
                });
            }
            if code >= high {
                break;
            }
            let (Some(next_byte), Some(next_code)) = (byte.checked_add(1), code.checked_add(1))
            else {
                break;
            };
            byte = next_byte;
            code = next_code;
        }
    }

    /// The text this map's own statements give a code, without its base.
    fn own(&self, code: SourceCode) -> Option<Own<'_>> {
        let exact = code
            .length
            .filter(|length| self.lengths & (1 << length) != 0);
        let fits = |length: u8| exact.is_none_or(|exact| exact == length);
        if let Some(text) = self
            .singles
            .range((code.value, 0)..=(code.value, u8::MAX))
            .find(|((_, length), _)| fits(*length))
            .map(|(_, text)| text)
        {
            return Some(Own::Text(text));
        }
        let span = CODE_LENGTHS
            .filter(|&length| self.lengths & (1 << length) != 0 && fits(length))
            .find_map(|length| self.span_of(length, code.value))?;
        Some(Own::Scalar(
            span.first
                .checked_add(code.value.saturating_sub(span.low))
                .and_then(char::from_u32),
        ))
    }

    /// Appends the text a character code represents, reporting whether any was found.
    ///
    /// Takes the destination by reference rather than returning a `String` because
    /// extraction calls this once per character on the page.
    pub fn append(&self, code: impl Into<SourceCode>, out: &mut String) -> bool {
        let code = code.into();
        match self.own(code) {
            Some(Own::Text(text)) => {
                out.push_str(text);
                return true;
            }
            Some(Own::Scalar(Some(ch))) => {
                out.push(ch);
                return true;
            }
            Some(Own::Scalar(None)) | None => {}
        }
        // Table 118: a referencing `CMap` "shall specify only the character mappings that
        // differ from the referenced CMap", so the base is what a code this file says nothing
        // about means — and it is consulted only here, after everything this file does say.
        self.base
            .as_ref()
            .is_some_and(|base| base.append(code, out))
    }

    /// What a `beginbfrange` entry leaves undefined for a code, and the count it began still gives.
    ///
    /// ISO 32000-2 §9.10.3 bounds a range by its destination's last byte:
    ///
    /// > This ensures that the last byte of the string shall not be incremented past 255;
    /// > otherwise, the result of mapping is undefined.
    ///
    /// **So this is no statement of the map's.** [`Self::append`], [`Self::states`] and
    /// [`Self::mappings`] pass such a code over, and nothing may write the answer down as the
    /// file's. It is for the caller that has asked every method of §9.10.2 and may choose
    /// (ADR 10218).
    fn carried(&self, code: SourceCode) -> Option<(&Carried, char)> {
        let mut part = Some(self);
        while let Some(map) = part {
            if let Some(answer) = map.own_carried(code) {
                return Some(answer);
            }
            part = map.base();
        }
        None
    }

    /// [`Self::carried`] of this map's own ranges, without its base's.
    fn own_carried(&self, code: SourceCode) -> Option<(&Carried, char)> {
        #[cfg(test)]
        crate::cost::add("counts asked for a code", 1);
        let exact = code
            .length
            .filter(|length| self.lengths & (1 << length) != 0);
        CODE_LENGTHS
            .filter(|&length| exact.is_none_or(|exact| exact == length))
            .find_map(|length| {
                let at = self.carried.partition_point(|carried| {
                    (carried.span.length, carried.span.high) < (length, code.value)
                });
                self.carried.get(at).filter(|carried| {
                    carried.span.length == length && carried.span.low <= code.value
                })
            })
            .and_then(|carried| {
                carried
                    .span
                    .first
                    .checked_add(code.value.saturating_sub(carried.span.low))
                    .and_then(char::from_u32)
                    .map(|character| (carried, character))
            })
    }

    /// The counts of [`Self::counts`] that give one of `codes` its character, each ending at the last
    /// code it gives one: in the order the file states them, so that written in that order they answer
    /// [`Self::append_carried`] for `codes` as this map does.
    ///
    /// Each code is looked up once, whatever the number of ranges: a map may hold `MAX_RANGES` of
    /// them, all over the same codes (ADR 10304). A count is given once for each length its codes are
    /// written in, since a producer who writes a simple font's codes in two bytes is read by value
    /// (ADR 2972).
    #[must_use]
    pub fn counts_reaching(&self, codes: impl IntoIterator<Item = crate::Code>) -> Vec<Count> {
        let mut out: BTreeMap<(usize, usize, u8), Count> = BTreeMap::new();
        for code in codes {
            let mut depth = 0_usize;
            let mut part = Some(self);
            while let Some(map) = part {
                if let Some((carried, _)) = map.own_carried(code.into()) {
                    let key = (depth, carried.place, code.length());
                    if let Some(held) = out.get_mut(&key) {
                        held.high = held.high.max(code.value());
                    } else if let Some(mut count) = carried.count() {
                        count.high = code.value();
                        count.length = code.length();
                        out.insert(key, count);
                    }
                    break;
                }
                depth = depth.saturating_add(1);
                part = map.base();
            }
        }
        out.into_values().collect()
    }

    /// The counts that go on past what §9.10.3 defines, this map's own before its base's, each in the
    /// order the file states them: written in that order after every mapping, they answer
    /// [`Self::append_carried`] as this map does. A count whose every code an earlier one holds is
    /// left out.
    #[must_use]
    pub fn counts(&self) -> Vec<Count> {
        let mut out = Vec::new();
        let mut part = Some(self);
        while let Some(map) = part {
            let mut by_place: BTreeMap<usize, Count> = BTreeMap::new();
            for carried in &map.carried {
                let Some(stated) = carried.count() else {
                    continue;
                };
                let high = stated.high;
                let count = by_place.entry(carried.place).or_insert(stated);
                count.high = count.high.max(high);
            }
            out.extend(by_place.into_values());
            part = map.base();
        }
        out
    }

    /// Where the counts of this map that `other` does not give begin: for each code
    /// [`Self::append_carried`] answers and `other`'s answers differently or not at all, the code the
    /// count goes on from ([`Count::from`]).
    ///
    /// Exact however many codes the counts hold. Between two codes at which a count of either map
    /// begins, ends or passes into or out of the surrogates, both answers go up by one with the code,
    /// so the first code of each such stretch is asked and no other. It is asked by value, and by
    /// each length both maps write codes in.
    #[must_use]
    pub fn counts_not_in(&self, other: &Self) -> BTreeSet<u32> {
        let mut stretches = BTreeSet::new();
        let mut written = [0_u8; 2];
        for (map, written) in [self, other].into_iter().zip(&mut written) {
            let mut part = Some(map);
            while let Some(map) = part {
                *written |= map.lengths;
                for Carried { span, .. } in &map.carried {
                    stretches.insert(span.low);
                    stretches.extend(span.high.checked_add(1));
                    // The surrogates are no scalar values, nor is anything past U+10FFFF.
                    for bound in [0xD800, 0xE000, 0x0011_0000_u32] {
                        let at = bound
                            .checked_sub(span.first)
                            .and_then(|further| span.low.checked_add(further));
                        stretches.extend(at.filter(|at| *at <= span.high));
                    }
                }
                part = map.base();
            }
        }
        let [own, others] = written;
        let lengths: Vec<Option<u8>> = std::iter::once(None)
            .chain(
                CODE_LENGTHS
                    .filter(|length| own & others & (1 << length) != 0)
                    .map(Some),
            )
            .collect();
        let mut out = BTreeSet::new();
        for value in stretches {
            for &length in &lengths {
                let code = SourceCode { value, length };
                let Some((carried, character)) = self.carried(code) else {
                    continue;
                };
                let alike = other.carried(code).is_some_and(|(theirs, reached)| {
                    theirs.before == carried.before && reached == character
                });
                if !alike {
                    out.insert(carried.from);
                }
            }
        }
        out
    }

    /// Appends the text a range counts on to for a code past its destination's last byte 255,
    /// reporting whether one does: a reader's choice, never what the map states. ISO 32000-2
    /// §9.10.3 calls the result undefined and §9.10.2 lets a processor choose (ADR 10218).
    pub fn append_carried(&self, code: impl Into<SourceCode>, out: &mut String) -> bool {
        let Some((carried, character)) = self.carried(code.into()) else {
            return false;
        };
        out.push_str(&carried.before);
        out.push(character);
        true
    }

    /// The one character [`Self::append_carried`] would give, for a stand-in face, which is
    /// addressed by a single character.
    #[must_use]
    pub fn carried_char(&self, code: impl Into<SourceCode>) -> Option<char> {
        self.carried(code.into())
            .filter(|(carried, _)| carried.before.is_empty())
            .map(|(_, character)| character)
    }

    /// Whether the `CMap` states anything at all about a code, whatever it states.
    ///
    /// The question ISO 32000-2 §9.10.2's ranking turns on: a method that answers is final for
    /// that code, and one that "fail\[s] to produce a Unicode value" hands the code to the next.
    /// [`Self::char_for`] cannot answer it, because it says `None` both for a code this table
    /// omits and for one it maps to a sequence — and the second is an answer. The same walk as
    /// [`Self::append`], without the destination.
    #[must_use]
    pub fn states(&self, code: impl Into<SourceCode>) -> bool {
        let code = code.into();
        self.own(code).is_some() || self.base.as_ref().is_some_and(|base| base.states(code))
    }

    /// Whether what [`Self::append`] gives a code is written in the file, and not in one of Adobe's
    /// published `CMap`s, which the file names and does not hold.
    #[must_use]
    pub fn is_the_files_word(&self, code: impl Into<SourceCode>) -> bool {
        let code = code.into();
        let mut part = Some(self);
        while let Some(map) = part {
            if matches!(map.own(code), Some(Own::Text(_) | Own::Scalar(Some(_)))) {
                return !map.published;
            }
            part = map.base.as_deref();
        }
        false
    }

    /// Returns the single character a code represents, when it represents exactly one.
    ///
    /// This is what font substitution needs: a `cmap` is keyed by character, so a code
    /// mapping to a ligature or a cluster has no single glyph to look up.
    #[must_use]
    pub fn char_for(&self, code: impl Into<SourceCode>) -> Option<char> {
        let code = code.into();
        match self.own(code) {
            Some(Own::Text(text)) => {
                let mut chars = text.chars();
                let first = chars.next()?;
                chars.next().is_none().then_some(first)
            }
            Some(Own::Scalar(scalar)) => scalar,
            None => self.base.as_ref().and_then(|base| base.char_for(code)),
        }
    }

    /// Every statement this `CMap` makes, the base it builds on included.
    ///
    /// The complement of [`Self::append`]: that answers "what does this code mean", this answers
    /// "what does this file say". A caller that needs the second and has only the first has to
    /// guess a code space and walk it, which is exact for no font and expensive for every one.
    ///
    /// # The base is enumerated too
    ///
    /// Table 118 makes a referencing `CMap` state "only the character mappings that differ from
    /// the referenced `CMap`", so the pair is one statement in two files and [`Self::append`]
    /// already reads it as one. Dropping the base here would make a code that `append` answers
    /// absent from the enumeration, which is the inconsistency a reader would trip over first.
    /// This map's own statements come before the base's, in the order `append` consults them,
    /// and a code both state therefore appears twice — the child's first. That is deliberate:
    /// both files said it, and which of the two a caller cares about is the caller's question.
    /// A value one map writes at two lengths, `<01>` and `<0001>`, is two codes (§9.7.6.2) and
    /// appears once for each.
    pub fn mappings(&self) -> impl Iterator<Item = Mapping<'_>> {
        // The chain is walked into a list rather than recursed into, because a recursive
        // `impl Iterator` cannot name its own opaque type. `base` is an owned tree built by the
        // caller, so the walk terminates without a visited set.
        let mut chain = Vec::new();
        let mut next = Some(self);
        while let Some(map) = next {
            chain.push(map);
            next = map.base();
        }
        chain.into_iter().flat_map(Self::own_mappings)
    }

    /// The statements this `CMap` makes itself, without those of the one it builds on
    /// ([`Self::base`]): the codes that "differ from the referenced `CMap`", where it has one.
    pub fn own_mappings(&self) -> impl Iterator<Item = Mapping<'_>> {
        self.singles
            .iter()
            .map(|(&(code, length), text)| Mapping::Single { code, length, text })
            .chain(self.ranges.iter().map(|span| Mapping::Span {
                low: span.low,
                high: span.high,
                first: span.first,
                length: span.length,
            }))
    }

    /// The `CMap` this one states only its differences from (§9.10.3's `/UseCMap`), where it
    /// names one that was read.
    #[must_use]
    pub fn base(&self) -> Option<&Self> {
        self.base.as_deref()
    }

    /// Whether the `CMap` said nothing at all.
    ///
    /// A file that states no mapping of its own but names a base has still said something,
    /// which is exactly the shape §9.10.3's `/UseCMap` sentence describes.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.singles.is_empty()
            && self.ranges.is_empty()
            && self.base.as_ref().is_none_or(|base| base.is_empty())
    }
}

/// How [`ToUnicode::unread`] names an entry refused under [`MAX_DESTINATION_BYTES`]: the operator
/// and source code where the caller has them, and the destination by its length rather than its
/// bytes, so the report stays as short as the bound it names.
fn refused(operator: &str, source: &[u8], target: &[u8]) -> String {
    let head = if operator.is_empty() {
        String::new()
    } else {
        format!("{operator} {}", hex(source))
    };
    format!(
        "{head}: a destination of {} bytes, past the {MAX_DESTINATION_BYTES} ISO 32000-2 §9.10.3 \
         allows",
        target.len()
    )
}

/// A `CMap` string as the file's hexadecimal form, `<` and `>` included, for a report.
fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().saturating_mul(2).saturating_add(2));
    out.push('<');
    for byte in bytes {
        for nibble in [byte >> 4, byte & 0x0F] {
            out.push(
                char::from_digit(u32::from(nibble), 16).map_or('?', |c| c.to_ascii_uppercase()),
            );
        }
    }
    out.push('>');
    out
}

/// Reads a source code from a `CMap` hex string, which is one to four bytes big-endian: its
/// value, and how many bytes it was written in.
fn code_of(bytes: &[u8]) -> Option<(u32, u8)> {
    // not a repair: a length narrowed for the one-to-four test; a code of any other length reads
    // as none, and both callers then mark the map damaged (`TO_UNICODE_DAMAGED`).
    let length = u8::try_from(bytes.len())
        .ok()
        .filter(|n| (1..=4).contains(n))?;
    let mut code = 0u32;
    for &byte in bytes {
        code = code.checked_mul(256)?.checked_add(u32::from(byte))?;
    }
    Some((code, length))
}

/// What a map's own statements give a code: a `bfchar`'s text, or a span's scalar value, which
/// is `None` where the span's arithmetic leaves the scalar values.
enum Own<'a> {
    /// A `bfchar` entry, or one code of a range whose destination is a sequence.
    Text(&'a str),
    /// A span's scalar value for the code.
    Scalar(Option<char>),
}

/// Decodes a destination, which is UTF-16BE text rather than a code.
///
/// `None` for one that is not: empty, of an odd length, or holding a unit UTF-16 does not pair.
/// §9.10.3 has the map define "the mapping from character codes to Unicode character sequences
/// expressed in UTF-16BE encoding", so each caller marks the map damaged (`TO_UNICODE_DAMAGED`)
/// and maps the code no further: the mappings that read are the ones kept.
fn text_of(bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() || !bytes.len().is_multiple_of(2) {
        return None;
    }
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
        .collect();
    // An unpaired unit leaves the destination unread (`TO_UNICODE_DAMAGED`, above).
    let text: String = char::decode_utf16(units).collect::<Result<_, _>>().ok()?;
    (!text.is_empty()).then_some(text)
}

/// Decodes a destination that is exactly one character, as a scalar value.
fn scalar_of(bytes: &[u8]) -> Option<u32> {
    let text = text_of(bytes)?;
    let mut chars = text.chars();
    let first = chars.next()?;
    chars.next().is_none().then(|| u32::from(first))
}

#[cfg(test)]
mod tests {
    use super::{
        CUT_BY_OPERANDS, CUT_BY_RANGES, CUT_BY_SINGLES, MAX_RANGES, MAX_SINGLES, Mapping, ToUnicode,
    };

    /// One `beginbfrange` section of `entries` one-code spans, each mapping to U+0041.
    fn ranges(entries: usize) -> Vec<u8> {
        let mut source = format!("{entries} beginbfrange\n").into_bytes();
        for code in 0..entries {
            source.extend_from_slice(format!("<{code:08x}> <{code:08x}> <0041>\n").as_bytes());
        }
        source.extend_from_slice(b"endbfrange\n");
        source
    }

    /// A `/ToUnicode` that outruns [`MAX_RANGES`] says which bound took the rest.
    ///
    /// §9.10.2's first method is the producer's own table and a bound of ours discarding part
    /// of it leaves codes unnamed; for a composite font with no program §9.7.4.2 makes that
    /// the only route to a glyph, so it is a mark missed as well. ADR 0971.
    #[test]
    fn a_tounicode_past_the_range_bound_is_reported_by_name() {
        let map = ToUnicode::parse(&ranges(MAX_RANGES.saturating_add(1)));
        assert_eq!(map.truncated(), Some(CUT_BY_RANGES));
        // The entries before the bound are still there, which is what makes this a truncation
        // rather than a refusal.
        assert_eq!(map.char_for(0), Some('A'));
    }

    /// A `/ToUnicode` whose last entry lands exactly on the bound lost nothing and says nothing.
    ///
    /// Trap 11: a report fires on a *discarded entry*, never on reaching a count.
    #[test]
    fn a_tounicode_exactly_on_the_range_bound_reports_nothing_about_it() {
        let map = ToUnicode::parse(&ranges(MAX_RANGES));
        assert_eq!(map.truncated(), None);
        let last = u32::try_from(MAX_RANGES.saturating_sub(1)).expect("the bound fits a code");
        assert_eq!(map.char_for(last), Some('A'));
    }

    /// The same pair for the individual mappings, which `beginbfchar` states.
    #[test]
    fn a_tounicode_past_the_single_bound_is_reported_by_name() {
        let mut source = Vec::new();
        source.extend_from_slice(b"1 beginbfchar\n");
        for code in 0..=MAX_SINGLES {
            source.extend_from_slice(format!("<{code:08x}> <0041>\n").as_bytes());
        }
        source.extend_from_slice(b"endbfchar\n");
        let map = ToUnicode::parse(&source);
        assert_eq!(map.truncated(), Some(CUT_BY_SINGLES));

        // One fewer, and nothing was discarded.
        let mut fits = Vec::new();
        fits.extend_from_slice(b"1 beginbfchar\n");
        for code in 0..MAX_SINGLES {
            fits.extend_from_slice(format!("<{code:08x}> <0041>\n").as_bytes());
        }
        fits.extend_from_slice(b"endbfchar\n");
        assert_eq!(ToUnicode::parse(&fits).truncated(), None);
    }

    /// A restated code overwrites rather than being discarded, even at the bound.
    ///
    /// §9.10.3 does not forbid a later section from naming a code an earlier one named, and a
    /// restatement takes nothing away — so the bound is asked about the entry rather than about
    /// the count, and the map is full without this reporting anything.
    #[test]
    fn restating_a_code_at_the_bound_discards_nothing() {
        let mut source = Vec::new();
        source.extend_from_slice(b"1 beginbfchar\n");
        for code in 0..MAX_SINGLES {
            source.extend_from_slice(format!("<{code:08x}> <0041>\n").as_bytes());
        }
        source.extend_from_slice(b"endbfchar\n1 beginbfchar\n<00000000> <0042>\nendbfchar\n");
        let map = ToUnicode::parse(&source);
        assert_eq!(map.truncated(), None);
        assert_eq!(map.char_for(0), Some('B'));
    }

    /// A section whose operands outrun the buffer names that bound.
    #[test]
    fn a_tounicode_past_the_operand_buffer_is_reported_by_name() {
        let mut source = Vec::new();
        source.extend_from_slice(b"1 beginbfchar\n");
        // Four operands per entry is the buffer's own ratio, so twice as many entries as
        // `MAX_SINGLES` fills it with room to spare.
        for _ in 0..MAX_SINGLES.saturating_mul(2).saturating_add(1) {
            source.extend_from_slice(b"<0041> <0041>\n");
        }
        source.extend_from_slice(b"endbfchar\n");
        assert_eq!(ToUnicode::parse(&source).truncated(), Some(CUT_BY_OPERANDS));
    }

    /// A map inherits what the `CMap` it builds on lost, because the two are consulted as one.
    ///
    /// §9.10.3's `/UseCMap`, and Table 118's "shall specify only the character mappings that
    /// differ from the referenced CMap": an answer missing from the base is missing from the
    /// pair. The child's own bound wins where both cut, because that is the one a reader of
    /// this stream can act on.
    #[test]
    fn a_base_that_was_cut_is_carried_into_the_map_built_on_it() {
        let base = ToUnicode::parse(&ranges(MAX_RANGES.saturating_add(1)));
        assert_eq!(base.truncated(), Some(CUT_BY_RANGES));
        let built = ToUnicode::parse_on(b"1 beginbfchar\n<0001> <0041>\nendbfchar\n", Some(base));
        assert_eq!(built.truncated(), Some(CUT_BY_RANGES));
    }

    #[test]
    fn single_mappings_are_read() {
        let map = ToUnicode::parse(b"2 beginbfchar\n<0003> <0020>\n<0004> <0041>\nendbfchar\n");
        assert_eq!(map.char_for(3), Some(' '));
        assert_eq!(map.char_for(4), Some('A'));
        assert_eq!(map.char_for(5), None);
    }

    #[test]
    fn ranges_map_to_consecutive_characters() {
        let map = ToUnicode::parse(b"1 beginbfrange\n<0010> <0012> <0041>\nendbfrange\n");
        assert_eq!(map.char_for(0x10), Some('A'));
        assert_eq!(map.char_for(0x11), Some('B'));
        assert_eq!(map.char_for(0x12), Some('C'));
        assert_eq!(
            map.char_for(0x13),
            None,
            "the range must not run past its end"
        );
    }

    #[test]
    fn ranges_with_an_explicit_list_take_one_destination_per_code() {
        let map =
            ToUnicode::parse(b"1 beginbfrange\n<0020> <0022> [<0058> <0059> <005A>]\nendbfrange\n");
        assert_eq!(map.char_for(0x20), Some('X'));
        assert_eq!(map.char_for(0x21), Some('Y'));
        assert_eq!(map.char_for(0x22), Some('Z'));
    }

    /// **What an array holds past its range is not the next range.** §9.10.3 maps "\[c]onsecutive
    /// codes starting with srcCode1 and ending with srcCode2" to the array's strings, so a
    /// string past the last code maps nothing, and neither does one after an element that is no
    /// string: each element stands for one code.
    #[test]
    fn an_array_is_read_to_its_closing_bracket_whatever_it_holds() {
        let map = ToUnicode::parse(
            b"2 beginbfrange\n<0000> <0001> [<0041> <0042> <0043> <0044> <0045>]\n\
              <0050> <0051> <0061>\nendbfrange\n",
        );
        assert_eq!(map.char_for(0x00), Some('A'));
        assert_eq!(map.char_for(0x01), Some('B'));
        assert_eq!(map.char_for(0x43), None);
        assert_eq!(map.char_for(0x44), None);
        assert_eq!(map.char_for(0x50), Some('a'));
        assert_eq!(map.char_for(0x51), Some('b'));
        assert!(
            !map.damaged(),
            "a longer array takes nothing from the range"
        );

        let map = ToUnicode::parse(
            b"2 beginbfrange\n<0000> <0003> [<0041> 7 <0043> <0044>]\n\
              <0050> <0051> <0061>\nendbfrange\n",
        );
        assert_eq!(map.char_for(0x00), Some('A'));
        assert_eq!(map.char_for(0x01), None);
        assert_eq!(map.char_for(0x02), Some('C'));
        assert_eq!(map.char_for(0x03), Some('D'));
        assert_eq!(map.char_for(0x43), None);
        assert_eq!(map.char_for(0x51), Some('b'));
        assert!(map.damaged());

        let map = ToUnicode::parse(
            b"1 beginbfrange\n<0000> <0002> [<0041> [<0058>] <0043>]\nendbfrange\n",
        );
        assert_eq!(map.char_for(0x01), None);
        assert_eq!(map.char_for(0x02), Some('C'));
        assert!(map.damaged());
    }

    /// A destination outside the basic plane arrives as a surrogate pair.
    #[test]
    fn surrogate_pairs_decode_to_one_character() {
        let map = ToUnicode::parse(b"1 beginbfchar\n<0001> <D83DDE00>\nendbfchar\n");
        assert_eq!(map.char_for(1), Some('\u{1F600}'));
    }

    /// §9.10.3's destinations are "expressed in UTF-16BE encoding": one holding an unpaired
    /// surrogate maps nothing and marks the map damaged, in each of the three statements.
    #[test]
    fn an_unpaired_surrogate_maps_nothing_and_damages_the_map() {
        for statement in [
            &b"1 beginbfchar\n<0001> <D83D>\nendbfchar\n"[..],
            b"1 beginbfrange\n<0001> <0001> [<DC00>]\nendbfrange\n",
            b"1 beginbfrange\n<0001> <0002> <0041D800>\nendbfrange\n",
        ] {
            let map = ToUnicode::parse(statement);
            let mut out = String::new();
            assert!(!map.append(1, &mut out), "{statement:?}");
            assert!(map.damaged(), "{statement:?}");
        }
        assert!(!ToUnicode::parse(b"1 beginbfchar\n<0001> <D83DDE00>\nendbfchar\n").damaged());
    }

    /// A code may stand for several characters, which extraction must keep and
    /// substitution must decline.
    /// The reader names each entry it read past as the file wrote it, so that a restatement of
    /// the map can state what it drops; a base's entries come after the map's own.
    #[test]
    fn the_entries_read_past_are_named_as_written() {
        let base = ToUnicode::parse(b"1 beginbfchar\n<09> <DC00>\nendbfchar\n");
        let map = ToUnicode::parse_on(
            b"2 beginbfchar\n<01> <0041>\n<02> <D800>\nendbfchar\n\
              1 beginbfrange\n<05> <03> <0041>\nendbfrange\n",
            Some(base),
        );
        assert_eq!(map.unread_count(), 3);
        assert_eq!(
            map.unread()
                .iter()
                .map(AsRef::as_ref)
                .collect::<Vec<&str>>(),
            [
                "beginbfchar <02> <D800>",
                "beginbfrange <05> <03> <0041>: high below low",
                "beginbfchar <09> <DC00>",
            ]
        );
        assert_eq!(
            ToUnicode::parse(b"1 beginbfchar\n<01> <0041>\nendbfchar\n").unread_count(),
            0
        );
    }

    #[test]
    fn multi_character_destinations_are_text_but_not_a_single_character() {
        let map = ToUnicode::parse(b"1 beginbfchar\n<0007> <00660066>\nendbfchar\n");
        let mut out = String::new();
        assert!(map.append(7, &mut out));
        assert_eq!(out, "ff", "the ff ligature stands for two characters");
        assert_eq!(map.char_for(7), None, "no single glyph can be looked up");
    }

    /// A range covering the whole two-byte space must not expand into entries.
    #[test]
    fn a_huge_range_is_stored_as_a_range_rather_than_expanded() {
        let map = ToUnicode::parse(b"1 beginbfrange\n<0000> <FFFF> <0041>\nendbfrange\n");
        assert!(map.singles.is_empty(), "nothing should have been expanded");
        assert_eq!(map.ranges.len(), 1);
        assert_eq!(map.char_for(0), Some('A'));
    }

    #[test]
    fn damage_leaves_what_was_understood_before_it() {
        let map = ToUnicode::parse(b"1 beginbfchar\n<0003> <0020>\n<00");
        assert_eq!(map.char_for(3), Some(' '));
    }

    #[test]
    fn an_absent_cmap_is_empty_rather_than_wrong() {
        assert!(ToUnicode::parse(b"").is_empty());
        assert!(ToUnicode::parse(b"begincmap endcmap").is_empty());
    }

    /// Table 118: a referencing `CMap` "shall specify only the character mappings that differ
    /// from the referenced `CMap`". So a code the file states answers from the file, and one it
    /// does not answers from the base.
    #[test]
    fn a_base_answers_the_codes_the_file_states_nothing_about() {
        let base = ToUnicode::parse(b"1 beginbfrange\n<0000> <00FF> <0041>\nendbfrange\n");
        let map = ToUnicode::parse_on(b"1 beginbfchar\n<0002> <005A>\nendbfchar\n", Some(base));
        assert_eq!(map.char_for(2), Some('Z'), "the file's own mapping wins");
        assert_eq!(map.char_for(3), Some('D'), "and the base answers the rest");
    }

    /// The enumerator answers what the file *said*: a `bfchar` entry per code, a `bfrange` as
    /// one span, and neither expanded into the other.
    #[test]
    fn the_statements_come_back_in_the_form_they_were_written() {
        let map = ToUnicode::parse(
            b"1 beginbfchar\n<0003> <0020>\nendbfchar\n\
              1 beginbfrange\n<0010> <0012> <0041>\nendbfrange\n",
        );
        let seen: Vec<Mapping<'_>> = map.mappings().collect();
        assert_eq!(
            seen,
            vec![
                Mapping::Single {
                    code: 3,
                    length: 2,
                    text: " "
                },
                Mapping::Span {
                    low: 0x10,
                    high: 0x12,
                    first: 0x41,
                    length: 2
                },
            ]
        );
    }

    /// The whole two-byte space as one statement, which is the case an enumerator that expanded
    /// spans would turn into sixty-five thousand items.
    #[test]
    fn a_span_is_one_statement_however_wide_it_is() {
        let map = ToUnicode::parse(b"1 beginbfrange\n<0000> <FFFF> <0041>\nendbfrange\n");
        assert_eq!(
            map.mappings().count(),
            1,
            "one line of the CMap is one statement"
        );
    }

    /// A four-byte code is enumerated like any other, which is what asking per code over a
    /// guessed two-byte space could not do.
    #[test]
    fn a_code_wider_than_two_bytes_is_enumerated() {
        let map = ToUnicode::parse(b"1 beginbfchar\n<00A10001> <0041>\nendbfchar\n");
        assert_eq!(
            map.mappings().collect::<Vec<_>>(),
            vec![Mapping::Single {
                code: 0x00A1_0001,
                length: 4,
                text: "A"
            }]
        );
    }

    /// Table 118 makes the pair one statement in two files, so the enumeration covers both —
    /// otherwise a code [`ToUnicode::append`] answers would be absent from it.
    #[test]
    fn the_base_is_enumerated_after_this_maps_own_statements() {
        let base = ToUnicode::parse(b"1 beginbfchar\n<0009> <0058>\nendbfchar\n");
        let map = ToUnicode::parse_on(b"1 beginbfchar\n<0002> <005A>\nendbfchar\n", Some(base));
        assert_eq!(
            map.mappings().collect::<Vec<_>>(),
            vec![
                Mapping::Single {
                    code: 2,
                    length: 2,
                    text: "Z"
                },
                Mapping::Single {
                    code: 9,
                    length: 2,
                    text: "X"
                },
            ]
        );
    }

    /// A file whose only statement is the base it builds on has still said something, which is
    /// what §9.10.3's `/UseCMap` sentence describes.
    #[test]
    fn a_file_that_only_names_a_base_is_not_empty() {
        let base = ToUnicode::parse(b"1 beginbfchar\n<0001> <0041>\nendbfchar\n");
        let map = ToUnicode::parse_on(b"begincmap endcmap", Some(base));
        assert!(!map.is_empty());
        assert_eq!(map.char_for(1), Some('A'));
        assert!(ToUnicode::parse_on(b"begincmap endcmap", Some(ToUnicode::default())).is_empty());
    }
}

#[cfg(test)]
mod states_tests {
    use super::ToUnicode;

    /// A code mapped to a sequence is *stated* and has no single character, and a code the file
    /// omits is neither. §9.10.2's ranking turns on the first distinction.
    #[test]
    fn a_stated_sequence_is_an_answer_and_an_omitted_code_is_not() {
        let table = ToUnicode::parse(
            b"1 begincodespacerange <00> <FF> endcodespacerange\n\
              2 beginbfchar <41> <00660066> <42> <0043> endbfchar\n\
              1 beginbfrange <50> <52> <0061> endbfrange\n",
        );
        assert!(table.states(0x41), "a ligature is stated");
        assert_eq!(table.char_for(0x41), None, "and addresses no single glyph");
        assert!(table.states(0x42));
        assert_eq!(table.char_for(0x42), Some('C'));
        assert!(table.states(0x51), "a range states each code it spans");
        assert!(!table.states(0x43), "a code the file omits is not stated");
        assert!(!table.states(0x53));
    }

    /// The base a `/ToUnicode` builds on (§9.10.3, `/UseCMap`) states codes for the pair.
    #[test]
    fn a_base_states_the_codes_the_child_leaves_to_it() {
        let base = ToUnicode::parse(b"1 beginbfchar <41> <0041> endbfchar\n");
        let child = ToUnicode::parse_on(b"1 beginbfchar <42> <0042> endbfchar\n", Some(base));
        assert!(child.states(0x41));
        assert!(child.states(0x42));
        assert!(!child.states(0x43));
    }
}

#[cfg(test)]
mod code_length_tests {
    use super::{Mapping, SourceCode, ToUnicode};

    fn sized(value: u32, length: u8) -> SourceCode {
        SourceCode {
            value,
            length: Some(length),
        }
    }

    fn text(map: &ToUnicode, code: impl Into<SourceCode>) -> Option<String> {
        let mut out = String::new();
        map.append(code, &mut out).then_some(out)
    }

    /// §9.7.6.2 matches a code byte by byte, so a map writing `<01>` and `<0001>` states two
    /// codes, and a lookup that knows its code's length gets that code's text (ADR 2972).
    #[test]
    fn equal_values_written_at_two_lengths_are_two_codes() {
        let map =
            ToUnicode::parse(b"3 beginbfchar <01> <0041> <0001> <03A9> <0002> <03B2> endbfchar");
        assert_eq!(text(&map, sized(1, 1)).as_deref(), Some("A"));
        assert_eq!(text(&map, sized(1, 2)).as_deref(), Some("\u{3a9}"));
        assert_eq!(text(&map, sized(2, 2)).as_deref(), Some("\u{3b2}"));
        // The map states one-byte codes, so a one-byte 0x02 is a code it says nothing about.
        assert_eq!(text(&map, sized(2, 1)), None);
        // Asked by value alone, the shortest code of that value answers.
        assert_eq!(text(&map, 1_u32).as_deref(), Some("A"));
    }

    /// A map that writes no code of the asked length is read by value: the producer who wrote a
    /// simple font's one-byte codes as two bytes keeps every mapping.
    #[test]
    fn a_map_written_wholly_at_another_length_is_read_by_value() {
        let map = ToUnicode::parse(
            b"1 beginbfchar <0041> <0061> endbfchar 1 beginbfrange <0042> <0043> <0062> endbfrange",
        );
        assert_eq!(text(&map, sized(0x41, 1)).as_deref(), Some("a"));
        assert_eq!(text(&map, sized(0x43, 1)).as_deref(), Some("c"));
        assert_eq!(map.char_for(sized(0x42, 1)), Some('b'));
        assert!(map.states(sized(0x42, 1)));
    }

    /// §9.10.3 bounds every destination: in `beginbfchar` "dstString may be a string of up to 512
    /// bytes", and of `beginbfrange` "\[t]he value of dstString can be a string of up to 512
    /// bytes". A longer one is refused by name, whole, in each of the three statements, and the
    /// code is left to §9.10.2's next method (A1720); one exactly on the bound is read.
    #[test]
    fn a_destination_past_512_bytes_is_refused_by_name_and_maps_nothing() {
        let long = "0041".repeat(257);
        for statement in [
            format!("1 beginbfchar\n<01> <{long}>\nendbfchar\n"),
            format!("1 beginbfrange\n<01> <01> [<{long}>]\nendbfrange\n"),
            format!("1 beginbfrange\n<01> <03> <{long}>\nendbfrange\n"),
        ] {
            let map = ToUnicode::parse(statement.as_bytes());
            assert!(!map.states(sized(1, 1)), "{statement:.40}");
            assert!(!map.states(sized(2, 1)), "{statement:.40}");
            assert!(map.damaged(), "{statement:.40}");
            assert_eq!(map.unread_count(), 1, "{statement:.40}");
            let named = map.unread().first().map_or("", AsRef::as_ref);
            assert!(
                named.contains("514 bytes") && named.contains("512"),
                "{named:.200}"
            );
        }
        let fits = "0041".repeat(256);
        let map = ToUnicode::parse(format!("1 beginbfchar\n<01> <{fits}>\nendbfchar\n").as_bytes());
        assert!(!map.damaged());
        assert_eq!(text(&map, sized(1, 1)).map(|t| t.len()), Some(256));
    }

    /// §9.10.3: "the last byte of the string shall be incremented for each consecutive code",
    /// and a range whose last byte would pass 255 is undefined past that point.
    #[test]
    fn a_sequence_destination_increments_its_last_byte_and_stops_at_255() {
        let map = ToUnicode::parse(b"1 beginbfrange <01> <03> <006600FE> endbfrange");
        assert_eq!(text(&map, sized(1, 1)).as_deref(), Some("f\u{fe}"));
        assert_eq!(text(&map, sized(2, 1)).as_deref(), Some("f\u{ff}"));
        assert_eq!(text(&map, sized(3, 1)), None);
    }

    /// §9.10.3's one sentence, one answer: a scalar destination stops where a sequence does.
    ///
    /// `<00FE>` is one scalar and is stored as a span; `<006600FE>` is a sequence and goes
    /// through [`ToUnicode::take_sequence_range`]. Both last bytes start at 0xFE, so both ranges
    /// define two codes and leave the third, whose last byte would pass 255, unmapped — and the
    /// span's mappings, as [`ToUnicode::mappings`] lists them, end there too.
    #[test]
    fn a_scalar_destination_stops_at_255_as_a_sequence_does() {
        let scalar = ToUnicode::parse(b"1 beginbfrange <00> <02> <00FE> endbfrange");
        let sequence = ToUnicode::parse(b"1 beginbfrange <00> <02> <006600FE> endbfrange");
        assert_eq!(text(&scalar, sized(0, 1)).as_deref(), Some("\u{fe}"));
        assert_eq!(text(&scalar, sized(1, 1)).as_deref(), Some("\u{ff}"));
        for code in 0..=2 {
            assert_eq!(
                text(&scalar, sized(code, 1)).is_some(),
                text(&sequence, sized(code, 1)).is_some(),
                "code {code}"
            );
        }
        assert_eq!(text(&scalar, sized(2, 1)), None);
        assert!(!scalar.states(sized(2, 1)));
        assert!(
            scalar
                .mappings()
                .all(|mapping| !matches!(mapping, Mapping::Span { high, .. } if high > 1))
        );
    }

    /// What `map` counts on to for a code its ranges leave undefined.
    fn counted(map: &ToUnicode, code: SourceCode) -> Option<String> {
        let mut out = String::new();
        map.append_carried(code, &mut out).then_some(out)
    }

    /// ISO 32000-2 §9.10.3 leaves the codes past the last byte 255 undefined, and the count the
    /// range began goes on for whoever may choose: U+00FE, U+00FF, then U+0100. A code the range
    /// defines, or never held, has no such count (ADR 10218).
    #[test]
    fn a_range_counts_on_past_255_for_a_reader_that_may_choose() {
        let scalar = ToUnicode::parse(b"1 beginbfrange <00> <02> <00FE> endbfrange");
        assert_eq!(counted(&scalar, sized(1, 1)), None);
        assert_eq!(counted(&scalar, sized(2, 1)).as_deref(), Some("\u{100}"));
        assert_eq!(scalar.carried_char(sized(2, 1)), Some('\u{100}'));
        assert_eq!(counted(&scalar, sized(3, 1)), None);
        let sequence = ToUnicode::parse(b"1 beginbfrange <00> <02> <006600FE> endbfrange");
        assert_eq!(counted(&sequence, sized(1, 1)), None);
        assert_eq!(counted(&sequence, sized(2, 1)).as_deref(), Some("f\u{100}"));
        assert_eq!(sequence.carried_char(sized(2, 1)), None, "no one character");
    }

    /// Two ranges written out of order, and a map's base, are asked as the defined codes are: the
    /// first range in the file to hold the code, by the code's own length, and then the base.
    #[test]
    fn a_count_past_255_is_found_as_a_defined_code_is() {
        let map = ToUnicode::parse(
            b"3 beginbfrange <0300> <0410> <11F0> <0100> <0210> <22F0> <0200> <0310> <33F0> \
              endbfrange",
        );
        assert_eq!(map.carried_char(sized(0x400, 2)), Some('\u{12F0}'));
        assert_eq!(map.carried_char(sized(0x200, 2)), Some('\u{23F0}'));
        // Only the third range holds 0x211. 0x310 is in the first and in the third, and the first
        // in the file has it.
        assert_eq!(map.carried_char(sized(0x211, 2)), Some('\u{3401}'));
        assert_eq!(map.carried_char(sized(0x310, 2)), Some('\u{1200}'));
        let based = ToUnicode::parse_on(b"1 beginbfchar <0001> <0041> endbfchar", Some(map));
        assert_eq!(based.carried_char(sized(0x400, 2)), Some('\u{12F0}'));
        assert!(!based.states(sized(0x400, 2)));
    }

    /// `counts` written as entries, as a map of its own.
    fn counted_again(counts: &[super::Count]) -> ToUnicode {
        use std::fmt::Write as _;
        let mut lines = String::new();
        for count in counts {
            let digits = usize::from(count.length) * 2;
            let _ = write!(
                lines,
                "<{:0digits$X}> <{:0digits$X}> <",
                count.from, count.high
            );
            for unit in count.text.encode_utf16() {
                let _ = write!(lines, "{unit:04X}");
            }
            lines.push_str(">\n");
        }
        ToUnicode::parse(format!("1 beginbfrange\n{lines}endbfrange").as_bytes())
    }

    /// ADR 10278: the counts written as entries of their own define the one code each goes on from,
    /// as the producer's entry defined it, and count as the producer's did: ranges that overlap, a
    /// base's, one to a sequence, one through the surrogates, and codes of one to four bytes.
    #[test]
    fn the_counts_written_again_count_alike_and_define_nothing_more() {
        let overlapping = "3 beginbfrange <0300> <0410> <11F0> <0100> <0210> <22F0> <0200> <0310> \
                           <33F0> endbfrange";
        for (own, base) in [
            (overlapping, None),
            (
                "1 beginbfrange <0200> <0500> <41F0> endbfrange",
                Some(overlapping),
            ),
            ("1 beginbfrange <01> <FF> <006600F0> endbfrange", None),
            ("1 beginbfrange <0000> <FFFF> <0001> endbfrange", None),
            ("1 beginbfrange <000000> <FFFFFF> <0001> endbfrange", None),
            (
                "1 beginbfrange <00000000> <FFFFFFFF> <D835DC00> endbfrange",
                None,
            ),
        ] {
            let base = base.map(|base: &str| ToUnicode::parse(base.as_bytes()));
            let map = ToUnicode::parse_on(own.as_bytes(), base);
            let again = counted_again(&map.counts());
            assert!(!map.counts().is_empty(), "{own}");
            assert!(map.counts_not_in(&again).is_empty(), "{own}");
            assert!(again.counts_not_in(&map).is_empty(), "{own}");
            for count in map.counts() {
                assert_eq!(text(&again, count.from), text(&map, count.from), "{own}");
                assert!(
                    !again.states(count.from + 1) || map.states(count.from + 1),
                    "{own}"
                );
            }
        }
    }

    /// Codes of two bytes, as a composite font's string holds them.
    fn two_byte_codes(values: &[u16]) -> Vec<crate::Code> {
        let identity = crate::cmap::CMap::identity();
        values
            .iter()
            .map(|value| identity.next_code(&value.to_be_bytes()))
            .collect()
    }

    /// The counts reaching some codes give each the character the whole map counts to, and hold no
    /// other count: here code 0x0400 is in the first range alone, and 0x0310 in the first and the third,
    /// of which the first has it (ADR 10304).
    #[test]
    fn the_counts_reaching_some_codes_answer_for_them_as_the_map_does() {
        let map = ToUnicode::parse(
            b"3 beginbfrange <0300> <0410> <11F0> <0100> <0210> <22F0> <0200> <0310> <33F0> \
              endbfrange",
        );
        for (asked, ranges) in [
            (&[0x0400, 0x0310][..], 1),
            (&[0x0400, 0x0211], 2),
            (&[0x0200, 0x0211, 0x0310], 3),
            (&[0x00FF, 0x0500], 0),
        ] {
            let counts = map.counts_reaching(two_byte_codes(asked));
            assert_eq!(counts.len(), ranges, "{asked:04X?}");
            let again = counted_again(&counts);
            for code in asked {
                let code = sized(u32::from(*code), 2);
                assert_eq!(again.carried_char(code), map.carried_char(code), "{code:?}");
            }
        }
    }

    /// As many ranges as a map may hold, each counting on to two codes of its own, cost one question
    /// for each code and not one for each code of each range (ADR 10304).
    #[test]
    fn the_counts_reaching_many_codes_ask_for_each_code_once() {
        use std::fmt::Write as _;
        let mut lines = String::new();
        let mut shown = Vec::new();
        for low in (0..=0xFFFF_u16).step_by(4) {
            let _ = writeln!(lines, "<{low:04X}> <{:04X}> <00FE>", low + 3);
            shown.extend([low + 2, low + 3]);
        }
        let ranges = 0x1_0000_usize / 4;
        let map = ToUnicode::parse(format!("1 beginbfrange\n{lines}endbfrange").as_bytes());
        let codes = two_byte_codes(&shown);
        let (counts, asked) =
            crate::cost::of("counts asked for a code", || map.counts_reaching(codes));
        assert_eq!(counts.len(), ranges);
        assert_eq!(usize::try_from(asked), Ok(2 * ranges));
    }

    /// A count that ends sooner, starts elsewhere or is not there is told by the code it goes on from.
    #[test]
    fn a_count_another_map_does_not_give_is_told_by_where_it_begins() {
        let map = ToUnicode::parse(b"1 beginbfrange <0001> <FFFF> <0001> endbfrange");
        for (other, lost, gained) in [
            ("<0001> <FFFF> <0001>", &[][..], &[][..]),
            ("<0001> <00FF> <0001>", &[0xFF], &[]),
            ("<0001> <FFFE> <0001>", &[0xFF], &[]),
            ("<0001> <FFFF> <0002>", &[0xFF], &[0xFE]),
        ] {
            let other = ToUnicode::parse(format!("1 beginbfrange {other} endbfrange").as_bytes());
            let told: Vec<u32> = map.counts_not_in(&other).into_iter().collect();
            assert_eq!(told, lost);
            let told: Vec<u32> = other.counts_not_in(&map).into_iter().collect();
            assert_eq!(told, gained);
        }
    }
}

#[cfg(test)]
thread_local! {
    /// The spans [`ToUnicode::span_of`] compared a code with on this thread, which is what the
    /// lookup's cost is counted in.
    static SPANS_COMPARED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
mod lookup_tests {
    //! A code is found among a map's ranges by bisection, and answered as the file-order walk of
    //! them answers it (ADR 9714).

    use std::fmt::Write as _;

    use super::{MAX_RANGES, SPANS_COMPARED, SourceCode, Span, ToUnicode};

    /// `value` asked for as a code of `length` bytes, or by its value alone.
    fn asked(value: u32, length: Option<u8>) -> SourceCode {
        SourceCode { value, length }
    }

    /// The most ranges a map keeps, of two codes each, and 2^10 codes asked of the last. Walked in
    /// file order, each code was 2^14 comparisons; bisected spans are at most fifteen.
    #[test]
    fn a_code_in_the_last_of_many_ranges_is_found_by_bisection() {
        const CODES: usize = 1 << 10;
        let mut body = format!("{MAX_RANGES} beginbfrange\n");
        for range in 0..u32::try_from(MAX_RANGES).expect("2^14 fits") {
            let low = range * 2;
            let _ = writeln!(body, "<{low:04X}> <{:04X}> <0041>", low + 1);
        }
        body.push_str("endbfrange\n");
        let map = ToUnicode::parse(body.as_bytes());
        assert_eq!(map.truncated(), None);
        assert!(
            map.by_code.is_empty(),
            "ranges written in order are bisected as written"
        );

        for length in [Some(2), None] {
            let before = SPANS_COMPARED.with(std::cell::Cell::get);
            for _ in 0..CODES {
                assert_eq!(map.char_for(asked(0x7FFF, length)), Some('B'));
            }
            let compared = SPANS_COMPARED
                .with(std::cell::Cell::get)
                .saturating_sub(before);
            assert!(
                compared <= CODES * 15,
                "{compared} comparisons for {CODES} codes over 2^14 ranges"
            );
        }
    }

    /// The character the walk of `ranges` gives a code: the shortest length first, and within one
    /// the first range the file states.
    fn by_file_order(map: &ToUnicode, code: SourceCode) -> Option<char> {
        let exact = code
            .length
            .filter(|length| map.ranges.iter().any(|span| span.length == *length));
        let mut holding: Vec<&Span> = map
            .ranges
            .iter()
            .filter(|span| exact.is_none_or(|exact| exact == span.length))
            .filter(|span| (span.low..=span.high).contains(&code.value))
            .collect();
        holding.sort_by_key(|span| span.length);
        holding.first().and_then(|span| {
            char::from_u32(
                span.first
                    .saturating_add(code.value.saturating_sub(span.low)),
            )
        })
    }

    /// Two hundred ranges of one- and two-byte codes that overlap, nest and repeat, each code
    /// asked with either length and with none.
    #[test]
    fn overlapping_ranges_answer_as_the_file_order_walk_does() {
        // A fixed linear congruential sequence, so the fixture is the same on every run.
        let mut state: u32 = 0x3203_0006;
        let mut next = |bound: u32| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) % bound
        };
        let mut body = String::from("200 beginbfrange\n");
        for _ in 0..200 {
            let digits = if next(2) == 0 { 2 } else { 4 };
            let low = next(256);
            let high = (low + next(24)).min(255);
            let _ = writeln!(
                body,
                "<{low:0digits$X}> <{high:0digits$X}> <{:04X}>",
                0x4E00 + next(4096)
            );
        }
        body.push_str("endbfrange\n");
        let map = ToUnicode::parse(body.as_bytes());
        assert!(!map.by_code.is_empty(), "the fixture is out of order");
        for value in 0..=256 {
            for length in [None, Some(1), Some(2), Some(3)] {
                let code = asked(value, length);
                assert_eq!(map.char_for(code), by_file_order(&map, code), "{code:?}");
                assert_eq!(
                    map.states(code),
                    by_file_order(&map, code).is_some(),
                    "{code:?}"
                );
            }
        }
    }
}
