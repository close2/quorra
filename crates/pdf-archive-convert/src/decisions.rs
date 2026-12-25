//! How many times one document may be decided: one count for everything a conversion tries.
//!
//! A decision prepares the document again, and a conversion takes several: with its pictures, with
//! fewer of them, with its fonts redrawn. Each of those is bounded where it is made, and **the
//! bounds multiply where one runs inside another**: a small hostile file asked for several hundred
//! decisions under bounds that each allowed a few. So they share this count, and what is optional
//! stops where it is spent (ADR 9983).
//!
//! **The PDFs embedded in the document have a count beside it** (ADR 10062). Each is converted by
//! itself, and out of one count the files a document carries took from it the decisions its own
//! pages were answered by. Theirs is bounded the same way, and what each file came to is kept here for
//! the next time the document is decided, up to [`MOST_BYTES_KEPT`].
//!
//! **A file past those bytes is converted again, to the same end** (ADR 10070). It is let ask for what
//! it was let ask for the first time and no less, so that the file written holds what the trials
//! before it held. What that costs is counted by itself, and once that count is spent the document is
//! tried no further.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use super::derived::{Asked, Converted};

/// How many decisions one document is given.
///
/// A document whose fonts are all redrawn asks for some sixty, two or three for each of the
/// conversions that find which fonts have to be.
pub(super) const MOST_DECISIONS: usize = 96;

/// How many of them are kept back for the conversion that writes the file, after every conversion
/// tried in memory: its first decision, its pictures' turns and the rows weighed.
const KEPT_FOR_THE_FILE: usize = 32;

/// How many decisions the PDFs embedded in one document share.
const MOST_FOR_THE_EMBEDDED: usize = 96;

/// How many each of them is given whatever the others took: its first decision, two turns of
/// pictures and one row weighed.
const KEPT_FOR_EACH: usize = 4;

/// How many embedded files have [`KEPT_FOR_EACH`]: as many as are laid out as pages
/// (`super::prepare::MOST_ATTACHMENTS_AS_PAGES`). With [`MOST_FOR_THE_EMBEDDED`] it bounds what they
/// ask for together, 352.
const MOST_KEPT_FOR: usize = 64;

/// The most bytes of converted files kept for the next time the document is decided.
const MOST_BYTES_KEPT: usize = 64 << 20;

/// How many decisions of embedded files converted a second time are enough for the document to be
/// tried no further. The conversion that writes the file has as many of its own.
const MOST_AGAIN: usize = 96;

/// What one conversion has spent, by every step together.
#[derive(Default)]
pub(super) struct Spent {
    /// The decisions of the document.
    document: Cell<usize>,
    /// The decisions of the PDFs embedded in it.
    embedded: Cell<usize>,
    /// What each embedded PDF came to.
    converted: RefCell<BTreeMap<Asked, Result<Converted, String>>>,
    /// The bytes of the files in it.
    bytes: Cell<usize>,
    /// Of each embedded PDF converted, how many decisions it had taken when it was first refused one,
    /// or `None` for one that never was.
    stopped: RefCell<BTreeMap<Asked, Option<usize>>>,
    /// The decisions of embedded PDFs converted before, in the conversion that writes the file.
    again: Cell<usize>,
    /// Those in the conversions tried in memory.
    again_in_trials: Cell<usize>,
}

impl Spent {
    /// How many times the document was decided.
    pub(super) fn decisions(&self) -> usize {
        self.document.get()
    }
}

