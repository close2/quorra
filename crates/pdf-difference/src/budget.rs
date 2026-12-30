//! How much work one comparison may do.

use std::cell::Cell;
use std::time::Instant;

/// How many steps pass between two looks at the clock.
const STEPS_BETWEEN_LOOKS: u64 = 1024;

/// What one comparison may spend before it stops and says so.
///
/// The documents are strangers', and what is compared is as long as they make it. A step is one
/// object followed to what it names, or one mark or word held against another, so what is spent is
/// the same at every run, and the clock only ends it earlier. **Whatever is not reached is said to be
/// unseen**, never the same ([`crate::Plan::complete`], [`crate::Page::undrawn`]).
#[derive(Debug)]
pub struct Budget {
    left: Cell<u64>,
    until: Option<Instant>,
}

impl Budget {
    /// The steps [`Self::default`] has.
    ///
    /// The thousand-page document of ADR 11103's trial spends some twenty thousand, and a page as
    /// dense as a map, with a hundred thousand marks, some hundred thousand when little of it
    /// changed. Thirty-two million are about a second of work.
    pub const STEPS: u64 = 1 << 25;

    /// `steps` steps, ended early once `until` has passed.
    #[must_use]
    pub fn new(steps: u64, until: Option<Instant>) -> Self {
        Self {
            left: Cell::new(steps),
            until,
        }
    }

    /// Whether nothing is left.
    #[must_use]
    pub fn is_spent(&self) -> bool {
        self.left.get() == 0
    }

    /// Spends one step. `false` once there is none, and from then on.
    pub(crate) fn step(&self) -> bool {
        let left = self.left.get();
        if left == 0 {
            return false;
        }
        if left.is_multiple_of(STEPS_BETWEEN_LOOKS)
            && self.until.is_some_and(|until| Instant::now() >= until)
        {
            self.left.set(0);
            return false;
        }
        self.left.set(left.saturating_sub(1));
        true
    }
}

impl Default for Budget {
    fn default() -> Self {
        Self::new(Self::STEPS, None)
    }
}
