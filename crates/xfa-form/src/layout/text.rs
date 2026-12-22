//! XFA 3.3's line breaking (pages 56 and 58): a text record set into lines no wider than a
//! region, at the boundaries of its text layout units.
//!
//! Page 56 delimits text layout units by white space and gives the complete rules for parsing
//! words to Unicode Standard Annex 14, while asking every implementation to support a locale of
//! Basic Latin and Latin-1. This module carries out UAX #14's rules (revision 57, Unicode 18.0.0)
//! over the characters whose `Line_Break` class it reads, each class as `LineBreak.txt` assigns
//! it: Basic Latin's and Latin-1's printable characters and the soft hyphen, Latin Extended-A's
//! letters, General Punctuation's hyphens, dashes, quotation marks, bullets and leaders (U+2010 to
//! U+2027), its zero-width space, joiners and word joiner, U+FEFF, the breaking spaces, U+25CC and
//! U+25CF; and, from [`classes`]'s table, every other character `LineBreak.txt` lists in every
//! block beyond those three but the surrogates, the two hard breaks of General Punctuation
//! excepted (ADRs 7942, 7981, 8014, 8054, 8094, 8135 and 8198), and U+FFFC, `CB`. Every rule
//! from `LB7` to `LB31` is taken; `LB4` to `LB6` read the hard breaks, which end a record before
//! this module sees it. [`unread_break_class`] names
//! a character outside that set, so that the layout can decline a broken record that holds one
//! rather than present a guess as UAX #14 (ADR 7925).
//!
//! A line that breaks after a soft hyphen shows a hyphenation mark there, and a soft hyphen
//! anywhere else shows nothing ([`shown`], ADR 7981).
//!
//! Page 58 places units on a line until the next unit, not white space, cannot be placed without
//! going beyond the margin, so a line keeps the white space it ends with; a word wider than the
//! whole region is broken between characters, and one character wider than the region extends
//! beyond it.

mod classes;

use std::borrow::Cow;

use super::TextMetrics;
use crate::template::Font;

/// Whether `c` is a breaking white-space character: UAX #14's `SP` (U+0020), and the spaces its
/// class `BA` holds, after a run of which `LB18` breaks. U+00A0, U+2007 and U+202F are `GL`, which
/// glue rather than break.
pub(super) fn breaks_after(c: char) -> bool {
    matches!(
        c,
        ' ' | '\u{1680}'
            | '\u{2000}'..='\u{2006}'
            | '\u{2008}'..='\u{200A}'
            | '\u{205F}'
            | '\u{3000}'
    )
}

/// A character of `record` whose UAX #14 class this module does not read, and so whose own break
/// opportunities it does not take.
pub(super) fn unread_break_class(record: &str) -> Option<char> {
    record.chars().find(|&c| class(c).is_none())
}

/// A UAX #14 `Line_Break` class, of those the characters this module reads hold (section 5.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    /// `SP`, the space.
    Space,
    /// `BA`, break after: the other breaking spaces, the vertical line, the en dash.
    After,
    /// `BB`, break before: the acute accent.
    Before,
    /// `B2`, break on either side but not between: the em dash.
    Both,
    /// `HY`, the hyphen-minus.
    HyphenMinus,
    /// `HH`, the hyphen.
    Hyphen,
    /// `GL`, non-breaking glue.
    Glue,
    /// `IS`, an infix numeric separator.
    Infix,
    /// `NU`, a digit.
    Numeric,
    /// `AL`, an ordinary alphabetic or symbol character, and `AI` resolved to it by `LB1`.
    Alphabetic,
    /// `QU` whose general category is `Pi`.
    QuoteInitial,
    /// `QU` whose general category is `Pf`.
    QuoteFinal,
    /// `QU` of neither.
    Quote,
    /// `OP`, opening punctuation.
    Open,
    /// `CL`, closing punctuation.
    Close,
    /// `CP`, a closing parenthesis.
    CloseParenthesis,
    /// `EX`, exclamation or interrogation.
    Exclamation,
    /// `SY`, the solidus.
    Solidus,
    /// `PR`, a numeric prefix.
    Prefix,
    /// `PO`, a numeric postfix.
    Postfix,
    /// `IN`, an inseparable leader.
    Inseparable,
    /// `CM`, a combining mark, and `SA` whose general category is `Mn` or `Mc` resolved to it by
    /// `LB1`. `LB9` and `LB10` leave none in the sequence the later rules read.
    Combining,
    /// `ID`, an ideograph, a kana, and most full-width forms.
    Ideographic,
    /// `NS`, a nonstarter, and `CJ` resolved to it by `LB1`.
    Nonstarter,
    /// `ZW`, the zero-width space.
    ZeroWidthSpace,
    /// `ZWJ`, the zero-width joiner. `LB9` and `LB10` treat it as `CM`.
    ZeroWidthJoiner,
    /// `WJ`, the word joiner and the zero-width no-break space.
    WordJoiner,
    /// `CB`, a contingent break opportunity: U+FFFC OBJECT REPLACEMENT CHARACTER, which no
    /// criterion outside the algorithm resolves here, so it stays unresolved for `LB20`.
    ContingentBreak,
    /// `HL`, a Hebrew letter.
    HebrewLetter,
    /// `JL`, a Hangul leading consonant.
    LeadingJamo,
    /// `JV`, a Hangul vowel.
    VowelJamo,
    /// `JT`, a Hangul trailing consonant.
    TrailingJamo,
    /// `H2`, a Hangul syllable of a leading consonant and a vowel.
    HangulLv,
    /// `H3`, a Hangul syllable of a leading consonant, a vowel and a trailing consonant.
    HangulLvt,
    /// `AK`, an aksara: a base of a Brahmic orthographic syllable that can follow a virama.
    Aksara,
    /// `AP`, an aksara that precedes the base of its syllable.
    AksaraPrebase,
    /// `AS`, an aksara that starts a syllable but cannot follow a virama.
    AksaraStart,
    /// `VI`, a virama that joins the aksara after it.
    Virama,
    /// `VF`, a virama that ends a syllable.
    ViramaFinal,
    /// `EB`, an emoji base.
    EmojiBase,
    /// `EM`, an emoji modifier.
    EmojiModifier,
    /// `RI`, a regional indicator.
    RegionalIndicator,
}

/// `c`'s class as `LineBreak.txt` 18.0.0 assigns it, `None` for a character this module does not
/// read. `LB1` resolves `AI`, `CJ` and `SA` "into other line breaking classes depending on
/// criteria outside the scope of this algorithm", and "\[i]n the absence of such criteria" by its
/// table, which this layout takes: `AI` to `AL`, as it reads no East Asian context; `CJ` to `NS`;
/// `SA` to `CM` where its general category is `Mn` or `Mc` and to `AL` otherwise, as it holds no
/// dictionary of the South-East Asian scripts' words. U+200C ZERO WIDTH NON-JOINER is `CM`.
fn class(c: char) -> Option<Class> {
    use Class::{
        After, Alphabetic, Before, Both, Close, CloseParenthesis, Combining, Exclamation, Glue,
        Hyphen, HyphenMinus, Infix, Inseparable, Numeric, Open, Postfix, Prefix, Quote, QuoteFinal,
        QuoteInitial, Solidus, Space, WordJoiner, ZeroWidthJoiner, ZeroWidthSpace,
    };
    Some(match c {
        ' ' => Space,
        '!' | '?' => Exclamation,
        '"' | '\'' => Quote,
        '$' | '+' | '\\' | '\u{A3}'..='\u{A5}' | '\u{B1}' => Prefix,
        '%' | '\u{A2}' | '\u{B0}' => Postfix,
        '(' | '[' | '{' | '\u{A1}' | '\u{BF}' | '\u{201A}' | '\u{201E}' => Open,
        ')' | ']' => CloseParenthesis,
        '}' => Close,
        ',' | '.' | ':' | ';' | '\u{B7}' => Infix,
        '-' => HyphenMinus,
        '/' => Solidus,
        '0'..='9' => Numeric,
        '|'
        | '\u{1680}'
        | '\u{2000}'..='\u{2006}'
        | '\u{2008}'..='\u{200A}'
        | '\u{2012}'
        | '\u{2013}'
        | '\u{2027}'
        | '\u{205F}'
        | '\u{3000}' => After,
        '\u{A0}' | '\u{2011}' => Glue,
        '\u{AB}' | '\u{2018}' | '\u{201B}' | '\u{201C}' | '\u{201F}' => QuoteInitial,
        '\u{BB}' | '\u{2019}' | '\u{201D}' => QuoteFinal,
        '\u{B4}' => Before,
        '\u{AD}' | '\u{2010}' => Hyphen,
        '\u{200B}' => ZeroWidthSpace,
        '\u{200C}' => Combining,
        '\u{200D}' => ZeroWidthJoiner,
        '\u{FFFC}' => Class::ContingentBreak,
        '\u{2060}' | '\u{FEFF}' => WordJoiner,
        '\u{AC00}'..='\u{D7A3}' => hangul_syllable(c),
        '\u{2014}' => Both,
        '\u{2024}'..='\u{2026}' => Inseparable,
        '#'
        | '&'
        | '*'
        | '<'..='>'
        | '@'..='Z'
        | '^'..='z'
        | '~'
        | '\u{A6}'..='\u{AA}'
        | '\u{AC}'
        | '\u{AE}'..='\u{AF}'
        | '\u{B2}'..='\u{B3}'
        | '\u{B5}'..='\u{B6}'
        | '\u{B8}'..='\u{BA}'
        | '\u{BC}'..='\u{BE}'
        | '\u{C0}'..='\u{17F}'
        | '\u{2015}'..='\u{2017}'
        | '\u{2020}'..='\u{2023}'
        | DOTTED_CIRCLE
        | '\u{25CF}' => Alphabetic,
        _ => return classes::listed(c),
    })
}

