//! Whether an element painted now overlaps one painted before it, in a time a page can bound.
//!
//! ISO 32000-2 §9.3.8 and §11.4.6 ask it of every element of a text object and of a knockout
//! group, and asked of each pair it costs the square of their number. Boxes painted one after
//! another lie near one another, so [`PaintedBoxes`] keeps them in runs of [`RUN`] with the box
//! around each run, and looks inside a run only where its box is met. Under callgrind, a text object
//! of 20 000 separate translucent glyphs spends 65.5 million instructions here, and 1 784 million
//! where every pair is compared, which was 93 in 100 of the page's. What it costs a reader is this
//! module beside a loop of three lines.

use pdf_render::Rect;

/// How many boxes a run holds.
const RUN: usize = 64;

/// The most comparisons one object or group is given; past it an overlap is answered.
///
/// Ninety thousand boxes no run of which meets another's are asked exactly under it, and a page of
/// that many glyphs that does reach it is interpreted in under a second. Answering an overlap that is not there is the direction every caller may
/// err in: a knockout group whose elements do not overlap is drawn as the group without it.
const MOST_COMPARISONS: u64 = 1 << 26;

/// The boxes of what one object or group has painted, in order.
#[derive(Debug, Default)]
pub(super) struct PaintedBoxes {
    boxes: Vec<Rect>,
    /// The box around each [`RUN`] of `boxes`, the last run perhaps short.
    runs: Vec<Rect>,
    /// How many elements had no box: each is taken to overlap everything.
    unbounded: usize,
    comparisons: u64,
}

impl PaintedBoxes {
    /// How many elements were added.
    pub(super) fn len(&self) -> usize {
        self.boxes.len().saturating_add(self.unbounded)
    }

    /// Forgets them all, and what comparing them cost.
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    /// Adds an element, whose box is `bounds` or not known.
    pub(super) fn push(&mut self, bounds: Option<Rect>) {
        let Some(bounds) = bounds else {
            self.unbounded = self.unbounded.saturating_add(1);
            return;
        };
        match self.runs.last_mut() {
            Some(run) if !self.boxes.len().is_multiple_of(RUN) => *run = run.union(bounds),
            _ => self.runs.push(bounds),
        }
        self.boxes.push(bounds);
    }

    /// Whether an element whose box is `bounds` overlaps one added before.
    ///
    /// `true` as well where either box is not known, and once [`MOST_COMPARISONS`] are spent.
    pub(super) fn meets(&mut self, bounds: Option<Rect>) -> bool {
        if self.len() == 0 {
            return false;
        }
        let Some(bounds) = bounds else {
            return true;
        };
        if self.unbounded > 0 {
            return true;
        }
        for (run, boxes) in self.runs.iter().zip(self.boxes.chunks(RUN)) {
            self.comparisons = self.comparisons.saturating_add(1);
            if overlap(*run, bounds) {
                self.comparisons = self.comparisons.saturating_add(boxes.len() as u64);
                if boxes.iter().any(|below| overlap(*below, bounds)) {
                    return true;
                }
            }
            if self.comparisons > MOST_COMPARISONS {
                return true;
            }
        }
        false
    }
}

/// Whether two boxes share an area; two that share an edge do not.
fn overlap(first: Rect, second: Rect) -> bool {
    first.min.x < second.max.x
        && second.min.x < first.max.x
        && first.min.y < second.max.y
        && second.min.y < first.max.y
}

#[cfg(test)]
mod tests {
    use pdf_render::{Point, Rect};

    use super::{MOST_COMPARISONS, PaintedBoxes};

    /// The unit box whose lower left corner is `(x, y)`.
    fn unit(x: u16, y: u16) -> Rect {
        let (x, y) = (f32::from(x), f32::from(y));
        Rect::from_corners(Point::new(x, y), Point::new(x + 1.0, y + 1.0))
    }

    /// Twenty thousand boxes set as text is, a hundred to a line: no two overlap, the count of
    /// comparisons is a small part of the two hundred million pairs, and one more box over any of
    /// them is found.
    #[test]
    fn a_page_of_separate_boxes_is_not_compared_pair_by_pair() {
        let mut painted = PaintedBoxes::default();
        for line in 0..200 {
            for column in 0..100 {
                let next = Some(unit(column, line));
                assert!(!painted.meets(next), "{column} {line}");
                painted.push(next);
            }
        }
        assert_eq!(painted.len(), 20_000);
        assert!(painted.comparisons < 8_000_000, "{}", painted.comparisons);
        for (column, line) in [(0, 0), (99, 199), (50, 100)] {
            assert!(painted.meets(Some(unit(column, line))));
        }
        assert!(!painted.meets(Some(unit(200, 0))));
        assert!(painted.meets(None));
    }

    #[test]
    fn a_box_that_is_not_known_overlaps_whatever_is_there() {
        let mut painted = PaintedBoxes::default();
        assert!(!painted.meets(None));
        painted.push(None);
        assert_eq!(painted.len(), 1);
        assert!(painted.meets(Some(unit(0, 0))));
        painted.clear();
        assert!(!painted.meets(Some(unit(0, 0))));
    }

    #[test]
    fn an_overlap_is_answered_once_the_comparisons_are_spent() {
        let mut painted = PaintedBoxes::default();
        painted.push(Some(unit(0, 0)));
        assert!(!painted.meets(Some(unit(5, 5))));
        painted.comparisons = MOST_COMPARISONS;
        assert!(painted.meets(Some(unit(5, 5))));
    }
}
