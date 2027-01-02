//! Pages read for a list beside the page, of a document that another process has open.
//!
//! A [`crate::WordsReader`], a [`crate::CommentsReader`] and a [`crate::StepPlaceReader`] are read on a
//! thread of the window's, one page after another. What they hold of a document in this process they
//! cannot hold of one in a confined worker, so there they ask for each page through this.

use pdf_model::progress::Speculation;

use crate::{CommentsOfPage, Matching, PageWords, PictureOf, Place, ReadPlace};

/// The way to a document that another process has open, for the threads that read its pages.
///
/// Each of these waits until the page is read or `stop` is cancelled, and answers nothing where there is
/// no such page or none can be read any more.
pub trait ReadsElsewhere: std::fmt::Debug + Send + Sync {
    /// The words of page `page`.
    fn words(&self, page: usize, stop: &Speculation) -> Option<PageWords>;

    /// Where `needle` stands on it, read as `matching` says ([`crate::WordsReader::places`]).
    fn places(
        &self,
        page: usize,
        needle: &str,
        matching: Matching,
        stop: &Speculation,
    ) -> Option<Vec<Place>>;

    /// The comments of page `page`.
    fn comments(&self, page: usize, stop: &Speculation) -> Option<CommentsOfPage>;

    /// The page a small picture is drawn from.
    fn picture(&self, what: PictureOf, stop: &Speculation) -> Option<ReadPlace>;
}

/// What `read` answers, and nothing where nobody waits for it: not before it, and not any more after it.
pub(crate) fn unless_stopped<T>(
    stop: &Speculation,
    read: impl FnOnce(&Speculation) -> Option<T>,
) -> Option<T> {
    if stop.is_cancelled() {
        return None;
    }
    read(stop).filter(|_| !stop.is_cancelled())
}
