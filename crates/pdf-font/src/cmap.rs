//! A composite font's `CMap`: the mapping from character codes to CIDs.
//!
//! ISO 32000-2 §9.7.5.1 states what one is:
//!
//! > A CMap shall specify the mapping from character codes to character selectors. In PDF,
//! > the character selectors shall be CIDs in a CIDFont
//!
//! and §9.7.1 for why the same module answers "how long is a code":
//!
//! > When the current font is composite, the text-showing operators shall behave differently
//! > than with simple fonts. For simple fonts, each byte of a string to be shown selects one
//! > glyph, whereas for composite fonts, a sequence of one or more bytes are decoded to
//! > select a glyph from the descendant CIDFont.
//!
//! So a `CMap` decides two separate things, and both are here because both are stated in
//! terms of its codespace ranges: how many bytes the next code occupies (§9.7.6.2), and
//! which CID that code selects (§9.7.6.2 and §9.7.6.3).
//!
//! # Why the code's length travels with its value
//!
//! §9.7.6.2 looks a code up "in the character code mappings **for codes of that length**", so
//! the one-byte code `20` and the two-byte code `0020` are different codes that happen to
//! share a numeric value. A `CMap` that maps both is legal. [`Code`] therefore carries the
//! length, and every table here is indexed by it — which is also what §9.3.3's word spacing
//! needs, since that rule is about a code's encoded length rather than its value.
//!
//! # This is not [`crate::tounicode`]
//!
//! Both are `CMap` files and both are read with the same lexer, and they answer different
//! questions: this one maps a code to a *CID*, which selects a glyph, and that one maps a
//! code to *text*, which is what the code means. A `bfchar` destination is UTF-16BE text
//! there and a character selector here — see `CMap::take_chars` for the clause that
//! decides it.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use pdf_syntax::{Lexer, Token};

/// The longest code a `CMap` may define, in bytes.
///
/// ISO 32000-2 §9.7.6.2: "The code length shall not be greater than 4."
const MAX_CODE_BYTES: usize = 4;

/// Bounds the individually-listed mappings one `CMap` may contribute, per code length.
///
/// A two-byte `CMap` cannot state more than this many distinct codes, so the bound can only
/// cut a file whose codes are three or four bytes long. Reaching it is recorded — see
/// [`CMap::truncated`].
const MAX_SINGLES: usize = 1 << 16;

/// Bounds the ranges, per code length, which are cheap individually but not unbounded.
///
/// **Its floor is the standard's, and this constant sat below that floor.**
/// §9.7.5.2's Table 116 names the predefined `CMap`s a reader resolves by name, Adobe publishes
/// their files, and this binary carries 239 of them (`data/cmaps/`). The largest of them,
/// `UniCNS-UCS2-H`, states **16 418** `cidrange` entries, every one of them a two-byte code —
/// so a bound of `1 << 14` dropped its last 34 ranges, which are U+FF02 to U+FFE4: the
/// fullwidth digits, the fullwidth Latin letters and most of the fullwidth punctuation of the
/// Adobe-CNS1 collection. `no_registered_cmap_is_cut_by_these_bounds` is the measurement, taken
/// over every `CMap` this binary carries rather than over the one that was found; ADR 0963 has
/// the finding.
///
/// `1 << 15` is that figure with a little under a factor of two to spare, and what raising it
/// costs against a hostile file is priced rather than assumed. A range is three `u32`s, so a
/// mapping that reaches this bound holds 384 KiB and a `CMap` whose eight mappings all do holds
/// 3 MiB — twice what the old constant admitted. A lookup bisects [`Mapping`]'s disjoint spans
/// (ADR 5928), so the bound costs a lookup one comparison more than half of it would.
const MAX_RANGES: usize = 1 << 15;

/// Bounds the codespace ranges, which are scanned per code decoded.
///
/// No registered `CMap` comes near it — the largest states five — and reaching it is recorded.
const MAX_CODESPACE: usize = 1 << 8;

/// What [`CMap::truncated`] answers when `MAX_RANGES` dropped a `cidrange` or `notdefrange`.
///
/// These four are the words a report carries, so they are spelled as the bound a reader would
/// grep for rather than as prose.
pub const CUT_BY_RANGES: &str = "max_cmap_ranges";

/// What [`CMap::truncated`] answers when `MAX_SINGLES` dropped a `cidchar` or `notdefchar`.
pub const CUT_BY_SINGLES: &str = "max_cmap_singles";

/// What [`CMap::truncated`] answers when `MAX_CODESPACE` dropped a codespace range.
pub const CUT_BY_CODESPACE: &str = "max_cmap_codespace";

/// What [`CMap::truncated`] answers when one section's operands outran the buffer.
pub const CUT_BY_OPERANDS: &str = "max_cmap_operands";

/// The cut [`CMap::truncated`]'s answer is, for a map read at `at` (ADR 9630).
pub(crate) fn cut(bound: &'static str, at: pdf_syntax::Site) -> pdf_syntax::Cut {
    let (class, limit) = match bound {
        CUT_BY_SINGLES => (&crate::repair::CMAP_SINGLES, MAX_SINGLES),
        CUT_BY_RANGES => (&crate::repair::CMAP_RANGES, MAX_RANGES),
        CUT_BY_CODESPACE => (&crate::repair::CMAP_CODESPACE_RANGES, MAX_CODESPACE),
        _ => (&crate::repair::CMAP_OPERANDS, MAX_SINGLES.saturating_mul(4)),
    };
    crate::repair::one_past(class, limit, at)
}

/// A character code taken from a string shown by a text operator.
///
/// Its length is part of its identity, not a decoding detail: see the module comment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Code {
    /// The code's value, its bytes read most significant first.
    value: u32,
    /// How many bytes of the string it occupied, from 1 to 4.
    length: u8,
    /// Whether it matched a codespace range.
    ///
    /// ISO 32000-2 §9.7.6.3 calls a code that matched none *invalid* and sends it straight
    /// to a substitute glyph rather than to the character mappings, so the two cases cannot
    /// be told apart by the value alone.
    in_codespace: bool,
}

impl Code {
    /// A simple font's code, which is one byte and always valid (§9.7.1: "each byte of a
    /// string to be shown selects one glyph").
    #[must_use]
    pub const fn single_byte(byte: u8) -> Self {
        Self {
            // `u32::from` is not a const function on this toolchain; the widening is exact.
            value: byte as u32,
            length: 1,
            in_codespace: true,
        }
    }

    /// The code's value.
    #[must_use]
    pub const fn value(self) -> u32 {
        self.value
    }

    /// How many bytes of the string the code occupied (§9.7.6.2), from 1 to 4.
    #[must_use]
    pub const fn length(self) -> u8 {
        self.length
    }

    /// Whether the code matched a codespace range: `false` for a code ISO 32000-2 §9.7.6.3 calls
    /// invalid, whose length is the best partially matching range's.
    #[must_use]
    pub const fn in_codespace(self) -> bool {
        self.in_codespace
    }

    /// Whether ISO 32000-2 §9.3.3's word spacing applies to this code.
    ///
    /// > Word spacing shall be applied to every occurrence of the single-byte character code
    /// > 32 in a string when using a simple font (including Type 3) or a composite font that
    /// > defines code 32 as a single-byte code. It shall not apply to occurrences of the byte
    /// > value 32 in multiple-byte codes.
    ///
    /// The rule is about the code's *encoded length*, which is why that length is carried
    /// here rather than answered per font: an embedded `CMap` may define codes of several
    /// lengths in one font, and four of the corpus's do.
    ///
    /// A code §9.7.6.3's recovery returns is not one the `CMap` *defines*: the clause calls it
    /// invalid, its bytes being ones that "do not match any codespace range", and
    /// only its length comes from the best partial match. A one-byte 0x20
    /// recovered that way is therefore not "code 32 as a single-byte code", and takes no word
    /// spacing. A simple font's code is always in its codespace ([`Code::single_byte`]).
    #[must_use]
    pub const fn takes_word_spacing(self) -> bool {
        self.in_codespace && self.length == 1 && self.value == 32
    }
}

/// One codespace range: a pair of bounds of equal length (§9.7.6.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Codespace {
    /// How many bytes the bounds have, from 1 to 4.
    length: u8,
    low: [u8; MAX_CODE_BYTES],
    high: [u8; MAX_CODE_BYTES],
}

impl Codespace {
    /// Whether one byte of a code lies inside this range's corresponding byte.
    ///
    /// ISO 32000-2 §9.7.6.2 makes the test per byte rather than on the code's value:
    ///
    /// > A code shall be considered to match the range if it is the same length as the
    /// > bounding codes and the value of each of its bytes lies between the corresponding
    /// > bytes of the lower and upper bounds.
    ///
    /// That is not the same as comparing the whole code numerically, and the difference is
    /// load-bearing on a UTF-8-shaped `CMap`: `<C280> <DFBF>` admits `C2 80` but not
    /// `C2 C0`, which a numeric comparison against `0xC280..=0xDFBF` would accept.
    fn byte_matches(self, index: usize, byte: u8) -> bool {
        let (Some(&low), Some(&high)) = (self.low.get(index), self.high.get(index)) else {
            return false;
        };
        (low..=high).contains(&byte)
    }

    /// Whether a code of this range's own length matches it.
    fn matches(self, bytes: &[u8]) -> bool {
        usize::from(self.length) == bytes.len()
            && bytes
                .iter()
                .enumerate()
                .all(|(index, &byte)| self.byte_matches(index, byte))
    }

    /// How many leading bytes of a string this range accepts, up to its own length.
    ///
    /// §9.7.6.3's recovery for an invalid code is stated in terms of this "partial match".
    fn partial_match(self, bytes: &[u8]) -> usize {
        let limit = usize::from(self.length).min(bytes.len());
        (0..limit)
            .take_while(|&index| {
                bytes
                    .get(index)
                    .is_some_and(|&byte| self.byte_matches(index, byte))
            })
            .count()
    }
}