/// Whose decisions are counted.
#[derive(Clone, Copy)]
enum Whose<'a> {
    /// The document's.
    Document,
    /// An embedded PDF's, converted for the first time.
    Embedded(&'a Own),
    /// An embedded PDF's that was converted before, with how many decisions it had taken when it was
    /// refused one.
    Again(&'a Own, Option<usize>),
}

/// What one conversion of an embedded PDF took.
#[derive(Default)]
struct Own {
    /// How many decisions.
    taken: Cell<usize>,
    /// How many it had taken when it was first refused one.
    stopped: Cell<Option<usize>>,
}

/// The decisions taken so far for one document, with how many its present step may reach.
#[derive(Clone, Copy)]
pub(super) struct Decisions<'a> {
    /// What was spent, by every step together.
    spent: &'a Spent,
    /// Whose this step takes.
    whose: Whose<'a>,
    /// How many this step may bring the document's to.
    most: usize,
    /// Whether this step is a conversion tried in memory.
    trial: bool,
}

impl<'a> Decisions<'a> {
    /// The whole count, over `spent`.
    pub(super) const fn over(spent: &'a Spent) -> Self {
        Self {
            spent,
            whose: Whose::Document,
            most: MOST_DECISIONS,
            trial: false,
        }
    }

    /// The same count for a conversion tried in memory, which leaves the file's own conversion what
    /// that needs.
    pub(super) const fn for_a_trial(self) -> Self {
        Self {
            most: MOST_DECISIONS.saturating_sub(KEPT_FOR_THE_FILE),
            trial: true,
            ..self
        }
    }

