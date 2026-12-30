//! How much work one comparison may do.

use std::cell::Cell;
use std::time::Instant;

use pdf_render::Interrupt;

/// How many steps pass between two looks at the clock.
const STEPS_BETWEEN_LOOKS: u64 = 1024;

/// What one comparison may spend before it stops and says so.
///
/// The documents are strangers', and what is compared is as long as they make it. A step is one
/// object followed to what it names, one mark or word held against another, or one dot drawn, so
/// what is spent is the same at every run, and the clock only ends it earlier. **Whatever is not reached is said to be
/// unseen**, never the same ([`crate::Plan::complete`], [`crate::Page::undrawn`]).
#[derive(Debug)]
pub struct Budget {
    left: Cell<u64>,
    until: Option<Instant>,
    interrupt: Option<Interrupt>,
}

impl Budget {
    /// The steps [`Self::default`] has.
    ///
    /// The thousand-page document of ADR 11103's trial spends some twenty thousand before a page is
    /// drawn, and a page as dense as a map, with a hundred thousand marks, some hundred thousand.
    /// Drawing is what costs: two versions of an A4 page, each with what lies over it and without,
    /// are eight million dots, and of an A0 sheet a hundred and twenty-eight million. This is twice
    /// that.
    pub const STEPS: u64 = 1 << 28;

    /// `steps` steps, ended early once `until` has passed.
    #[must_use]
    pub fn new(steps: u64, until: Option<Instant>) -> Self {
        Self {
            left: Cell::new(steps),
            until,
            interrupt: None,
        }
    }

    /// The same budget, ended as well when somebody raises `interrupt`.
    ///
    /// The clock is looked at between two drawings and not inside one, where a page written to be
    /// slow spends its time. Whoever keeps the time raises this from beside it.
    #[must_use]
    pub fn interruptible(mut self, interrupt: Interrupt) -> Self {
        self.interrupt = Some(interrupt);
        self
    }

    /// The steps [`Self::for_what_is_held`] has at the most: a page of a hundred thousand marks spends
    /// some hundred thousand.
    const HELD: u64 = 1 << 25;

    /// The part of this budget that the marks and the words of one page may spend. What of it is spent
    /// is spent here by [`Self::take_back`].
    ///
    /// They are held against each other in steps that a page can be written to multiply. Bounded
    /// apart, they leave enough to draw such a page, and the drawing gives a place (ADR 11438).
    pub(crate) fn for_what_is_held(&self) -> Self {
        Self {
            left: Cell::new(self.left.get().min(Self::HELD)),
            until: self.until,
            interrupt: self.interrupt.clone(),
        }
    }

    /// Spends here what `part`, a part of this budget, spent.
    pub(crate) fn take_back(&self, part: &Self) {
        let given = self.left.get().min(Self::HELD);
        self.spend(given.saturating_sub(part.left.get()));
        if self.is_over() {
            self.left.set(0);
        }
    }

    pub(crate) fn interrupt(&self) -> Option<&Interrupt> {
        self.interrupt.as_ref()
    }

    /// Whether nothing is left.
    #[must_use]
    pub fn is_spent(&self) -> bool {
        self.left.get() == 0
    }

    /// Spends one step. `false` once there is none, and from then on.
    pub(crate) fn step(&self) -> bool {
        self.spend(1)
    }

    /// Spends `steps` at once, all or, where fewer are left, whatever is left. `false` then, and
    /// from then on.
    pub(crate) fn spend(&self, steps: u64) -> bool {
        let left = self.left.get();
        let Some(after) = left.checked_sub(steps).filter(|_| left > 0) else {
            self.left.set(0);
            return false;
        };
        if left / STEPS_BETWEEN_LOOKS != after / STEPS_BETWEEN_LOOKS && self.is_over() {
            self.left.set(0);
            return false;
        }
        self.left.set(after);
        true
    }

    fn is_over(&self) -> bool {
        self.interrupt.as_ref().is_some_and(Interrupt::raised)
            || self.until.is_some_and(|until| Instant::now() >= until)
    }
}

impl Default for Budget {
    fn default() -> Self {
        Self::new(Self::STEPS, None)
    }
}