/// Whether `c` stays with the character before it as `LB9` keeps a combining mark or a joiner:
/// `CM`, a combining mark, or `ZWJ`.
pub(super) fn combines(c: char) -> bool {
    matches!(class(c), Some(Class::Combining | Class::ZeroWidthJoiner))
}

/// U+25CC DOTTED CIRCLE, `AL`, which `LB28a` names beside the aksaras: "the class \[◌] contains
/// the single character U+25CC DOTTED CIRCLE".
const DOTTED_CIRCLE: char = '\u{25CC}';

/// A precomposed Hangul syllable's class: `H2` for an LV syllable, `H3` for an LVT. The Unicode
/// Standard's section 3.12 composes the 11 172 syllables from U+AC00 in order, 28 trailing
/// consonants (the first none) to each leading consonant and vowel, so a syllable is LV exactly
/// where its index from U+AC00 is a multiple of 28; `LineBreak.txt` 18.0.0 lists the same
/// classes, which the script that generated [`classes`] checked one by one.
fn hangul_syllable(c: char) -> Class {
    if u32::from(c).saturating_sub(0xAC00) % 28 == 0 {
        Class::HangulLv
    } else {
        Class::HangulLvt
    }
}

/// The soft hyphen, U+00AD, class `HH`: "an invisible format character that merely indicates a
/// preferred intraword line break position" (UAX #14 section 5.4).
const SOFT_HYPHEN: char = '\u{AD}';

/// The hyphenation mark a line shows where it breaks after a soft hyphen: U+002D HYPHEN-MINUS, a
/// choice (ADR 7981). XFA 3.3 page 66 indicates hyphenation by "a hyphenation mark affixed to the
/// end (in the current flow direction) of the line where the leading part of the word is
/// located" without naming the character, and UAX #14 section 5.4 leaves the mark's shape "as
/// appropriate for the situation"; U+002D is the one every simple font's encoding holds.
const HYPHENATION_MARK: char = '-';

/// `part` as it is drawn and measured: without its soft hyphens, which show nothing, but with
/// [`HYPHENATION_MARK`] in place of one that ends it where `broken_after` says the line breaks
/// right after `part`. UAX #14 section 5.4: "If the line is broken at that point, then whatever
/// mechanism is appropriate for intraword line breaks should be invoked, just as if the line break
/// had been triggered by another hyphenation mechanism", which for XFA is page 66's mark.
pub(super) fn shown(part: &str, broken_after: bool) -> Cow<'_, str> {
    if !part.contains(SOFT_HYPHEN) {
        return Cow::Borrowed(part);
    }
    let mut out: String = part.chars().filter(|&c| c != SOFT_HYPHEN).collect();
    if broken_after && part.ends_with(SOFT_HYPHEN) {
        out.push(HYPHENATION_MARK);
    }
    Cow::Owned(out)
}

/// Whether a line of `record` that ends at byte `end` breaks there, rather than ending with the
/// record: `end` is inside the record and no white space follows it, which a line keeps.
pub(super) fn breaks_at(record: &str, end: usize) -> bool {
    record
        .get(end..)
        .and_then(|rest| rest.chars().next())
        .is_some_and(|next| !breaks_after(next))
}

/// Whether `c` is East Asian in `LB19a`'s and `LB30`'s sense (`$EastAsian`, `East_Asian_Width`
/// `F`, `W` or `H` in `EastAsianWidth.txt` 18.0.0): of the characters this module reads, the
/// ideographic space and the CJK blocks' wide and half-width forms.
fn east_asian(c: char) -> bool {
    c == '\u{3000}' || classes::wide(c)
}

/// `record` broken into lines (pages 56 and 58): the first no wider than `first_room`, each
/// after it no wider than `room`, white space ending a line kept on it, and each as it is
/// [`shown`]. A record with no text is one empty line.
pub(super) fn break_record<'r>(
    metrics: &dyn TextMetrics,
    font: &Font,
    record: &'r str,
    first_room: f64,
    room: f64,
) -> Vec<Cow<'r, str>> {
    let line = |start: usize, end: usize| {
        record
            .get(start..end)
            .map(|part| shown(part, breaks_at(record, end)))
    };
    let advance = |start: usize, end: usize| {
        line(start, end).map_or(0.0, |part| metrics.advance(font, &part))
    };
    break_measured(record, first_room, room, &advance)
        .into_iter()
        .filter_map(|(start, end)| line(start, end))
        .collect()
}

/// [`break_record`] for a record whose characters are not all in one font: `advance(start, end)`
/// measures the bytes `start..end` of `record`, each in its own font, and the lines come back as
/// byte ranges. Rich text's runs are broken by this (pages 43 and 58), so that one algorithm
/// places a word whatever its styles. `advance` measures the bytes as they are [`shown`].
pub(super) fn break_measured(
    record: &str,
    first_room: f64,
    room: f64,
    advance: &dyn Fn(usize, usize) -> f64,
) -> Vec<(usize, usize)> {
    let places = Places::of(record);
    let mut lines = Vec::new();
    let mut start = 0;
    let mut width = first_room;
    loop {
        let end = places.fit(record, start, width, advance);
        lines.push((start, end));
        if end >= record.len() {
            return lines;
        }
        start = end;
        width = room;
    }
}

/// Where a record may be cut, found once for all its lines: a line that classified the whole of
/// what is left of its record would cost the record's length for each of them (ADR 9548).
struct Places {
    /// The byte offsets UAX #14 allows a break at, classified over the whole record, as the
    /// annex reads a text.
    breaks: Vec<usize>,
    /// The byte offsets a word too wide for its region may be broken at (page 58): before every
    /// character but one that combines with the character before it, or that follows a soft
    /// hyphen, whose line would be shown with a mark the longer line has not and so is no
    /// narrower than every longer one ([`Self::fit`] asks that opportunity by itself); and the end.
    characters: Vec<usize>,
}

impl Places {
    fn of(record: &str) -> Self {
        let mut previous = None;
        let characters = record
            .char_indices()
            .filter(|&(at, c)| {
                let after_hyphen = previous.replace(c) == Some(SOFT_HYPHEN);
                at > 0 && !combines(c) && !after_hyphen
            })
            .map(|(at, _)| at)
            .chain([record.len()])
            .collect();
        Self {
            breaks: opportunities(record).collect(),
            characters,
        }
    }

    /// Where a line `room` wide that starts at byte `start` of `record` ends: the end where the
    /// rest's units fit; otherwise the last break opportunity whose units fit, white space
    /// included; otherwise — its first word wider than the region — after the most characters of
    /// that word that fit, and never fewer than one, so that every line takes something and the
    /// loop ends (page 58). `advance(from, to)` measures those bytes of `record`.
    ///
    /// The prefixes' advances are taken to grow with their length, which a host's kerning does
    /// not undo by a whole character, so the longest that fits is found by doubling a prefix
    /// until one does not and halving between the last two: what is measured is the line's length
    /// a few times over, and never the record's.
    fn fit(
        &self,
        record: &str,
        start: usize,
        room: f64,
        advance: &dyn Fn(usize, usize) -> f64,
    ) -> usize {
        let fits = |end: usize| {
            record.get(start..end).is_some_and(|line| {
                let units = line.trim_end_matches(breaks_after).len();
                advance(start, start.saturating_add(units)) <= room
            })
        };
        let rest = {
            let from = self.characters.partition_point(|&at| at <= start);
            // not a repair: `from` is a place among the offsets, or their end.
            self.characters.get(from..).unwrap_or_default()
        };
        // How many of `rest`'s offsets fit: `low` do, and `high` is the least known not to.
        let nth = |count: usize| count.checked_sub(1).and_then(|at| rest.get(at).copied());
        let (mut low, mut high) = (0_usize, 1_usize);
        while nth(high).is_some_and(fits) {
            low = high;
            high = high.saturating_mul(2).min(rest.len().saturating_add(1));
        }
        while high.saturating_sub(low) > 1 {
            let middle = low.midpoint(high);
            if nth(middle).is_some_and(fits) {
                low = middle;
            } else {
                high = middle;
            }
        }
        // Page 58: a character too wide for the region by itself extends beyond it, so a line
        // takes at least one.
        // not a repair: `rest` is empty only for an empty record, whose one line is all of it.
        let longest = nth(low.max(1)).unwrap_or(record.len());
        if longest >= record.len() && low > 0 {
            return record.len();
        }
        // A line of white space alone holds no unit, so the opportunity after leading spaces
        // ends no line: the first unit goes on with them, broken if it must be.
        let unit = record
            .get(start..)
            .and_then(|rest| rest.find(|c| !breaks_after(c)))
            .map_or(record.len(), |spaces| start.saturating_add(spaces));
        // Page 66's mark is narrower than some letters, so a line can end at a soft hyphen before
        // the first offset that does not fit; every opportunity below that one is asked.
        // not a repair: past the last offset, every opportunity is below the record's end.
        let next = nth(low.max(1).saturating_add(1)).unwrap_or(record.len());
        let within = self.breaks.partition_point(|&at| at < next);
        // not a repair: `within` is a place among the breaks, or their end.
        self.breaks
            .get(..within)
            .unwrap_or_default()
            .iter()
            .rev()
            .copied()
            .take_while(|&end| end > unit)
            .find(|&end| fits(end))
            // not a repair: a line no opportunity ends takes page 58's characters.
            .unwrap_or(longest)
    }
}

/// The byte offsets in `text` where UAX #14 allows a break: between two characters, never at
/// the start or the end (`LB2`, `LB3`), where the first of its rules that decides the pair allows one
/// ([`Classified::allowed`]).
fn opportunities(text: &str) -> impl Iterator<Item = usize> + '_ {
    let classified = Classified::new(text);
    (1..classified.classes.len()).filter_map(move |k| {
        if classified.allowed(k) {
            classified.offsets.get(k).copied()
        } else {
            None
        }
    })
}

