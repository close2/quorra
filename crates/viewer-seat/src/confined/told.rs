//! What a viewer in this process answers by a method and never refuses, answered of one in a worker: by
//! what it said last, which is of the state the window shows. Before it has said anything the answer is
//! that there is nothing, and the window asks again when it has heard.

use pdf_model::restriction::Operation;
use pdf_signature::revocation::wanted::Wanted;
use pdf_syntax::{FileBytes, ObjectId};
use viewer_confined::{About, Answered, Method, Past, Standing, Under};
use viewer_core::{
    CommentsReader, DocumentId, Holding, Listed, PagesReader, PictureOf, PlaceInTheFile,
    SignatureMark, StepPlaceReader, WordsReader,
};

use super::Across;
use crate::NotYet;

impl Across {
    /// The counts and the yes and no of `document`.
    pub(crate) fn standing(&self, document: DocumentId) -> Option<&Standing> {
        match self.of(document, &Method::Standing(document))? {
            Answered::Standing(standing) => Some(standing),
            _ => None,
        }
    }

    /// The same of the document in front.
    pub(crate) fn front_standing(&self) -> Option<&Standing> {
        self.standing(self.front?)
    }

    /// [`Seat::pages_put_in`](crate::Seat::pages_put_in).
    pub(crate) fn pages_put_in(&self, document: DocumentId) -> Option<usize> {
        self.documents.get(&document)?.pages_put_in()
    }

    /// [`Seat::pages_as_saved`](crate::Seat::pages_as_saved).
    pub(crate) fn pages_as_saved(&self, document: DocumentId) -> Option<usize> {
        self.documents.get(&document)?.pages_as_saved
    }

    /// What there is to tell about `document`.
    pub(crate) fn about(&self, document: DocumentId) -> Option<&About> {
        match self.of(document, &Method::About(document))? {
            Answered::About(about) => Some(about),
            _ => None,
        }
    }

    /// The same of the document in front.
    pub(crate) fn front_about(&self) -> Option<&About> {
        self.about(self.front?)
    }

    /// What was done to `document`, and the count of that list.
    pub(crate) fn past(&self, document: DocumentId) -> Option<&Past> {
        match self.of(document, &Method::Past(document))? {
            Answered::Past(past) => Some(past),
            _ => None,
        }
    }

    /// [`Seat::revocation_wanted`](crate::Seat::revocation_wanted).
    pub(crate) fn revocation_wanted(&self, document: DocumentId) -> &[Wanted] {
        self.about(document)
            .map_or(&[], |about| about.revocation_wanted.as_slice())
    }

    /// [`Seat::file_to_compare`](crate::Seat::file_to_compare): the worker says whether, and the file is
    /// here.
    pub(crate) fn file_to_compare(&self, document: DocumentId) -> Option<FileBytes> {
        self.standing(document)
            .filter(|standing| standing.is_comparable)?;
        self.file_of(document)
    }

    /// [`Seat::earlier_states`](crate::Seat::earlier_states).
    pub(crate) fn earlier_states(&self, document: DocumentId) -> Listed {
        match self.of(document, &Method::EarlierStates(document)) {
            Some(Answered::EarlierStates(listed)) => Listed::clone(listed),
            _ => Listed::default(),
        }
    }

    /// [`Seat::page_names`](crate::Seat::page_names).
    pub(crate) fn page_names(&self, document: DocumentId) -> Result<Vec<String>, NotYet> {
        let one = self.documents.get(&document).ok_or(NotYet)?;
        match one.ask_by_method(&Method::PageNames(document))? {
            Answered::PageNames(names) => Ok(names.to_vec()),
            _ => Err(NotYet),
        }
    }

    /// [`Seat::shown_at`](crate::Seat::shown_at).
    pub(crate) fn shown_at(&self, place: PlaceInTheFile) -> Option<[f32; 8]> {
        match self.of(self.front?, &Method::ShownAt(place))? {
            Answered::ShownAt(corners) => *corners,
            _ => None,
        }
    }

    /// [`Seat::signature_marks`](crate::Seat::signature_marks).
    pub(crate) fn signature_marks(&self) -> Vec<SignatureMark> {
        match self
            .front
            .and_then(|front| self.of(front, &Method::SignatureMarks))
        {
            Some(Answered::SignatureMarks(marks)) => marks.to_vec(),
            _ => Vec::new(),
        }
    }

    /// [`Seat::refuses`](crate::Seat::refuses).
    pub(crate) fn refuses(&self, operation: Operation, annotation: Option<ObjectId>) -> bool {
        let method = Method::Refuses(operation, annotation);
        matches!(
            self.front.and_then(|front| self.of(front, &method)),
            Some(Answered::Refuses(true))
        )
    }

    /// What a press at `holding` would meet.
    pub(crate) fn under(&self, holding: Holding) -> Option<&Under> {
        match self.of(self.front?, &Method::Under(holding))? {
            Answered::Under(under) => Some(under),
            _ => None,
        }
    }

    /// [`Seat::note_says`](crate::Seat::note_says).
    pub(crate) fn note_says(&self, note: ObjectId) -> Option<String> {
        match self.of(self.front?, &Method::NoteSays(note))? {
            Answered::NoteSays(text) => text.clone(),
            _ => None,
        }
    }

    /// [`Seat::words`](crate::Seat::words), once the worker has said of which state it reads them.
    pub(crate) fn words(&self) -> Option<WordsReader> {
        let count = self.front_standing()?.words_count;
        let one = self.shown()?;
        let (_, pages) = one.page()?;
        Some(WordsReader::elsewhere(one.reads_there(), pages, count))
    }

    /// [`Seat::comments`](crate::Seat::comments), likewise.
    pub(crate) fn comments(&self) -> Option<CommentsReader> {
        let count = self.past(self.front?)?.count;
        let one = self.shown()?;
        let (_, pages) = one.page()?;
        Some(CommentsReader::elsewhere(one.reads_there(), pages, count))
    }

    /// What reads the page `what` is of.
    pub(crate) fn picture(&self, document: DocumentId, what: PictureOf) -> Option<StepPlaceReader> {
        let there = self.documents.get(&document)?.reads_there();
        Some(StepPlaceReader::elsewhere(there, what))
    }

    /// [`Seat::pages_reader`](crate::Seat::pages_reader), once the worker has said how many pages there are.
    pub(crate) fn pages_reader(&self, document: DocumentId) -> Option<PagesReader> {
        let one = self.documents.get(&document)?;
        let (_, pages) = one.page()?;
        Some(PagesReader::elsewhere(one.reads_there(), document, pages))
    }

    /// The last answer of the worker of `document` to `method`.
    fn of(&self, document: DocumentId, method: &Method) -> Option<&Answered> {
        self.documents.get(&document)?.by_method(method)
    }
}
