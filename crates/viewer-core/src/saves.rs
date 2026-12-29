//! Which save a host speaks of when it says that bytes are on disk (ADR 10548).
//!
//! Rule 2 makes the host the writer, so the bytes of a save leave this crate before anybody knows
//! whether they reach a file, and a person goes on working meanwhile. A second save can be asked
//! for before the first is written. The host's word that *a* save is on disk is then not enough:
//! taken for the last one's, the first save's word would call the second save's work written, and a
//! disk that fills up before the second is written would lose that work without a question.
//!
//! So each save has a [`SaveNumber`], on the event that hands over its bytes and on
//! [`crate::Command::Written`], and the work it holds is kept beside the number until the host's
//! word for it.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};

use pdf_model::view::Work;

/// How many saves of one document may wait for the host's word at once.
///
/// A choice. A write that failed is never spoken of, so its work would stay here for ever, and a
/// person on a full disk may save many times. Past the bound the oldest is forgotten, and a word
/// about it then changes nothing: the unsaved mark stays on, which asks a person once too often
/// and never once too few.
pub(crate) const MOST_WAITING: usize = 16;

/// The name of one save: on the event that hands over its bytes, and on
/// [`crate::Command::Written`].
///
/// Given out once in a process and never again, whichever document or viewer the save is of. A
/// document's name is the host's and can be given to another file, so a word that arrives late must
/// find nothing there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SaveNumber(u64);

impl SaveNumber {
    /// The number a transport carried as [`Self::get`]'s value. No save has the number 0.
    #[must_use]
    pub const fn new(number: u64) -> Self {
        Self(number)
    }

    /// The number, for a transport or a trace.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }

    /// A number no save of this process has had: for a save made here, and for one a window is handed
    /// from another process, whose own numbers say nothing here (ADR 10618).
    #[must_use]
    pub fn fresh() -> Self {
        static LAST: AtomicU64 = AtomicU64::new(0);
        // 2^64 saves are never made, so the count does not come round.
        Self(LAST.fetch_add(1, Ordering::Relaxed).wrapping_add(1))
    }
}

/// The saves of one document whose bytes were handed over and of which the host has not spoken,
/// oldest first, each with the work its bytes hold.
#[derive(Debug, Default)]
pub(crate) struct Waiting(VecDeque<(SaveNumber, Box<Work>)>);

impl Waiting {
    /// `work` is handed over in the bytes of a save, whose number is answered.
    pub(crate) fn hand_over(&mut self, work: Work) -> SaveNumber {
        let number = SaveNumber::fresh();
        if self.0.len() >= MOST_WAITING {
            self.0.pop_front();
        }
        self.0.push_back((number, Box::new(work)));
        number
    }

    /// The work of the save of that number, now on disk, or `None` where no such save waits.
    ///
    /// The saves before it are forgotten with it: the newest file is the one the person's work is
    /// measured against, so a word about an older one that arrives later moves nothing back.
    pub(crate) fn written(&mut self, number: SaveNumber) -> Option<Work> {
        let at = self.0.iter().position(|(waiting, _)| *waiting == number)?;
        self.0.drain(..=at).next_back().map(|(_, work)| *work)
    }

    /// Everything the document holds is on disk already, so no word is waited for.
    pub(crate) fn forget(&mut self) {
        self.0.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::{MOST_WAITING, SaveNumber, Waiting};
    use pdf_model::view::Work;

    #[test]
    fn a_number_nobody_was_given_finds_no_work() {
        let mut waiting = Waiting::default();
        let number = waiting.hand_over(Work::default());
        assert!(waiting.written(SaveNumber::new(0)).is_none());
        assert!(waiting.written(SaveNumber::new(u64::MAX)).is_none());
        assert!(
            waiting.written(number).is_some(),
            "the save itself waits still"
        );
        assert!(waiting.written(number).is_none(), "and is spoken of once");
    }

    #[test]
    fn the_newest_save_on_disk_answers_for_those_before_it_and_for_none_after() {
        let mut waiting = Waiting::default();
        let [first, second, third] = [(); 3].map(|()| waiting.hand_over(Work::default()));
        assert!(waiting.written(second).is_some());
        assert!(
            waiting.written(first).is_none(),
            "an older file is not the newest"
        );
        assert!(waiting.written(third).is_some());
    }

    #[test]
    fn saves_nobody_speaks_of_are_forgotten_oldest_first() {
        let mut waiting = Waiting::default();
        let first = waiting.hand_over(Work::default());
        let second = waiting.hand_over(Work::default());
        for _ in 2..=MOST_WAITING {
            waiting.hand_over(Work::default());
        }
        assert_eq!(waiting.0.len(), MOST_WAITING);
        assert!(waiting.written(first).is_none());
        assert!(waiting.written(second).is_some());
    }
}
