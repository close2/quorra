//! Tab stops: where a tab advances to and what fills the room it crosses — chapter 2's *Tab
//! Stops* and *Tab Leader Pattern* (XFA 3.3 pages 61–65) and chapter 27's *Tab Stops* (pages
//! 1205–1208), which sends rich text's `xfa-tab-stops` to chapter 2's grammar.
//!
//! A tab advances to the nearest stop beyond where the text has reached, and an `xfa-tab-count`
//! of `n` by `n` stops (page 1206). The stops are the stated ones and, page 802 says, "\[t]o the
//! right of that point the default tab stops apply": every multiple of the interval beyond the
//! last stated stop. This layout sets text left to right, so a default stop, aligned `after`
//! since XFA 2.8 (page 61), is a left one, and `before` is a right one. Where no stop lies
//! beyond, the tab advances by nothing — chapter 2 sets none where nothing declares one (page
//! 61: "When this attribute is omitted or empty no default tab stops are set") — which is the
//! reading a field's appearance takes (ADR 1679).

use std::cell::Cell;

use crate::rich_text::style::{Leader, Linear, TabAlign, TabStop};

/// How far past a position a stop must lie to be beyond it, so that text that ends exactly on a
/// stop, measured in floating point, advances to the next one.
const SLACK: f64 = 1e-6;

/// The most repetitions one leader is drawn in: a page's width over the narrowest glyph is far
/// below it, and a pattern of a hair's width is not a reason to draw a million runs.
const MOST_CYCLES: usize = 4096;

/// The most bytes one object's leaders repeat, each run of a leader's at its own cost besides: a
/// page of dotted leaders is some thousands, and an object may hold a tab for each of its
/// characters, each reaching a stop with a leader of [`MOST_CYCLES`] (principle 3, ADR 9891).
pub(super) const MOST_REPEATED: usize = 1 << 24;

/// Which edge of the text after a tab stands at the stop (page 62's table).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    /// The text's left edge.
    Left,
    /// The text's middle.
    Centre,
    /// The text's right edge.
    Right,
    /// The text's first radix character, or its right edge where it holds none.
    Decimal,
}

/// One stop, from the left margin.
#[derive(Debug, Clone, Copy)]
pub(super) struct Stop<'a> {
    pub(super) at: f64,
    pub(super) side: Side,
    pub(super) leader: Option<&'a Leader>,
}

/// A paragraph's stops: the stated ones, nearest the margin first, and the default interval.
pub(super) struct Stops<'a> {
    stated: Vec<Stop<'a>>,
    interval: Option<f64>,
    /// What of [`MOST_REPEATED`] the object's leaders may still repeat.
    repeats: &'a Cell<usize>,
}

impl<'a> Stops<'a> {
    /// The stops `stated` and the default `interval`, their relative lengths taken against
    /// `size`, the paragraph's font size. A stop left of the margin, and an interval that is not
    /// positive, sets nothing. `repeats` is what the object's leaders may still repeat, shared by
    /// all its paragraphs.
    pub(super) fn new(
        stated: &'a [TabStop],
        interval: Option<Linear>,
        size: f32,
        repeats: &'a Cell<usize>,
    ) -> Self {
        let mut stated: Vec<Stop<'a>> = stated
            .iter()
            .map(|stop| Stop {
                at: f64::from(stop.at.at(size)),
                side: match stop.align {
                    TabAlign::Left | TabAlign::After => Side::Left,
                    TabAlign::Right | TabAlign::Before => Side::Right,
                    TabAlign::Centre => Side::Centre,
                    TabAlign::Decimal => Side::Decimal,
                },
                leader: stop.leader.as_ref(),
            })
            .filter(|stop| stop.at.is_finite() && stop.at >= 0.0)
            .collect();
        stated.sort_by(|one, other| one.at.total_cmp(&other.at));
        let interval = interval
            .map(|interval| f64::from(interval.at(size)))
            .filter(|interval| interval.is_finite() && *interval > 0.0);
        Self {
            stated,
            interval,
            repeats,
        }
    }

