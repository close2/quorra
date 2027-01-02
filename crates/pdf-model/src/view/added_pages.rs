//! The pages an import added to the document (ISO 32000-2 §12.7.8.3.3), and the objects a second
//! file brought with them, as one value an undo takes back and puts there again.
//!
//! The pages and the objects are kept together because either without the other is false: a page
//! whose fields no form lists, or fields on no page.

use std::ops::Deref;
use std::sync::Arc;

use pdf_syntax::{Document, ObjectId, Supplement};

use super::{AppendedPage, ServedTemplate, ViewState};
use crate::page::AddedPage;
use crate::page_order::PageOrder;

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
    /// The object each page of [`Self::appended`] is written as, in the same order: a page of a
    /// second file's own, and for a page made of a template of this document the number held for
    /// it, so that a mark put on it has a page to name (ADR 10337). `None` where the page tree has
    /// no place for another page, so that no save writes this one.
    pub(super) ids: Vec<Option<ObjectId>>,
    /// [`ViewState::allocated`] once the last of [`Self::ids`] was held: where the count starts
    /// again, since these numbers are taken while the pages are.
    pub(super) numbered: u32,
    /// The objects the pages of a second file brought: the pages, their annotations, their fields
    /// and this document's form with those fields in it (ADR 10082).
    pub(super) supplement: Option<Arc<Supplement>>,
    /// The order a person gave the pages, the file's and the added ones alike; `None` while they stand
    /// as the file and the imports put them (ADR 11675).
    pub(super) order: Option<Arc<PageOrder>>,
    /// How many pages the file has, where there is an order: what the added ones are numbered on from.
    pub(super) own: usize,
}

/// By what they hold, a supplement first by its address: the question is asked after every command
/// ([`ViewState::unsaved`]), and an unmoved supplement is the same allocation. The numbers held say
/// nothing of what a page is, and are not compared.
impl PartialEq for Pages {
    fn eq(&self, other: &Self) -> bool {
        self.order == other.order
            && self.appended == other.appended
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
    /// The pages of `document` and these after them ([`ViewState::pages_of`]).
    pub(super) fn after<'d>(&self, document: &'d Document) -> crate::page::Pages<'d> {
        let added = self
            .appended
            .iter()
            .zip(&self.ids)
            .map(|(page, id)| AddedPage {
                page: page.clone(),
                id: *id,
            });
        crate::page::Pages::with_added(document, added.collect(), self.order.clone())
    }

    /// The object appended page `offset` is written as.
    pub(super) fn id_of(&self, offset: usize) -> Option<ObjectId> {
        self.ids.get(offset).copied().flatten()
    }

    /// Whether `id` is the number held for a page made of a template of this document.
    pub(super) fn makes(&self, id: ObjectId) -> bool {
        self.ids.contains(&Some(id)) && !self.supplies(id)
    }

    /// Whether `id` is an object a second file brought.
    fn supplies(&self, id: ObjectId) -> bool {
        self.supplement
            .as_ref()
            .is_some_and(|supplement| supplement.objects().contains_key(&id))
    }
}

impl AddedPages {
    /// Adds one page, made of `served` and written as `id`, with the count of numbers handed out
    /// at `numbered`.
    pub(super) fn add(
        &mut self,
        page: AppendedPage,
        served: Vec<ServedTemplate>,
        id: Option<ObjectId>,
        numbered: u32,
    ) {
        let offset = self.held.appended.len();
        self.held.appended.push(page);
        self.held.served.push(served);
        self.held.ids.push(id);
        self.held.numbered = numbered;
        if let Some(order) = &mut self.held.order {
            let order = Arc::make_mut(order);
            order.push(offset, self.held.own.saturating_add(offset));
        }
        self.moved = true;
    }

    /// Stands the pages in `order`, over the `own` ones the file has.
    pub(super) fn stand_in(&mut self, order: PageOrder, own: usize) {
        // Pages put back where they were are in the order of the file, and there is nothing to write.
        let as_it_was = order == PageOrder::of(own, self.held.appended.len());
        self.held.order = (!as_it_was).then(|| Arc::new(order));
        self.held.own = if as_it_was { 0 } else { own };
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
    /// each page is. The numbers held for them are taken again, and free where there are none.
    pub(super) fn put_pages(&mut self, pages: &Pages) {
        if self.pages.order != pages.order {
            self.scripting.forget_order();
        }
        self.pages.put(pages);
        self.release_numbers_if_nothing_is_held();
        self.allocated = self.allocated.max(self.pages.numbered);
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
        self.pages.supplies(id)
    }

    /// **The pages a person has open**: `document`'s own, and after them each page an import added
    /// ([`Self::appended_pages`]), under one numbering and one set of questions (ADR 10227).
    ///
    /// The one way to ask for a page of what is open. [`crate::Pages::new`] answers for the file,
    /// which is what a save writes into, what a signature signs and what an outline is of, and to it
    /// an added page is no page at all. `document` is the one this state's [`Self::supplement`]
    /// stands with ([`Self::document_with_supplement`]).
    ///
    /// The answer borrows the document alone, so a caller may change this state while it holds
    /// it, and then holds the pages as they were.
    #[must_use]
    pub fn pages_of<'d>(&self, document: &'d Document) -> crate::page::Pages<'d> {
        self.pages.after(document)
    }

    /// The page object `id` names, whether the page tree holds it, a second file brought it, or it
    /// is the number held for a page made of a template.
    ///
    /// A template of this document is not the page it was added as, so its own identity names
    /// none of the pages added.
    pub(super) fn page_named(
        &self,
        document: &Document,
        id: ObjectId,
    ) -> Option<crate::page::Page> {
        let pages = self.pages_of(document);
        pages.get(pages.index_of(id)?)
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
