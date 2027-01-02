//! Which document is in front, where it stands, and the file it is of.

use pdf_syntax::FileBytes;
#[cfg(doc)]
use viewer_core::Viewer;
use viewer_core::{DocumentId, InFront, Listed, PlaceInTheFile, ReadbackCache};

use crate::{Arrived, PagePart, Seat};

impl Seat {
    /// The document in front and the file it is of ([`Viewer::in_front`]).
    #[must_use]
    pub fn in_front(&self) -> Option<InFront> {
        match self {
            Self::Here(viewer) => viewer.in_front(),
            Self::Confined(across) => across.in_front(),
        }
    }

    /// `document` and the file that stands under its name now ([`Viewer::stands_in`]).
    #[must_use]
    pub fn stands_in(&self, document: DocumentId) -> Option<InFront> {
        match self {
            Self::Here(viewer) => viewer.stands_in(document),
            Self::Confined(across) => across.stands_in(document),
        }
    }

    /// The document that was in front as the last one to open took its place ([`Viewer::opened_over`]).
    #[must_use]
    pub fn opened_over(&self) -> Option<DocumentId> {
        match self {
            Self::Here(viewer) => viewer.opened_over(),
            Self::Confined(across) => across.opened_over(),
        }
    }

    /// The page of `document` that shows, from zero, and how many it has ([`Viewer::page_of`]).
    #[must_use]
    pub fn page_of(&self, document: DocumentId) -> Option<(usize, usize)> {
        match self {
            Self::Here(viewer) => viewer.page_of(document),
            Self::Confined(across) => across.page_of(document),
        }
    }

    /// Whether an edit of `document` was sent that the viewer has not answered, so that [`Event::Dirty`]
    /// may be on its way: a window that is to be closed asks about the work all the same. Never of a viewer
    /// in this process.
    ///
    /// [`Event::Dirty`]: viewer_core::Event::Dirty
    #[must_use]
    pub fn changes_are_owed(&self, document: DocumentId) -> bool {
        match self {
            Self::Here(_) => false,
            Self::Confined(across) => across.changes_are_owed(document),
        }
    }

    /// The pages of the document in front that are on the screen ([`Viewer::pages_in_sight`]).
    #[must_use]
    pub fn pages_in_sight(&self) -> Vec<usize> {
        match self {
            Self::Here(viewer) => viewer.pages_in_sight(),
            Self::Confined(across) => across.pages_in_sight(),
        }
    }

    /// Which part of `page` of the document in front its pixels are ([`Answer::Frame`](viewer_core::Answer::Frame)),
    /// where they are not the whole of it. They always are of a viewer in this process.
    #[must_use]
    pub fn part_of(&self, page: usize) -> Option<PagePart> {
        match self {
            Self::Here(_) => None,
            Self::Confined(across) => across.part_of(page),
        }
    }

    /// The pictures of pages of the document in front that came since this was last asked and that the
    /// window asked nobody for. None of a viewer in this process, which has every page drawn by its window.
    pub fn arrived(&mut self) -> Vec<Arrived<'_>> {
        match self {
            Self::Here(_) => Vec::new(),
            Self::Confined(across) => across.arrived(),
        }
    }

    /// The corners of `place` in device pixels of the viewport, where its page is on the screen
    /// ([`Viewer::shown_at`]).
    #[must_use]
    pub fn shown_at(&self, place: PlaceInTheFile) -> Option<[f32; 8]> {
        match self {
            Self::Here(viewer) => viewer.shown_at(place),
            Self::Confined(across) => across.shown_at(place),
        }
    }

    /// How many things the pages on the screen are drawn without, and on how many of them
    /// ([`Viewer::undrawn`]).
    #[must_use]
    pub fn undrawn(&self) -> (usize, usize) {
        match self {
            Self::Here(viewer) => viewer.undrawn(),
            Self::Confined(across) => across
                .front_standing()
                .map_or((0, 0), |standing| standing.undrawn),
        }
    }

    /// The file `document` was opened from ([`Viewer::file_of`]).
    #[must_use]
    pub fn file_of(&self, document: DocumentId) -> Option<FileBytes> {
        match self {
            Self::Here(viewer) => viewer.file_of(document),
            Self::Confined(across) => across.file_of(document),
        }
    }

    /// The two strings of `document`'s file identifier, ISO 32000-2 §14.4 ([`Viewer::identifier_of`]).
    #[must_use]
    pub fn identifier_of(&self, document: DocumentId) -> Option<[Vec<u8>; 2]> {
        match self {
            Self::Here(viewer) => viewer.identifier_of(document),
            Self::Confined(across) => across.about(document)?.identifier.clone(),
        }
    }

    /// The bytes of `document` where it is shown as it once was ([`Viewer::as_it_was`]).
    #[must_use]
    pub fn as_it_was(&self, document: DocumentId) -> Option<FileBytes> {
        match self {
            Self::Here(viewer) => viewer.as_it_was(document),
            Self::Confined(across) => across
                .file_of(document)
                .filter(|_| across.looks_as_signed()),
        }
    }

    /// The file `document` was opened from, where it is to be compared with what was signed
    /// ([`Viewer::file_to_compare`]).
    #[must_use]
    pub fn file_to_compare(&self, document: DocumentId) -> Option<FileBytes> {
        match self {
            Self::Here(viewer) => viewer.file_to_compare(document),
            Self::Confined(across) => across.file_to_compare(document),
        }
    }

    /// Whether the document in front is shown as somebody signed it ([`Viewer::looks_as_signed`]).
    #[must_use]
    pub fn looks_as_signed(&self) -> bool {
        match self {
            Self::Here(viewer) => viewer.looks_as_signed(),
            Self::Confined(across) => across.looks_as_signed(),
        }
    }

    /// In how many states the file of `document` was saved ([`Viewer::states_of`]).
    #[must_use]
    pub fn states_of(&self, document: DocumentId) -> usize {
        match self {
            Self::Here(viewer) => viewer.states_of(document),
            Self::Confined(across) => across
                .standing(document)
                .map_or(0, |standing| standing.states),
        }
    }

    /// Those states and what each save did ([`Viewer::earlier_states`]).
    #[must_use]
    pub fn earlier_states(&self, document: DocumentId) -> Listed {
        match self {
            Self::Here(viewer) => viewer.earlier_states(document),
            Self::Confined(across) => across.earlier_states(document),
        }
    }

    /// What `document`'s readback cache is holding ([`Viewer::readback_cache`]).
    #[must_use]
    pub fn readback_cache(&self, document: DocumentId) -> Option<ReadbackCache> {
        match self {
            Self::Here(viewer) => viewer.readback_cache(document),
            Self::Confined(_) => None,
        }
    }
}