/// A text's characters classified for UAX #14, with what the rules that read through a run look
/// back to, found once for the whole text so that no boundary walks back over a run again. The
/// characters are those the rules after `LB10` read: a combining mark or a joiner `LB9` joins to
/// the character before it is not one of them, and no break falls before it.
struct Classified {
    /// Each character's byte offset.
    offsets: Vec<usize>,
    /// Each character, the base where `LB9` joined marks to it.
    characters: Vec<char>,
    classes: Vec<Class>,
    /// Whether each follows a zero-width joiner directly, joined or not (`LB8a`).
    joined: Vec<bool>,
    /// For each character, how many regional indicators end at it in a row (`LB30a`).
    indicators: Vec<usize>,
    /// Whether each is East Asian ([`east_asian`]).
    wide: Vec<bool>,
    /// For each character, the last at or before it that is not `SP` (`X SP*`).
    unspaced: Vec<Option<usize>>,
    /// For each character, the last at or before it that is neither `SY` nor `IS`
    /// (`NU ( SY | IS )*`).
    unseparated: Vec<Option<usize>>,
}

impl Classified {
    fn new(text: &str) -> Self {
        let mut out = Self {
            offsets: Vec::new(),
            characters: Vec::new(),
            classes: Vec::new(),
            joined: Vec::new(),
            indicators: Vec::new(),
            wide: Vec::new(),
            unspaced: Vec::new(),
            unseparated: Vec::new(),
        };
        let (mut unspaced, mut unseparated) = (None, None);
        let mut after_joiner = false;
        for (at, c) in text.char_indices() {
            // not a repair: LB1 resolves a character of no known class (`XX`) to `AL`; a broken
            //   record holding one is declined by name.
            let mut class = class(c).unwrap_or(Class::Alphabetic);
            let mut wide = east_asian(c);
            let mut character = c;
            let joined = std::mem::replace(&mut after_joiner, class == Class::ZeroWidthJoiner);
            if matches!(class, Class::Combining | Class::ZeroWidthJoiner) {
                // LB9: "Treat ZWJ as if it were CM. Treat X (CM | ZWJ)* as if it were X", X any
                //   class but `BK`, `CR`, `LF`, `NL`, `SP` and `ZW`, of which this module reads
                //   `SP` and `ZW`.
                if out
                    .classes
                    .last()
                    .is_some_and(|&last| !matches!(last, Class::Space | Class::ZeroWidthSpace))
                {
                    continue;
                }
                // LB10: "Treat any remaining CM or ZWJ as if it had the properties of U+0041 A
                //   LATIN CAPITAL LETTER A, that is, Line_Break=AL, General_Category=Lu,
                //   East_Asian_Width=Na, Extended_Pictographic=N".
                class = Class::Alphabetic;
                wide = false;
                character = 'A';
            }
            let indicators = if class == Class::RegionalIndicator {
                out.indicators.last().map_or(1, |run| run.saturating_add(1))
            } else {
                0
            };
            let index = out.classes.len();
            if class != Class::Space {
                unspaced = Some(index);
            }
            if !matches!(class, Class::Solidus | Class::Infix) {
                unseparated = Some(index);
            }
            out.offsets.push(at);
            out.characters.push(character);
            out.classes.push(class);
            out.joined.push(joined);
            out.indicators.push(indicators);
            out.wide.push(wide);
            out.unspaced.push(unspaced);
            out.unseparated.push(unseparated);
        }
        out
    }

    fn class(&self, index: Option<usize>) -> Option<Class> {
        index.and_then(|index| self.classes.get(index).copied())
    }

    fn is_wide(&self, index: Option<usize>) -> bool {
        // not a repair: before the start and past the end of the text there is no character,
        //   and so none that is East Asian (LB19a's `sot` and `eot`).
        index
            .and_then(|index| self.wide.get(index).copied())
            .unwrap_or(false)
    }

    /// The class of the last character before the run of `SP` that ends just before `k`, or of
    /// the character before `k` where none does.
    fn past_spaces(&self, k: usize) -> (Option<usize>, Option<Class>) {
        let index = k
            .checked_sub(1)
            .and_then(|before| self.unspaced.get(before).copied().flatten());
        (index, self.class(index))
    }

    /// The class of what precedes the run of `SY` and `IS` that ends just before `end`.
    fn past_separators(&self, end: usize) -> Option<Class> {
        let index = end
            .checked_sub(1)
            .and_then(|before| self.unseparated.get(before).copied().flatten());
        self.class(index)
    }

