//! XFA 3.3's line breaking (pages 56 and 58): a text record set into lines no wider than a
//! region, at the boundaries of its text layout units.
//!
//! Page 56 delimits text layout units by white space and gives the complete rules for parsing
//! words to Unicode Standard Annex 14, while asking every implementation to support a locale of
//! Basic Latin and Latin-1. This module carries out UAX #14's rules (revision 57, Unicode 18.0.0)
//! over the characters whose `Line_Break` class it reads, each class as `LineBreak.txt` assigns
//! it: Basic Latin's and Latin-1's printable characters but the soft hyphen, Latin Extended-A's
//! letters, General Punctuation's hyphens, dashes, quotation marks, bullets and leaders (U+2010 to
//! U+2027), the breaking spaces and U+25CF; and, from [`classes`]'s table, Greek, Cyrillic, the
//! combining marks' blocks, the CJK blocks with their punctuation, kana, ideographs and full-width
//! forms, and the South-East Asian scripts Thai, Lao, Myanmar, Khmer, Tai Le, New Tai Lue, Tai
//! Tham and Tai Viet (ADR 7942). Rules `LB4` to `LB6`, `LB8`, `LB8a`, `LB11`, `LB20`, `LB21a`,
//! `LB21b`, `LB26`, `LB27`, `LB28a`, `LB30a` and `LB30b` name only classes no character it reads
//! holds, and are left out. [`unread_break_class`] names a character outside that set, so that
//! the layout can decline a broken record that holds one rather than present a guess as UAX #14
//! (ADR 7925).
//!
//! Page 58 places units on a line until the next unit, not white space, cannot be placed without
//! going beyond the margin, so a line keeps the white space it ends with; a word wider than the
//! whole region is broken between characters, and one character wider than the region extends
//! beyond it.

mod classes;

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
}

/// `c`'s class as `LineBreak.txt` 18.0.0 assigns it, `None` for a character this module does not
/// read. `LB1` resolves `AI`, `CJ` and `SA` "into other line breaking classes depending on
/// criteria outside the scope of this algorithm", and "\[i]n the absence of such criteria" by its
/// table, which this layout takes: `AI` to `AL`, as it reads no East Asian context; `CJ` to `NS`;
/// `SA` to `CM` where its general category is `Mn` or `Mc` and to `AL` otherwise, as it holds no
/// dictionary of the South-East Asian scripts' words. The soft hyphen (`HH`) is not read: a break
/// there shows a hyphen that the text does not hold, which this layout does not draw.
fn class(c: char) -> Option<Class> {
    use Class::{
        After, Alphabetic, Before, Both, Close, CloseParenthesis, Exclamation, Glue, Hyphen,
        HyphenMinus, Infix, Inseparable, Numeric, Open, Postfix, Prefix, Quote, QuoteFinal,
        QuoteInitial, Solidus, Space,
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
        '\u{2010}' => Hyphen,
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
        | '\u{25CF}' => Alphabetic,
        _ => return classes::listed(c),
    })
}

/// Whether `c` is East Asian in `LB19a`'s and `LB30`'s sense (`$EastAsian`, `East_Asian_Width`
/// `F`, `W` or `H` in `EastAsianWidth.txt` 18.0.0): of the characters this module reads, the
/// ideographic space and the CJK blocks' wide and half-width forms.
fn east_asian(c: char) -> bool {
    c == '\u{3000}' || classes::wide(c)
}

/// `record` broken into lines (pages 56 and 58): the first no wider than `first_room`, each
/// after it no wider than `room`, white space ending a line kept on it. A record with no text is
/// one empty line.
pub(super) fn break_record<'r>(
    metrics: &dyn TextMetrics,
    font: &Font,
    record: &'r str,
    first_room: f64,
    room: f64,
) -> Vec<&'r str> {
    let advance = |start: usize, end: usize| {
        record
            .get(start..end)
            .map_or(0.0, |part| metrics.advance(font, part))
    };
    break_measured(record, first_room, room, &advance)
        .into_iter()
        .filter_map(|(start, end)| record.get(start..end))
        .collect()
}