/// The mappings for codes of one length: individual codes and ranges of them.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Mapping {
    /// Codes given a selector one at a time, by `cidchar` or `notdefchar`.
    singles: BTreeMap<u32, u32>,
    /// Spans of codes mapping to consecutive CIDs: low, high, and the first CID.
    ///
    /// Kept as ranges rather than expanded, because a single `<0000> <FFFF>` line would
    /// otherwise allocate sixty-five thousand entries — the same decoding bomb
    /// [`crate::tounicode`] avoids the same way.
    ranges: Vec<(u32, u32, u32)>,
    /// The codes `ranges` cover, as disjoint spans sorted by their first code, each answered by
    /// the range that holds it first in file order: [`Mapping::get`] bisects these, where a walk
    /// of `ranges` per code was up to [`MAX_RANGES`] comparisons for every code a page shows
    /// (review 2492's U07, ADR 5928). Built by [`Mapping::reindex`] once the file's mappings
    /// are laid over what it inherited; `ranges` stays as written for
    /// [`CMap::sections_as_read`].
    spans: Vec<Span>,
}

/// A run of codes one range answers, after earlier ranges have taken their codes out of it.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Span {
    /// The first and last code of the run.
    low: u32,
    high: u32,
    /// The first code of the range that answers it, from which a `cidrange` counts.
    range_low: u32,
    /// The selector that range names for its first code.
    first: u32,
}

impl Span {
    /// Whether every code of the run is below `code`: how a search passes a run over, and what a
    /// test counts (ADR 9781).
    fn ends_before(self, code: u32) -> bool {
        #[cfg(test)]
        crate::cost::add("cmap spans compared", 1);
        self.high < code
    }
}

impl Mapping {
    /// What this mapping holds, in bytes, from its lengths (ADR 4487).
    fn resident_bytes(&self) -> usize {
        self.singles
            .len()
            .saturating_mul(size_of::<(u32, u32)>())
            .saturating_add(
                self.ranges
                    .len()
                    .saturating_mul(size_of::<(u32, u32, u32)>()),
            )
            .saturating_add(self.spans.len().saturating_mul(size_of::<Span>()))
    }

    /// The selector a code maps to, or `None` where this mapping says nothing about it.
    ///
    /// `consecutive` is what separates the two kinds of range a `CMap` may state. A
    /// `cidrange` numbers its codes upward from the CID it names — §9.7.5.4's example maps
    /// `<20> <7D>` to 231 and following — while a `notdefrange` gives *every* code in the
    /// range the one CID it names. ISO 32000-2 does not spell the second out; §9.7.5.3 hands
    /// the file's syntax to Adobe Technical Note #5014, which does, and §9.7.6.3's purpose for
    /// a notdef mapping says the same thing in different words: it exists "to obtain a
    /// substitute character selector", and a run of undefined codes wants one substitute
    /// rather than a run of consecutive CIDs the `CIDFont` has no reason to carry.
    fn get(&self, code: u32, consecutive: bool) -> Option<u32> {
        if let Some(&cid) = self.singles.get(&code) {
            return Some(cid);
        }
        // The spans are disjoint and sorted, so the one that can hold the code is the first
        // whose last code is not below it.
        let span = self
            .spans
            .get(self.spans.partition_point(|span| span.ends_before(code)))?;
        if span.low > code {
            return None;
        }
        Some(if consecutive {
            span.first
                .saturating_add(code.saturating_sub(span.range_low))
        } else {
            span.first
        })
    }

    /// Builds [`Mapping::spans`] from `ranges`.
    ///
    /// First match in file order wins. Ranges in a `CMap` are not supposed to overlap, and where
    /// a malformed one does, taking the earliest is the same rule §9.7.4.3 states for a repeated
    /// CID in `/W`: "the first specification is the one that shall be used".
    fn reindex(&mut self) {
        self.spans = first_to_hold(self.ranges.iter().map(|&(low, high, _)| (low, high)))
            .into_iter()
            .filter_map(|held| {
                self.ranges
                    .get(held.range)
                    .map(|&(range_low, _, first)| Span {
                        low: held.low,
                        high: held.high,
                        range_low,
                        first,
                    })
            })
            .collect();
    }

    /// Lays a referencing file's mappings for this length over the ones it inherited.
    ///
    /// Table 118's `/UseCMap`: "If this entry is present, the referencing `CMap` shall specify
    /// only the character mappings that differ from the referenced `CMap`." A code the
    /// referencing file states is therefore answered by that file, whichever operator either
    /// file used for it; [`Mapping::get`] asks singles before ranges, so the order of the two
    /// kinds alone cannot carry that. Each pair is settled here instead:
    ///
    /// - a single over a single replaces it in the map;
    /// - a single over a range answers first, because singles are asked first;
    /// - a range over a range is put in front, and the first range to hold a code answers;
    /// - a range over a single removes the inherited single, which would otherwise answer
    ///   before the range is reached.
    ///
    /// The last is the only pair that needs removal, and it costs one ordered-map range walk
    /// per range the referencing file states, bounded by the inherited singles it removes.
    fn override_with(&mut self, own: Self) {
        for &(low, high, _) in &own.ranges {
            let restated: Vec<u32> = self
                .singles
                .range(low..=high)
                .map(|(&code, _)| code)
                .collect();
            for code in restated {
                self.singles.remove(&code);
            }
        }
        self.singles.extend(own.singles);
        let mut ranges = own.ranges;
        ranges.append(&mut self.ranges);
        self.ranges = ranges;
        self.reindex();
    }

    /// Whether this mapping says nothing at all.
    fn is_empty(&self) -> bool {
        self.singles.is_empty() && self.ranges.is_empty()
    }
}

/// A run of codes that one of several ranges answers, for [`first_to_hold`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct Held {
    /// The first code of the run.
    pub(crate) low: u32,
    /// The last code of the run.
    pub(crate) high: u32,
    /// Which of the ranges answers it, by its place among them.
    pub(crate) range: usize,
}

/// The codes `ranges` cover, as disjoint runs sorted by their codes, each with the first range that
/// holds it: what a lookup bisects in place of walking the ranges (ADR 5928).
///
/// Each range, in order, contributes only the codes no earlier range covered: the gaps it finds in
/// `covered`, the union of the earlier ranges kept merged. Every interval of the union a range
/// passes over is merged into one with it, so the walk is `n log n` in the ranges however they
/// overlap.
pub(crate) fn first_to_hold(ranges: impl IntoIterator<Item = (u32, u32)>) -> Vec<Held> {
    let mut covered: BTreeMap<u64, u64> = BTreeMap::new();
    let mut runs = Vec::new();
    for (range, (low, high)) in ranges.into_iter().enumerate() {
        let (start, end) = (u64::from(low), u64::from(high));
        // The union's intervals the range touches: the one that starts before it and reaches into
        // it, and every one that starts inside it.
        let before = covered
            .range(..start)
            .next_back()
            .filter(|&(_, &reach)| reach >= start)
            .map(|(&from, &reach)| (from, reach));
        let inside: Vec<(u64, u64)> = covered
            .range(start..=end)
            .map(|(&from, &reach)| (from, reach))
            .collect();
        let mut cursor = start;
        for &(from, reach) in before.iter().chain(&inside) {
            if from > cursor {
                runs.push(held(cursor, from.saturating_sub(1), range));
            }
            cursor = cursor.max(reach.saturating_add(1));
        }
        if cursor <= end {
            runs.push(held(cursor, end, range));
        }
        let mut merged = (start, end);
        for (from, reach) in before.into_iter().chain(inside) {
            covered.remove(&from);
            merged = (merged.0.min(from), merged.1.max(reach));
        }
        covered.insert(merged.0, merged.1);
    }
    runs.sort_unstable_by_key(|run| run.low);
    runs
}

/// The run of codes `from..=to` that `range` answers.
fn held(from: u64, to: u64, range: usize) -> Held {
    // not a repair: both ends lie between a range's own `u32` bounds, so neither conversion can
    //   fail; the unreachable fallback keeps the run empty rather than wrong.
    let low = u32::try_from(from).unwrap_or(u32::MAX);
    // not a repair: the same bound as the line above.
    let high = u32::try_from(to).unwrap_or(0);
    Held { low, high, range }
}

/// Which kind of section a `CMap` file's buffered operands belong to.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    /// `begincodespacerange`: pairs of bounds.
    Codespace,
    /// `begincidrange` or `beginnotdefrange`: two bounds and a CID.
    Ranges { notdef: bool },
    /// `begincidchar` or `beginnotdefchar`: a code and a CID.
    Chars { notdef: bool },
    /// `beginbfchar`, which §9.7.5.4 c) forbids here and one corpus document writes anyway —
    /// see [`CMap::take_chars`].
    BfChars,
    /// `beginbfrange`, for the same reason.
    BfRanges,
}

/// A `CMap`: how a composite font's codes are extracted from a string and what they select.
#[derive(Debug, Clone)]
pub struct CMap {
    /// The codespace ranges, in the order the file gave them.
    codespace: Vec<Codespace>,
    /// The character mappings, indexed by code length − 1 (§9.7.6.2).
    mappings: [Mapping; MAX_CODE_BYTES],
    /// The notdef mappings, indexed the same way (§9.7.6.3).
    notdef: [Mapping; MAX_CODE_BYTES],
    /// `WMode` from the `CMap` file: 0 horizontal, 1 vertical (§9.7.5.1).
    wmode: u8,
    /// Whether the file contains a `usecmap` reference.
    ///
    /// §9.7.5.4 a) requires such a reference to be named by the stream dictionary's
    /// `/UseCMap` as well, so this is what lets the loader notice a file whose mappings are
    /// incomplete because the `CMap` it builds on was never identified.
    references_another: bool,
    /// Which of this module's bounds dropped something this file stated, if one did.
    ///
    /// §9.7.6.2 makes the lookup a `shall` — "\[t]he code extracted from the string shall be
    /// looked up in the character code mappings for codes of that length" — and a mapping a
    /// bound of ours discarded is one the lookup cannot find, so the code takes §9.7.6.3's
    /// substitute and the page draws the wrong glyph. That is a bound stopping a reading part
    /// of the way through, which this project reports rather than absorbs; see
    /// [`CMap::truncated`]. The first bound to cut is kept, because a report names one limit.
    truncated: Option<&'static str>,
    /// Whether the file departs from §9.7.5.3's syntax: a section the stream ends inside, or an
    /// entry whose operands do not read (ADR 3565).
    damaged: bool,
    /// Whether the file's own `/WMode` was an integer other than 0 or 1, read as the nearer.
    wmode_unusable: bool,
}

