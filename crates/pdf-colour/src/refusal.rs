//! Why a colour space was not read as the file stated it, and what stood in for it.
//!
//! The colour layer refuses some inputs by its own bounds and some because they state what this
//! reader does not read, and either way it draws on: an `ICCBased` space falls to Table 65's
//! `/Alternate` or to the device space of `/N` (ISO 32000-2 §8.6.5.5), and a `Separation` or
//! `DeviceN` space whose tint transform is refused is refused whole (§8.6.6.4, §8.6.6.5). A
//! refusal by a bound is a cut, recorded on the document's channel where the bound was reached
//! (`doc/questions/A1746`); this type is what reaches a page's report, so that a reader of the
//! report can tell a hostile file — a bound named — from a feature this reader lacks — none
//! named (review 2495's L08, ADR 5958).

use std::cell::RefCell;

use pdf_syntax::RepairClass;

/// What a colour space's reading refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Refused {
    /// An `ICCBased` space's profile (§8.6.5.5).
    Profile,
    /// A `Separation` or `DeviceN` space's tint transform (§8.6.6.4, §8.6.6.5).
    TintTransform,
    /// A `Separation` or `DeviceN` space's tint transform that was read, and gives another number
    /// of values than the alternate space has components (§8.6.6.4, §8.6.6.5; ADR 10422).
    TintOutputs,
}

/// What stood in for what was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Fallback {
    /// Table 65's `/Alternate`, the space the stream names for a reader that does not support
    /// its profile.
    Alternate,
    /// The device space with `/N`'s component count, where no `/Alternate` is stated or read.
    DeviceOfComponents,
    /// Nothing in the space: it is refused whole, and its caller's own fallback draws.
    Refused,
}

/// Why a colour space was not read as stated: what was refused, the bound that refused it if a
/// bound did, and what stood in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Refusal {
    /// What was refused.
    pub refused: Refused,
    /// The stable name of the bound of this reader's that was reached
    /// ([`pdf_syntax::BoundClass::name`]), whose cut is on the document's channel; `None` where
    /// the file states something this reader does not read.
    pub bound: Option<&'static str>,
    /// What stood in.
    pub fallback: Fallback,
}

/// One thing a colour space's reading has to say to the page it is read for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Told {
    /// The space was not read as stated, and something stood in for it.
    Refused(Refusal),
    /// The space departs from the standard and was read past the departure. The class is on the
    /// document's channel too, at the object it was made in (ADR 10418).
    Repaired(&'static RepairClass),
}

impl Told {
    /// Whether this says that something stood in for the space.
    #[must_use]
    pub fn is_refusal(&self) -> bool {
        matches!(self, Self::Refused(_))
    }
}

/// Where a reading leaves what it refuses and repairs, for a caller with a report to read back.
///
/// A [`crate::colour::Reading`] is `Copy` and threads through every recursive parse, so it holds
/// a shared reference to this rather than a vector of its own; the interior mutability is the
/// price of reporting from inside a parse that returns only the space.
#[derive(Debug, Default)]
pub struct Refusals(RefCell<Vec<Told>>);

impl Refusals {
    /// No refusals yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Keeps `told`.
    pub(crate) fn push(&self, told: Told) {
        self.0.borrow_mut().push(told);
    }

    /// What was told since the last call, in order.
    pub fn take(&self) -> Vec<Told> {
        std::mem::take(&mut *self.0.borrow_mut())
    }
}
