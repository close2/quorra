//! The pages an import added to the document (ISO 32000-2 §12.7.8.3.3), and the objects a second
//! file brought with them, as one value an undo takes back and puts there again.
//!
//! The pages and the objects are kept together because either without the other is false: a page
//! whose fields no form lists, or fields on no page.

use std::collections::BTreeMap;
use std::ops::Deref;
use std::sync::Arc;

use pdf_syntax::{Document, ObjectId, Supplement};

use super::{AppendedPage, ServedTemplate, ViewState};

/// The pages added, as an undo compares and restores them.
#[derive(Debug, Clone, Default)]
pub(super) struct Pages {
    /// Pages §12.7.8.3.3's imported templates have added, after the document's own.
    ///
    /// §12.7.7 says what naming a page is *for*: "\[a]n import-data action can add the named page
    /// to the document into which FDF is being imported". The file says nothing about it, and a
    /// second render of the document without this state has the pages the file has.
    ///
    /// In the order the FDF file's `/Pages` array states.
    pub(super) appended: Vec<AppendedPage>,
    /// The templates of this document each page of [`Self::appended`] is made of, one list per
    /// page and in the same order, with the Table 252 `/Rename` each was imported under.
    ///
    /// What the save needs to carry a template's widgets under the names §12.7.8.3.3 decides
    /// (ADR 6157): empty for a page of a second file, whose widgets are objects of this document
    /// already (ADR 10082).
    pub(super) served: Vec<Vec<ServedTemplate>>,
    /// The objects the pages of a second file brought: the pages, their annotations, their fields
    /// and this document's form with those fields in it (ADR 10082).
    pub(super) supplement: Option<Arc<Supplement>>,
}

/// By what they hold, a supplement first by its address: the question is asked after every command
/// ([`ViewState::unsaved`]), and an unmoved supplement is the same allocation.
impl PartialEq for Pages {
    fn eq(&self, other: &Self) -> bool {
        self.appended == other.appended
            && self.served == other.served
            && match (&self.supplement, &other.supplement) {
                (Some(mine), Some(its)) => Arc::ptr_eq(mine, its) || mine == its,
                (None, None) => true,
                _ => false,
            }
    }
}

/// [`Pages`] read as they are and changed only through the methods here, so that a change is one
/// [`ViewState::take_moved_fields`] tells of.
#[derive(Debug, Clone, Default)]
pub(super) struct AddedPages {
    held: Pages,
    moved: bool,
}

impl Deref for AddedPages {
    type Target = Pages;

    fn deref(&self) -> &Pages {
        &self.held
    }
}

/// Two are equal that hold the same: how they got there draws nothing and writes nothing.
impl PartialEq for AddedPages {
    fn eq(&self, other: &Self) -> bool {
        self.held == other.held
    }
}

impl Pages {
    /// Every page's zero-based index by its object: the page tree's, then each page a second file
    /// brought, in its place among the pages added.
    pub(super) fn indices(&self, document: &Document) -> BTreeMap<ObjectId, usize> {
        let tree = crate::page::Pages::new(document);
        let mut indices: BTreeMap<ObjectId, usize> = tree.indices().into_iter().collect();
        if let Some(supplement) = &self.supplement {
            for (offset, page) in self.appended.iter().enumerate() {
                if let AppendedPage::Named(id) = page
                    && supplement.objects().contains_key(id)
                {
                    indices.insert(*id, tree.len().saturating_add(offset));
                }
            }
        }
        indices
    }
}

impl AddedPages {
    /// Adds one page, made of `served`.
    pub(super) fn add(&mut self, page: AppendedPage, served: Vec<ServedTemplate>) {
        self.held.appended.push(page);
        self.held.served.push(served);
        self.moved = true;
    }

    /// Takes `supplement` as everything the added pages rest on.
    pub(super) fn supply(&mut self, supplement: Arc<Supplement>) {
        self.held.supplement = Some(supplement);
        self.moved = true;
    }

    /// The pages where they moved since this was last asked.
    pub(super) fn take_moved(&mut self) -> Option<Pages> {
        std::mem::take(&mut self.moved).then(|| self.held.clone())
    }

    /// Puts `pages` in place of what is held.
    pub(super) fn put(&mut self, pages: &Pages) {
        self.held.clone_from(pages);
        self.moved = true;
    }
}

impl ViewState {
    /// Takes back every page an import added, and every object that came with one.
    ///
    /// A replay of an edit log starts from here and puts back what still stands
    /// ([`Self::move_fields`]).
    pub fn clear_added_pages(&mut self) {
        self.put_pages(&Pages::default());
    }

    /// Puts `pages` in place of the pages added, and forgets what a script was last told of where
    /// each page is.
    pub(super) fn put_pages(&mut self, pages: &Pages) {
        self.pages.put(pages);
        self.scripting.forget_pages();
    }

    /// The objects this state has added beside the file's, which the document it is shown and
    /// saved with stands with ([`Document::supplemented`]); none until a page of a second file is
    /// supplied (ADR 10082).
    #[must_use]
    pub fn supplement(&self) -> Option<&Arc<Supplement>> {
        self.pages.supplement.as_ref()
    }

    /// Whether `id` is a page a second file brought.
    pub(super) fn is_supplied(&self, id: ObjectId) -> bool {
        self.supplement()
            .is_some_and(|supplement| supplement.objects().contains_key(&id))
    }

    /// `document` read with [`Self::supplement`], or `None` where it is already.
    ///
    /// Asked by whoever holds the document, after [`Self::supply_named_pages`] added a page and
    /// after an undo: everything that takes a `&Document` beside this state takes the answer.
    #[must_use]
    pub fn document_with_supplement(&self, document: &Document) -> Option<Document> {
        let stands = match (self.supplement(), document.supplement()) {
            (None, None) => true,
            (Some(mine), Some(its)) => Arc::ptr_eq(mine, its),
            _ => false,
        };
        (!stands).then(|| document.supplemented(self.supplement().cloned()))
    }
}
