//! What a person may do, has done and may take back, and what is looked for and marked.

use pdf_model::restriction::Operation;
use pdf_model::view::{QualifiedName, ShownValue};
use pdf_syntax::ObjectId;
#[cfg(doc)]
use viewer_core::Viewer;
use viewer_core::{
    Allowed, Answer, CommentsReader, DocumentId, Holding, MarkedPage, Marks, Matching, Moment,
    PagesReader, PastEntry, PictureOf, Query, RestrictionOverride, Step, StepPlace,
    StepPlaceReader, WordsReader,
};

use crate::{NotYet, Seat};

impl Seat {
    /// Whether the reader's level refuses `operation`, on `annotation` where one is named
    /// ([`Viewer::refuses`]).
    #[must_use]
    pub fn refuses(&self, operation: Operation, annotation: Option<ObjectId>) -> bool {
        match self {
            Self::Here(viewer) => viewer.refuses(operation, annotation),
            Self::Confined(across) => across.refuses(operation, annotation),
        }
    }

    /// What the document in front says against `operation`, and what the reader's level makes of it
    /// ([`Viewer::allowed`]).
    ///
    /// # Errors
    ///
    /// [`NotYet`] where the viewer has not said, which is not that nothing is said against it.
    pub fn allowed(&self, operation: Operation) -> Result<Allowed, NotYet> {
        match self {
            Self::Here(viewer) => {
                #[cfg(any(test, feature = "unheard"))]
                if crate::unheard::is(crate::unheard::Asked::Allowed) {
                    return Err(NotYet);
                }
                Ok(viewer.allowed(operation))
            }
            Self::Confined(across) => across.allowed(operation),
        }
    }

    /// What page `page` of the print that was granted would leave out, as
    /// [`viewer_core::PrintPage::losses`] words it; nothing where there is no such page or no print.
    ///
    /// Asked of every page of a job before its first is drawn. Of a viewer in a worker the pages are read
    /// one by one as they are asked for, and **only this is held of each**: the marks a page is drawn
    /// from are asked for again as its turn comes, with [`Self::ask`], which answers [`NotYet`] until
    /// they are there (ADR 11595).
    ///
    /// # Errors
    ///
    /// [`NotYet`] where the viewer has not said, which is not that nothing is left out.
    pub fn print_losses(&self, page: usize) -> Result<Vec<String>, NotYet> {
        match self {
            Self::Here(_) => Ok(match self.ask(Query::PrintPage(page))? {
                Answer::PrintPage(printed) => printed.losses(),
                _ => Vec::new(),
            }),
            Self::Confined(across) => across.print_losses(page),
        }
    }

    /// What the document in front departs from the window's levels in ([`Viewer::departures`]).
    #[must_use]
    pub fn departures(&self) -> RestrictionOverride {
        match self {
            Self::Here(viewer) => viewer.departures(),
            Self::Confined(across) => across.departures(),
        }
    }

    /// The link a press at `holding` would follow, or the annotation itself where it is one
    /// ([`Viewer::link`]).
    #[must_use]
    pub fn link(&self, holding: Holding) -> Option<ObjectId> {
        match self {
            Self::Here(viewer) => viewer.link(holding),
            Self::Confined(across) => across.under(holding)?.link,
        }
    }

    /// The address `link` leads to ([`Viewer::address_of`]).
    #[must_use]
    pub fn address_of(&self, link: ObjectId) -> Option<String> {
        match self {
            Self::Here(viewer) => viewer.address_of(link),
            Self::Confined(across) => across.under(Holding::Object(link))?.address.clone(),
        }
    }

    /// What the field of that name holds, on whichever page it is ([`Viewer::field_holds`]).
    #[must_use]
    pub fn field_holds(&self, field: &QualifiedName) -> Option<ShownValue> {
        match self {
            Self::Here(viewer) => viewer.field_holds(field),
            Self::Confined(across) => across.field_holds(field),
        }
    }

    /// What the text note says ([`Viewer::note_says`]).
    #[must_use]
    pub fn note_says(&self, note: ObjectId) -> Option<String> {
        match self {
            Self::Here(viewer) => viewer.note_says(note),
            Self::Confined(across) => across.note_says(note),
        }
    }

    /// Everything done to `document`, the newest first ([`Viewer::past`]).
    #[must_use]
    pub fn past(&self, document: DocumentId) -> Vec<PastEntry> {
        match self {
            Self::Here(viewer) => viewer.past(document),
            Self::Confined(across) => across
                .past(document)
                .map_or_else(Vec::new, |past| past.entries.clone()),
        }
    }

    /// A number that is another one whenever [`Self::past`] may answer another list, and 0 while nothing was
    /// done ([`Viewer::past_count`]).
    #[must_use]
    pub fn past_count(&self, document: DocumentId) -> u64 {
        match self {
            Self::Here(viewer) => viewer.past_count(document),
            Self::Confined(across) => across.past(document).map_or(0, |past| past.count),
        }
    }

    /// What an undo would take back in `document` now, and what a redo would do again
    /// ([`Viewer::undo_and_redo`]): of a viewer in a worker as it was last heard, which is the state the
    /// window shows, and nothing until it was.
    #[must_use]
    pub fn undo_and_redo(&self, document: DocumentId) -> (Option<Step>, Option<Step>) {
        match self {
            Self::Here(viewer) => viewer.undo_and_redo(document),
            Self::Confined(across) => across.undo_and_redo(document),
        }
    }