    /// Whether UAX #14 allows a break before the `k`th character (section 6): rules `LB7` to `LB31`
    /// in the annex's order, the first that decides the pair deciding.
    #[expect(
        clippy::too_many_lines,
        reason = "one rule a clause, in the annex's order, which is the order that decides"
    )]
    fn allowed(&self, k: usize) -> bool {
        use Class::{
            After, Aksara, AksaraPrebase, AksaraStart, Alphabetic, Before, Both, Close,
            CloseParenthesis, ContingentBreak, EmojiBase, EmojiModifier, Exclamation, Glue,
            HangulLv, HangulLvt, HebrewLetter, Hyphen, HyphenMinus, Ideographic, Infix,
            Inseparable, LeadingJamo, Nonstarter, Numeric, Open, Postfix, Prefix, Quote,
            QuoteFinal, QuoteInitial, RegionalIndicator, Solidus, Space, TrailingJamo, Virama,
            ViramaFinal, VowelJamo, WordJoiner, ZeroWidthSpace,
        };
        let (Some(before), Some(after)) = (self.class(k.checked_sub(1)), self.class(Some(k)))
        else {
            return false;
        };
        let next = self.class(k.checked_add(1));
        let quote = |class: Option<Class>| matches!(class, Some(Quote | QuoteInitial | QuoteFinal));
        let letter = |class: Option<Class>| matches!(class, Some(Alphabetic | HebrewLetter));
        let (spaced_from, past_spaces) = self.past_spaces(k);
        // LB7: `× SP`, `× ZW`.
        if matches!(after, Space | ZeroWidthSpace) {
            return false;
        }
        // LB8: `ZW SP* ÷`.
        if past_spaces == Some(ZeroWidthSpace) {
            return true;
        }
        // LB8a: `ZWJ ×`.
        if self.joined.get(k) == Some(&true) {
            return false;
        }
        // LB11: `× WJ`, `WJ ×`.
        if before == WordJoiner || after == WordJoiner {
            return false;
        }
        // LB12: `GL ×`. LB12a: `[^SP HY HH] × GL`.
        if before == Glue || (after == Glue && !matches!(before, Space | HyphenMinus | Hyphen)) {
            return false;
        }
        // LB13: `× CL`, `× CP`, `× EX`, `× SY`.
        if matches!(after, Close | CloseParenthesis | Exclamation | Solidus) {
            return false;
        }
        // LB14: `OP SP* ×`.
        if past_spaces == Some(Open) {
            return false;
        }
        // LB15a: `(sot | BK | CR | LF | NL | OP | QU | GL | SP | ZW) [\p{Pi}&QU] SP* ×`.
        if past_spaces == Some(QuoteInitial)
            && spaced_from.is_some_and(|p| {
                let preceding = self.class(p.checked_sub(1));
                p == 0
                    || quote(preceding)
                    || matches!(preceding, Some(Open | Glue | Space | ZeroWidthSpace))
            })
        {
            return false;
        }
        // LB15b: `× [\p{Pf}&QU] ( SP | GL | WJ | CL | QU | CP | EX | IS | SY | BK | CR | LF | NL
        //   | ZW | eot)`.
        if after == QuoteFinal
            && (next.is_none()
                || quote(next)
                || matches!(
                    next,
                    Some(
                        Space
                            | Glue
                            | WordJoiner
                            | Close
                            | CloseParenthesis
                            | Exclamation
                            | Infix
                            | Solidus
                            | ZeroWidthSpace
                    )
                ))
        {
            return false;
        }
        // LB15c: `SP ÷ IS NU`. LB15d: `× IS`.
        if after == Infix {
            return before == Space && next == Some(Numeric);
        }
        // LB16: `(CL | CP) SP* × NS`.
        if after == Nonstarter && matches!(past_spaces, Some(Close | CloseParenthesis)) {
            return false;
        }
        // LB17: `B2 SP* × B2`.
        if after == Both && past_spaces == Some(Both) {
            return false;
        }
        // LB18: `SP ÷`.
        if before == Space {
            return true;
        }
        // LB19: `× [ QU - \p{Pi} ]`, `[ QU - \p{Pf} ] ×`.
        if matches!(after, Quote | QuoteFinal) || matches!(before, Quote | QuoteInitial) {
            return false;
        }
        // LB19a: `[^$EastAsian] × QU`, `× QU ( [^$EastAsian] | eot )`, `QU × [^$EastAsian]`,
        //   `( sot | [^$EastAsian] ) QU ×`.
        if quote(Some(after))
            && (!self.is_wide(k.checked_sub(1))
                || next.is_none()
                || !self.is_wide(k.checked_add(1)))
        {
            return false;
        }
        if quote(Some(before))
            && (!self.is_wide(Some(k)) || k < 2 || !self.is_wide(k.checked_sub(2)))
        {
            return false;
        }
        // LB20: `÷ CB`, `CB ÷` — "the default action is to treat unresolved CB as breaking before
        //   and after", and a plain text value holds no object to resolve it by.
        if before == ContingentBreak || after == ContingentBreak {
            return true;
        }
        // LB20a: `( sot | BK | CR | LF | NL | SP | ZW | CB | GL ) ( HY | HH ) × ( AL | HL )`.
        if matches!(before, HyphenMinus | Hyphen)
            && letter(Some(after))
            && (k < 2
                || matches!(
                    self.class(k.checked_sub(2)),
                    Some(Space | ZeroWidthSpace | ContingentBreak | Glue)
                ))
        {
            return false;
        }
        // LB21: `× BA`, `× HH`, `× HY`, `× NS`, `BB ×`. LB22: `× IN`.
        if matches!(
            after,
            After | Hyphen | HyphenMinus | Nonstarter | Inseparable
        ) || before == Before
        {
            return false;
        }
        // LB21a: `HL (HY | HH) × [^HL]`.
        if matches!(before, HyphenMinus | Hyphen)
            && after != HebrewLetter
            && self.class(k.checked_sub(2)) == Some(HebrewLetter)
        {
            return false;
        }
        // LB21b: `SY × HL`.
        if before == Solidus && after == HebrewLetter {
            return false;
        }
        // LB23: `(AL | HL) × NU`, `NU × (AL | HL)`. LB23a: `PR × (ID | EB | EM)`, `(ID | EB | EM)
        //   × PO`. LB24: `(PR | PO) × (AL | HL)`, `(AL | HL) × (PR | PO)`.
        if matches!(
            (before, after),
            (Alphabetic | HebrewLetter, Numeric | Prefix | Postfix)
                | (Numeric | Prefix | Postfix, Alphabetic | HebrewLetter)
                | (Prefix, Ideographic | EmojiBase | EmojiModifier)
                | (Ideographic | EmojiBase | EmojiModifier, Postfix)
        ) {
            return false;
        }
        // LB25: `NU ( SY | IS )* CL × PO`, `NU ( SY | IS )* CP × PO`, `NU ( SY | IS )* CL × PR`,
        //   `NU ( SY | IS )* CP × PR`, `NU ( SY | IS )* × PO`, `NU ( SY | IS )* × PR`.
        if matches!(after, Postfix | Prefix)
            && (self.past_separators(k) == Some(Numeric)
                || (matches!(before, Close | CloseParenthesis)
                    && self.past_separators(k.saturating_sub(1)) == Some(Numeric)))
        {
            return false;
        }
        // LB25: `PO × OP NU`, `PO × OP IS NU`, `PO × NU`, `PR × OP NU`, `PR × OP IS NU`,
        //   `PR × NU`.
        if matches!(before, Postfix | Prefix)
            && (after == Numeric
                || (after == Open
                    && (next == Some(Numeric)
                        || (next == Some(Infix) && self.class(k.checked_add(2)) == Some(Numeric)))))
        {
            return false;
        }
        // LB25: `HY × NU`, `IS × NU`, `NU ( SY | IS )* × NU`.
        if after == Numeric
            && (matches!(before, HyphenMinus | Infix) || self.past_separators(k) == Some(Numeric))
        {
            return false;
        }
        // LB26: `JL × (JL | JV | H2 | H3)`, `(JV | H2) × (JV | JT)`, `(JT | H3) × JT`.
        if matches!(
            (before, after),
            (LeadingJamo, LeadingJamo | VowelJamo | HangulLv | HangulLvt)
                | (VowelJamo | HangulLv, VowelJamo | TrailingJamo)
                | (TrailingJamo | HangulLvt, TrailingJamo)
        ) {
            return false;
        }
        // LB27: `(JL | JV | JT | H2 | H3) × PO`, `PR × (JL | JV | JT | H2 | H3)`.
        let korean = |class: Class| {
            matches!(
                class,
                LeadingJamo | VowelJamo | TrailingJamo | HangulLv | HangulLvt
            )
        };
        if (korean(before) && after == Postfix) || (before == Prefix && korean(after)) {
            return false;
        }
        // LB28: `(AL | HL) × (AL | HL)`. LB29: `IS × (AL | HL)`.
        if matches!(before, Alphabetic | HebrewLetter | Infix) && letter(Some(after)) {
            return false;
        }
        // LB28a: `AP × (AK | [◌] | AS)`, `(AK | [◌] | AS) × (VF | VI)`, `(AK | [◌] | AS) VI × (AK
        //   | [◌])`, `(AK | [◌] | AS) × (AK | [◌] | AS) VF`.
        let aksara = |index: Option<usize>| {
            matches!(self.class(index), Some(Aksara | AksaraStart))
                || index.and_then(|index| self.characters.get(index)) == Some(&DOTTED_CIRCLE)
        };
        let previous = k.checked_sub(1);
        if (before == AksaraPrebase && aksara(Some(k)))
            || (aksara(previous) && matches!(after, ViramaFinal | Virama))
            || (before == Virama
                && aksara(k.checked_sub(2))
                && (after == Aksara || self.characters.get(k) == Some(&DOTTED_CIRCLE)))
            || (aksara(previous) && aksara(Some(k)) && next == Some(ViramaFinal))
        {
            return false;
        }
        // LB30: `(AL | HL | NU) × [OP-$EastAsian]`, `[CP-$EastAsian] × (AL | HL | NU)`.
        if (matches!(before, Alphabetic | HebrewLetter | Numeric)
            && after == Open
            && !self.is_wide(Some(k)))
            || (before == CloseParenthesis
                && matches!(after, Alphabetic | HebrewLetter | Numeric)
                && !self.is_wide(previous))
        {
            return false;
        }
        // LB30a: `sot (RI RI)* RI × RI`, `[^RI] (RI RI)* RI × RI` — no break inside a pair, the
        //   indicators counted in a row from the first.
        if before == RegionalIndicator
            && after == RegionalIndicator
            && previous
                .and_then(|index| self.indicators.get(index))
                .is_some_and(|run| run % 2 == 1)
        {
            return false;
        }
        // LB30b: `EB × EM`, `[\p{Extended_Pictographic}&\p{Cn}] × EM`.
        if after == EmojiModifier
            && (before == EmojiBase
                || previous
                    .and_then(|index| self.characters.get(index))
                    .is_some_and(|&c| classes::unassigned_pictographic(c)))
        {
            return false;
        }
        // LB31: `ALL ÷`, `÷ ALL`.
        true
    }
}

/// `line` cut into its text layout units, each with the breaking white space that follows it,
/// and the count of those spaces (page 59's blank regions are one per such character). White
/// space before the first unit stays with it.
pub(super) fn units(line: &str) -> Vec<(&str, f64)> {
    unit_bounds(line)
        .into_iter()
        // not a repair: `unit_bounds` hands out character boundaries of `line` itself.
        .map(|(from, to, spaces)| (line.get(from..to).unwrap_or_default(), spaces))
        .collect()
}

/// [`units`] as byte ranges of `line`: where each unit starts and where its characters end, before
/// the breaking white space that follows it, with the count of that white space.
pub(super) fn unit_bounds(line: &str) -> Vec<(usize, usize, f64)> {
    let mut bounds = Vec::new();
    let mut unit = |from: usize, end: usize| {
        if let Some(unit) = line.get(from..end) {
            let word = unit.trim_end_matches(breaks_after).len();
            let spaces = unit
                .chars()
                .rev()
                .take_while(|&c| breaks_after(c))
                .fold(0.0, |n, _| n + 1.0);
            bounds.push((from, from.saturating_add(word), spaces));
        }
    };
    let mut start = 0;
    for end in opportunities(line) {
        if let Some(part) = line.get(start..end) {
            if part.trim_start_matches(breaks_after).is_empty() {
                continue;
            }
            unit(start, end);
            start = end;
        }
    }
    unit(start, line.len());
    bounds
}

#[cfg(test)]
mod tests {
    use super::{Class, break_measured, class, opportunities};

    /// A line is found by its own length and not by its record's: a record twice as long, broken
    /// into twice the lines, measures twice the text, whether its lines end at opportunities or
    /// inside one word (page 58). XFA 3.3 states no limit on a value's length, so this is
    /// principle 3's.
    #[test]
    fn a_long_record_breaks_in_linear_work() {
        let measured = |record: &str| {
            let bytes = std::cell::Cell::new(0_usize);
            let lines = break_measured(record, 20.0, 20.0, &|from, to| {
                bytes.set(bytes.get().saturating_add(to.saturating_sub(from)));
                record
                    .get(from..to)
                    .map_or(0.0, |part| part.chars().fold(0.0, |n, _| n + 5.0))
            });
            (lines.len(), bytes.get())
        };
        for (word, count) in [("abc ", 1 << 13), ("abcd", 1 << 13)] {
            let small = measured(&word.repeat(count));
            let large = measured(&word.repeat(2 * count));
            assert_eq!((small.0, large.0), (count, 2 * count), "{word:?}");
            assert!(
                large.1 <= small.1.saturating_mul(2).saturating_add(64),
                "{word:?}: {small:?} and {large:?}"
            );
        }
    }

    /// `text` cut at each opportunity UAX #14 allows.
    fn cut(text: &str) -> Vec<&str> {
        let mut pieces = Vec::new();
        let mut start = 0;
        for at in opportunities(text).chain([text.len()]) {
            pieces.extend(text.get(start..at));
            start = at;
        }
        pieces
    }

