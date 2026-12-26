//! The rows of a panel's list, built only where somebody looks.
//!
//! A panel lists every page of a document, or every open item of its outline, and shows a few
//! dozen. Building each row — a label's `String` and what is drawn beside it — at every draw,
//! scroll and move of the pointer made all three cost the document's length. A [`Listing`] is
//! told which part of the list is wanted and is offered every row in order; only a row in that
//! part is built, and a run of equal rows is passed over without being visited.
//!
//! What it buys is ADR 10295's table; what it costs is that a tab's rows are offered as closures
//! rather than pushed as values.

use std::ops::Range;

use super::Row;

/// A row that was wanted, and where it lies in the whole list.
#[derive(Debug, Clone)]
pub(super) struct Listed {
    /// Which row of the list it is.
    pub(super) index: usize,
    /// How many row heights lie above it.
    pub(super) top: usize,
    /// The row.
    pub(super) row: Row,
}

/// A list being walked, holding the rows of the part that was asked for.
#[derive(Debug)]
pub(super) struct Listing {
    /// The part wanted, in row heights from the list's top.
    wanted: Range<usize>,
    /// How many rows have been offered.
    count: usize,
    /// How many row heights they take.
    units: usize,
    /// The rows of the wanted part.
    rows: Vec<Listed>,
}

impl Listing {
    /// A list of which the row heights in `wanted` are looked at.
    pub(super) const fn over(wanted: Range<usize>) -> Self {
        Self {
            wanted,
            count: 0,
            units: 0,
            rows: Vec::new(),
        }
    }

    /// A row already built, for the lists whose length is a handful.
    pub(super) fn push(&mut self, row: Row) {
        self.offer(row.units, || row);
    }

    /// The next row, `units` row heights tall, built only if it is wanted.
    pub(super) fn offer(&mut self, units: usize, build: impl FnOnce() -> Row) {
        let top = self.units;
        self.units = top.saturating_add(units);
        let meets = top < self.wanted.end && self.units > self.wanted.start;
        if meets && !self.wanted.is_empty() {
            self.rows.push(Listed {
                index: self.count,
                top,
                row: build(),
            });
        }
        self.count = self.count.saturating_add(1);
    }

    /// The next `count` rows, each `units` row heights tall: `build` is asked for the wanted ones
    /// by their place in the run, and the rest are not visited.
    pub(super) fn offer_run(&mut self, count: usize, units: usize, build: impl Fn(usize) -> Row) {
        let each = units.max(1);
        let above = self.wanted.start.saturating_sub(self.units);
        let below = self.wanted.end.saturating_sub(self.units);
        #[expect(clippy::arithmetic_side_effects, reason = "`each` is at least one")]
        let first = (above / each).min(count);
        let last = below.div_ceil(each).clamp(first, count);
        self.pass(first, units);
        for at in first..last {
            self.offer(units, || build(at));
        }
        self.pass(count.saturating_sub(last), units);
    }

    /// Counts rows nobody asked for.
    fn pass(&mut self, count: usize, units: usize) {
        self.count = self.count.saturating_add(count);
        self.units = self.units.saturating_add(count.saturating_mul(units));
    }

    /// Whether no row has been offered, wanted or not.
    pub(super) const fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// How many row heights the whole list takes.
    pub(super) const fn units(&self) -> usize {
        self.units
    }

    /// The wanted rows, in the list's order.
    pub(super) fn into_rows(self) -> Vec<Listed> {
        self.rows
    }
}

#[cfg(test)]
mod tests {
    use super::super::Row;
    use super::Listing;

    /// The indices and tops of what `wanted` answers over a line, `count` rows of three heights
    /// and a line.
    fn answered(wanted: std::ops::Range<usize>, count: usize) -> Vec<(usize, usize)> {
        let mut listing = Listing::over(wanted);
        listing.push(Row::plain(0, "first".to_owned()));
        listing.offer_run(count, 3, |at| {
            let mut row = Row::plain(0, at.to_string());
            row.units = 3;
            row
        });
        listing.push(Row::plain(0, "last".to_owned()));
        assert_eq!(listing.units(), count.saturating_mul(3).saturating_add(2));
        listing
            .into_rows()
            .into_iter()
            .map(|listed| (listed.index, listed.top))
            .collect()
    }

    /// Every part of a list answers exactly the rows of the whole list that meet it.
    #[test]
    fn a_part_answers_the_rows_of_the_whole_that_meet_it() {
        let whole = answered(0..usize::MAX, 5);
        assert_eq!(whole.len(), 7);
        for start in 0..19 {
            for end in start..19 {
                let expected: Vec<_> = whole
                    .iter()
                    .copied()
                    .filter(|&(index, top)| {
                        let units = if index == 0 || index == 6 { 1 } else { 3 };
                        start < end && top < end && top + units > start
                    })
                    .collect();
                assert_eq!(answered(start..end, 5), expected, "{start}..{end}");
            }
        }
    }
}