impl CMap {
    /// What this `CMap` holds beside itself, in bytes, from its lengths: its codespace ranges and
    /// every length's mappings and `notdef` mappings (ADR 4487). Reported for the caller that
    /// charges a loaded font's resident size; this crate keeps no account.
    #[must_use]
    pub fn resident_bytes(&self) -> usize {
        self.mappings.iter().chain(&self.notdef).fold(
            self.codespace.len().saturating_mul(size_of::<Codespace>()),
            |total, mapping| total.saturating_add(mapping.resident_bytes()),
        )
    }

    /// The `Identity-H` and `Identity-V` mapping of §9.7.5.2 Table 116.
    ///
    /// > It maps 2-byte character codes ranging from 0 to 65,535 to the same 2-byte CID value
    ///
    /// Held as one range rather than 65 536 entries, which is also what the sentence says.
    #[must_use]
    pub fn identity() -> Self {
        let mut mappings: [Mapping; MAX_CODE_BYTES] = Default::default();
        if let Some(two_byte) = mappings.get_mut(1) {
            two_byte.ranges.push((0, 0xFFFF, 0));
            two_byte.reindex();
        }
        Self {
            codespace: vec![Codespace {
                length: 2,
                low: [0x00, 0x00, 0, 0],
                high: [0xFF, 0xFF, 0, 0],
            }],
            mappings,
            notdef: Default::default(),
            wmode: 0,
            references_another: false,
            truncated: None,
            damaged: false,
            wmode_unusable: false,
        }
    }

    /// `Identity-V`, which §9.7.5.2's Table 116 makes `Identity-H`'s vertical twin.
    ///
    /// > Vertical version of Identity-H . The mapping is the same as for Identity-H .
    ///
    /// Same codespace and same mapping; the writing mode is the whole difference, and what it
    /// changes is which of §9.7.4.3's two sets of metrics places the next glyph.
    #[must_use]
    pub fn identity_vertical() -> Self {
        Self {
            wmode: 1,
            ..Self::identity()
        }
    }

    /// Parses an embedded `CMap` file (§9.7.5.3), optionally over the one it builds on.
    ///
    /// The `used` argument is §9.7.5.3's `/UseCMap`: "If this entry is present, the
    /// referencing `CMap` shall specify only the character mappings that differ from the
    /// referenced `CMap`." So the referenced map supplies the starting point — its codespace
    /// ranges included, since a file that states only its differences states no codespace
    /// ranges either — and this file's own entries are consulted first.
    ///
    /// A malformed file yields whatever was understood before the damage, as
    /// [`crate::tounicode::ToUnicode::parse`] does: the loader then refuses it for having no
    /// codespace ranges or no mappings, rather than a truncated file silently mapping a few
    /// codes and sending the rest to `.notdef`.
    #[must_use]
    pub fn parse(bytes: &[u8], used: Option<&Self>) -> Self {
        // not a repair: a CMap with no `usecmap` starts from an empty map, a state of this reader.
        let mut map = used.cloned().unwrap_or_else(Self::empty);
        // A referenced map's own `usecmap` is already resolved; only this file's matters.
        map.references_another = false;
        // Anything this file defines is consulted before what it inherited, which is what
        // "only the character mappings that differ" asks for.
        let mut own = Self {
            wmode: map.wmode,
            ..Self::empty()
        };

        let mut lexer = Lexer::new(bytes);
        // Operands seen since the last keyword. A section is introduced by a count followed
        // by a keyword, and the count is not trustworthy — the terminating keyword is what
        // ends a section — so operands are simply buffered.
        let mut operands: Vec<Token<'_>> = Vec::new();
        let mut section: Option<Section> = None;
        // Whether the next integer is `/WMode`'s value.
        let mut expecting_wmode = false;

        while let Some(token) = lexer.next_token() {
            match token {
                Token::Keyword(word) => {
                    match word {
                        b"begincodespacerange" => section = Some(Section::Codespace),
                        b"begincidrange" => section = Some(Section::Ranges { notdef: false }),
                        b"beginnotdefrange" => section = Some(Section::Ranges { notdef: true }),
                        b"begincidchar" => section = Some(Section::Chars { notdef: false }),
                        b"beginnotdefchar" => section = Some(Section::Chars { notdef: true }),
                        b"beginbfchar" => section = Some(Section::BfChars),
                        b"beginbfrange" => section = Some(Section::BfRanges),
                        b"endcodespacerange" | b"endcidrange" | b"endnotdefrange"
                        | b"endcidchar" | b"endnotdefchar" | b"endbfchar" | b"endbfrange" => {
                            own.take(section, &operands);
                            section = None;
                        }
                        b"usecmap" => own.references_another = true,
                        _ => section = None,
                    }
                    operands.clear();
                    expecting_wmode = false;
                }
                // A name outside a section begins a definition (`/WMode 0 def`) and ends the
                // operands before it. Inside one it is an operand §9.7.5.3's syntax does not
                // admit — a code is a string and a CID an integer — so it stays among the
                // section's operands, where the entry it stands in reads as no mapping and the
                // map as damaged, and the entries before it are kept (ADR 3804).
                Token::Name(name) if section.is_none() => {
                    expecting_wmode = name.as_slice() == b"WMode";
                    operands.clear();
                }
                Token::Integer(value) if expecting_wmode => {
                    // §9.7.5.1: "A CMap shall specify the writing mode — horizontal or
                    // vertical". Table 118 requires the stream dictionary's `/WMode` to
                    // agree with the file's; the loader reads both and refuses if either
                    // asks for vertical writing, because agreeing is the producer's duty
                    // and being drawn horizontally is not a near miss.
                    //
                    // Another integer names neither mode, and is read as the nearer of the
                    // two, as the loader reads the dictionary's (`WMODE_UNUSABLE`).
                    own.wmode_unusable = !(0..=1).contains(&value);
                    own.wmode = u8::from(value > 0);
                    expecting_wmode = false;
                    operands.clear();
                }
                other => {
                    expecting_wmode = false;
                    if operands.len() < MAX_SINGLES.saturating_mul(4) {
                        operands.push(other);
                    } else {
                        own.cut_by(CUT_BY_OPERANDS);
                    }
                }
            }
        }
        // A file that ends mid-section still described every mapping before the damage.
        own.damaged |= section.is_some();
        own.take(section, &operands);

        map.absorb(own);
        map
    }

    /// A `CMap` that states nothing, which every parse starts from.
    fn empty() -> Self {
        Self {
            codespace: Vec::new(),
            mappings: Default::default(),
            notdef: Default::default(),
            wmode: 0,
            references_another: false,
            truncated: None,
            damaged: false,
            wmode_unusable: false,
        }
    }

    /// Records that a bound discarded something the file stated.
    ///
    /// Called with the entry already in hand and nowhere to put it, never on reaching a count:
    /// the difference is a file whose last entry lands exactly on the bound, which lost
    /// nothing and has nothing to report (`doc/traps/instruments-and-reports.md` trap 11).
    fn cut_by(&mut self, bound: &'static str) {
        self.truncated.get_or_insert(bound);
    }

    /// Puts this file's entries in front of whatever it inherited.
    fn absorb(&mut self, own: Self) {
        self.wmode = own.wmode;
        self.wmode_unusable |= own.wmode_unusable;
        self.references_another = own.references_another;
        // A `CMap` inherits what the one it builds on lost as well as what it holds: the
        // mappings are consulted together, so an answer missing from either is missing.
        if let Some(bound) = own.truncated {
            self.cut_by(bound);
        }
        self.damaged |= own.damaged;
        // Codespace ranges are scanned by length rather than in order, so appending is
        // enough; a shorter code is always tried first (§9.7.6.2).
        for range in own.codespace {
            if self.codespace.len() < MAX_CODESPACE {
                self.codespace.push(range);
            } else {
                self.cut_by(CUT_BY_CODESPACE);
            }
        }
        for (into, from) in self.mappings.iter_mut().zip(own.mappings) {
            into.override_with(from);
        }
        for (into, from) in self.notdef.iter_mut().zip(own.notdef) {
            into.override_with(from);
        }
    }

    /// Reads one section's buffered operands.
    fn take(&mut self, section: Option<Section>, operands: &[Token<'_>]) {
        match section {
            Some(Section::Codespace) => self.take_codespace(operands),
            Some(Section::Ranges { notdef }) => self.take_ranges(operands, notdef, false),
            Some(Section::Chars { notdef }) => self.take_chars(operands, notdef, false),
            Some(Section::BfChars) => self.take_chars(operands, false, true),
            Some(Section::BfRanges) => self.take_ranges(operands, false, true),
            None => {}
        }
    }

    /// Reads a `begincodespacerange` section: pairs of bounds of equal length.
    fn take_codespace(&mut self, operands: &[Token<'_>]) {
        for pair in operands.chunks(2) {
            let [Token::String(low), Token::String(high)] = pair else {
                continue;
            };
            if low.len() != high.len() || low.is_empty() || low.len() > MAX_CODE_BYTES {
                continue;
            }
            if self.codespace.len() >= MAX_CODESPACE {
                self.cut_by(CUT_BY_CODESPACE);
                return;
            }
            let mut range = Codespace {
                // Checked non-empty and at most four just above.
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "the length is bounded by MAX_CODE_BYTES, which is 4"
                )]
                length: low.len() as u8,
                low: [0; MAX_CODE_BYTES],
                high: [0; MAX_CODE_BYTES],
            };
            for (index, (&lo, &hi)) in low.iter().zip(high.iter()).enumerate() {
                if let Some(slot) = range.low.get_mut(index) {
                    *slot = lo;
                }
                if let Some(slot) = range.high.get_mut(index) {
                    *slot = hi;
                }
            }
            self.codespace.push(range);
        }
    }

