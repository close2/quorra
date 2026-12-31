//! Which document is in front, where it stands, and the file it is of.

use pdf_syntax::FileBytes;
#[cfg(doc)]
use viewer_core::Viewer;
use viewer_core::{DocumentId, InFront, Listed, PlaceInTheFile, ReadbackCache};

use crate::Seat;

impl Seat {
    /// The document in front and the file it is of ([`Viewer::in_front`]).
    #[must_use]
    pub fn in_front(&self) -> Option<InFront> {
        let Self::Here(viewer) = self;
        viewer.in_front()
    }

    /// `document` and the file that stands under its name now ([`Viewer::stands_in`]).
    #[must_use]
    pub fn stands_in(&self, document: DocumentId) -> Option<InFront> {
        let Self::Here(viewer) = self;
        viewer.stands_in(document)
    }

    /// The document that was in front as the last one to open took its place ([`Viewer::opened_over`]).
    #[must_use]
    pub fn opened_over(&self) -> Option<DocumentId> {
        let Self::Here(viewer) = self;
        viewer.opened_over()
    }

    /// The page of `document` that shows, from zero, and how many it has ([`Viewer::page_of`]).
    #[must_use]
    pub fn page_of(&self, document: DocumentId) -> Option<(usize, usize)> {
        let Self::Here(viewer) = self;
        viewer.page_of(document)
    }

    /// The pages of the document in front that are on the screen ([`Viewer::pages_in_sight`]).
    #[must_use]
    pub fn pages_in_sight(&self) -> Vec<usize> {
        let Self::Here(viewer) = self;
        viewer.pages_in_sight()
    }

    /// The corners of `place` in device pixels of the viewport, where its page is on the screen
    /// ([`Viewer::shown_at`]).
    #[must_use]
    pub fn shown_at(&self, place: PlaceInTheFile) -> Option<[f32; 8]> {
        let Self::Here(viewer) = self;
        viewer.shown_at(place)
    }

    /// How many things the pages on the screen are drawn without, and on how many of them
    /// ([`Viewer::undrawn`]).
    #[must_use]
    pub fn undrawn(&self) -> (usize, usize) {
        let Self::Here(viewer) = self;
        viewer.undrawn()
    }

    /// The file `document` was opened from ([`Viewer::file_of`]).
    #[must_use]
    pub fn file_of(&self, document: DocumentId) -> Option<FileBytes> {
        let Self::Here(viewer) = self;
        viewer.file_of(document)
    }

    /// The two strings of `document`'s file identifier, ISO 32000-2 §14.4 ([`Viewer::identifier_of`]).
    #[must_use]
    pub fn identifier_of(&self, document: DocumentId) -> Option<[Vec<u8>; 2]> {
        let Self::Here(viewer) = self;
        viewer.identifier_of(document)
    }

    /// The bytes of `document` where it is shown as it once was ([`Viewer::as_it_was`]).
    #[must_use]
    pub fn as_it_was(&self, document: DocumentId) -> Option<FileBytes> {
        let Self::Here(viewer) = self;
        viewer.as_it_was(document)
    }

    /// The file `document` was opened from, where it is to be compared with what was signed
    /// ([`Viewer::file_to_compare`]).
    #[must_use]
    pub fn file_to_compare(&self, document: DocumentId) -> Option<FileBytes> {
        let Self::Here(viewer) = self;
        viewer.file_to_compare(document)
    }

    /// Whether the document in front is shown as somebody signed it ([`Viewer::looks_as_signed`]).
    #[must_use]
    pub fn looks_as_signed(&self) -> bool {
        let Self::Here(viewer) = self;
        viewer.looks_as_signed()
    }

    /// In how many states the file of `document` was saved ([`Viewer::states_of`]).
    #[must_use]
    pub fn states_of(&self, document: DocumentId) -> usize {
        let Self::Here(viewer) = self;
        viewer.states_of(document)
    }

    /// Those states and what each save did ([`Viewer::earlier_states`]).
    #[must_use]
    pub fn earlier_states(&self, document: DocumentId) -> Listed {
        let Self::Here(viewer) = self;
        viewer.earlier_states(document)
    }

    /// What `document`'s readback cache is holding ([`Viewer::readback_cache`]).
    #[must_use]
    pub fn readback_cache(&self, document: DocumentId) -> Option<ReadbackCache> {
        let Self::Here(viewer) = self;
        viewer.readback_cache(document)
    }
}
