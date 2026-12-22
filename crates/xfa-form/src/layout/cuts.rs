//! What pagination asks of a galley's heights (XFA 3.3 pages 290–294): which of a container's
//! members, or of an object's lines, a cut at a height crosses, found by the height rather than
//! by a look at each of them (ADR 9544).
//!
//! A form of N members over N pages is cut N times, so a cut that looked at every member would
//! cost the square of the form. Each list of members and of lines is therefore held sorted by its
//! tops, with the lowest bottom any up to each place reaches: the two searches that bound what a
//! height can cross are logarithms, and only what lies between them is looked at. Every look is
//! counted, and pagination holds the count to a bound of its own, because a form whose members
//! all reach past every page does cross each of them with every cut.

use std::cell::Cell;

use super::paginate::EPSILON;
use crate::template::Para;

/// How many looks a pagination has taken at its galley.
pub(super) type Looks = Cell<usize>;

/// Counts `n` more looks.
pub(super) fn looked(looks: &Looks, n: usize) {
    looks.set(looks.get().saturating_add(n));
}

/// Vertical spans, each known by its place in the list it was made from.
#[derive(Debug, Default)]
pub(super) struct Spans {
    /// Each span's top, bottom and place, by their tops; spans of one top in their list's order.
    by_top: Vec<(f64, f64, usize)>,
    /// Beside each of `by_top`, the lowest bottom of it and every one before it.
    lowest: Vec<f64>,
}

impl Spans {
    /// The spans `spans`, each a top and a bottom.
    pub(super) fn new(spans: impl Iterator<Item = (f64, f64)>) -> Self {
        let mut by_top: Vec<(f64, f64, usize)> = spans
            .enumerate()
            .map(|(at, (top, bottom))| (top, bottom, at))
            .collect();
        by_top.sort_by(|a, b| a.0.total_cmp(&b.0));
        let lowest = by_top
            .iter()
            .scan(f64::NEG_INFINITY, |lowest, &(_, bottom, _)| {
                *lowest = lowest.max(bottom);
                Some(*lowest)
            })
            .collect();
        Self { by_top, lowest }
    }

    /// The spans a cut at `y` crosses, those that begin above it and end below it: each one's
    /// place and top.
    pub(super) fn crossing<'s>(
        &'s self,
        y: f64,
        looks: &'s Looks,
    ) -> impl Iterator<Item = (usize, f64)> + 's {
        let from = self.lowest.partition_point(|&bottom| bottom <= y + EPSILON);
        let to = self
            .by_top
            .partition_point(|&(top, _, _)| top < y - EPSILON);
        looked(looks, 1);
        self.between(from, to)
            .inspect(|_| looked(looks, 1))
            .filter(move |&&(_, bottom, _)| bottom > y + EPSILON)
            .map(|&(top, _, at)| (at, top))
    }

    /// The places of the spans that begin at `y`.
    pub(super) fn level(&self, y: f64) -> impl Iterator<Item = usize> + '_ {
        let from = self
            .by_top
            .partition_point(|&(top, _, _)| top < y - EPSILON);
        let to = self
            .by_top
            .partition_point(|&(top, _, _)| top <= y + EPSILON);
        self.between(from, to).map(|&(_, _, at)| at)
    }

    /// The spans from the place `from` to before `to` by their tops: none where every span that
    /// begins above a height also ends above it, which leaves `from` past `to`.
    fn between(&self, from: usize, to: usize) -> std::slice::Iter<'_, (f64, f64, usize)> {
        // not a repair: both are places among the spans, and `from` past `to` holds none.
        self.by_top.get(from..to).unwrap_or(&[]).iter()
    }
}

/// A paragraph of an object's text: its lines and page 291's orphans and widows, zero meaning
/// one (pages 67, 801 and 803).
#[derive(Debug)]
struct Paragraph {
    /// Each line's top, and the lowest bottom of it and every line before it.
    lines: Vec<(f64, f64)>,
    orphans: usize,
    widows: usize,
}

/// How many of a paragraph's lines a split keeps together on each side of it, zero meaning one
/// (pages 291, 801 and 803).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Kept {
    pub(super) orphans: u32,
    pub(super) widows: u32,
}

impl Kept {
    /// What the containing element's `para` states.
    pub(super) fn of(para: &Para) -> Self {
        Self {
            orphans: para.orphans,
            widows: para.widows,
        }
    }
}

/// Which paragraph of its node a text run sets a line of, and what a split of that paragraph
/// keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Tag {
    pub(super) paragraph: usize,
    pub(super) kept: Kept,
}