    /// The annex's examples of what does not break (UAX #14 revision 57): `LB25`'s numbers
    /// "$(12.35)", "2,1234", "(12)¢", "12.54¢", ".50" and "-1/12"; section 5.1's "1/2" and
    /// "06/07/99" (`SY`), "100.00", "10,000" and "12:59" (`IS`), "(s)he" (`CP`), "$(100.00)"
    /// (`PR`) and "(12.00)%" (`PO`); `LB22`'s "9...", "a..." and "H..."; `LB28`'s "at", `LB29`'s "e.g."
    /// and `LB30`'s "person(s)".
    #[test]
    fn the_annex_s_unbroken_examples_hold_no_opportunity() {
        for text in [
            "$(12.35)",
            "2,1234",
            "(12)\u{A2}",
            "12.54\u{A2}",
            ".50",
            "-1/12",
            "1/2",
            "06/07/99",
            "100.00",
            "10,000",
            "12:59",
            "(s)he",
            "$(100.00)",
            "(12.00)%",
            "9...",
            "a...",
            "H...",
            "9\u{2026}",
            "at",
            "e.g.",
            "person(s)",
        ] {
            assert_eq!(cut(text), [text], "{text}");
        }
    }

    /// The annex's examples of where a break falls: section 5.3's "czerwono-" before "niebieska"
    /// and "dispara-" before "te" (a break after a hyphen, `LB31`, none before it, `LB21`); `LB15c`'s
    /// "subtract .5", broken before the decimal mark that follows a space; section 5.1's
    /// "Dr.<NBSP>Joseph Becker", glued across the no-break space (`LB12`, `LB12a`).
    #[test]
    fn the_annex_s_broken_examples_break_where_it_says() {
        assert_eq!(
            cut("Tam wisi czerwono-niebieska flaga."),
            ["Tam ", "wisi ", "czerwono-", "niebieska ", "flaga."]
        );
        assert_eq!(cut("dispara-te"), ["dispara-", "te"]);
        assert_eq!(cut("subtract .5"), ["subtract ", ".5"]);
        assert_eq!(
            cut("Dr.\u{A0}Joseph Becker"),
            ["Dr.\u{A0}Joseph ", "Becker"]
        );
    }

    /// `LB13` holds a closing mark, an exclamation and a solidus to what precedes them even after
    /// spaces, `LB14` an opening mark to what follows, `LB15a` and `LB15b` a guillemet that opens or
    /// closes, `LB17` two em dashes, `LB20a` a word-initial hyphen, and `LB19` a straight quotation mark
    /// to both sides.
    #[test]
    fn punctuation_holds_across_spaces_where_the_rules_say() {
        assert_eq!(cut("a ) b ! c / d"), ["a ) ", "b ! ", "c / ", "d"]);
        assert_eq!(cut("a ( b"), ["a ", "( b"]);
        assert_eq!(cut("a \u{AB} b \u{BB} c"), ["a ", "\u{AB} b \u{BB} ", "c"]);
        assert_eq!(cut("a\u{2014} \u{2014}b"), ["a", "\u{2014} \u{2014}", "b"]);
        assert_eq!(cut("a -b"), ["a ", "-b"]);
        assert_eq!(cut("say \"x\" now"), ["say ", "\"x\" ", "now"]);
    }

    /// Every character of Basic Latin, Latin-1 and Latin Extended-A is read, the soft hyphen among
    /// them; Greek, Cyrillic, Armenian, Georgian, Hebrew, Arabic, N'Ko, Ethiopic, Samaritan,
    /// Mandaic, Cherokee, the Canadian syllabics, Ogham, Runic, Mongolian, Tifinagh, Vai, Bamum,
    /// Tangut, Khitan, Adlam, Hangul, Devanagari, the CJK ideographs, the emoji, Glagolitic and
    /// U+FFFC are read; U+0378, which `LineBreak.txt` does not list, is not.
    #[test]
    fn latin_1_and_extended_a_are_read_with_the_soft_hyphen() {
        for c in (' '..='~').chain('\u{A0}'..='\u{17F}') {
            assert!(class(c).is_some(), "{c:?}");
        }
        for c in [
            '\u{3B1}',
            '\u{416}',
            '\u{531}',
            '\u{10D0}',
            '\u{5D0}',
            '\u{627}',
            '\u{7CA}',
            '\u{1200}',
            '\u{800}',
            '\u{840}',
            '\u{13A0}',
            '\u{1401}',
            '\u{1681}',
            '\u{16A0}',
            '\u{1820}',
            '\u{11660}',
            '\u{2D30}',
            '\u{A500}',
            '\u{A6A0}',
            '\u{17000}',
            '\u{18B00}',
            '\u{1E900}',
            '\u{FFFC}',
            '\u{AC00}',
            '\u{915}',
            '\u{4E00}',
            '\u{3042}',
            '\u{20000}',
            '\u{1F600}',
            '\u{2C00}',
        ] {
            assert!(class(c).is_some(), "{c:?}");
        }
        assert!(class('\u{378}').is_none());
    }

    /// `LB7`, `LB8` and `LB11`: no break before a zero-width space, one after it even past spaces;
    /// no break on either side of a word joiner or a zero-width no-break space, even after a space
    /// or between ideographs.
    #[test]
    fn a_zero_width_space_opens_a_break_and_a_word_joiner_closes_one() {
        assert_eq!(cut("ab\u{200B}cd"), ["ab\u{200B}", "cd"]);
        assert_eq!(cut("ab\u{200B}  cd"), ["ab\u{200B}  ", "cd"]);
        assert_eq!(cut("ab \u{200B}cd"), ["ab \u{200B}", "cd"]);
        assert_eq!(cut("ab \u{2060}cd"), ["ab \u{2060}cd"]);
        assert_eq!(
            cut("\u{6F22}\u{FEFF}\u{5B57}"),
            ["\u{6F22}\u{FEFF}\u{5B57}"]
        );
    }

    /// `LB8a`: "A ZWJ will prevent breaks between most pairs of characters. This behavior is used to
    /// prevent breaks within emoji zwj sequences" — two ideographs joined, an emoji sequence, and
    /// section 5.1's U+0021 with a joiner in place of its mark, which `LB9` treats as `EX` but which
    /// no longer breaks before the letter after it.
    #[test]
    fn a_zero_width_joiner_holds_what_follows_it() {
        assert_eq!(
            cut("\u{6F22}\u{200D}\u{5B57}"),
            ["\u{6F22}\u{200D}\u{5B57}"]
        );
        assert_eq!(
            cut("\u{1F468}\u{200D}\u{1F469}"),
            ["\u{1F468}\u{200D}\u{1F469}"]
        );
        assert_eq!(cut("x!\u{200D}y"), ["x!\u{200D}y"]);
    }

    /// The soft hyphen is `HH` (`LineBreak.txt` 18.0.0): `LB21`'s `× HH` holds it to the word
    /// before it and `LB31` breaks after it; a line broken there shows the hyphenation mark, and
    /// one that is not shows nothing (UAX #14 section 5.4, XFA 3.3 page 66, ADR 7981).
    #[test]
    fn a_soft_hyphen_breaks_after_and_shows_a_mark_only_there() {
        assert_eq!(cut("Silben\u{AD}trennung"), ["Silben\u{AD}", "trennung"]);
        assert_eq!(super::shown("Silben\u{AD}", true), "Silben-");
        assert_eq!(super::shown("Silben\u{AD}", false), "Silben");
        assert_eq!(super::shown("Sil\u{AD}ben\u{AD}tren", true), "Silbentren");
        assert!(super::breaks_at("ab\u{AD}cd", 4));
        assert!(!super::breaks_at("ab\u{AD} cd", 4));
        assert!(!super::breaks_at("ab\u{AD}", 4));
    }

    /// Page 66's goal is "to place as many grapheme clusters as possible before the hyphenation", with
    /// the mark at the line's end: where `super-` is 28 wide and `superm` 35, a region of 30 ends its
    /// line at the soft hyphen, though the letter after it is wider than the mark. One of 27 has no
    /// room for the mark, and the word is broken where its letters stop fitting (page 58).
    #[test]
    fn a_line_ends_at_a_soft_hyphen_narrower_than_the_next_letter() {
        let text = "super\u{AD}market";
        let width = |shown: &str| -> f64 {
            let each = shown.chars().map(|c| match c {
                'm' => 10.0,
                '-' | '\u{2010}' => 3.0,
                _ => 5.0,
            });
            each.sum()
        };
        let advance = |from: usize, to: usize| {
            let part = text.get(from..to).expect("character boundaries");
            width(&super::shown(part, to < text.len()))
        };
        assert_eq!(
            break_measured(text, 30.0, 40.0, &advance),
            [(0, 7), (7, 13)]
        );
        assert_eq!(
            break_measured(text, 27.0, 40.0, &advance),
            [(0, 5), (5, 13)]
        );
        // The word is not the line's first: the line ends in it, not at the word before.
        let text = "a super\u{AD}market";
        let advance = |from: usize, to: usize| {
            let part = text.get(from..to).expect("character boundaries");
            width(&super::shown(part, to < text.len()))
        };
        assert_eq!(
            break_measured(text, 40.0, 40.0, &advance),
            [(0, 9), (9, 15)]
        );
    }

    /// Hebrew words break at their spaces (`LB18`) and not within (`LB28`); `LB21a` holds a hyphen
    /// after a Hebrew letter to a following letter of another script, while one between Hebrew
    /// letters breaks after; `LB21b` holds a solidus to a Hebrew letter after it, as no rule holds
    /// it to a Latin one.
    #[test]
    fn hebrew_holds_its_hyphen_to_another_script_and_its_solidus() {
        assert_eq!(
            cut("\u{5E9}\u{5DC}\u{5D5}\u{5DD} \u{5E2}\u{5D5}\u{5DC}\u{5DD}"),
            [
                "\u{5E9}\u{5DC}\u{5D5}\u{5DD} ",
                "\u{5E2}\u{5D5}\u{5DC}\u{5DD}"
            ]
        );
        assert_eq!(cut("\u{5D0}\u{5D1}-ab"), ["\u{5D0}\u{5D1}-ab"]);
        assert_eq!(cut("\u{5D0}-\u{5D1}"), ["\u{5D0}-", "\u{5D1}"]);
        assert_eq!(cut("a/\u{5D0}"), ["a/\u{5D0}"]);
        assert_eq!(cut("a/b"), ["a/", "b"]);
    }