    /// The place of one line of [`Self::past`], to be read for a small picture of it
    /// ([`Viewer::step_place`]).
    pub fn step_place(&mut self, document: DocumentId, at: Moment) -> StepPlace {
        match self {
            Self::Here(viewer) => viewer.step_place(document, at),
            Self::Confined(across) => across
                .picture(document, PictureOf::Step(document, at))
                .map_or(StepPlace::Nowhere, |reader| StepPlace::At(Box::new(reader))),
        }
    }

    /// The first page of `document` as its file has it, to be read for a small picture that is kept
    /// ([`Viewer::first_page_of`]).
    #[must_use]
    pub fn first_page_of(&self, document: DocumentId) -> Option<StepPlaceReader> {
        match self {
            Self::Here(viewer) => viewer.first_page_of(document),
            Self::Confined(across) => across.picture(document, PictureOf::FirstPage(document)),
        }
    }

    /// What reads the pages of `document` as they stand ([`Viewer::pages_reader`]).
    #[must_use]
    pub fn pages_reader(&self, document: DocumentId) -> Option<PagesReader> {
        match self {
            Self::Here(viewer) => viewer.pages_reader(document),
            Self::Confined(across) => across.pages_reader(document),
        }
    }

    /// What `document` calls its pages, in the order they stand in ([`Viewer::page_names`]).
    ///
    /// # Errors
    ///
    /// [`NotYet`] where the viewer has not said how they are called since something was last done.
    pub fn page_names(&self, document: DocumentId) -> Result<Vec<String>, NotYet> {
        match self {
            Self::Here(viewer) => Ok(viewer.page_names(document)),
            Self::Confined(across) => across.page_names(document),
        }
    }

    /// A number that changes as the pages of `document` do ([`Viewer::pages_put_in`]): `None` where the
    /// viewer has not said it since the pages last moved, so that nobody takes the order that was for the
    /// one that is, and where the document is not open.
    #[must_use]
    pub fn pages_put_in(&self, document: DocumentId) -> Option<usize> {
        match self {
            Self::Here(viewer) => viewer
                .page_of(document)
                .map(|_| viewer.pages_put_in(document)),
            Self::Confined(across) => across.pages_put_in(document),
        }
    }

    /// [`Self::pages_put_in`] of the last file that was made of `document` to be saved: what a person did to
    /// the pages since is not in that file, and may be heard of with it.
    #[must_use]
    pub fn pages_as_saved(&self, document: DocumentId) -> Option<usize> {
        match self {
            Self::Here(viewer) => Some(viewer.pages_put_in(document)),
            Self::Confined(across) => across.pages_as_saved(document),
        }
    }

    /// The marks for removal in `document` as they stand ([`Viewer::marks`]).
    pub fn marks(&mut self, document: DocumentId) -> Marks {
        match self {
            Self::Here(viewer) => viewer.marks(document),
            Self::Confined(across) => across
                .standing(document)
                .map_or_else(Marks::default, |standing| standing.marks),
        }
    }

    /// Every page of `document` with such a mark on it ([`Viewer::marked_pages`]).
    ///
    /// # Errors
    ///
    /// [`NotYet`] where the viewer has not said, which is not that nothing is marked.
    pub fn marked_pages(&self, document: DocumentId) -> Result<Vec<MarkedPage>, NotYet> {
        match self {
            Self::Here(viewer) => {
                #[cfg(any(test, feature = "unheard"))]
                if crate::unheard::is(crate::unheard::Asked::MarkedPages) {
                    return Err(NotYet);
                }
                Ok(viewer.marked_pages(document))
            }
            Self::Confined(across) => across.marked_pages(document),
        }
    }

    /// What reads the comments of the document in front on a thread of the window's
    /// ([`Viewer::comments`]).
    #[must_use]
    pub fn comments(&self) -> Option<CommentsReader> {
        match self {
            Self::Here(viewer) => viewer.comments(),
            Self::Confined(across) => across.comments(),
        }
    }

    /// What reads the words of its every page on a thread of the window's ([`Viewer::words`]).
    #[must_use]
    pub fn words(&self) -> Option<WordsReader> {
        match self {
            Self::Here(viewer) => viewer.words(),
            Self::Confined(across) => across.words(),
        }
    }

    /// A number that is another one whenever a page of `document` may read otherwise
    /// ([`Viewer::words_count`]).
    #[must_use]
    pub fn words_count(&self, document: DocumentId) -> u64 {
        match self {
            Self::Here(viewer) => viewer.words_count(document),
            Self::Confined(across) => across
                .standing(document)
                .map_or(0, |standing| standing.words_count),
        }
    }

    /// Reads the words looked for as `matching` says, from now on ([`Viewer::match_as`]).
    pub fn match_as(&mut self, matching: Matching) {
        match self {
            Self::Here(viewer) => viewer.match_as(matching),
            Self::Confined(across) => across.match_as(matching),
        }
    }

    /// What [`Self::match_as`] was last given ([`Viewer::matching`]).
    #[must_use]
    pub fn matching(&self) -> Matching {
        match self {
            Self::Here(viewer) => viewer.matching(),
            Self::Confined(across) => across.matching(),
        }
    }

    /// The one page and the range of its readback that are selected in `document`
    /// ([`Viewer::selected_words`]).
    #[must_use]
    pub fn selected_words(&self, document: DocumentId) -> Option<(usize, (usize, usize))> {
        match self {
            Self::Here(viewer) => viewer.selected_words(document),
            Self::Confined(across) => across.standing(document)?.selected_words,
        }
    }
}