/// An object's lines of text, which page 291 splits it between.
#[derive(Debug, Default)]
pub(super) struct Lines {
    spans: Spans,
    /// The lines' bottoms, in the order of their heights.
    bottoms: Vec<f64>,
    paragraphs: Vec<Paragraph>,
    /// Beside each paragraph, from its first line's top to its last's bottom.
    extents: Spans,
}

impl Lines {
    /// The lines `lines`, each a top and a bottom, of the paragraphs `tags` names beside them. A
    /// paragraph's runs are consecutive, and a run of a justified line shares the line's top with
    /// the others of its line.
    pub(super) fn new(lines: &[(f64, f64)], tags: &[Tag]) -> Self {
        let mut bottoms: Vec<f64> = lines.iter().map(|&(_, bottom)| bottom).collect();
        bottoms.sort_by(f64::total_cmp);
        let runs: Vec<((f64, f64), Tag)> =
            lines.iter().copied().zip(tags.iter().copied()).collect();
        let paragraphs: Vec<Paragraph> = runs
            .chunk_by(|(_, one), (_, next)| one.paragraph == next.paragraph)
            .filter_map(|runs| {
                let &(_, tag) = runs.first()?;
                let mut lines: Vec<(f64, f64)> = Vec::new();
                for &((top, bottom), _) in runs {
                    match lines.last() {
                        Some(&(last, _)) if (top - last).abs() <= EPSILON => {}
                        Some(&(_, above)) => lines.push((top, bottom.max(above))),
                        None => lines.push((top, bottom)),
                    }
                }
                // not a repair: a count past the address space is past every paragraph's lines.
                let least = |lines: u32| usize::try_from(lines).unwrap_or(usize::MAX).max(1);
                Some(Paragraph {
                    lines,
                    orphans: least(tag.kept.orphans),
                    widows: least(tag.kept.widows),
                })
            })
            .collect();
        let extents = Spans::new(paragraphs.iter().map(|paragraph| {
            let first = paragraph.lines.first().map_or(0.0, |&(top, _)| top);
            // not a repair: `chunk_by` makes no empty paragraph, so both ends are its own.
            (
                first,
                paragraph.lines.last().map_or(first, |&(_, bottom)| bottom),
            )
        }));
        Self {
            spans: Spans::new(lines.iter().copied()),
            bottoms,
            paragraphs,
            extents,
        }
    }

    /// Page 291: a line of text is not cut through; a cut that would cross one moves to the
    /// bottom of the line above it, the lowest descender, or to the line's top where none is. A
    /// cut inside a paragraph keeps its orphans and widows, or moves above the paragraph.
    pub(super) fn cut(&self, mut y: f64, looks: &Looks) -> f64 {
        loop {
            let was = y;
            while let Some((_, top)) = {
                let mut crossed = self.spans.crossing(y, looks);
                crossed.next()
            } {
                y = self.above(top);
            }
            y = self.paragraph_cut(y, looks);
            if was - y <= EPSILON {
                return y;
            }
        }
    }

    /// The bottom of the lowest line that ends at or above `top`, the lowest descender (page
    /// 291); `top` itself where none does.
    fn above(&self, top: f64) -> f64 {
        let ended = self
            .bottoms
            .partition_point(|&bottom| bottom <= top + EPSILON);
        // not a repair: page 291 splits below a line; with none above, the line's own top.
        ended
            .checked_sub(1)
            .and_then(|last| self.bottoms.get(last))
            .copied()
            .unwrap_or(top)
    }

    /// A cut at `y`, between lines, moved where a paragraph's orphans and widows allow it (pages
    /// 67, 291, 801 and 803): one that leaves fewer than `orphans` of the paragraph's lines above
    /// it moves above the paragraph, and one that carries fewer than `widows` below moves up to
    /// the line that carries enough, or above the paragraph where that breaks its orphans.
    fn paragraph_cut(&self, y: f64, looks: &Looks) -> f64 {
        for (place, first) in self.extents.crossing(y, looks) {
            let Some(paragraph) = self.paragraphs.get(place) else {
                continue;
            };
            let lines = &paragraph.lines;
            let above = lines.partition_point(|&(_, bottom)| bottom <= y + EPSILON);
            let most = lines.len().saturating_sub(paragraph.widows);
            let keeps = above.min(most);
            if keeps < paragraph.orphans {
                return self.above(first);
            }
            if keeps < above {
                return self.above(lines.get(keeps).map_or(first, |&(top, _)| top));
            }
        }
        y
    }
}
