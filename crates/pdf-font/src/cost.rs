//! What a reader spent, counted for a test: how many segments, records, tokens or bytes it
//! touched, so that a bound is asserted by a count and never by a clock (ADR 9559).
//!
//! A reader adds to a count beside the loop it measures, under `#[cfg(test)]`; the shipped program
//! holds none of it.

use std::cell::RefCell;
use std::collections::BTreeMap;

thread_local! {
    static SPENT: RefCell<BTreeMap<&'static str, u64>> = const { RefCell::new(BTreeMap::new()) };
}

/// Adds `steps` to what this thread has spent on `what`.
pub(crate) fn add(what: &'static str, steps: usize) {
    let steps = u64::try_from(steps).expect("a count fits 64 bits");
    SPENT.with_borrow_mut(|spent| {
        let total = spent.entry(what).or_default();
        *total = total.saturating_add(steps);
    });
}

/// What `run` answers, and how much it spent on `what`.
pub(crate) fn of<T>(what: &'static str, run: impl FnOnce() -> T) -> (T, u64) {
    // not a repair: a cost nothing has added to is none, in a test build's counter.
    let read = || SPENT.with_borrow(|spent| spent.get(what).copied().unwrap_or(0));
    let before = read();
    let answer = run();
    (answer, read().saturating_sub(before))
}
