//! How many entries the comparison's walks read, for the tests that hold them to the file's size.
//!
//! A file chooses how many fields, pages, annotations and appearances it holds, so a walk that
//! read the product of two of those counts would be the file's to make endless. A count says so
//! on every machine alike; a clock does not. Outside a test build it is nothing.

#[cfg(test)]
thread_local! {
    /// The entries this thread's comparisons have read.
    static READ: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Counts one entry read.
#[inline]
pub(super) fn step() {
    #[cfg(test)]
    READ.with(|read| read.set(read.get().saturating_add(1)));
}

/// The entries read since this was last asked.
#[cfg(test)]
pub(super) fn taken() -> u64 {
    READ.with(|read| read.replace(0))
}
