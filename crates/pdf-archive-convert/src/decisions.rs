//! How many times one document may be decided: one count for everything a conversion tries.
//!
//! A decision prepares the document again, and a conversion takes several: with its pictures, with
//! fewer of them, with its fonts redrawn, and again for each PDF it converts inside itself. Each of
//! those is bounded where it is made, and **the bounds multiply where one runs inside another**: a
//! small hostile file asked for several hundred decisions under bounds that each allowed a few. So
//! they share this count, and what is optional stops where it is spent (ADR 9983).

use std::cell::Cell;

/// How many decisions one document is given.
///
/// A document whose fonts are all redrawn asks for some sixty, two or three for each of the
/// conversions that find which fonts have to be.
pub(super) const MOST_DECISIONS: usize = 96;

/// How many of them are kept back for the conversion that writes the file, after every conversion
/// tried in memory: its first decision, its pictures' turns and the rows weighed.
const KEPT_FOR_THE_FILE: usize = 32;

/// The decisions taken so far for one document, with how many its present step may reach.
#[derive(Debug, Clone, Copy)]
pub(super) struct Decisions<'a> {
    /// How many were taken, by every step together.
    taken: &'a Cell<usize>,
    /// How many this step may bring them to.
    most: usize,
}

impl<'a> Decisions<'a> {
    /// The whole count, over `taken`.
    pub(super) const fn over(taken: &'a Cell<usize>) -> Self {
        Self {
            taken,
            most: MOST_DECISIONS,
        }
    }

    /// The same count for a conversion tried in memory, which leaves the file's own conversion what
    /// that needs.
    pub(super) const fn for_a_trial(self) -> Self {
        Self {
            most: MOST_DECISIONS.saturating_sub(KEPT_FOR_THE_FILE),
            ..self
        }
    }

    /// Counts one decision.
    pub(super) fn take(self) {
        self.taken.set(self.taken.get().saturating_add(1));
    }

    /// Whether `further` decisions may still be taken. A decision a conversion cannot do without is
    /// taken either way: this is asked of the ones it can.
    pub(super) fn allow(self, further: usize) -> bool {
        self.taken.get().saturating_add(further) <= self.most
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trial_leaves_the_file_its_own() {
        let taken = Cell::new(0);
        let file = Decisions::over(&taken);
        let trial = file.for_a_trial();
        while trial.allow(1) {
            trial.take();
        }
        assert_eq!(taken.get(), MOST_DECISIONS - KEPT_FOR_THE_FILE);
        assert!(file.allow(KEPT_FOR_THE_FILE));
        assert!(!file.allow(KEPT_FOR_THE_FILE + 1));
    }
}