    /// Reads a `begincidchar` or `beginnotdefchar` section: a code and a CID each.
    ///
    /// `bf` marks a `beginbfchar` section, whose destination is a hex string rather than an
    /// integer. §9.7.5.4 c) is a constraint on the *file* — the clause opens "\[e]mbedded `CMap`
    /// files shall conform to the format documented in Adobe Technical Note #5014, subject to
    /// these additional constraints" — and one corpus document breaks it, writing an `Encoding`
    /// `CMap` whose only mappings are `bfchar` lines. What a processor does with the file in
    /// front of it is §9.7.6.2's, and that clause's algorithm names them:
    ///
    /// > The code extracted from the string shall be looked up in the character code mappings
    /// > for codes of that length. (These are the mappings defined by `beginbfchar` … and
    /// > corresponding operators for ranges.)
    ///
    /// So the destination is a character selector, which in PDF is a CID (§9.7.5.1), read from
    /// the hex string most significant byte first. Reading it as [`crate::tounicode`] would —
    /// UTF-16BE text — is §9.10.3's question about the same bytes.
    ///
    /// **The entries are stepped rather than chunked**, here and in [`CMap::take_ranges`]: a
    /// section holding an entry of the wrong length puts every entry after it at an odd offset,
    /// and a stride that cannot resynchronise turns the rest of the producer's mappings into
    /// mappings it never wrote.
    fn take_chars(&mut self, operands: &[Token<'_>], notdef: bool, bf: bool) {
        let mut index = 0usize;
        while index.saturating_add(1) < operands.len() {
            let Some(Token::String(source)) = operands.get(index) else {
                self.damaged = true;
                index = index.saturating_add(1);
                continue;
            };
            let target = operands.get(index.saturating_add(1));
            index = index.saturating_add(2);
            let (Some(code), Some(length)) = (code_of(source), code_length(source)) else {
                self.damaged = true;
                continue;
            };
            let Some(cid) = target.and_then(|token| selector_of(token, bf)) else {
                self.damaged = true;
                continue;
            };
            self.insert_single(notdef, length, code, cid);
        }
    }

    /// Reads a `begincidrange` or `beginnotdefrange` section: two bounds and a CID.
    ///
    /// Stepped for [`CMap::take_chars`]'s reason and for one this section has of its own: a
    /// `bfrange` may state its destinations as an array, `<lo> <hi> [<d0> <d1> …]`, and a
    /// three-token stride lands inside it and reads the destinations themselves as the bounds
    /// of the next entry. §9.10.3 is where ISO 32000-2 writes that syntax down —
    ///
    /// > Consecutive codes starting with srcCode1 and ending with srcCode2 shall be mapped to
    /// > the destination strings in the array starting with dstString1 and ending with
    /// > dstStringm .
    ///
    /// — and it grants the form to "the `CMaps` used for the `ToUnicode` entry", so an `Encoding`
    /// `CMap` writing one is outside what the standard sanctions. **Reading it rather than
    /// dropping it is a deliberate choice** (ADR 1092): the standard states what the syntax
    /// means for this operator in the one place it describes it, an `Encoding` `CMap`'s
    /// destination is a CID rather than a Unicode string (§9.7.6.2), and one selector per
    /// consecutive code is the only reading those two sentences leave. What is *not* a choice
    /// is the alignment — whatever the array holds, the reader leaves it at the matching `]`,
    /// so no entry after it is assembled out of somebody else's operands.
    fn take_ranges(&mut self, operands: &[Token<'_>], notdef: bool, bf: bool) {
        let mut index = 0usize;
        while index.saturating_add(2) < operands.len() {
            let (Some(Token::String(low)), Some(Token::String(high))) =
                (operands.get(index), operands.get(index.saturating_add(1)))
            else {
                self.damaged = true;
                index = index.saturating_add(1);
                continue;
            };
            let (low_code, high_code, length) =
                match (code_of(low), code_of(high), code_length(low)) {
                    (Some(low_code), Some(high_code), Some(length))
                        if low.len() == high.len() && low_code <= high_code =>
                    {
                        (low_code, high_code, length)
                    }
                    _ => {
                        self.damaged = true;
                        index = index.saturating_add(2);
                        continue;
                    }
                };
            match operands.get(index.saturating_add(2)) {
                // `<lo> <hi> [<d0> <d1> …]`: one selector per consecutive code.
                Some(Token::ArrayOpen) => {
                    let mut at = index.saturating_add(3);
                    let mut code = low_code;
                    let mut depth = 1usize;
                    while let Some(token) = operands.get(at) {
                        at = at.saturating_add(1);
                        match token {
                            Token::ArrayOpen => depth = depth.saturating_add(1),
                            Token::ArrayClose => {
                                depth = depth.saturating_sub(1);
                                if depth == 0 {
                                    break;
                                }
                            }
                            // An array longer than the span it belongs to has said nothing
                            // about the codes past `<hi>`; the rest of it is consumed all the
                            // same, because reaching the `]` is what this arm is for.
                            token if depth == 1 => {
                                if code <= high_code {
                                    match selector_of(token, bf) {
                                        Some(cid) => self.insert_single(notdef, length, code, cid),
                                        None => self.damaged = true,
                                    }
                                }
                                code = code.saturating_add(1);
                            }
                            _ => {}
                        }
                    }
                    index = at;
                }
                // `<lo> <hi> dst`: codes numbered upward from the selector it names.
                Some(target) => {
                    match selector_of(target, bf) {
                        Some(cid) => self.insert_range(notdef, length, (low_code, high_code, cid)),
                        None => self.damaged = true,
                    }
                    index = index.saturating_add(3);
                }
                None => break,
            }
        }
    }

    /// Puts one code's selector in the table for its length, or records the bound that refused.
    fn insert_single(&mut self, notdef: bool, length: usize, code: u32, cid: u32) {
        let Some(mapping) = self.mapping_mut(notdef, length) else {
            return;
        };
        if mapping.singles.len() < MAX_SINGLES {
            mapping.singles.insert(code, cid);
        } else {
            self.cut_by(CUT_BY_SINGLES);
        }
    }

    /// Puts a span of codes in the table for its length, or records the bound that refused.
    fn insert_range(&mut self, notdef: bool, length: usize, range: (u32, u32, u32)) {
        let Some(mapping) = self.mapping_mut(notdef, length) else {
            return;
        };
        if mapping.ranges.len() < MAX_RANGES {
            mapping.ranges.push(range);
        } else {
            self.cut_by(CUT_BY_RANGES);
        }
    }

    /// The table a mapping of the given code length belongs in.
    fn mapping_mut(&mut self, notdef: bool, length: usize) -> Option<&mut Mapping> {
        let index = length.checked_sub(1)?;
        if notdef {
            self.notdef.get_mut(index)
        } else {
            self.mappings.get_mut(index)
        }
    }

    /// Extracts the next character code from a string (§9.7.6.2).
    ///
    /// > A sequence of one or more bytes shall be extracted from the string and matched
    /// > against the codespace ranges in the CMap. That is, the first byte shall be matched
    /// > against 1-byte codespace ranges; if no match is found, a second byte shall be
    /// > extracted, and the 2-byte code shall be matched against 2-byte codespace ranges.
    /// > This process continues for successively longer codes until a match is found or all
    /// > codespace ranges have been tested.
    ///
    /// Returns a code of at least one byte for any non-empty string, so a caller advancing
    /// by the code's length always terminates.
    #[must_use]
    pub fn next_code(&self, bytes: &[u8]) -> Code {
        for length in 1..=MAX_CODE_BYTES.min(bytes.len()) {
            let Some(head) = bytes.get(..length) else {
                break;
            };
            if self.codespace.iter().any(|range| range.matches(head)) {
                return Code {
                    value: value_of(head),
                    // Bounded by MAX_CODE_BYTES.
                    #[expect(
                        clippy::cast_possible_truncation,
                        reason = "length is at most MAX_CODE_BYTES, which is 4"
                    )]
                    length: length as u8,
                    in_codespace: true,
                };
            }
        }
        self.recover(bytes)
    }

