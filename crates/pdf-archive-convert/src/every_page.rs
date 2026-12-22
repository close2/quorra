//! The pages of a document looked up by index, for the price of one walk of the page tree.

use std::cell::OnceCell;

use pdf_model::{Page, Pages};
use pdf_syntax::Document;

/// The document's pages, read in one walk of the page tree the first time one is asked for.
///
/// `Pages::get` finds a page from the root of the tree, so a lookup for each form, name and font
/// of a long document reads the tree once for each (`doc/adr/9643`).
pub(super) struct EveryPage<'a> {
    /// The document whose page tree is read.
    document: &'a Document,
    /// The pages in the tree's order, once one has been asked for.
    read: OnceCell<Vec<Option<Page>>>,
}

impl<'a> EveryPage<'a> {
    /// The pages of `document`, none read yet.
    pub(super) fn of(document: &'a Document) -> Self {
        Self {
            document,
            read: OnceCell::new(),
        }
    }

    /// Page `index`, counted from zero; `None` where the tree holds no page there.
    pub(super) fn get(&self, index: usize) -> Option<&Page> {
        self.read
            .get_or_init(|| {
                #[cfg(test)]
                crate::counted::one(crate::counted::Work::TreeWalked);
                Pages::new(self.document).every()
            })
            .get(index)?
            .as_ref()
    }
}
