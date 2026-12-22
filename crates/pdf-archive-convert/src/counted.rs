//! Counts of the work a preparation does, for the tests that hold it to the size of the file.
//!
//! A cost that is the product of two of a file's counts is shown by counting and never by a clock:
//! a test asks how often a step ran for a document of `n` parts, and the answer does not move with
//! the machine. Compiled into the tests alone.

use std::cell::Cell;

/// A step whose number of runs a test bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Work {
    /// An object number asked of the document by the walk for the fonts naming a renamed
    /// descriptor.
    ObjectAsked,
    /// Two whole font dictionaries compared with each other.
    FontCompared,
    /// A program's `loca` table decoded.
    LocaDecoded,
    /// A face asked for one glyph's advance by the simple-font route.
    AdvanceAsked,
    /// The page tree walked by the explicit-resources remedy.
    TreeWalked,
    /// A font a `.notdef` finding names, read to learn its descendant.
    DescendantRead,
    /// A font of the survey read in the search for one object's.
    SurveyRead,
}

thread_local! {
    /// How often each step has run on this thread.
    static COUNTS: [Cell<usize>; 7] = const { [const { Cell::new(0) }; 7] };
}

/// Records that `work` ran once.
pub(crate) fn one(work: Work) {
    COUNTS.with(|counts| {
        if let Some(count) = counts.get(work as usize) {
            count.set(count.get().saturating_add(1));
        }
    });
}

/// What `run` answers, and how often `work` ran in it.
pub(crate) fn during<T>(work: Work, run: impl FnOnce() -> T) -> (T, usize) {
    let read = || COUNTS.with(|counts| counts.get(work as usize).map_or(0, Cell::get));
    let before = read();
    let answer = run();
    (answer, read().saturating_sub(before))
}