    /// Arabic, as `LineBreak.txt` 18.0.0 classes it, reads by the rules other scripts take: words
    /// break at their spaces (`LB18`) and not within (`LB28`), a harakah (U+064E, `CM`) stays on
    /// its letter (`LB9`); the Arabic-Indic digits hold to the percent sign (U+066A, `PO`), the
    /// rial sign (U+FDFC, `PO`) and the Arabic comma (U+060C, `IS`) as `LB25` holds a number; the
    /// Arabic full stop (U+06D4, `EX`) is held to what precedes it (`LB13`); and the ornate
    /// parentheses, U+FD3F `OP` and U+FD3E `CL` as the file gives them for text read right to left,
    /// hold what they enclose (`LB14`, `LB13`).
    #[test]
    fn arabic_breaks_at_its_spaces_and_holds_its_numbers() {
        assert_eq!(
            cut("\u{633}\u{644}\u{627}\u{645} \u{639}\u{644}\u{64A}\u{643}\u{645}"),
            [
                "\u{633}\u{644}\u{627}\u{645} ",
                "\u{639}\u{644}\u{64A}\u{643}\u{645}"
            ]
        );
        for text in [
            "\u{643}\u{64E}\u{62A}\u{64E}\u{628}\u{64E}",
            "\u{665}\u{660}\u{66A}",
            "\u{661}\u{660}\u{660}\u{FDFC}",
            "\u{661}\u{60C}\u{662}",
            "\u{645}\u{631}\u{62D}\u{628}\u{627}\u{6D4}",
            "\u{FD3F}\u{661}\u{662}\u{FD3E}",
        ] {
            assert_eq!(cut(text), [text], "{text:?}");
            assert_eq!(super::unread_break_class(text), None, "{text:?}");
        }
    }

    /// Armenian, Georgian, N'Ko and Ethiopic, as `LineBreak.txt` 18.0.0 classes them (ADR 8054):
    /// words break at their spaces (`LB18`), Georgian's and Ethiopic's letters hold together
    /// (`LB28`), and the Ethiopic wordspace (U+1361, `BA`) breaks after it and not before
    /// (`LB21`); the Armenian full stop (U+0589, `IS`) and the N'Ko exclamation mark (U+07F9, `EX`)
    /// hold to what precedes them (`LB13`, `LB15d`); the Armenian hyphen (U+058A, `HH`) holds to
    /// the word before it and breaks after it (`LB21`); a N'Ko tone mark (U+07EB, `CM`) stays on its
    /// letter (`LB9`); and the N'Ko digits hold to the N'Ko dorome sign before them (U+07FE, `PR`)
    /// and to the N'Ko comma between them (U+07F8, `IS`) as `LB25` holds a number.
    #[test]
    fn armenian_georgian_n_ko_and_ethiopic_break_by_their_classes() {
        assert_eq!(
            cut("\u{532}\u{561}\u{580}\u{587} \u{561}\u{577}\u{56D}"),
            ["\u{532}\u{561}\u{580}\u{587} ", "\u{561}\u{577}\u{56D}"]
        );
        assert_eq!(
            cut("\u{1230}\u{120B}\u{121D}\u{1361}\u{12D3}\u{1208}\u{121D}"),
            [
                "\u{1230}\u{120B}\u{121D}\u{1361}",
                "\u{12D3}\u{1208}\u{121D}"
            ]
        );
        assert_eq!(
            cut("\u{531}\u{532}\u{58A}\u{533}\u{534}"),
            ["\u{531}\u{532}\u{58A}", "\u{533}\u{534}"]
        );
        for text in [
            "\u{10D2}\u{10D0}\u{10DB}\u{10D0}\u{10E0}\u{10EF}\u{10DD}\u{10D1}\u{10D0}",
            "\u{561}\u{562}\u{589}",
            "\u{7CA}\u{7CB}\u{7F9}",
            "\u{7CA}\u{7EB}\u{7CB}",
            "\u{7FE}\u{7C1}\u{7C2}",
            "\u{7C1}\u{7F8}\u{7C2}",
        ] {
            assert_eq!(cut(text), [text], "{text:?}");
            assert_eq!(super::unread_break_class(text), None, "{text:?}");
        }
    }

    /// Samaritan, Mandaic, Cherokee, the Canadian syllabics, Ogham, Runic and Mongolian, as
    /// `LineBreak.txt` 18.0.0 classes them (ADR 8094): the Ogham space mark (U+1680) and the Runic
    /// single punctuation (U+16EB), both `BA`, break after them and not before (`LB21`); the
    /// Canadian syllabics hyphen (U+1400, `HH`) holds to the word before it and breaks after it
    /// (`LB21`); the Mongolian todo soft hyphen (U+1806) and a Mongolian birga (U+11660), both `BB`,
    /// break before them and hold to what follows (`LB21`); the Ogham feather marks (U+169B `OP`,
    /// U+169C `CL`) hold to the letters they enclose (`LB13`, `LB14`); a Samaritan mark (U+0816,
    /// `CM`) and a Mongolian free variation selector (U+180B, `CM`) stay on their letters (`LB9`);
    /// and the Mongolian vowel separator (U+180E, `GL`) holds on each side (`LB12`, `LB12a`).
    #[test]
    fn the_scripts_from_samaritan_to_mongolian_break_by_their_classes() {
        assert_eq!(
            cut("\u{1681}\u{1682}\u{1680}\u{1683}\u{1684}"),
            ["\u{1681}\u{1682}\u{1680}", "\u{1683}\u{1684}"]
        );
        assert_eq!(
            cut("\u{16A0}\u{16A2}\u{16EB}\u{16A6}\u{16A8}"),
            ["\u{16A0}\u{16A2}\u{16EB}", "\u{16A6}\u{16A8}"]
        );
        assert_eq!(
            cut("\u{1401}\u{1402}\u{1400}\u{1403}\u{1404}"),
            ["\u{1401}\u{1402}\u{1400}", "\u{1403}\u{1404}"]
        );
        assert_eq!(
            cut("\u{1820}\u{1821}\u{1806}\u{1822}\u{1823}"),
            ["\u{1820}\u{1821}", "\u{1806}\u{1822}\u{1823}"]
        );
        assert_eq!(
            cut("\u{1820}\u{11660}\u{1821}"),
            ["\u{1820}", "\u{11660}\u{1821}"]
        );
        assert_eq!(
            cut("\u{13A0}\u{13A1} \u{840}\u{841} \u{800}\u{801}"),
            ["\u{13A0}\u{13A1} ", "\u{840}\u{841} ", "\u{800}\u{801}"]
        );
        for text in [
            "\u{169B}\u{1681}\u{1682}\u{169C}",
            "\u{800}\u{816}\u{801}",
            "\u{1820}\u{180B}\u{1821}",
            "\u{1820}\u{180E}\u{1821}",
            "\u{18B0}\u{18B1}",
            "\u{AB70}\u{AB71}",
            "\u{11AB0}\u{11AB1}",
        ] {
            assert_eq!(cut(text), [text], "{text:?}");
            assert_eq!(super::unread_break_class(text), None, "{text:?}");
        }
    }

    /// The first letter of `AL` `LineBreak.txt` 18.0.0 lists in each block ADR 8198 adds, an `AI`
    /// or `XX` resolved to it by `LB1` among them, in the blocks' order.
    #[rustfmt::skip]
    const BLOCK_LETTERS: [char; 173] = [
        '\u{0180}', '\u{0250}', '\u{02B0}', '\u{1700}', '\u{1720}', '\u{1740}', '\u{1760}',
        '\u{1900}', '\u{1A00}', '\u{1C00}', '\u{1C5A}', '\u{1D00}', '\u{1D80}', '\u{1E00}',
        '\u{2070}', '\u{2100}', '\u{2150}', '\u{2190}', '\u{2200}', '\u{2400}', '\u{2440}',
        '\u{2460}', '\u{2500}', '\u{2580}', '\u{25A0}', '\u{27C0}', '\u{27F0}', '\u{2801}',
        '\u{2900}', '\u{2980}', '\u{2A00}', '\u{2B00}', '\u{2C00}', '\u{2C60}', '\u{2C80}',
        '\u{2E16}', '\u{4DC0}', '\u{A4D0}', '\u{A700}', '\u{A720}', '\u{A800}', '\u{A840}',
        '\u{A882}', '\u{A90A}', '\u{A930}', '\u{AAE0}', '\u{AB30}', '\u{ABC0}', '\u{E000}',
        '\u{10000}', '\u{10080}', '\u{10107}', '\u{10140}', '\u{10190}', '\u{101D0}', '\u{10280}',
        '\u{102A0}', '\u{102E1}', '\u{10300}', '\u{10330}', '\u{10350}', '\u{10380}', '\u{103A0}',
        '\u{10400}', '\u{10450}', '\u{104B0}', '\u{10500}', '\u{10530}', '\u{10570}', '\u{105C0}',
        '\u{10600}', '\u{10780}', '\u{10800}', '\u{10840}', '\u{10860}', '\u{10880}', '\u{108E0}',
        '\u{10900}', '\u{10920}', '\u{10940}', '\u{10980}', '\u{109A0}', '\u{10A00}', '\u{10A60}',
        '\u{10A80}', '\u{10AC0}', '\u{10B00}', '\u{10B40}', '\u{10B60}', '\u{10B80}', '\u{10C00}',
        '\u{10C80}', '\u{10D00}', '\u{10D4A}', '\u{10E60}', '\u{10E80}', '\u{10F00}', '\u{10F30}',
        '\u{10F70}', '\u{10FB0}', '\u{10FE0}', '\u{11083}', '\u{110D0}', '\u{11103}', '\u{11150}',
        '\u{11183}', '\u{111E1}', '\u{11200}', '\u{11280}', '\u{112B0}', '\u{11400}', '\u{11480}',
        '\u{11580}', '\u{11600}', '\u{11680}', '\u{11800}', '\u{118A0}', '\u{119A0}', '\u{11A00}',
        '\u{11A50}', '\u{11AC0}', '\u{11BC0}', '\u{11C00}', '\u{11C72}', '\u{11D00}', '\u{11D60}',
        '\u{11DB0}', '\u{11DF1}', '\u{11FB0}', '\u{11FC0}', '\u{12000}', '\u{12400}', '\u{12480}',
        '\u{12550}', '\u{12F90}', '\u{13000}', '\u{13441}', '\u{13460}', '\u{14400}', '\u{16A40}',
        '\u{16A70}', '\u{16AD0}', '\u{16D40}', '\u{16E40}', '\u{16EA0}', '\u{1AFF0}', '\u{1BC00}',
        '\u{1CC00}', '\u{1CEC0}', '\u{1CF50}', '\u{1D000}', '\u{1D100}', '\u{1D200}', '\u{1D253}',
        '\u{1D2C0}', '\u{1D2E0}', '\u{1D300}', '\u{1D360}', '\u{1D400}', '\u{1D800}', '\u{1DB00}',
        '\u{1DF00}', '\u{1E030}', '\u{1E290}', '\u{1E4D0}', '\u{1E5D0}', '\u{1E6C0}', '\u{1E800}',
        '\u{1EC71}', '\u{1ED01}', '\u{1FB00}', '\u{F0000}', '\u{100000}',
    ];

