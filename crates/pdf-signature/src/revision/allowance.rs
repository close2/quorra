//! What the comparison reads again: the arrays and the contents many changed objects share.
//!
//! A changed page is judged by its `/Annots`, a page tree node by its `/Kids`, an added page by
//! its `/Contents`, and each may be an object of its own that any number of them name. What two
//! states of a page gained and lost is a question for each page, so the reading cannot be done
//! once for all of them, and the product of the two counts is the file's to choose. One
//! comparison therefore reads this much and no more. An object there is nothing left for is
//! answered as one that could not be judged, which no level and no right permits (ADR 9898).

use std::cell::Cell;

/// The units of one comparison: 2^30 bytes of content, or 2^24 members of arrays.
const UNITS: u64 = 1 << 30;

/// What one member of an array costs beside one byte of content: it is resolved and looked up,
/// where a byte is copied.
const A_MEMBER: u64 = 64;

#[cfg(test)]
thread_local! {
    /// What this thread's comparisons are given instead of [`UNITS`].
    pub(super) static GIVEN: Cell<u64> = const { Cell::new(UNITS) };
}

/// What is left for one comparison to read.
#[derive(Debug)]
pub(super) struct Allowance(Cell<u64>);

impl Default for Allowance {
    fn default() -> Self {
        #[cfg(test)]
        let units = GIVEN.with(Cell::get);
        #[cfg(not(test))]
        let units = UNITS;
        Self(Cell::new(units))
    }
}

impl Allowance {
    /// Takes `count` members, or answers `false` where so many are not left.
    pub(super) fn members(&self, count: usize) -> bool {
        self.take(u64::try_from(count).map_or(u64::MAX, |count| count.saturating_mul(A_MEMBER)))
    }

    /// Takes `count` bytes, or answers `false` where so many are not left.
    pub(super) fn bytes(&self, count: usize) -> bool {
        self.take(u64::try_from(count).unwrap_or(u64::MAX))
    }

    fn take(&self, units: u64) -> bool {
        // Nothing smaller is let through once something was refused, so what is judged does not
        // depend on which of two shared arrays is the longer.
        let left = self.0.get().checked_sub(units);
        self.0.set(left.unwrap_or(0));
        left.is_some()
    }
}