    /// Chooses how many bytes an invalid code consumes (§9.7.6.3).
    ///
    /// > The character mapping algorithm shall be reset to its original position in the
    /// > string, and a modified mapping algorithm chooses the best partially matching
    /// > codespace range … The length of the codes in the chosen codespace range determines
    /// > the total number of bytes to consume from the string for the current mapping
    /// > operation.
    ///
    /// The two rules the clause states are a) no first-byte match at all, take the range
    /// with the shortest codes, and b) otherwise the longest partial match, ties going to
    /// the shortest codes.
    fn recover(&self, bytes: &[u8]) -> Code {
        let shortest = self
            .codespace
            .iter()
            .map(|range| usize::from(range.length))
            .min();
        // A `CMap` with no codespace ranges cannot decode at all, and the loader refuses one
        // before it reaches here; one byte keeps this function total either way.
        // not a repair: one byte keeps this function total for a map this reader holds, not a value
        // the file states.
        let mut chosen = shortest.unwrap_or(1);
        let mut best_partial = 0usize;
        for range in &self.codespace {
            let matched = range.partial_match(bytes);
            if matched == 0 {
                continue;
            }
            let length = usize::from(range.length);
            if matched > best_partial || (matched == best_partial && length < chosen) {
                best_partial = matched;
                chosen = length;
            }
        }
        // Never zero, so a caller advancing by the length always makes progress even on a
        // string that has run out mid-code.
        // not a repair: a byte count bounded by this reader's maximum code length and the string's
        // length.
        let taken = chosen.min(bytes.len()).clamp(1, MAX_CODE_BYTES);
        let head = bytes.get(..taken).unwrap_or(bytes);
        Code {
            value: value_of(head),
            #[expect(
                clippy::cast_possible_truncation,
                reason = "clamped to MAX_CODE_BYTES, which is 4"
            )]
            length: taken as u8,
            in_codespace: false,
        }
    }

    /// The CID a code maps to, or `None` where the `CMap` defines none (§9.7.6.2).
    #[must_use]
    pub fn cid(&self, code: Code) -> Option<u32> {
        if !code.in_codespace {
            // §9.7.6.3: an invalid code goes straight to a substitute glyph. Looking it up
            // would let a code the codespace excludes borrow a mapping meant for a code of
            // the same value and a different length.
            return None;
        }
        self.mappings
            .get(usize::from(code.length).checked_sub(1)?)?
            .get(code.value, true)
    }

    /// The CID a code's notdef mapping supplies, if the `CMap` has one (§9.7.6.3).
    ///
    /// > If a code maps to a CID for which no such glyph exists in the descendant CIDFont,
    /// > the notdef mappings in the CMap shall be consulted to obtain a substitute character
    /// > selector.
    #[must_use]
    pub fn notdef_cid(&self, code: Code) -> Option<u32> {
        self.notdef
            .get(usize::from(code.length).checked_sub(1)?)?
            .get(code.value, false)
    }

    /// The writing mode: 0 horizontal, 1 vertical (§9.7.5.1).
    #[must_use]
    pub fn wmode(&self) -> u8 {
        self.wmode
    }

    /// Whether the file names a `CMap` to build on (§9.7.5.4 a)).
    #[must_use]
    pub fn references_another(&self) -> bool {
        self.references_another
    }

    /// Which of this module's bounds discarded a mapping this `CMap` stated, if one did.
    ///
    /// `None` for every `CMap` that was read whole, which is every registered one and every
    /// embedded one any corpus on this disk carries. `Some` names the bound, in the words
    /// [`CUT_BY_RANGES`] and its three neighbours use, and means the answer to some code is
    /// missing: §9.7.6.2 requires the lookup and §9.7.6.3 substitutes CID 0 where it fails, so
    /// the page draws `.notdef` for a code the producer mapped to a glyph. A caller that draws
    /// is expected to say so — `pdf_model`'s interpreter raises `Unsupported::LimitReached`
    /// with this string — because a bound reached in silence is indistinguishable from a
    /// document that never stated the mapping.
    #[must_use]
    pub fn truncated(&self) -> Option<&'static str> {
        self.truncated
    }

    /// Whether the file departs from §9.7.5.3's syntax — a section the stream ends inside, or an
    /// entry whose code, bounds or selector does not read — so that what it maps is what was
    /// readable around the damage (ADR 3565). A map it builds on carries its damage up.
    #[must_use]
    pub fn damaged(&self) -> bool {
        self.damaged
    }

    /// Whether the file's own `/WMode` was an integer other than §9.7.5.1's 0 and 1, which
    /// [`Self::wmode`] reads as the nearer of the two; a map it builds on carries this up.
    #[must_use]
    pub fn wmode_unusable(&self) -> bool {
        self.wmode_unusable
    }

    /// Whether any codespace range was stated, without which no code can be extracted.
    #[must_use]
    pub fn has_codespace(&self) -> bool {
        !self.codespace.is_empty()
    }

    /// Whether any character mapping was stated.
    #[must_use]
    pub fn has_mappings(&self) -> bool {
        self.mappings.iter().any(|mapping| !mapping.is_empty())
    }

    /// Whether `other` cuts every string into the codes this map cuts it into and selects the
    /// character selector this map selects for each: the same codespace ranges in the same order,
    /// which §9.7.6.2's extraction consults in turn, the same character and notdef mappings for
    /// each code length, consulted in the same order, and the same writing mode (§9.7.5.1).
    ///
    /// These are everything [`Self::next_code`], [`Self::cid`] and [`Self::notdef_cid`] read, so
    /// two maps alike here draw every shown string alike (ADR 3804).
    #[must_use]
    pub fn reads_alike(&self, other: &Self) -> bool {
        self.codespace == other.codespace
            && self.mappings == other.mappings
            && self.notdef == other.notdef
            && self.wmode == other.wmode
    }

    /// This map's codespace ranges and mappings written as §9.7.5.4's sections, in the order
    /// [`Self::parse`] reads them back into the same map: the codespace ranges in the order
    /// extraction consults them, and for each code length the single codes and then the ranges in
    /// the order the lookup consults them, `cidchar` and `cidrange` for the character mappings
    /// and `notdefchar` and `notdefrange` for the notdef ones (ADR 3804). Each section holds at most
    /// a hundred entries, Adobe Technical Note #5014's limit, to which §9.7.5.3 sends the syntax.
    ///
    /// The frame around the sections — the procedure set, `/CIDSystemInfo`, `/CMapName`,
    /// `/WMode` — is the caller's. `None` where one of this module's bounds cut the reading, so
    /// that the sections would state less than the file did.
    #[must_use]
    pub fn sections_as_read(&self) -> Option<String> {
        if self.truncated.is_some() {
            return None;
        }
        let mut out = String::new();
        let codespace: Vec<String> = self
            .codespace
            .iter()
            .map(|range| {
                let length = usize::from(range.length);
                format!(
                    "<{}> <{}>",
                    hex_of(range.low.iter().take(length)),
                    hex_of(range.high.iter().take(length))
                )
            })
            .collect();
        sections_of(&mut out, &codespace, "codespacerange");
        for (kind, tables) in [("cid", &self.mappings), ("notdef", &self.notdef)] {
            for (index, mapping) in tables.iter().enumerate() {
                let length = index.saturating_add(1);
                let singles: Vec<String> = mapping
                    .singles
                    .iter()
                    .map(|(&code, &cid)| format!("<{}> {cid}", code_hex(code, length)))
                    .collect();
                sections_of(&mut out, &singles, &format!("{kind}char"));
                let ranges: Vec<String> = mapping
                    .ranges
                    .iter()
                    .map(|&(low, high, first)| {
                        format!(
                            "<{}> <{}> {first}",
                            code_hex(low, length),
                            code_hex(high, length)
                        )
                    })
                    .collect();
                sections_of(&mut out, &ranges, &format!("{kind}range"));
            }
        }
        Some(out)
    }

    /// The greatest character selector any of this `CMap`'s sections states.
    ///
    /// `None` for a `CMap` that states no mapping at all. Both kinds of section are read — the
    /// `cidrange`/`cidchar` mappings and the `notdefrange`/`notdefchar` ones — because both name
    /// a CID, and a `notdef` mapping's CID selects a glyph exactly as the other's does
    /// (§9.7.6.3: it is consulted "to obtain a substitute character selector").
    ///
    /// The two range shapes are counted the way `Mapping::get` reads them, which is the whole
    /// reason this lives here rather than in a caller: a `cidrange` numbers its codes upward
    /// from the CID it names, so its greatest selector is that CID plus the width of the range,
    /// while a `notdefrange` gives every code in the range the one CID it names.
    ///
    /// # Why this is a `pdf-font` accessor
    ///
    /// It reads structures the parse already built, allocates nothing, and is on no path a
    /// viewer takes — `pdf-font` computes it only when something asks. What asks is
    /// ISO 19005-2 section 6.1.13, whose implementation limit is stated about a *CID value* rather
    /// than about a glyph: `pdf-archive` cannot ask the question without reaching the numbers
    /// on the far side of `cidrange`, and reimplementing a `CMap` parser to reach them would be
    /// a second reading of §9.7.5.3 for one rule to disagree with.
    #[must_use]
    pub fn greatest_selector(&self) -> Option<u32> {
        let consecutive = self.mappings.iter().flat_map(|mapping| {
            let singles = mapping.singles.values().copied();
            let ranges = mapping
                .ranges
                .iter()
                .map(|&(low, high, first)| first.saturating_add(high.saturating_sub(low)));
            singles.chain(ranges)
        });
        let substitutes = self.notdef.iter().flat_map(|mapping| {
            let singles = mapping.singles.values().copied();
            let ranges = mapping.ranges.iter().map(|&(_, _, first)| first);
            singles.chain(ranges)
        });
        consecutive.chain(substitutes).max()
    }

    /// Visits every code this `CMap` states a mapping for that its own codespace admits.
    ///
    /// The inverse direction of [`Self::next_code`], and the only way to ask a composite font
    /// which codes exist: §12.7.4.3 has a processor *write* a string in a font's own codes, and
    /// a code is a length as well as a value (§9.7.6.2), so nothing outside the `CMap` can
    /// produce one.
    ///
    /// **A code is offered only if a decoder reading its own bytes back would extract exactly
    /// it**, which is `Self::extracted` and is the whole of what inverting the codespace
    /// ranges amounts to. A mapping alone does not make a code usable: a `CMap` stating
    /// `<00> <FF>` as its codespace and a two-byte `cidrange` maps codes no string can ever
    /// contain, because §9.7.6.2 matches the first byte against the one-byte ranges and stops
    /// there. Writing such a code would produce a string that draws two other glyphs.
    ///
    /// **Visited shortest length first**, which is the order §9.7.6.2 extracts codes in, and
    /// within one length the individually stated codes ascending and then the ranges in file
    /// order — `Mapping::get`'s own precedence. So a caller keeping the first code that means
    /// a character keeps the one this `CMap` answers with.
    ///
    /// Returns `false` without visiting anything where the mappings state more than `limit`
    /// codes. All or nothing on purpose: a partial inverse would tell a caller that the font has
    /// no code for a character it has a code for, and the report would then name the wrong
    /// reason (`CLAUDE.md` trap 5).
    #[must_use]
    pub fn each_addressable_code(&self, limit: u64, mut visit: impl FnMut(Code)) -> bool {
        if self.stated_code_count() > limit {
            return false;
        }
        for (index, mapping) in self.mappings.iter().enumerate() {
            let Ok(length) = u8::try_from(index.saturating_add(1)) else {
                continue;
            };
            let mut offer = |value: u32| {
                if let Some(code) = self.extracted(value, length) {
                    visit(code);
                }
            };
            for &value in mapping.singles.keys() {
                offer(value);
            }
            for &(low, high, _) in &mapping.ranges {
                for value in low..=high {
                    offer(value);
                }
            }
        }
        true
    }

    /// How many codes the character mappings state, as the walk above would visit them.
    ///
    /// An upper bound on the work rather than a count of usable codes — the codespace test is
    /// applied per code and cannot be summed — which is exactly what a bound against a limit
    /// needs to be. Saturating throughout: a single `cidrange` may span the whole four-byte
    /// space, and a total that overflowed would report a small number for the largest input
    /// there is.
    fn stated_code_count(&self) -> u64 {
        self.mappings.iter().fold(0_u64, |total, mapping| {
            // not a repair: a length widened for a total this reader saturates, not a value the
            // file states.
            let singles = u64::try_from(mapping.singles.len()).unwrap_or(u64::MAX);
            let ranges = mapping.ranges.iter().fold(0_u64, |sum, &(low, high, _)| {
                sum.saturating_add(u64::from(high.saturating_sub(low)).saturating_add(1))
            });
            total.saturating_add(singles).saturating_add(ranges)
        })
    }

    /// The code [`Self::next_code`] extracts from a value's own bytes, where it extracts that one.
    ///
    /// `None` where the codespace ranges give those bytes a different length or reject them
    /// outright, which is the whole of the test described above.
    fn extracted(&self, value: u32, length: u8) -> Option<Code> {
        let wanted = Code {
            value,
            length,
            in_codespace: true,
        };
        let bytes = value.to_be_bytes();
        // A value wider than the length it is claimed for keeps its low bytes here and is then
        // rejected below, because what those bytes decode to is not the value asked about.
        let skip = bytes.len().checked_sub(usize::from(length))?;
        let head = bytes.get(skip..)?;
        (self.next_code(head) == wanted).then_some(wanted)
    }
}