    /// The first character of each block ADR 8198 adds whose characters are all `ID`.
    const BLOCK_IDEOGRAPHS: [char; 9] = [
        '\u{A000}',
        '\u{A490}',
        '\u{FE58}',
        '\u{18D80}',
        '\u{18E00}',
        '\u{191A0}',
        '\u{1B000}',
        '\u{1B100}',
        '\u{1B170}',
    ];

    /// Every block [`classes`] reads beyond those of ADR 8135 reads as `LineBreak.txt` 18.0.0
    /// classes it (ADR 8198). Each block's first letter of `AL` (an `AI` or `XX` resolved to it by
    /// `LB1` among them: Number Forms, Box Drawing, the private use areas) holds to the letter
    /// before it (`LB28`) and breaks after a space (`LB18`); each block whose letters are all `ID`
    /// breaks between two (`LB31`); and the first character of each of the eight others is read.
    /// Then one of each class those blocks bring that the tests before did not reach: a currency
    /// sign (U+20AC, `PR`) holds to the digit after it (`LB25`) and the per mille sign (U+2030,
    /// `PO`) to the digit before it; the double parentheses of Supplemental Punctuation (U+2E28,
    /// `OP`; U+2E29, `CL`) hold to what they enclose (`LB14`, `LB13`); a vertical comma (U+FE10,
    /// `CL`) holds to the ideograph before it (`LB13`); a small kana of the Small Kana Extension
    /// (U+1B132, `CJ` resolved to `NS`) holds to the kana before it (`LB21`); and an Ahom vowel
    /// sign (U+1171D, `SA` of general category `Mn`, so `CM` by `LB1`) stays on its letter (`LB9`),
    /// whose own `SA` of `Lo` is `AL`.
    #[test]
    fn every_block_beyond_latin_breaks_by_its_classes() {
        for c in BLOCK_LETTERS {
            let text = format!("{c}{c} {c}");
            assert_eq!(cut(&text), [format!("{c}{c} "), c.to_string()], "{c:?}");
            assert_eq!(super::unread_break_class(&text), None, "{c:?}");
        }
        for c in BLOCK_IDEOGRAPHS {
            let text = format!("{c}{c}");
            assert_eq!(cut(&text), [c.to_string(), c.to_string()], "{c:?}");
        }
        for c in [
            '\u{20A0}',
            '\u{FE10}',
            '\u{116D0}',
            '\u{11700}',
            '\u{11B60}',
            '\u{1B132}',
            '\u{1BCA0}',
            '\u{1E000}',
        ] {
            assert!(class(c).is_some(), "{c:?}");
        }
        assert_eq!(cut("a \u{20AC}5"), ["a ", "\u{20AC}5"]);
        assert_eq!(cut("a 5\u{2030}"), ["a ", "5\u{2030}"]);
        assert_eq!(cut("a \u{2E28}b\u{2E29}"), ["a ", "\u{2E28}b\u{2E29}"]);
        assert_eq!(
            cut("\u{4E00}\u{FE10}\u{4E00}"),
            ["\u{4E00}\u{FE10}", "\u{4E00}"]
        );
        assert_eq!(
            cut("\u{3042}\u{1B132}\u{3042}"),
            ["\u{3042}\u{1B132}", "\u{3042}"]
        );
        assert_eq!(
            cut("\u{11700}\u{1171D}\u{11701}"),
            ["\u{11700}\u{1171D}\u{11701}"]
        );
    }

    /// Tifinagh, Vai, Bamum, Tangut, Khitan Small Script and the Ideographic Symbols and
    /// Punctuation, as `LineBreak.txt` 18.0.0 classes them (ADR 8135): the Tifinagh separator mark
    /// (U+2D70) and the Vai comma (U+A60D), both `BA`, hold to what precedes and break after
    /// (`LB21`, then `LB31`: "Break everywhere else."); the Vai full stop (U+A60E, `EX`) holds to
    /// the syllable before it (`LB13`) and breaks after; letters of `AL`, Tifinagh, Vai, Bamum and
    /// Khitan among them, do not break from each other (`LB28`); a Tifinagh consonant joiner
    /// (U+2D7F) and a Bamum combining mark (U+A6F0), both `CM`, stay on their letters (`LB9`);
    /// Tangut ideographs and components (`ID`) break between any two (`LB31`); the Tangut
    /// iteration mark (U+16FE0, `NS`) holds to the ideograph before it (`LB21`), and so does a
    /// Vietnamese alternate reading mark (U+16FF0, `CM`, `LB9`); and the Khitan small script
    /// filler (U+16FE4, `GL`) holds on each side (`LB12`, `LB12a`).
    #[test]
    fn the_scripts_from_tifinagh_to_khitan_break_by_their_classes() {
        assert_eq!(
            cut("\u{2D30}\u{2D31}\u{2D70}\u{2D32}\u{2D33}"),
            ["\u{2D30}\u{2D31}\u{2D70}", "\u{2D32}\u{2D33}"]
        );
        assert_eq!(
            cut("\u{A500}\u{A501}\u{A60D}\u{A502}\u{A503}"),
            ["\u{A500}\u{A501}\u{A60D}", "\u{A502}\u{A503}"]
        );
        assert_eq!(
            cut("\u{A500}\u{A501}\u{A60E}\u{A502}"),
            ["\u{A500}\u{A501}\u{A60E}", "\u{A502}"]
        );
        assert_eq!(
            cut("\u{17000}\u{17001}\u{18800}\u{18D00}"),
            ["\u{17000}", "\u{17001}", "\u{18800}", "\u{18D00}"]
        );
        assert_eq!(
            cut("\u{17000}\u{16FE0}\u{17001}\u{16FF0}\u{17002}"),
            ["\u{17000}\u{16FE0}", "\u{17001}\u{16FF0}", "\u{17002}"]
        );
        for text in [
            "\u{2D30}\u{2D7F}\u{2D31}",
            "\u{A6A0}\u{A6F0}\u{A6A1}",
            "\u{A6A0}\u{A6A1}\u{16800}\u{16801}",
            "\u{18B00}\u{18B01}\u{18B02}",
            "\u{18B00}\u{16FE4}\u{18B01}",
        ] {
            assert_eq!(cut(text), [text], "{text:?}");
            assert_eq!(super::unread_break_class(text), None, "{text:?}");
        }
    }

    /// `LB20`: "\[b]reak before and after unresolved CB", whose "default action is to treat
    /// unresolved CB as breaking before and after"; U+FFFC breaks on each side even between
    /// letters (`LB28` would hold them), and `LB20a` holds a word-initial hyphen after it to its
    /// letter.
    #[test]
    fn an_object_replacement_character_breaks_before_and_after() {
        assert_eq!(cut("ab\u{FFFC}cd"), ["ab", "\u{FFFC}", "cd"]);
        assert_eq!(cut("\u{FFFC}-ab"), ["\u{FFFC}", "-ab"]);
        assert_eq!(super::unread_break_class("ab\u{FFFC}cd"), None);
    }

    /// `LB26` keeps a Korean syllable block of conjoining jamos together, and an LV syllable with a
    /// trailing jamo; `LB27` holds a block to a postfix after it and a prefix before it; precomposed
    /// syllables break between them as ideographs do (`LB31`). The syllables' arithmetic gives
    /// U+AC00 and U+AC1C `H2` and U+AC01 `H3`, as `LineBreak.txt` lists them.
    #[test]
    fn hangul_keeps_its_syllable_blocks_together() {
        assert_eq!(cut("\u{D55C}\u{AE00}"), ["\u{D55C}", "\u{AE00}"]);
        assert_eq!(
            cut("\u{1112}\u{1161}\u{11AB}\u{1100}"),
            ["\u{1112}\u{1161}\u{11AB}", "\u{1100}"]
        );
        assert_eq!(cut("\u{D558}\u{11AB}"), ["\u{D558}\u{11AB}"]);
        assert_eq!(cut("\u{D55C}%"), ["\u{D55C}%"]);
        assert_eq!(cut("$\u{D55C}"), ["$\u{D55C}"]);
        assert_eq!(class('\u{AC00}'), Some(Class::HangulLv));
        assert_eq!(class('\u{AC01}'), Some(Class::HangulLvt));
        assert_eq!(class('\u{AC1C}'), Some(Class::HangulLv));
    }

