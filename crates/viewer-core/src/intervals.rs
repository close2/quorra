//! Ranges of a page's text, found by the text they touch.
//!
//! A page's tree asks after every content item of every element, and reading the page's whole list
//! of character codes, or of ISO 32000-2 §14.9's substitutions, for each would cost elements times
//! codes (ADR 9760). The lists do not nest or end in order — every code of a §14.9.4 replacement
//! reads back as the whole of it, and one `/Lang` may be stated around the page — so a sorted list
//! alone does not bound the search. This is the interval tree that does: a question costs what it
//! finds, times the depth of the tree.

use std::ops::Range;

/// The places in a list of ranges, found by what each range touches.
#[derive(Debug, Default)]
pub(crate) struct Intervals {
    /// Where each range begins and its place in the list it was built from, sorted.
    starts: Vec<(usize, usize)>,
    /// A complete binary tree over [`Self::starts`], its root at 1: the furthest end below each
    /// node.
    furthest: Vec<usize>,
    /// How many leaves the tree has, a power of two.
    leaves: usize,
}

impl Intervals {
    /// The index of `ranges`, which answers with their places in this order.
    pub(crate) fn of<'r>(ranges: impl IntoIterator<Item = &'r Range<usize>>) -> Self {
        let mut sorted: Vec<(usize, usize, usize)> = ranges
            .into_iter()
            .enumerate()
            .map(|(at, range)| (range.start, at, range.end))
            .collect();
        sorted.sort_unstable();
        let leaves = sorted.len().next_power_of_two();
        let mut furthest = vec![0; leaves.saturating_mul(2)];
        for (slot, (_, _, end)) in furthest.iter_mut().skip(leaves).zip(&sorted) {
            *slot = *end;
        }
        for node in (1..leaves).rev() {
            let below = node.saturating_mul(2);
            let end = furthest
                .get(below..=below.saturating_add(1))
                .and_then(|pair| pair.iter().max())
                .copied();
            if let (Some(end), Some(slot)) = (end, furthest.get_mut(node)) {
                *slot = end;
            }
        }
        Self {
            starts: sorted
                .into_iter()
                .map(|(start, at, _)| (start, at))
                .collect(),
            furthest,
            leaves,
        }
    }

    /// The places of the ranges that begin before `range` ends and end after it begins, in the
    /// list's own order. A range of no text is among them where it stands strictly inside.
    pub(crate) fn touching(&self, range: &Range<usize>) -> Vec<usize> {
        let before = self.starts.partition_point(|(start, _)| *start < range.end);
        let mut found = Vec::new();
        self.descend(1, 0..self.leaves, before, range.start, &mut found);
        found.sort_unstable();
        found
    }

    /// The places below `node`, which covers `leaves`, that stand among the first `before` starts
    /// and end after `after`.
    fn descend(
        &self,
        node: usize,
        leaves: Range<usize>,
        before: usize,
        after: usize,
        found: &mut Vec<usize>,
    ) {
        #[cfg(test)]
        tests::VISITS.with(|visits| visits.set(visits.get().saturating_add(1)));
        if leaves.start >= before || self.furthest.get(node).is_none_or(|end| *end <= after) {
            return;
        }
        if leaves.len() <= 1 {
            found.extend(self.starts.get(leaves.start).map(|(_, at)| *at));
            return;
        }
        let middle = leaves.start.midpoint(leaves.end);
        let below = node.saturating_mul(2);
        self.descend(below, leaves.start..middle, before, after, found);
        self.descend(
            below.saturating_add(1),
            middle..leaves.end,
            before,
            after,
            found,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::Intervals;
    use std::cell::Cell;
    use std::ops::Range;

    thread_local! {
        /// How many nodes this thread's questions have looked at.
        pub(super) static VISITS: Cell<usize> = const { Cell::new(0) };
    }

    /// What a search of the whole list answers.
    fn searched(ranges: &[Range<usize>], asked: &Range<usize>) -> Vec<usize> {
        ranges
            .iter()
            .enumerate()
            .filter(|(_, range)| range.start < asked.end && range.end > asked.start)
            .map(|(at, _)| at)
            .collect()
    }

    /// The index answers what reading the whole list would, in the list's own order: nested
    /// ranges, equal ones, ones of no text and ones out of order included.
    #[test]
    fn the_index_answers_what_a_search_of_the_list_does() {
        let ranges = [
            4..9,
            0..20,
            4..9,
            6..6,
            0..2,
            9..12,
            12..12,
            2..4,
            19..20,
            30..31,
        ];
        let index = Intervals::of(&ranges);
        for start in 0..33 {
            for end in start..33 {
                let asked = start..end;
                assert_eq!(
                    index.touching(&asked),
                    searched(&ranges, &asked),
                    "{asked:?}"
                );
            }
        }
        assert_eq!(Intervals::of(&[]).touching(&(0..9)), [0_usize; 0]);
    }

    /// One question per range, with a range around them all: twice the ranges is about twice the
    /// work, not four times it (ADR 9760).
    #[test]
    fn asking_after_every_range_grows_with_the_ranges() {
        let work = |count: usize| {
            let mut ranges: Vec<Range<usize>> = (0..count).map(|at| at * 2..at * 2 + 1).collect();
            ranges.push(0..count * 2);
            let index = Intervals::of(&ranges);
            VISITS.with(|visits| visits.set(0));
            for asked in ranges.iter().take(count) {
                assert_eq!(
                    index.touching(asked).len(),
                    2,
                    "itself and the one around it"
                );
            }
            VISITS.with(Cell::get)
        };
        let (once, twice) = (work(500), work(1000));
        assert!(twice * 2 <= once * 5, "{once} nodes read, then {twice}");
    }
}
