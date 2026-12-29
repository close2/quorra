//! The pages of an open document: which exists, how large, and which is showing.
//!
//! Counting §12.7.8.3.3's imported template pages after the document's own, and the one question
//! that places a point of the screen on a byte of a page's readback.

use std::sync::Arc;

use pdf_model::{Page, Pages};
use pdf_render::Size;
use pdf_syntax::{Document, ObjectId};

use super::Open;

impl Open {
    /// **The pages a person has open**: the file's own and, after them, each one an import added
    /// (`ViewState::pages_of`, ADR 10227).
    ///
    /// What everything in this crate asks that wants a page of what is open. `Pages::new` answers
    /// for a file, and is asked here only where the file is what is meant: as one opens, of one
    /// that is not this one, and for what the file states of its own tree, as its outline does.
    /// `tests/one_way_to_ask_for_a_page.rs` holds every other use out.
    pub(crate) fn pages(&self) -> Pages<'_> {
        self.view.pages_of(&self.document)
    }

    /// The index of the page object `id`: in the file's tree, placed once for the life of the
    /// document, or among the pages an import added.
    pub(crate) fn index_of(&self, id: ObjectId) -> Option<usize> {
        self.page_indices()
            .get(&id)
            .copied()
            .or_else(|| self.pages().index_of(id))
    }

    /// The page at `index`, counting §12.7.8.3.3's imported template pages after the
    /// document's own.
    ///
    /// §12.7.7's template pages are objects of this document that the page *tree* does not
    /// reach — the clause puts them in a name tree precisely so that they are not displayed
    /// until something asks — so showing one means building it without the inheritance a tree
    /// would have given it, which `ViewState::pages_of` does. Their position is this program's
    /// choice: §12.7.8.3.3 says a template page is added to the document and states no place,
    /// and after the document's own pages is the only order that leaves every existing page
    /// index meaning what it meant.
    ///
    /// **And on §12.2's print pair of boundaries while a print operation stands.** Table 147
    /// states `/PrintArea` and `/PrintClip` beside `/ViewArea` and `/ViewClip` — "\[t]he name of
    /// the page boundary representing the area of a page that shall be rendered when printing
    /// the document" against the same sentence about the screen — so which pair a page carries
    /// is decided by what the output is for, and this is the one place in this crate where a
    /// page is built. The purpose is the one `begin_printing` stated, which is why nothing here
    /// consults `printing` instead: `ViewState` is where an operation says what it is producing
    /// and `Page::render_for_printing` is where that reaches a rectangle. ADR 1227.
    ///
    /// **And turned as the view is** ([`Self::turned`], ADR 11248): the view's quarters are added to
    /// §7.7.3.3's `/Rotate` in the value handed out, and in no object of the file. Everything that maps
    /// between a page and the screen starts from this value, so nothing else knows of the turn.
    pub(crate) fn page(&self, index: usize) -> Option<Page> {
        let mut page = self.page_to_print(index)?;
        page.rotate = page.rotate.saturating_add(self.turned.degrees()) % 360;
        Some(page)
    }

    /// [`Self::page`] as the file turns it, however the view is turned: the page a printer is given.
    pub(crate) fn page_to_print(&self, index: usize) -> Option<Page> {
        let mut page = self.pages().get(index)?;
        if self.view.purpose() == pdf_model::optional_content::Purpose::Print {
            page.render_for_printing();
        }
        Some(page)
    }

    /// The text position a point in one page's display-list coordinates selects.
    pub(crate) fn position_at(&self, page: usize, point: (f32, f32)) -> Option<usize> {
        let readback = self.readback(page)?;
        crate::select::position_at(&readback.placed, point)
    }

    /// Whether a point in one page's display-list coordinates is inside a glyph of its text.
    pub(crate) fn text_at(&self, page: usize, point: (f32, f32)) -> bool {
        self.readback(page)
            .is_some_and(|readback| crate::select::over_text(&readback.placed, point))
    }

    /// The page's extent in user space units, after §7.7.3.3's rotation and `/UserUnit`.
    ///
    /// Read from the page rather than from a display list, because the zoom has to be decided
    /// before there is one: fitting a page to a window is what says how large to interpret it
    /// for, and asking the other way round would interpret every page twice.
    ///
    /// For the page already interpreted the display list carries the same extent, and answering
    /// from it saves a walk of the page tree — which is what the magnification, the geometry and
    /// every mapping of a pointer position ask for.
    pub(crate) fn page_size(&self, index: usize) -> Option<Size> {
        if let Some(on_screen) = self.on(index) {
            if let Some(interpreted) = on_screen.interpreted.as_ref() {
                return Some(interpreted.list.page_size);
            }
            return Some(pdf_model::content::displayed_size(&on_screen.object));
        }
        self.page(index)
            .map(|page| pdf_model::content::displayed_size(&page))
    }

    /// The current page, without walking the tree for it again.
    pub(crate) fn shown_page(&self) -> Option<&Page> {
        self.placed_page(self.page_index)
    }

    /// Any page the arrangement shows, without walking the tree for it again.
    pub(crate) fn placed_page(&self, page: usize) -> Option<&Page> {
        self.on(page).map(|on_screen| &on_screen.object)
    }

    /// Makes [`Self::document`] the one the view's pages and fields are objects of.
    ///
    /// Asked where the pages an import added may have moved: after a second file was supplied, and
    /// at each step of a replay. It costs a comparison where they have not.
    pub(crate) fn restand(&mut self) {
        let Some(wanted) = self.view.supplement() else {
            if self.document.supplement().is_some() {
                self.document = Arc::clone(&self.opened);
            }
            return;
        };
        let stands_with_it = |document: &Document| {
            document
                .supplement()
                .is_some_and(|supplement| Arc::ptr_eq(supplement, wanted))
        };
        if stands_with_it(&self.document) {
            return;
        }
        let document = match self.stood.take() {
            Some(stood) if stands_with_it(&stood) => stood,
            _ => Arc::new(self.opened.supplemented(Some(Arc::clone(wanted)))),
        };
        self.stood = Some(Arc::clone(&document));
        self.document = document;
    }

    /// How many pages there are now, which §12.7.8.3.3's imported templates may have changed.
    pub(crate) fn recount(&mut self) {
        self.page_count = self.pages().len();
    }
}