    /// Takes `bytes` of what the object's leaders may still repeat; `false`, and nothing left for
    /// any after, where that is more than they may.
    pub(super) fn repeat(&self, bytes: usize) -> bool {
        let left = self.repeats.get().checked_sub(bytes);
        // not a repair: a leader past the bound ends the drawing of leaders in the object, which
        //   the measure declines by name.
        self.repeats.set(left.unwrap_or_default());
        left.is_some()
    }

    /// The nearest stop beyond `from`.
    fn beyond(&self, from: f64) -> Option<Stop<'a>> {
        if let Some(stop) = self.stated.iter().find(|stop| stop.at > from + SLACK) {
            return Some(*stop);
        }
        let interval = self.interval?;
        // not a repair: a paragraph that states no stop has its default stops from the margin.
        let last = self.stated.last().map_or(0.0, |stop| stop.at);
        let at = (((from.max(last) + SLACK) / interval).floor() + 1.0) * interval;
        at.is_finite().then_some(Stop {
            at,
            side: Side::Left,
            leader: None,
        })
    }

    /// The stop `count` stops beyond `from` (page 1206), `None` where there are not so many.
    pub(super) fn advance(&self, from: f64, count: u16) -> Option<Stop<'a>> {
        let mut reached = None;
        let mut at = from;
        for _ in 0..count {
            let stop = self.beyond(at)?;
            at = stop.at;
            reached = Some(stop);
        }
        reached
    }
}

/// Where text that reaches `reach` past its left edge, its first radix character `radix` past it
/// where it holds one, starts at `stop` (page 62's table), never left of `cursor`: text a stop
/// would set back over what precedes it starts where that ends, a choice — chapter 2 does not say
/// what a stop too near the text before it does (ADR 7869).
pub(super) fn place(stop: &Stop<'_>, cursor: f64, reach: f64, radix: Option<f64>) -> f64 {
    let at = match stop.side {
        Side::Left => stop.at,
        Side::Centre => stop.at - reach / 2.0,
        Side::Right => stop.at - reach,
        // not a repair: page 62, "If the aligned text does not contain a radix character the right
        //   edge of the text's layout extent is positioned at the same point".
        Side::Decimal => stop.at - radix.unwrap_or(reach),
    };
    at.max(cursor)
}

/// Where each whole repetition of a leader `cycle` wide starts across `from` to `to`, on a grid
/// from the left margin, so that leaders on different lines line up — `leaderAlignment`'s `none`
/// leaves that to the processor (page 64) — and a repetition the room cannot hold whole is left
/// blank. A field's appearance lays its leaders on the same grid (ADR 1722).
pub(super) fn cycles(from: f64, to: f64, cycle: f64) -> Vec<f64> {
    if !cycle.is_finite() || cycle <= 0.0 || !from.is_finite() || !to.is_finite() || to <= from {
        return Vec::new();
    }
    let mut index = (from / cycle - SLACK).ceil();
    let mut out = Vec::new();
    while (index + 1.0) * cycle <= to + SLACK && out.len() < MOST_CYCLES {
        out.push(index * cycle);
        index += 1.0;
    }
    out
}

/// A leader's `pattern`, `own` wide, at each start of `starts`, whole repetitions `cycle` apart
/// (page 64): one run of all of them where the pattern fills its repetition, a run for each where
/// blank space pads it, as `(start, text)`.
pub(super) fn repetitions(
    pattern: &str,
    own: f64,
    cycle: f64,
    starts: &[f64],
) -> Vec<(f64, String)> {
    if own >= cycle {
        starts
            .first()
            .map_or_else(Vec::new, |&at| vec![(at, pattern.repeat(starts.len()))])
    } else {
        starts.iter().map(|&at| (at, pattern.to_owned())).collect()
    }
}
