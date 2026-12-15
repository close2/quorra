//! XFA 3.3's line breaking (pages 56 and 58): a text record set into lines no wider than a
//! region, at the boundaries of its text layout units.
//!
//! Page 56 delimits text layout units by white space and gives the complete rules for parsing
//! words to Unicode Standard Annex 14, while asking every implementation to support a locale of
//! Basic Latin and Latin-1. This module takes UAX #14's white-space opportunity — a break after a
//! run of spaces, its rule LB18 — and no other: [`unread_break_class`] names the characters whose
//! own opportunities it does not take, so that the layout can decline a broken record that holds
//! one rather than present a guess as UAX #14.
//!
//! Page 58 places units on a line until the next unit, not white space, cannot be placed without
//! going beyond the margin, so a line keeps the white space it ends with; a word wider than the
//! whole region is broken between characters, and one character wider than the region extends
//! beyond it.

use super::TextMetrics;
use crate::template::Font;

/// Whether `c` is a breaking white-space character: UAX #14's `SP` (U+0020), and the spaces its
/// class `BA` holds, after a run of which LB18 breaks. U+00A0, U+2007 and U+202F are `GL`, which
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
/// opportunities it does not take: anything but a breaking space, an ASCII letter or digit, a
/// Latin-1 letter, and the `IS` and `QU` punctuation of Basic Latin (`, . : ; ' "`), none of
/// which UAX #14 breaks beside a letter (LB13, LB19, LB29).
pub(super) fn unread_break_class(record: &str) -> Option<char> {
    record.chars().find(|&c| {
        !(breaks_after(c)
            || c.is_ascii_alphanumeric()
            || matches!(c, ',' | '.' | ':' | ';' | '\'' | '"')
            || (('\u{00C0}'..='\u{00FF}').contains(&c) && c != '\u{00D7}' && c != '\u{00F7}'))
    })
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
    // whole character, so a binary search finds the longest that fits.
    let boundaries: Vec<usize> = rest
        .char_indices()
        .skip(1)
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

/// The byte offsets in `text` where LB18 allows a break: after each run of breaking white space
/// that something follows.
fn opportunities(text: &str) -> impl Iterator<Item = usize> + '_ {
    let mut previous_space = false;
    text.char_indices().filter_map(move |(at, c)| {
        let space = breaks_after(c);
        let opportunity = previous_space && !space;
        previous_space = space;
        opportunity.then_some(at)
    })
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