/// Reads a code from a `CMap` hex string, which is one to four bytes most significant first.
/// How many entries [`CMap::sections_as_read`] puts in one section: Adobe Technical Note #5014's
/// limit.
const ENTRIES_PER_SECTION: usize = 100;

/// Appends `entries` to `out` in sections of [`ENTRIES_PER_SECTION`], each between
/// `begin<keyword>` and `end<keyword>` and preceded by its count.
fn sections_of(out: &mut String, entries: &[String], keyword: &str) {
    for chunk in entries.chunks(ENTRIES_PER_SECTION) {
        // Writing to a `String` cannot fail.
        let _ = writeln!(out, "{} begin{keyword}", chunk.len());
        for entry in chunk {
            out.push_str(entry);
            out.push('\n');
        }
        let _ = writeln!(out, "end{keyword}");
    }
}

/// `bytes` as a hexadecimal string's digits.
fn hex_of<'a>(bytes: impl IntoIterator<Item = &'a u8>) -> String {
    let mut out = String::new();
    for byte in bytes {
        // Writing to a `String` cannot fail.
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// A code's value as the `length` bytes it is written in, most significant first.
fn code_hex(code: u32, length: usize) -> String {
    let bytes = code.to_be_bytes();
    hex_of(bytes.iter().skip(bytes.len().saturating_sub(length)))
}

fn code_of(bytes: &[u8]) -> Option<u32> {
    (!bytes.is_empty() && bytes.len() <= MAX_CODE_BYTES).then(|| value_of(bytes))
}

/// A code's length in bytes, which is part of its identity (§9.7.6.2).
fn code_length(bytes: &[u8]) -> Option<usize> {
    (!bytes.is_empty() && bytes.len() <= MAX_CODE_BYTES).then_some(bytes.len())
}

/// Reads up to four bytes as one value, most significant byte first.
fn value_of(bytes: &[u8]) -> u32 {
    bytes
        .iter()
        .take(MAX_CODE_BYTES)
        .fold(0u32, |value, &byte| (value << 8_u32) | u32::from(byte))
}

/// Reads a mapping's destination, which is a CID either way.
///
/// A `cidchar` or `cidrange` states it as an integer; a `bfchar` or `bfrange` states it as a
/// hex string, and [`CMap::take_chars`] has the clause that says to read it as a selector.
///
/// A selector that is no CID — an integer below zero or past `u32`, a string of another length
/// — is `None`, and every caller marks the map damaged for it (`CMAP_DAMAGED`).
fn selector_of(target: &Token<'_>, bf: bool) -> Option<u32> {
    match target {
        Token::Integer(value) => u32::try_from(*value).ok(),
        Token::String(bytes) if bf => code_of(bytes),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::{CMap, Code, Mapping};

    /// The example of §9.7.5.4, reduced to the parts that decide a mapping.
    const SHIFT_JIS: &[u8] = b"
        /CIDInit /ProcSet findresource begin
        12 dict begin begincmap
        /CMapName /90ms-RKSJ-H def
        /WMode 0 def
        4 begincodespacerange
        <00> <80>
        <8140> <9FFC>
        <A0> <DF>
        <E040> <FCFC>
        endcodespacerange
        1 beginnotdefrange
        <00> <1F> 231
        endnotdefrange
        2 begincidrange
        <20> <7D> 231
        <8140> <817E> 633
        endcidrange
        endcmap
    ";

    #[test]
    fn identity_maps_two_byte_codes_to_themselves() {
        let map = CMap::identity();
        let code = map.next_code(&[0x12, 0x34, 0x56]);
        assert_eq!(code.value(), 0x1234);
        assert_eq!(code.length, 2);
        assert_eq!(map.cid(code), Some(0x1234));
    }

    /// §9.7.6.2's algorithm tries the shortest codes first, so a one-byte range and a
    /// two-byte range starting with a different byte coexist.
    #[test]
    fn code_length_comes_from_the_codespace_ranges() {
        let map = CMap::parse(SHIFT_JIS, None);
        let one = map.next_code(&[0x41, 0x42]);
        assert_eq!((one.value(), one.length), (0x41, 1));
        let two = map.next_code(&[0x81, 0x45, 0x00]);
        assert_eq!((two.value(), two.length), (0x8145, 2));
    }

    /// The greatest selector a `cidrange` states is its first CID plus the width of the range,
    /// because [`Mapping::get`] numbers the codes upward from it; a `notdefrange` states one.
    #[test]
    fn the_greatest_selector_counts_a_range_to_its_end() {
        let map = CMap::parse(SHIFT_JIS, None);
        // `<8140> <817E> 633`: 62 codes above the first, so 633 + 62.
        assert_eq!(map.greatest_selector(), Some(695));
        let notdef_only = CMap::parse(
            b"1 begincodespacerange <00> <FF> endcodespacerange
              1 beginnotdefrange <00> <FF> 7 endnotdefrange",
            None,
        );
        assert_eq!(
            notdef_only.greatest_selector(),
            Some(7),
            "every code in a notdef range gets the one CID it names"
        );
        assert_eq!(
            CMap::parse(b"1 begincodespacerange <00> <FF> endcodespacerange", None)
                .greatest_selector(),
            None,
            "a CMap stating no mapping states no selector"
        );
    }

    /// ISO 19005-2 section 6.1.13's limit is on the number rather than on the glyph, so the answer
    /// has to come from the `cidrange` arithmetic and not from what the `CIDFont` happens to hold.
    #[test]
    fn a_cid_range_can_state_a_selector_above_the_archive_limit() {
        let map = CMap::parse(
            b"1 begincodespacerange <0000> <FFFF> endcodespacerange
              1 begincidrange <3f00> <3fff> 65536 endcidrange",
            None,
        );
        assert_eq!(map.greatest_selector(), Some(65536 + 0xFF));
    }

    #[test]
    fn a_cid_range_counts_from_its_first_cid() {
        let map = CMap::parse(SHIFT_JIS, None);
        let code = map.next_code(&[0x21]);
        assert_eq!(map.cid(code), Some(232), "231 for <20>, so 232 for <21>");
    }

    /// §9.7.6.2 tests each byte against the corresponding bound rather than comparing the
    /// code's value, which is what makes a UTF-8-shaped codespace work.
    #[test]
    fn a_codespace_range_is_matched_byte_by_byte() {
        let map = CMap::parse(
            b"2 begincodespacerange <00> <7F> <C280> <DFBF> endcodespacerange
              1 begincidrange <C280> <DFBF> 100 endcidrange",
            None,
        );
        let good = map.next_code(&[0xC2, 0x80]);
        assert_eq!((good.value(), good.length), (0xC280, 2));
        assert_eq!(map.cid(good), Some(100));

        // 0xC2C0 lies inside 0xC280..=0xDFBF numerically and outside it byte by byte,
        // because 0xC0 is above the second bound's 0xBF.
        let bad = map.next_code(&[0xC2, 0xC0]);
        assert!(!bad.in_codespace, "the second byte is outside 80..BF");
        assert_eq!(map.cid(bad), None);
    }

    /// §9.7.6.3 a): no first-byte match, so the shortest codes are chosen.
    #[test]
    fn an_unmatched_first_byte_consumes_the_shortest_code() {
        let map = CMap::parse(SHIFT_JIS, None);
        // 0xFF matches no one-byte range and no two-byte range's first byte.
        let code = map.next_code(&[0xFF, 0x41]);
        assert!(!code.in_codespace);
        assert_eq!(code.length, 1, "the shortest codespace range is one byte");
    }

    /// §9.7.6.3 b): a partial match consumes the partially matching range's length.
    #[test]
    fn a_partial_match_consumes_that_ranges_length() {
        let map = CMap::parse(SHIFT_JIS, None);
        // 0x81 begins the two-byte range <8140> <9FFC>; 0x00 is below its second bound.
        let code = map.next_code(&[0x81, 0x00, 0x41]);
        assert!(!code.in_codespace);
        assert_eq!(code.length, 2, "two bytes are consumed even though invalid");
        assert_eq!(code.value(), 0x8100);
    }

    /// A code shorter than the range it partially matches must still make progress.
    #[test]
    fn a_truncated_code_consumes_what_is_left() {
        let map = CMap::parse(SHIFT_JIS, None);
        let code = map.next_code(&[0x81]);
        assert_eq!(code.length, 1);
    }

    #[test]
    fn notdef_ranges_are_kept_apart_from_character_mappings() {
        let map = CMap::parse(SHIFT_JIS, None);
        let code = map.next_code(&[0x05]);
        assert_eq!(map.cid(code), None, "<05> has no character mapping");
        assert_eq!(
            map.notdef_cid(code),
            Some(231),
            "and the notdef range covers it"
        );
    }

    /// §9.7.6.2 looks a code up "in the character code mappings for codes of that length",
    /// so two codes of the same value and different lengths are different codes.
    #[test]
    fn a_codes_length_is_part_of_its_identity() {
        let map = CMap::parse(
            b"2 begincodespacerange <00> <7F> <8000> <FFFF> endcodespacerange
              1 begincidchar <41> 7 endcidchar
              1 begincidchar <8041> 9 endcidchar",
            None,
        );
        let one = map.next_code(&[0x41]);
        let two = map.next_code(&[0x80, 0x41]);
        assert_eq!(map.cid(one), Some(7));
        assert_eq!(map.cid(two), Some(9));
    }

    /// §9.3.3's rule is about the code's encoded length, and a `CMap` may mix lengths.
    #[test]
    fn word_spacing_follows_the_codes_length() {
        let map = CMap::parse(
            b"2 begincodespacerange <00> <7F> <8000> <FFFF> endcodespacerange
              1 begincidrange <00> <7F> 0 endcidrange",
            None,
        );
        assert!(map.next_code(&[0x20]).takes_word_spacing());
        assert!(
            !map.next_code(&[0x80, 0x20]).takes_word_spacing(),
            "the byte value 32 inside a two-byte code takes none"
        );
        assert!(
            !CMap::identity()
                .next_code(&[0x00, 0x20])
                .takes_word_spacing(),
            "Identity-H's codes are all two bytes"
        );
    }

    /// §9.3.3's "a composite font that defines code 32 as a single-byte code": a one-byte 0x20
    /// that §9.7.6.3's recovery returns is an invalid code, which the `CMap` does not define, so
    /// it takes no word spacing.
    ///
    /// The codespace is `<00> <1F>` and `<8000> <FFFF>`: 0x20 matches no first byte, so rule a)
    /// chooses the shortest range and returns one byte of value 32 outside every range.
    #[test]
    fn a_recovered_one_byte_code_32_takes_no_word_spacing() {
        let map = CMap::parse(
            b"2 begincodespacerange <00> <1F> <8000> <FFFF> endcodespacerange
              1 begincidrange <00> <1F> 0 endcidrange",
            None,
        );
        let code = map.next_code(b"\x20");
        assert_eq!(
            (code.value(), code.length(), code.in_codespace()),
            (32, 1, false)
        );
        assert!(!code.takes_word_spacing());
    }

    /// §9.7.5.4 c) forbids `bfchar` in an `Encoding` `CMap` and §9.7.6.2 names it among the
    /// character mappings anyway; one corpus document writes exactly this.
    #[test]
    fn a_bfchar_destination_is_read_as_a_selector() {
        let map = CMap::parse(
            b"1 begincodespacerange <0000> <FFFF> endcodespacerange
              2 beginbfchar <0020> <0003> <0021> <0004> endbfchar",
            None,
        );
        let code = map.next_code(&[0x00, 0x20]);
        assert_eq!(map.cid(code), Some(3));
        assert_eq!(map.cid(map.next_code(&[0x00, 0x21])), Some(4));
    }

    /// §9.7.5.3: "the referencing `CMap` shall specify only the character mappings that
    /// differ from the referenced `CMap`", so the codespace comes from the referenced one too.
    #[test]
    fn a_referencing_cmap_inherits_and_overrides() {
        let base = CMap::parse(
            b"1 begincodespacerange <00> <FF> endcodespacerange
              2 begincidchar <41> 1 <42> 2 endcidchar",
            None,
        );
        let over = CMap::parse(
            b"/Base usecmap 1 begincidchar <42> 99 endcidchar",
            Some(&base),
        );
        assert!(over.references_another());
        assert!(over.has_codespace(), "inherited from the referenced CMap");
        assert_eq!(over.cid(over.next_code(&[0x41])), Some(1), "inherited");
        assert_eq!(over.cid(over.next_code(&[0x42])), Some(99), "overridden");
    }

    /// Table 118's `/UseCMap` makes what the referencing file states the mapping for that code,
    /// so every pairing of the two operators across the inheritance gives the referencing
    /// file's CID, for the character mappings and the notdef mappings alike.
    #[test]
    fn a_referencing_cmap_overrides_whichever_operator_either_file_used() {
        let single = |kind: &str, cid: u32| format!("1 begin{kind}char <41> {cid} end{kind}char ");
        let range =
            |kind: &str, cid: u32| format!("1 begin{kind}range <41> <41> {cid} end{kind}range ");
        for kind in ["cid", "notdef"] {
            for (base_says, over_says) in [
                (single(kind, 5), single(kind, 10)),
                (single(kind, 5), range(kind, 10)),
                (range(kind, 5), single(kind, 10)),
                (range(kind, 5), range(kind, 10)),
            ] {
                let base = CMap::parse(
                    format!("1 begincodespacerange <00> <FF> endcodespacerange {base_says}")
                        .as_bytes(),
                    None,
                );
                let over =
                    CMap::parse(format!("/Base usecmap {over_says}").as_bytes(), Some(&base));
                let code = over.next_code(&[0x41]);
                let answer = if kind == "cid" {
                    over.cid(code)
                } else {
                    over.notdef_cid(code)
                };
                assert_eq!(answer, Some(10), "{over_says} over {base_says}");
            }
        }
    }

    #[test]
    fn wmode_is_read_from_the_file() {
        assert_eq!(CMap::parse(b"/WMode 0 def", None).wmode(), 0);
        assert_eq!(CMap::parse(b"/WMode 1 def", None).wmode(), 1);
        assert!(!CMap::parse(b"/WMode 1 def", None).wmode_unusable());
        // §9.7.5.1 names two modes; another integer is read as the nearer and said.
        let past = CMap::parse(b"/WMode 2 def", None);
        assert_eq!((past.wmode(), past.wmode_unusable()), (1, true));
        let below = CMap::parse(b"/WMode -1 def", None);
        assert_eq!((below.wmode(), below.wmode_unusable()), (0, true));
        assert_eq!(
            CMap::parse(b"/CMapName /X def", None).wmode(),
            0,
            "the default is horizontal"
        );
    }

    #[test]
    fn an_empty_cmap_states_nothing() {
        let map = CMap::parse(b"begincmap endcmap", None);
        assert!(!map.has_codespace());
        assert!(!map.has_mappings());
    }

    #[test]
    fn damage_leaves_what_was_understood_before_it() {
        let map = CMap::parse(
            b"1 begincodespacerange <00> <FF> endcodespacerange 2 begincidchar <41> 5 <42",
            None,
        );
        assert_eq!(map.cid(map.next_code(&[0x41])), Some(5));
    }

    /// §9.7.4.3's rule taken for overlapping ranges: the first in file order answers each code
    /// it holds, and a later range answers only the codes no earlier one covered — here a range
    /// nested inside a later one, and a later one straddling both.
    #[test]
    fn overlapping_ranges_answer_by_file_order() {
        let map = CMap::parse(
            b"1 begincodespacerange <00> <FF> endcodespacerange
              3 begincidrange <10> <20> 5 <00> <FF> 100 <18> <30> 900 endcidrange",
            None,
        );
        let cid = |code: u8| map.cid(map.next_code(&[code]));
        assert_eq!(cid(0x15), Some(10), "the nested range is first");
        assert_eq!(cid(0x20), Some(21), "its last code too");
        assert_eq!(cid(0x05), Some(105), "the wide range below it");
        assert_eq!(
            cid(0x21),
            Some(133),
            "and above it, counted from its own start"
        );
        assert_eq!(
            cid(0x30),
            Some(148),
            "the third range answers nothing the second covered"
        );
    }

    /// Review 2492's U07: 2^15 ranges (`MAX_RANGES`) of two codes each, and 2^10 codes asked of
    /// the last. Walked in file order, each code was 2^15 comparisons; bisected spans are at most
    /// sixteen (ADR 5928), counted by the comparisons themselves (ADR 9781).
    #[test]
    fn a_code_in_the_last_of_many_ranges_is_found_by_bisection() {
        const CODES: u64 = 1 << 10;
        let mut text = String::from(
            "1 begincodespacerange <0000> <FFFF> endcodespacerange\n32768 begincidrange\n",
        );
        for range in 0..1_u32 << 15 {
            let low = range * 2;
            let _ = writeln!(text, "<{low:04X}> <{:04X}> {low}", low + 1);
        }
        text.push_str("endcidrange\n");
        let map = CMap::parse(text.as_bytes(), None);
        let ((), compared) = crate::cost::of("cmap spans compared", || {
            for _ in 0..CODES {
                assert_eq!(map.cid(map.next_code(&[0xFF, 0xFF])), Some(0xFFFF));
            }
        });
        // A search that compares no span answers from somewhere this does not count.
        assert!(
            (CODES..=CODES * 16).contains(&compared),
            "{compared} comparisons for {CODES} codes over 2^15 spans"
        );
    }

    /// The code a file-order walk of `ranges` answers, which [`Mapping::spans`] must restate.
    fn by_file_order(mapping: &Mapping, code: u32) -> Option<u32> {
        mapping.singles.get(&code).copied().or_else(|| {
            mapping
                .ranges
                .iter()
                .find(|&&(low, high, _)| (low..=high).contains(&code))
                .map(|&(low, _, first)| first.saturating_add(code.saturating_sub(low)))
        })
    }

    /// ADR 5928's index against the walk it replaced, on every code of a one-byte map of 200
    /// ranges drawn to overlap, nest and repeat, and through a `/UseCMap` whose own ranges are
    /// laid over them: the bisected spans answer every code as the first range in file order does.
    #[test]
    fn overlapping_ranges_answer_as_the_file_order_walk_does() {
        // A fixed linear congruential sequence, so the fixture is the same on every run.
        let mut state: u32 = 0x2492_0007;
        let mut next = |bound: u32| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) % bound
        };
        let mut text = String::from("1 begincodespacerange <00> <FF> endcodespacerange\n");
        let mut own = text.clone();
        for (body, count) in [(&mut text, 200), (&mut own, 40)] {
            let _ = writeln!(body, "{count} begincidrange");
            for _ in 0..count {
                let low = next(256);
                let high = (low + next(48)).min(255);
                let _ = writeln!(body, "<{low:02X}> <{high:02X}> {}", next(5000));
            }
            body.push_str("endcidrange\n");
        }
        let inherited = CMap::parse(text.as_bytes(), None);
        let laid = CMap::parse(own.as_bytes(), Some(&inherited));
        for map in [&inherited, &laid] {
            let mapping = map.mappings.first().expect("one-byte mappings");
            assert!(mapping.spans.len() > 1, "the fixture makes spans");
            for code in 0..=255 {
                assert_eq!(
                    mapping.get(code, true),
                    by_file_order(mapping, code),
                    "code {code:02X}"
                );
            }
        }
    }

    /// A range covering the whole two-byte space must not expand into entries.
    #[test]
    fn a_huge_range_stays_a_range() {
        let map = CMap::parse(
            b"1 begincodespacerange <0000> <FFFF> endcodespacerange
              1 begincidrange <0000> <FFFF> 0 endcidrange",
            None,
        );
        let mapping = map.mappings.get(1).expect("two-byte mappings");
        assert!(mapping.singles.is_empty());
        assert_eq!(mapping.ranges.len(), 1);
        assert_eq!(map.cid(map.next_code(&[0x12, 0x34])), Some(0x1234));
    }

    #[test]
    fn a_simple_fonts_code_is_one_byte() {
        let code = Code::single_byte(32);
        assert_eq!(code.value(), 32);
        assert!(code.takes_word_spacing());
    }

    /// Every code offered for inversion is one this same `CMap` would extract from its bytes.
    ///
    /// The property in its general form, over the three shapes a `CMap` states codes in — a
    /// `cidchar`, a `cidrange`, and two codespace ranges of different lengths in one file.
    /// §12.7.4.3 writes a string in these codes, and §9.7.6.2 is what reads it back.
    #[test]
    fn every_addressable_code_decodes_back_to_itself() {
        let map = CMap::parse(
            b"2 begincodespacerange <00> <7F> <8140> <9FFC> endcodespacerange
              1 begincidchar <20> 1 endcidchar
              2 begincidrange <41> <5A> 2 <8140> <8150> 40 endcidrange",
            None,
        );
        let mut seen = Vec::new();
        assert!(map.each_addressable_code(1 << 16, |code| seen.push(code)));
        assert!(!seen.is_empty(), "the fixture offers no codes at all");
        for code in seen {
            let bytes: Vec<u8> = code
                .value
                .to_be_bytes()
                .into_iter()
                .skip(4 - usize::from(code.length))
                .collect();
            assert_eq!(map.next_code(&bytes), code, "{code:?} does not round-trip");
        }
    }

    /// A mapping the codespace does not admit offers nothing (§9.7.6.2).
    ///
    /// The codespace is one byte wide, so a decoder matches the first byte and stops; the
    /// two-byte `cidrange` beside it maps codes no string can ever contain. Writing one would
    /// produce two one-byte codes that select two other glyphs — which is the failure this
    /// filter exists for, and which no corpus document can show because none has a `/DA` naming
    /// a composite font at all.
    #[test]
    fn a_code_the_codespace_excludes_is_never_offered() {
        let map = CMap::parse(
            b"1 begincodespacerange <00> <FF> endcodespacerange
              2 begincidrange <41> <42> 1 <0041> <0042> 9 endcidrange",
            None,
        );
        let mut seen = Vec::new();
        assert!(map.each_addressable_code(1 << 16, |code| seen.push(code)));
        assert_eq!(
            seen,
            vec![
                Code {
                    value: 0x41,
                    length: 1,
                    in_codespace: true
                },
                Code {
                    value: 0x42,
                    length: 1,
                    in_codespace: true
                }
            ],
            "only the codes a one-byte codespace admits"
        );
    }

    /// A `CMap` stating more codes than the limit is declined whole, and visits nothing.
    ///
    /// All or nothing, because a partial inverse would tell a caller that the font has no code
    /// for a character it has a code for.
    #[test]
    fn a_cmap_beyond_the_limit_offers_nothing_at_all() {
        let map = CMap::identity();
        let mut seen = 0_u32;
        assert!(!map.each_addressable_code(1 << 8, |_| seen = seen.saturating_add(1)));
        assert_eq!(seen, 0);
        // The same map inside a limit that admits it: Table 116's own 65 536 codes.
        assert!(map.each_addressable_code(1 << 16, |_| seen = seen.saturating_add(1)));
        assert_eq!(seen, 1 << 16);
    }

    /// An `Encoding` `CMap` writing §9.10.3's array destinations, a form that clause grants to
    /// "the `CMaps` used for the `ToUnicode` entry" and this one is not — and whose three-element
    /// array is exactly what a stride of three tokens walks into. A plain `bfrange` follows it,
    /// so the section says both what the array means and where the next entry starts.
    const ARRAY_BFRANGE: &[u8] = b"
        /CIDInit /ProcSet findresource begin
        12 dict begin begincmap
        1 begincodespacerange
        <0000> <FFFF>
        endcodespacerange
        2 beginbfrange
        <0010> <0012> [<0041> <0042> <0043>]
        <0020> <0021> <0050>
        endbfrange
        endcmap
    ";

    /// §9.10.3's array read as §9.7.6.2's character selectors: one CID per consecutive code,
    /// and nothing said about a code past the range's own end.
    #[test]
    fn an_array_of_destinations_gives_one_selector_to_each_code() {
        let map = CMap::parse(ARRAY_BFRANGE, None);
        let cid = |bytes: &[u8]| map.cid(map.next_code(bytes));
        assert_eq!(cid(&[0x00, 0x10]), Some(0x41));
        assert_eq!(cid(&[0x00, 0x11]), Some(0x42));
        assert_eq!(cid(&[0x00, 0x12]), Some(0x43));
        assert_eq!(cid(&[0x00, 0x13]), None);
    }

    /// The control for the same change, and it is the half that must fail under the reading it
    /// replaced (trap 13). Three tokens at a time lands on `<0041> <0042> <0043>`, takes the
    /// array's own destinations for the next entry's bounds — codes the file never mentions —
    /// and loses the entry that really follows. Both halves are asserted, because each alone
    /// passes under one of the two readings.
    #[test]
    fn an_array_leaves_the_entry_after_it_where_the_file_put_it() {
        let map = CMap::parse(ARRAY_BFRANGE, None);
        let cid = |bytes: &[u8]| map.cid(map.next_code(bytes));
        assert_eq!(cid(&[0x00, 0x20]), Some(0x50));
        assert_eq!(cid(&[0x00, 0x21]), Some(0x51));
        assert_eq!(cid(&[0x00, 0x41]), None);
        assert_eq!(cid(&[0x00, 0x42]), None);
    }

    /// §9.7.6.2 makes the lookup a `shall`, so an entry the file stated is one this reader owes
    /// even when the entry before it was the wrong length. A stray operand ahead of the first
    /// pair puts every `cidchar` in the section at an odd offset, and a stride of two keeps it
    /// there; stepping recovers both entries without inventing either.
    #[test]
    fn a_stray_operand_does_not_cost_the_entries_after_it() {
        let map = CMap::parse(
            b"1 begincodespacerange <00> <FF> endcodespacerange
              2 begincidchar 9 <20> 5 <21> 7 endcidchar",
            None,
        );
        let cid = |bytes: &[u8]| map.cid(map.next_code(bytes));
        assert_eq!(cid(&[0x20]), Some(5));
        assert_eq!(cid(&[0x21]), Some(7));
    }

    /// ISO 32000-2 §9.7.5.4 e):
    ///
    /// > The beginrearrangedfont, endrearrangedfont, beginusematrix, and endusematrix operators
    /// > shall not be used.
    ///
    /// A file that uses one anyway meets a keyword this reader does not know, and that keyword
    /// ends the section it stands in: the operands after it are discarded rather than read as the
    /// enclosing section's entries, and the sections after it are read as written.
    #[test]
    fn an_unrecognised_keyword_ends_the_section_it_stands_in() {
        let map = CMap::parse(
            b"1 begincodespacerange <00> <FF> endcodespacerange
              2 begincidrange <20> <2F> 5 beginusematrix <30> <3F> 90 endcidrange
              1 begincidchar <40> 12 endcidchar",
            None,
        );
        let cid = |bytes: &[u8]| map.cid(map.next_code(bytes));
        assert_eq!(
            cid(&[0x30]),
            None,
            "an operand after the keyword was read as a range"
        );
        assert_eq!(cid(&[0x40]), Some(12));
    }

    /// §9.7.5.3's `cidchar` entry is a code string and an integer CID. A name standing as a CID
    /// reads as no mapping and marks the map damaged; the entries before it in the section are
    /// still read, and the map written again from the reading reads back alike (ADR 3804).
    #[test]
    fn a_name_inside_a_section_is_an_entry_read_past_and_the_rest_are_kept() {
        let map = CMap::parse(
            b"1 begincodespacerange\n<00> <ff>\nendcodespacerange\n\
              3 begincidchar\n<41> 36\n<42> /B\n<43> 38\nendcidchar\n",
            None,
        );
        assert!(map.damaged());
        let cid = |bytes: &[u8]| map.cid(map.next_code(bytes));
        assert_eq!(cid(&[0x41]), Some(36));
        assert_eq!(cid(&[0x42]), None);
        assert_eq!(cid(&[0x43]), Some(38));
        let sections = map.sections_as_read().expect("no bound cut it");
        let again = CMap::parse(sections.as_bytes(), None);
        assert!(!again.damaged(), "{sections}");
        assert!(map.reads_alike(&again), "{sections}");
    }
}