/// [`break_record`] for a record whose characters are not all in one font: `advance(start, end)`
/// measures the bytes `start..end` of `record`, each in its own font, and the lines come back as
/// byte ranges. Rich text's runs are broken by this (pages 43 and 58), so that one algorithm
/// places a word whatever its styles.
pub(super) fn break_measured(
    record: &str,
    first_room: f64,
    room: f64,
    advance: &dyn Fn(usize, usize) -> f64,
) -> Vec<(usize, usize)> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut width = first_room;
    loop {
        // not a repair: `start` is a line's end, a character boundary inside the record.
        let rest = record.get(start..).unwrap_or_default();
        let end = start.saturating_add(fit(rest, width, &|end| {
            advance(start, start.saturating_add(end))
        }));
        lines.push((start, end));
        if end >= record.len() {
            return lines;
        }
        start = end;
        width = room;
    }
}

/// How many bytes of `rest` go on a line `room` wide: all of it where its units fit; otherwise
/// up to the last break opportunity whose units fit, white space included; otherwise — its first
/// word wider than the region — the most characters of that word that fit, and never fewer than
/// one, so that every line takes something and the loop ends (page 58). `advance(end)` measures
/// the first `end` bytes of `rest`.
fn fit(rest: &str, room: f64, advance: &dyn Fn(usize) -> f64) -> usize {
    let fits = |end: usize| {
        rest.get(..end)
            .is_some_and(|line| advance(line.trim_end_matches(breaks_after).len()) <= room)
    };
    if fits(rest.len()) {
        return rest.len();
    }
    let mut taken = None;
    for end in opportunities(rest) {
        // A line of white space alone holds no unit, so the opportunity after leading spaces
        // ends no line: the first unit goes on with them, broken if it must be.
        let holds_a_unit = rest.get(..end).is_some_and(|line| {
            !line
                .trim_end_matches(breaks_after)
                .trim_start_matches(breaks_after)
                .is_empty()
        });
        if !holds_a_unit {
            continue;
        }
        if !fits(end) {
            break;
        }
        taken = Some(end);
    }
    if let Some(end) = taken {
        return end;
    }
    // Page 58: a word too wide for the region is broken between characters. The prefixes'
    // advances are taken to grow with their length, which a host's kerning does not undo by a
    // whole character, so a binary search finds the longest that fits. A combining mark stays
    // with the character it combines with, as `LB9` keeps it.
    let boundaries: Vec<usize> = rest
        .char_indices()
        .skip(1)
        .filter(|&(_, c)| class(c) != Some(Class::Combining))
        .map(|(at, _)| at)
        .chain([rest.len()])
        .collect();
    let end_of = |count: usize| {
        count
            .checked_sub(1)
            .and_then(|at| boundaries.get(at).copied())
    };
    let (mut low, mut high) = (0_usize, boundaries.len());
    while low < high {
        let middle = low.saturating_add(high.saturating_sub(low).div_ceil(2));
        if end_of(middle).is_some_and(fits) {
            low = middle;
        } else {
            high = middle.saturating_sub(1);
        }
    }
    // Page 58: a character too wide for the region by itself extends beyond it, so a line takes
    // at least one.
    // not a repair: `rest` is never empty here, since an empty one fits, so a first boundary
    //   exists and the default is never taken.
    end_of(low.max(1)).unwrap_or(rest.len())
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
/// characters are those the rules after `LB10` read: a combining mark `LB9` joins to the
/// character before it is not one of them, and no break falls before it.
struct Classified {
    /// Each character's byte offset.
    offsets: Vec<usize>,
    classes: Vec<Class>,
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
            classes: Vec::new(),
            wide: Vec::new(),
            unspaced: Vec::new(),
            unseparated: Vec::new(),
        };
        let (mut unspaced, mut unseparated) = (None, None);
        for (at, c) in text.char_indices() {
            // not a repair: LB1 resolves a character of no known class (`XX`) to `AL`; a broken
            //   record holding one is declined by name.
            let mut class = class(c).unwrap_or(Class::Alphabetic);
            let mut wide = east_asian(c);
            if class == Class::Combining {
                // LB9: "Treat X (CM | ZWJ)* as if it were X", X any class but `BK`, `CR`, `LF`,
                //   `NL`, `SP` and `ZW`, of which this module reads `SP` alone.
                if out.classes.last().is_some_and(|&last| last != Class::Space) {
                    continue;
                }
                // LB10: "Treat any remaining CM or ZWJ as if it had the properties of U+0041 A
                //   LATIN CAPITAL LETTER A", `AL` and East Asian width `Na`.
                class = Class::Alphabetic;
                wide = false;
            }
            let index = out.classes.len();
            if class != Class::Space {
                unspaced = Some(index);
            }
            if !matches!(class, Class::Solidus | Class::Infix) {
                unseparated = Some(index);
            }
            out.offsets.push(at);
            out.classes.push(class);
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
            After, Alphabetic, Before, Both, Close, CloseParenthesis, Exclamation, Glue, Hyphen,
            HyphenMinus, Ideographic, Infix, Inseparable, Nonstarter, Numeric, Open, Postfix,
            Prefix, Quote, QuoteFinal, QuoteInitial, Solidus, Space,
        };
        let (Some(before), Some(after)) = (self.class(k.checked_sub(1)), self.class(Some(k)))
        else {
            return false;
        };
        let next = self.class(k.checked_add(1));
        let quote = |class: Option<Class>| matches!(class, Some(Quote | QuoteInitial | QuoteFinal));
        let (spaced_from, past_spaces) = self.past_spaces(k);
        // LB7: `× SP`.
        if after == Space {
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
                p == 0 || quote(preceding) || matches!(preceding, Some(Open | Glue | Space))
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
                    Some(Space | Glue | Close | CloseParenthesis | Exclamation | Infix | Solidus)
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
        // LB20a: `( sot | BK | CR | LF | NL | SP | ZW | CB | GL ) ( HY | HH ) × ( AL | HL )`.
        if matches!(before, HyphenMinus | Hyphen)
            && after == Alphabetic
            && (k < 2 || matches!(self.class(k.checked_sub(2)), Some(Space | Glue)))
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
        // LB23: `(AL | HL) × NU`, `NU × (AL | HL)`. LB23a: `PR × (ID | EB | EM)`, `(ID | EB | EM)
        //   × PO`. LB24: `(PR | PO) × (AL | HL)`, `(AL | HL) × (PR | PO)`.
        if matches!(
            (before, after),
            (Alphabetic, Numeric | Prefix | Postfix)
                | (Numeric | Prefix | Postfix, Alphabetic)
                | (Prefix, Ideographic)
                | (Ideographic, Postfix)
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
        // LB28: `(AL | HL) × (AL | HL)`. LB29: `IS × (AL | HL)`.
        if matches!((before, after), (Alphabetic | Infix, Alphabetic)) {
            return false;
        }
        // LB30: `(AL | HL | NU) × [OP-$EastAsian]`, `[CP-$EastAsian] × (AL | HL | NU)`.
        if (matches!(before, Alphabetic | Numeric) && after == Open && !self.is_wide(Some(k)))
            || (before == CloseParenthesis
                && matches!(after, Alphabetic | Numeric)
                && !self.is_wide(k.checked_sub(1)))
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
    let mut units = Vec::new();
    let mut start = 0;
    for end in opportunities(line) {
        if let Some(unit) = line.get(start..end) {
            if unit.trim_start_matches(breaks_after).is_empty() {
                continue;
            }
            units.push(unit);
            start = end;
        }
    }
    if let Some(unit) = line.get(start..) {
        units.push(unit);
    }
    units
        .into_iter()
        .map(|unit| {
            let word = unit.trim_end_matches(breaks_after);
            let spaces = unit
                .chars()
                .rev()
                .take_while(|&c| breaks_after(c))
                .fold(0.0, |n, _| n + 1.0);
            (word, spaces)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{class, opportunities};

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

    /// Characters whose class is not read are none of Basic Latin's, Latin-1's but the soft
    /// hyphen, or Latin Extended-A's; Greek, Cyrillic and the CJK ideographs are read, Hebrew and
    /// Hangul are not.
    #[test]
    fn latin_1_and_extended_a_are_read_and_the_soft_hyphen_is_not() {
        for c in (' '..='~').chain('\u{A0}'..='\u{17F}') {
            assert_eq!(class(c).is_none(), c == '\u{AD}', "{c:?}");
        }
        for c in ['\u{3B1}', '\u{416}', '\u{4E00}', '\u{3042}', '\u{20000}'] {
            assert!(class(c).is_some(), "{c:?}");
        }
        for c in ['\u{5D0}', '\u{AC00}'] {
            assert!(class(c).is_none(), "{c:?}");
        }
    }

    /// The table's ranges are in order and apart, so that a binary search finds each code point's
    /// one range, and none lists a character the Latin match reads first.
    #[test]
    fn the_table_s_ranges_are_ordered_and_apart() {
        for ranges in [
            super::classes::CLASSES
                .iter()
                .map(|&(first, last, _)| (first, last))
                .collect::<Vec<_>>(),
            super::classes::WIDE.to_vec(),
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
                .all(|&(first, _, _)| first > 0x2FF),
            "a table range starts in Latin"
        );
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