    /// `LB28a` keeps a Brahmic orthographic syllable together: a Balinese aksara, its virama and
    /// the aksara after it, where two aksaras without a virama break apart (`LB31`); U+25CC with a
    /// virama; Batak aksaras before a final virama; a Brahmi prebase before its aksara. Devanagari
    /// letters and signs are `AL` and `CM`, so a word holds no break and breaks at its spaces.
    #[test]
    fn a_brahmic_orthographic_syllable_holds_together() {
        assert_eq!(
            cut("\u{1B13}\u{1B44}\u{1B13}"),
            ["\u{1B13}\u{1B44}\u{1B13}"]
        );
        assert_eq!(cut("\u{1B13}\u{1B13}"), ["\u{1B13}", "\u{1B13}"]);
        assert_eq!(cut("\u{25CC}\u{1B44}"), ["\u{25CC}\u{1B44}"]);
        assert_eq!(
            cut("\u{1BC0}\u{1BC2}\u{1BF2}"),
            ["\u{1BC0}\u{1BC2}\u{1BF2}"]
        );
        assert_eq!(cut("\u{11003}\u{11013}"), ["\u{11003}\u{11013}"]);
        assert_eq!(
            cut(
                "\u{928}\u{92E}\u{938}\u{94D}\u{924}\u{947} \u{926}\u{941}\u{928}\u{93F}\u{92F}\u{93E}"
            ),
            [
                "\u{928}\u{92E}\u{938}\u{94D}\u{924}\u{947} ",
                "\u{926}\u{941}\u{928}\u{93F}\u{92F}\u{93E}"
            ]
        );
    }

    /// `LB30a` breaks between regional indicators only after a pair, so flags stay whole; `LB30b`
    /// holds an emoji modifier to an emoji base and to an unassigned pictograph, and not to an
    /// ideographic emoji that is no base (`LB31`).
    #[test]
    fn flags_and_modified_emoji_stay_whole() {
        assert_eq!(
            cut("\u{1F1E9}\u{1F1EA}\u{1F1EB}\u{1F1F7}\u{1F1EE}"),
            ["\u{1F1E9}\u{1F1EA}", "\u{1F1EB}\u{1F1F7}", "\u{1F1EE}"]
        );
        assert_eq!(cut("\u{1F44D}\u{1F3FD}"), ["\u{1F44D}\u{1F3FD}"]);
        assert_eq!(cut("\u{1FAFB}\u{1F3FD}"), ["\u{1FAFB}\u{1F3FD}"]);
        assert_eq!(cut("\u{1F600}\u{1F3FD}"), ["\u{1F600}", "\u{1F3FD}"]);
    }

    /// The table's ranges are in order and apart, so that a binary search finds each code point's
    /// one range; none lists a character of Basic Latin, Latin-1 or Latin Extended-A, which the
    /// match reads; and every character it lists has its listed class, so that where the match
    /// reads one first (General Punctuation's, U+25CC's) the two agree.
    #[test]
    fn the_table_s_ranges_are_ordered_and_apart() {
        for ranges in [
            super::classes::CLASSES
                .iter()
                .map(|&(first, last, _)| (first, last))
                .collect::<Vec<_>>(),
            super::classes::WIDE.to_vec(),
            super::classes::UNASSIGNED_PICTOGRAPHIC.to_vec(),
        ] {
            for pair in ranges.windows(2) {
                if let [(first, last), (next, _)] = pair {
                    assert!(first <= last && last < next, "{pair:?}");
                }
            }
        }
        assert!(
            super::classes::CLASSES
                .iter()
                .all(|&(first, _, _)| first > 0x17F),
            "a table range starts in Latin"
        );
        for &(first, last, listed) in &super::classes::CLASSES {
            for c in (first..=last).filter_map(char::from_u32) {
                assert_eq!(class(c), Some(listed), "{c:?}");
            }
        }
    }

    /// `LB9` and `LB10`, by section 5.1's `CM` examples: "<0021, 20E4> ... is effectively treated as
    /// EX", so no break falls inside it and one falls after it before a letter (`EX ÷ AL`); U+3035
    /// "should not be separated from" U+3033; U+034F COMBINING GRAPHEME JOINER is ignored; a
    /// decomposed Greek accent stays on its letter; and a mark after a space is `AL` (`LB10`), joined
    /// to the letter after it (`LB28`) and broken from the space before it (`LB18`).
    #[test]
    fn a_combining_mark_takes_its_base_s_class_and_stays_with_it() {
        assert_eq!(cut("x!\u{20E4}y"), ["x!\u{20E4}", "y"]);
        assert_eq!(cut("\u{3033}\u{3035}"), ["\u{3033}\u{3035}"]);
        assert_eq!(cut("a\u{34F}b"), ["a\u{34F}b"]);
        assert_eq!(
            cut("\u{3B5}\u{301} \u{3B1}"),
            ["\u{3B5}\u{301} ", "\u{3B1}"]
        );
        assert_eq!(cut("a \u{301}b"), ["a ", "\u{301}b"]);
    }

    /// Greek and Cyrillic words break after their spaces (`LB18`) and not within (`LB28`); the Greek
    /// question mark is `IS`, held to the word before it (`LB15d`).
    #[test]
    fn greek_and_cyrillic_break_as_latin_does() {
        assert_eq!(
            cut("\u{3A4}\u{3B9}; \u{3BA}\u{3B1}\u{3BB}\u{3AC}"),
            ["\u{3A4}\u{3B9}; ", "\u{3BA}\u{3B1}\u{3BB}\u{3AC}"]
        );
        assert_eq!(
            cut("\u{41F}\u{440}\u{438}\u{432}\u{435}\u{442}, \u{43C}\u{438}\u{440}"),
            [
                "\u{41F}\u{440}\u{438}\u{432}\u{435}\u{442}, ",
                "\u{43C}\u{438}\u{440}"
            ]
        );
    }

    /// Section 5.1's ideographs and their punctuation: `ID ÷ ID` (`LB31`); "\u{3002}" is `CL`, held
    /// to what precedes it (`LB13`); "\u{300C}" is `OP`, held to what follows (`LB14`); the small kana
    /// and U+30FC are `CJ`, "treated as NS" (`LB1`), and U+3005 is `NS`, none of which starts a line
    /// (`LB21`); and `(CL | CP) SP* × NS` holds a nonstarter after a closing mark and spaces (`LB16`).
    #[test]
    fn ideographs_break_between_them_and_their_punctuation_holds() {
        assert_eq!(cut("\u{6F22}\u{5B57}"), ["\u{6F22}", "\u{5B57}"]);
        assert_eq!(
            cut("\u{6F22}\u{3002}\u{5B57}"),
            ["\u{6F22}\u{3002}", "\u{5B57}"]
        );
        assert_eq!(
            cut("\u{6F22}\u{300C}\u{5B57}\u{300D}"),
            ["\u{6F22}", "\u{300C}\u{5B57}\u{300D}"]
        );
        assert_eq!(
            cut("\u{30C1}\u{30A7}\u{30C3}\u{30AF}\u{30FC}"),
            ["\u{30C1}\u{30A7}\u{30C3}", "\u{30AF}\u{30FC}"]
        );
        assert_eq!(cut("\u{4EBA}\u{3005}"), ["\u{4EBA}\u{3005}"]);
        assert_eq!(cut("a) \u{3005}"), ["a) \u{3005}"]);
    }

    /// `LB23a`'s `PR × ID` and `ID × PO`: a currency sign before an ideograph and a percent sign after
    /// one; `LB30`'s `[OP-$EastAsian]`: a Latin letter before a wide opening bracket may break, one
    /// before "(" may not (`LB30`'s "person(s)" is in the unbroken examples).
    #[test]
    fn numeric_affixes_hold_to_ideographs_and_wide_brackets_open_a_break() {
        assert_eq!(cut("\u{FFE5}\u{767E}"), ["\u{FFE5}\u{767E}"]);
        assert_eq!(cut("\u{767E}\u{FF05}"), ["\u{767E}\u{FF05}"]);
        assert_eq!(cut("a\u{300C}b\u{300D}"), ["a", "\u{300C}b\u{300D}"]);
    }

    /// `LB19a`: "Unless surrounded by East Asian characters, do not break either side of any
    /// unresolved quotation marks" — curly quotation marks between ideographs open a break before
    /// the opening one and after the closing one, which `LB19` alone leaves.
    #[test]
    fn quotation_marks_between_ideographs_break_outside_them() {
        assert_eq!(
            cut("\u{6F22}\u{201C}\u{5B57}\u{201D}\u{6F22}"),
            ["\u{6F22}", "\u{201C}\u{5B57}\u{201D}", "\u{6F22}"]
        );
    }

    /// `LB1`'s `SA` without a dictionary: Thai letters are `AL` and its vowel signs `CM`, so a Thai
    /// word holds no break (`LB28`, `LB9`) and breaks at its spaces (`LB18`); Thai digits are `NU`.
    #[test]
    fn south_east_asian_text_breaks_only_at_its_spaces() {
        assert_eq!(
            cut("\u{E20}\u{E32}\u{E29}\u{E32}\u{E44}\u{E17}\u{E22} \u{E14}\u{E35}"),
            [
                "\u{E20}\u{E32}\u{E29}\u{E32}\u{E44}\u{E17}\u{E22} ",
                "\u{E14}\u{E35}"
            ]
        );
        assert_eq!(cut("\u{E51}\u{E52}\u{E53}"), ["\u{E51}\u{E52}\u{E53}"]);
    }
}