    /// The count of files converted again that this step adds to.
    const fn again(&self) -> &'a Cell<usize> {
        if self.trial {
            &self.spent.again_in_trials
        } else {
            &self.spent.again
        }
    }

    /// Counts one decision.
    pub(super) fn take(self) {
        let count = |taken: &Cell<usize>| taken.set(taken.get().saturating_add(1));
        match self.whose {
            Whose::Document => count(&self.spent.document),
            Whose::Embedded(own) => {
                count(&own.taken);
                count(&self.spent.embedded);
            }
            Whose::Again(own, _) => {
                count(&own.taken);
                count(self.again());
            }
        }
    }

    /// Whether `further` decisions may still be taken. A decision a conversion cannot do without is
    /// taken either way: this is asked of the ones it can.
    pub(super) fn allow(self, further: usize) -> bool {
        let reach = |taken: &Cell<usize>, most: usize| taken.get().saturating_add(further) <= most;
        match self.whose {
            Whose::Document => {
                reach(&self.spent.document, self.most) && self.again().get() < MOST_AGAIN
            }
            Whose::Embedded(own) => {
                let kept = KEPT_FOR_EACH.saturating_mul(MOST_KEPT_FOR);
                let allowed = reach(&self.spent.embedded, MOST_FOR_THE_EMBEDDED)
                    || (reach(&own.taken, KEPT_FOR_EACH)
                        && reach(
                            &self.spent.embedded,
                            MOST_FOR_THE_EMBEDDED.saturating_add(kept),
                        ));
                if !allowed && own.stopped.get().is_none() {
                    own.stopped.set(Some(own.taken.get()));
                }
                allowed
            }
            // Both counts only grow, so what was refused once was refused from there on.
            Whose::Again(own, stopped) => stopped.is_none_or(|at| own.taken.get() < at),
        }
    }

    /// What an embedded PDF came to when it was converted before for this document, or what
    /// `convert` makes of it now out of the count it is given, kept where [`MOST_BYTES_KEPT`] leaves
    /// room. It takes none of the document's decisions.
    pub(super) fn converted_once(
        self,
        asked: Asked,
        convert: impl FnOnce(Decisions<'_>) -> Result<Converted, String>,
    ) -> Result<Converted, String> {
        if let Some(before) = self.spent.converted.borrow().get(&asked) {
            return before.clone();
        }
        let before = self.spent.stopped.borrow().get(&asked).copied();
        let own = Own::default();
        let converted = convert(Decisions {
            spent: self.spent,
            whose: before.map_or(Whose::Embedded(&own), |stopped| Whose::Again(&own, stopped)),
            ..self
        });
        if before.is_none() {
            self.spent
                .stopped
                .borrow_mut()
                .insert(asked.clone(), own.stopped.get());
        }
        let bytes = converted
            .as_ref()
            .map_or(0, |converted| converted.bytes.len())
            .saturating_add(self.spent.bytes.get());
        if bytes <= MOST_BYTES_KEPT {
            self.spent.bytes.set(bytes);
            self.spent
                .converted
                .borrow_mut()
                .insert(asked, converted.clone());
        }
        converted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Takes every decision `decisions` allows, one at a time.
    fn take_all(decisions: Decisions<'_>) {
        while decisions.allow(1) {
            decisions.take();
        }
    }

    /// How many decisions the embedded file `number` takes, asking for all it is let have, where it
    /// comes to `bytes`.
    fn taken_by(decisions: Decisions<'_>, number: usize, bytes: usize) -> usize {
        let mut taken = 0_usize;
        let converted = decisions.converted_once(Asked::numbered(number), |decisions| {
            while decisions.allow(1) {
                decisions.take();
                taken = taken.saturating_add(1);
            }
            Ok(Converted::of_bytes(bytes))
        });
        assert_eq!(converted.map(|one| one.bytes.len()), Ok(bytes));
        taken
    }

    #[test]
    fn a_file_too_large_to_keep_is_converted_to_the_same_end_every_time() {
        const LARGE: usize = MOST_BYTES_KEPT + 1;
        let spent = Spent::default();
        let file = Decisions::over(&spent);
        let trial = file.for_a_trial();
        // The first takes what the files share, and the second what each has.
        let first = [taken_by(trial, 1, LARGE), taken_by(trial, 2, LARGE)];
        assert_eq!(first, [MOST_FOR_THE_EMBEDDED, KEPT_FOR_EACH]);
        assert!(trial.allow(1), "nothing was converted twice yet");
        // Again, in the trial after that one and in the pass that writes the file.
        assert_eq!(
            [taken_by(trial, 1, LARGE), taken_by(trial, 2, LARGE)],
            first
        );
        assert!(!trial.allow(1), "and that is enough of trials");
        assert!(file.allow(1), "but not of the file's own conversion");
        assert_eq!([taken_by(file, 1, LARGE), taken_by(file, 2, LARGE)], first);
        assert!(!file.allow(1), "which has as many");
        assert_eq!(spent.decisions(), 0);
        // What is kept is taken from there, and costs nothing.
        assert_eq!(
            [taken_by(file, 3, 1), taken_by(file, 3, 1)],
            [KEPT_FOR_EACH, 0]
        );
    }

    #[test]
    fn a_trial_leaves_the_file_its_own() {
        let spent = Spent::default();
        let file = Decisions::over(&spent);
        take_all(file.for_a_trial());
        assert_eq!(spent.decisions(), MOST_DECISIONS - KEPT_FOR_THE_FILE);
        assert!(file.allow(KEPT_FOR_THE_FILE));
        assert!(!file.allow(KEPT_FOR_THE_FILE + 1));
    }

    #[test]
    fn embedded_files_take_none_of_the_documents_and_leave_each_other_some() {
        let spent = Spent::default();
        let file = Decisions::over(&spent);
        assert_eq!(taken_by(file, 1, 0), MOST_FOR_THE_EMBEDDED);
        // The document has all of its own, and the next embedded file what every one has.
        assert_eq!(spent.decisions(), 0);
        assert!(file.allow(MOST_DECISIONS));
        assert_eq!(taken_by(file, 2, 0), KEPT_FOR_EACH);
    }

    #[test]
    fn however_many_files_are_embedded_their_count_is_bounded() {
        let spent = Spent::default();
        let file = Decisions::over(&spent);
        for number in 0..1_000 {
            taken_by(file, number, 0);
        }
        assert_eq!(
            spent.embedded.get(),
            MOST_FOR_THE_EMBEDDED + MOST_KEPT_FOR * KEPT_FOR_EACH
        );
    }
}
