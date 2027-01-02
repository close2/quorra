//! What was changed in a document after somebody signed it, for a window to show: one comparison for each
//! open document that needs one, in a locked process beside the window (ADRs 11435 to 11437).
//!
//! **How a window uses it.** Once a document's report is answered it asks
//! [`viewer_seat::Seat::file_to_compare`], and hands what it gets to [`SignedChanges::compare`]; `None`
//! means that there is nothing to compare, and nothing is started; [`SignedChanges::ask`] is both. After
//! every scroll it says which pages are in view. On its timer, or when woken, it calls
//! [`SignedChanges::collect`], and draws what [`SignedChanges::of`] answers for each document that is
//! named. After a save it hands the new file to [`SignedChanges::ask_of_the_saved`], and when a document
//! closes it calls [`SignedChanges::stop`].
//!
//! The report is values: places in the page's own points, kinds and grades. **Every sentence about them
//! is in [`words`]** and no window has one of its own (ADR 11105, point 7).

pub mod words;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use pdf_difference::Report;
use pdf_difference_worker::{Asked, Comparison};
use pdf_syntax::FileBytes;
use viewer_core::{DocumentId, Secret};
use viewer_seat::Seat;

/// What a window is woken with, from another thread.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// How the pages of a file stand that a document was opened from ([`Seat::pages_put_in`]), whatever was
/// done to them by the time it is compared.
const AS_OPENED: usize = 0;

/// The comparisons of a window's documents.
#[derive(Default)]
pub struct SignedChanges {
    running: BTreeMap<DocumentId, Under>,
    /// How many comparisons were begun.
    begun: u64,
}

/// One document under comparison, or compared.
struct Under {
    bytes: FileBytes,
    comparison: Comparison,
    /// How the file's pages stand ([`Seat::pages_put_in`]), where the viewer said.
    put_in: Option<usize>,
    /// How often something came.
    came: u64,
}

/// What is known of one document, for the strip and the line above the page.
#[derive(Debug, Clone, Copy)]
pub struct Compared<'a> {
    /// What the comparison found so far.
    pub report: &'a Report,
    /// Another number whenever [`Self::report`] is another.
    pub came: u64,
    /// Whether the window's pages are those of the compared file, so that a place of it can be shown.
    /// They are not while pages were put in or taken out and nothing was saved.
    pub stands: bool,
}

impl std::fmt::Debug for SignedChanges {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_map()
            .entries(
                self.running
                    .iter()
                    .map(|(document, under)| (document, &under.comparison)),
            )
            .finish()
    }
}

impl SignedChanges {
    /// Compares `bytes`, the file `document` was opened from or saved to, which opens with `password`.
    ///
    /// Asked again for the same file it goes on with what it has. For another, the one before is stopped
    /// and what it found is forgotten, for it was said of a file that is not shown any more.
    pub fn compare(
        &mut self,
        document: DocumentId,
        bytes: FileBytes,
        password: Option<Secret>,
        wake: Option<Wake>,
    ) {
        self.start(document, Asked::of(bytes, password), wake);
    }

    /// Compares the file `document` was opened from, where `viewer` says that there is something to
    /// compare: to be called once its signatures were checked, which is after page one.
    pub fn ask(
        &mut self,
        viewer: &Seat,
        document: DocumentId,
        password: Option<Secret>,
        wake: Option<Wake>,
    ) {
        // A file that was compared since, after a save, is the newer one.
        if self.running.contains_key(&document) {
            return;
        }
        if let Some(bytes) = viewer.file_to_compare(document) {
            self.compare(document, bytes, password, wake);
        }
    }

    /// Compares `saved`, the file `document` was just saved as, where somebody had signed it: what the
    /// person changed is in it now, behind the signatures.
    pub fn ask_of_the_saved(
        &mut self,
        viewer: &Seat,
        document: DocumentId,
        saved: FileBytes,
        password: Option<Secret>,
        wake: Option<Wake>,
    ) {
        if viewer.was_signed(document) {
            self.compare(document, saved, password, wake);
            self.stands_as(document, viewer.pages_as_saved(document));
        }
    }

