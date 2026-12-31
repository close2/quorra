//! What a person may do, has done and may take back, and what is looked for and marked.

use pdf_model::restriction::Operation;
use pdf_model::view::{QualifiedName, ShownValue};
use pdf_syntax::ObjectId;
#[cfg(doc)]
use viewer_core::Viewer;
use viewer_core::{
    Allowed, CommentsReader, DocumentId, Holding, MarkedPage, Marks, Matching, Moment, PastEntry,
    RestrictionOverride, Step, StepPlace, StepPlaceReader, WordsReader,
};

use crate::{NotYet, Seat};

impl Seat {
    /// Whether the reader's level refuses `operation`, on `annotation` where one is named
    /// ([`Viewer::refuses`]).
    #[must_use]
    pub fn refuses(&self, operation: Operation, annotation: Option<ObjectId>) -> bool {
        let Self::Here(viewer) = self;
        viewer.refuses(operation, annotation)
    }

    /// What the document in front says against `operation`, and what the reader's level makes of it
    /// ([`Viewer::allowed`]).
    ///
    /// # Errors
    ///
    /// [`NotYet`] where the viewer has not said, which is not that nothing is said against it.
    pub fn allowed(&self, operation: Operation) -> Result<Allowed, NotYet> {
        let Self::Here(viewer) = self;
        #[cfg(any(test, feature = "unheard"))]
        if crate::unheard::is(crate::unheard::Asked::Allowed) {
            return Err(NotYet);
        }
        Ok(viewer.allowed(operation))
    }

    /// What the document in front departs from the window's levels in ([`Viewer::departures`]).
    #[must_use]
    pub fn departures(&self) -> RestrictionOverride {
        let Self::Here(viewer) = self;
        viewer.departures()
    }

    /// The link a press at `holding` would follow, or the annotation itself where it is one
    /// ([`Viewer::link`]).
    #[must_use]
    pub fn link(&self, holding: Holding) -> Option<ObjectId> {
        let Self::Here(viewer) = self;
        viewer.link(holding)
    }

    /// The address `link` leads to ([`Viewer::address_of`]).
    #[must_use]
    pub fn address_of(&self, link: ObjectId) -> Option<String> {
        let Self::Here(viewer) = self;
        viewer.address_of(link)
    }

    /// What the field of that name holds, on whichever page it is ([`Viewer::field_holds`]).
    #[must_use]
    pub fn field_holds(&self, field: &QualifiedName) -> Option<ShownValue> {
        let Self::Here(viewer) = self;
        viewer.field_holds(field)
    }

    /// What the text note says ([`Viewer::note_says`]).
    #[must_use]
    pub fn note_says(&self, note: ObjectId) -> Option<String> {
        let Self::Here(viewer) = self;
        viewer.note_says(note)
    }

    /// Everything done to `document`, the newest first ([`Viewer::past`]).
    #[must_use]
    pub fn past(&self, document: DocumentId) -> Vec<PastEntry> {
        let Self::Here(viewer) = self;
        viewer.past(document)
    }

    /// A number that is another one whenever [`Self::past`] may answer another list, and 0 while nothing was
    /// done ([`Viewer::past_count`]).
    #[must_use]
    pub fn past_count(&self, document: DocumentId) -> u64 {
        let Self::Here(viewer) = self;
        viewer.past_count(document)
    }

    /// What an undo would take back in `document` now, and what a redo would do again
    /// ([`Viewer::undo_and_redo`]).
    #[must_use]
    pub fn undo_and_redo(&self, document: DocumentId) -> (Option<Step>, Option<Step>) {
        let Self::Here(viewer) = self;
        viewer.undo_and_redo(document)
    }

    /// The place of one line of [`Self::past`], to be read for a small picture of it
    /// ([`Viewer::step_place`]).
    pub fn step_place(&mut self, document: DocumentId, at: Moment) -> StepPlace {
        let Self::Here(viewer) = self;
        viewer.step_place(document, at)
    }

    /// The first page of `document` as its file has it, to be read for a small picture that is kept
    /// ([`Viewer::first_page_of`]).
    #[must_use]
    pub fn first_page_of(&self, document: DocumentId) -> Option<StepPlaceReader> {
        let Self::Here(viewer) = self;
        viewer.first_page_of(document)
    }

    /// How many pages were put into `document` since it opened ([`Viewer::pages_put_in`]).
    #[must_use]
    pub fn pages_put_in(&self, document: DocumentId) -> usize {
        let Self::Here(viewer) = self;
        viewer.pages_put_in(document)
    }

    /// The marks for removal in `document` as they stand ([`Viewer::marks`]).
    pub fn marks(&mut self, document: DocumentId) -> Marks {
        let Self::Here(viewer) = self;
        viewer.marks(document)
    }

    /// Every page of `document` with such a mark on it ([`Viewer::marked_pages`]).
    ///
    /// # Errors
    ///
    /// [`NotYet`] where the viewer has not said, which is not that nothing is marked.
    pub fn marked_pages(&self, document: DocumentId) -> Result<Vec<MarkedPage>, NotYet> {
        let Self::Here(viewer) = self;
        #[cfg(any(test, feature = "unheard"))]
        if crate::unheard::is(crate::unheard::Asked::MarkedPages) {
            return Err(NotYet);
        }
        Ok(viewer.marked_pages(document))
    }

    /// What reads the comments of the document in front on a thread of the window's
    /// ([`Viewer::comments`]).
    #[must_use]
    pub fn comments(&self) -> Option<CommentsReader> {
        let Self::Here(viewer) = self;
        viewer.comments()
    }

    /// What reads the words of its every page on a thread of the window's ([`Viewer::words`]).
    #[must_use]
    pub fn words(&self) -> Option<WordsReader> {
        let Self::Here(viewer) = self;
        viewer.words()
    }

    /// A number that is another one whenever a page of `document` may read otherwise
    /// ([`Viewer::words_count`]).
    #[must_use]
    pub fn words_count(&self, document: DocumentId) -> u64 {
        let Self::Here(viewer) = self;
        viewer.words_count(document)
    }

    /// Reads the words looked for as `matching` says, from now on ([`Viewer::match_as`]).
    pub fn match_as(&mut self, matching: Matching) {
        let Self::Here(viewer) = self;
        viewer.match_as(matching);
    }

    /// What [`Self::match_as`] was last given ([`Viewer::matching`]).
    #[must_use]
    pub fn matching(&self) -> Matching {
        let Self::Here(viewer) = self;
        viewer.matching()
    }

    /// The one page and the range of its readback that are selected in `document`
    /// ([`Viewer::selected_words`]).
    #[must_use]
    pub fn selected_words(&self, document: DocumentId) -> Option<(usize, (usize, usize))> {
        let Self::Here(viewer) = self;
        viewer.selected_words(document)
    }
}
