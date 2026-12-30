//! What was changed in a document after somebody signed it, for a window to show: one comparison for each
//! open document that needs one, in a locked process beside the window (ADRs 11435 to 11437).
//!
//! **How a window uses it.** Once a document's report is answered it asks
//! [`viewer_core::Viewer::file_to_compare`], and hands what it gets to [`SignedChanges::compare`]; `None`
//! means that there is nothing to compare, and nothing is started. After every scroll it says which pages
//! are in view. On its timer, or when woken, it calls [`SignedChanges::collect`], and draws what
//! [`SignedChanges::report`] holds for each document that is named. After a save it hands the new file to
//! [`SignedChanges::compare`] again, and when a document closes it calls [`SignedChanges::stop`].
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

/// What a window is woken with, from another thread.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// The comparisons of a window's documents.
#[derive(Default)]
pub struct SignedChanges {
    running: BTreeMap<DocumentId, Under>,
}

/// One document under comparison, or compared.
struct Under {
    bytes: FileBytes,
    comparison: Comparison,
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
        self.running.insert(document, Under { bytes, comparison });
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
            .filter_map(|(document, under)| under.comparison.collect().then_some(*document))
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

#[cfg(test)]
mod tests;