    /// Notes that the file `document` is compared as has its pages in the order called `put_in`
    /// ([`Seat::pages_put_in`]).
    fn stands_as(&mut self, document: DocumentId, put_in: Option<usize>) {
        if let Some(under) = self.running.get_mut(&document) {
            under.put_in = put_in;
        }
    }

    /// What is known of `document`, open in `viewer`; `None` where it is not compared.
    #[must_use]
    pub fn of(&self, viewer: &Seat, document: DocumentId) -> Option<Compared<'_>> {
        let under = self.running.get(&document)?;
        Some(Compared {
            report: under.comparison.report(),
            came: under.came,
            stands: under.put_in.is_some() && viewer.pages_put_in(document) == under.put_in,
        })
    }

    fn start(&mut self, document: DocumentId, asked: Asked, wake: Option<Wake>) {
        if self
            .running
            .get(&document)
            .is_some_and(|under| under.bytes.same(&asked.bytes))
        {
            return;
        }
        // The one before ends first, so that no two workers read for one document.
        self.running.remove(&document);
        let bytes = asked.bytes.clone();
        let comparison = Comparison::start(asked, move || {
            if let Some(wake) = &wake {
                wake();
            }
        });
        // Never the number of the comparison before: whoever kept that one's answers looks again.
        self.begun = self.begun.wrapping_add(1);
        self.running.insert(
            document,
            Under {
                bytes,
                comparison,
                put_in: Some(AS_OPENED),
                came: self.begun << 32,
            },
        );
    }

    /// Says which pages of `document` are in view, counted from nought, for them to be looked at first.
    pub fn in_view(&self, document: DocumentId, pages: impl IntoIterator<Item = usize>) {
        if let Some(under) = self.running.get(&document) {
            under.comparison.in_view(pages);
        }
    }

    /// Takes in what has come, and answers the documents there is something new of.
    pub fn collect(&mut self) -> Vec<DocumentId> {
        self.running
            .iter_mut()
            .filter_map(|(document, under)| {
                let any = under.comparison.collect();
                under.came = under.came.wrapping_add(u64::from(any));
                any.then_some(*document)
            })
            .collect()
    }

    /// What is known of `document` so far; `None` where it is not compared.
    #[must_use]
    pub fn report(&self, document: DocumentId) -> Option<&Report> {
        self.running
            .get(&document)
            .map(|under| under.comparison.report())
    }

    /// Why `document`'s comparison ended before its work did, for a log.
    #[must_use]
    pub fn why_ended(&self, document: DocumentId) -> Option<&str> {
        self.running.get(&document)?.comparison.why_ended()
    }

    /// Ends the comparison of `document`, which closed.
    pub fn stop(&mut self, document: DocumentId) {
        self.running.remove(&document);
    }

    /// How long a window without a wake waits before it looks again; `None` where nothing is to come.
    #[must_use]
    pub fn interval(&self) -> Option<Duration> {
        self.running
            .values()
            .any(|under| under.comparison.report().is_coming())
            .then_some(crate::submit::LOOK)
    }
}

/// How the signatures of `document` stand by everything known of it: with what the comparison found, where
/// there is one, so that whoever says the line again says no less than it said (ADR 11527).
#[must_use]
pub fn line(
    changes: &SignedChanges,
    viewer: &Seat,
    document: DocumentId,
) -> Option<crate::message_line::Saying> {
    let facts = viewer.facts(document)?;
    match changes.report(document) {
        Some(report) => crate::message_line::about::compared(&facts, report),
        None => crate::message_line::about::signatures(&facts),
    }
}

/// Has the line above the page say what is known of `document`, which is called `name`: in place of what
/// was said when only its signatures had been checked.
pub fn say(
    changes: &SignedChanges,
    viewer: &Seat,
    messages: &mut crate::message_line::Messages,
    document: DocumentId,
    name: &str,
) -> bool {
    changes.report(document).is_some()
        && line(changes, viewer, document)
            .is_some_and(|saying| messages.say_better(document, name, saying))
}

#[cfg(test)]
mod tests;
