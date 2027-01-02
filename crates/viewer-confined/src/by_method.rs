//! What a window decides on and [`viewer_core::Viewer`] answers by a method rather than as a
//! [`viewer_core::Query`], asked across the boundary: beside a command, as a question is, or by itself.
//!
//! The first three have a frame of their own ([`crate::Confined::undo_and_redo`] is the first of them, ADR
//! 11283), the others share one. Here all have one way of going down behind a command, so that a menu's
//! *Undo* costs a typed letter no second wait (ADR 11597).
//!
//! **What a window asks after every command crosses when it has changed** (ADR 11639). The list of what was
//! done and the report on the signatures are long, and after most commands they are what they were. So
//! the question says which answer this side holds, and the worker says that it still stands.

use std::hash::Hasher;
use std::sync::Arc;

use pdf_model::restriction::Operation;
use pdf_signature::revocation::wanted::Wanted;
use pdf_syntax::ObjectId;
use viewer_core::{
    Allowed, CommentsOfPage, DocumentId, Facts, Holding, Listed, MarkedPage, Marks, Matching,
    PageWords, PastEntry, PictureOf, Place, PlaceInTheFile, ReadPlace, SignatureMark, SignedBy,
    Told,
};

use crate::{Confined, ConfinedError, ProtocolError, Steps, protocol, refusal};

/// What is asked.
#[derive(Debug, Clone, PartialEq)]
pub enum Method {
    /// What an undo would take back and a redo do again ([`viewer_core::Viewer::undo_and_redo`]).
    UndoAndRedo(DocumentId),
    /// What the document in front says against an operation, and what the reader's level makes of it
    /// ([`viewer_core::Viewer::allowed`]).
    Allowed(Operation),
    /// Every page with a mark for removal on it ([`viewer_core::Viewer::marked_pages`]), which reads each
    /// page's list of annotations.
    MarkedPages(DocumentId),
    /// The counts and the yes and no a window looks at after each command ([`Standing`]).
    Standing(DocumentId),
    /// What there is to tell a person about the document ([`About`]).
    About(DocumentId),
    /// Everything done to it, with the count that names the list ([`viewer_core::Viewer::past`]).
    Past(DocumentId),
    /// The states its file was saved in ([`viewer_core::Viewer::earlier_states`]).
    EarlierStates(DocumentId),
    /// What it calls its pages ([`viewer_core::Viewer::page_names`]).
    PageNames(DocumentId),
    /// Where a place of the file is on the screen ([`viewer_core::Viewer::shown_at`]).
    ShownAt(PlaceInTheFile),
    /// Where the signatures stand ([`viewer_core::Viewer::signature_marks`]).
    SignatureMarks,
    /// Whether the reader's level refuses an operation, on an annotation where one is named
    /// ([`viewer_core::Viewer::refuses`]).
    Refuses(Operation, Option<ObjectId>),
    /// The link and the signature at a place ([`Under`]).
    Under(Holding),
    /// What a text note says ([`viewer_core::Viewer::note_says`]).
    NoteSays(ObjectId),
    /// Has the words looked for read so from now on ([`viewer_core::Viewer::match_as`]).
    MatchAs(Matching),
    /// The words of a page of the document in front ([`viewer_core::WordsReader::read`]).
    Words(usize),
    /// The places of a word on one ([`viewer_core::WordsReader::places`]).
    Places {
        /// Which page, zero-based.
        page: usize,
        /// The word.
        needle: Arc<str>,
        /// How it is looked for.
        matching: Matching,
    },
    /// The comments of one ([`viewer_core::CommentsReader::read`]).
    Comments(usize),
    /// The page a small picture is of ([`viewer_core::StepPlaceReader::read`]).
    Picture(PictureOf),
}

/// What was answered, each to its own [`Method`]. What is long is shared, so that whoever keeps one
/// keeps no second.
#[derive(Debug, Clone)]
pub enum Answered {
    /// To [`Method::UndoAndRedo`].
    UndoAndRedo(Box<Steps>),
    /// To [`Method::Allowed`].
    Allowed(Allowed),
    /// To [`Method::MarkedPages`].
    MarkedPages(Vec<MarkedPage>),
    /// To [`Method::Standing`].
    Standing(Arc<Standing>),
    /// To [`Method::About`].
    About(Arc<About>),
    /// To [`Method::Past`].
    Past(Arc<Past>),
    /// To [`Method::EarlierStates`].
    EarlierStates(Arc<Listed>),
    /// To [`Method::PageNames`].
    PageNames(Arc<[String]>),
    /// To [`Method::ShownAt`].
    ShownAt(Option<[f32; 8]>),
    /// To [`Method::SignatureMarks`].
    SignatureMarks(Arc<[SignatureMark]>),
    /// To [`Method::Refuses`].
    Refuses(bool),
    /// To [`Method::Under`].
    Under(Under),
    /// To [`Method::NoteSays`].
    NoteSays(Option<String>),
    /// To [`Method::MatchAs`].
    MatchesSo,
    /// To [`Method::Words`]; `None` where there is no such page.
    Words(Option<PageWords>),
    /// To [`Method::Places`], likewise.
    Places(Option<Vec<Place>>),
    /// To [`Method::Comments`], likewise.
    Comments(Option<CommentsOfPage>),
    /// To [`Method::Picture`]; `None` where there is nothing to be seen.
    Picture(Option<Arc<ReadPlace>>),
    /// To one of the last four: the page is being read on a thread of the worker's, and is asked for
    /// again.
    Later,
}

/// The counts and the yes and no [`viewer_core::Viewer`] answers by a method each, in one answer: what
/// they say of each other holds of one moment.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is the answer of one method of the viewer's, and none is a state of another"
)]
pub struct Standing {
    /// [`viewer_core::Viewer::past_count`].
    pub past_count: u64,
    /// [`viewer_core::Viewer::words_count`].
    pub words_count: u64,
    /// [`viewer_core::Viewer::information_count`].
    pub information_count: u64,
    /// [`viewer_core::Viewer::pages_put_in`].
    pub pages_put_in: usize,
    /// [`viewer_core::Viewer::states_of`].
    pub states: usize,
    /// [`viewer_core::Viewer::report_is_made`].
    pub report_is_made: bool,
    /// [`viewer_core::Viewer::report_waits`].
    pub report_waits: bool,
    /// [`viewer_core::Viewer::checks_signatures`].
    pub checks_signatures: bool,
    /// [`viewer_core::Viewer::may_have_something_to_say`].
    pub may_have_something_to_say: bool,
    /// [`viewer_core::Viewer::holds_a_signature`].
    pub holds_a_signature: bool,
    /// [`viewer_core::Viewer::was_signed`].
    pub was_signed: bool,
    /// Whether [`viewer_core::Viewer::file_to_compare`] answers the file, which the window has.
    pub is_comparable: bool,
    /// [`viewer_core::Viewer::went_on_over_a_certification`].
    pub went_on_over_a_certification: bool,
    /// [`viewer_core::Viewer::selected_words`].
    pub selected_words: Option<(usize, (usize, usize))>,
    /// [`viewer_core::Viewer::undrawn`].
    pub undrawn: (usize, usize),
    /// [`viewer_core::Viewer::marks`].
    pub marks: Marks,
}

/// What [`viewer_core::Viewer`] has to tell a person about a document, in one answer.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct About {
    /// [`viewer_core::Viewer::facts`].
    pub facts: Option<Facts>,
    /// [`viewer_core::Viewer::report`].
    pub report: Option<Vec<Told>>,
    /// [`viewer_core::Viewer::signed`].
    pub signed: Vec<SignedBy>,
    /// [`viewer_core::Viewer::revocation_wanted`].
    pub revocation_wanted: Vec<Wanted>,
    /// [`viewer_core::Viewer::own_certificate`].
    pub own_certificate: Option<Vec<u8>>,
    /// [`viewer_core::Viewer::identifier_of`].
    pub identifier: Option<[Vec<u8>; 2]>,
    /// [`viewer_core::Viewer::reference_refusals`].
    pub reference_refusals: Vec<pdf_model::reference::Refusal>,
}

/// What was done to a document, the newest first, and the count that is another one where the list is.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Past {
    /// [`viewer_core::Viewer::past_count`].
    pub count: u64,
    /// [`viewer_core::Viewer::past`].
    pub entries: Vec<PastEntry>,
}

/// What a press at a place would meet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Under {
    /// [`viewer_core::Viewer::link`].
    pub link: Option<ObjectId>,
    /// Where that link leads, or the annotation itself where it is named
    /// ([`viewer_core::Viewer::address_of`]).
    pub address: Option<String>,
    /// [`viewer_core::Viewer::signature`].
    pub signature: Option<usize>,
}

/// How many bytes of answers are kept to be recognised again. A page's words are a few kilobytes, so this
/// is some thousands of pages; what is let go crosses once more where it is asked for.
const MOST_REMEMBERED: usize = 16 << 20;

/// The answers this side holds, by which the worker need not send one again.
#[derive(Debug, Default)]
pub(crate) struct Remembered {
    /// Each with its name and how many bytes it crossed in, the oldest first.
    answers: Vec<(Method, u64, usize, Answered)>,
}

impl Remembered {
    /// The name of the answer held to `method`, or 0.
    fn known(&self, method: &Method) -> u64 {
        self.find(method).map_or(0, |(_, name, _, _)| *name)
    }

    fn find(&self, method: &Method) -> Option<&(Method, u64, usize, Answered)> {
        if !is_remembered(method) {
            return None;
        }
        self.answers.iter().find(|(asked, ..)| asked == method)
    }

    fn keep(&mut self, method: &Method, bytes: &[u8], answer: &Answered) {
        if !is_remembered(method) || matches!(answer, Answered::Later) {
            return;
        }
        self.answers.retain(|(asked, ..)| asked != method);
        self.answers
            .push((method.clone(), name_of(bytes), bytes.len(), answer.clone()));
        let mut held: usize = self.answers.iter().map(|(_, _, bytes, _)| *bytes).sum();
        let mut over = 0_usize;
        for (_, _, bytes, _) in &self.answers {
            if held <= MOST_REMEMBERED {
                break;
            }
            held = held.saturating_sub(*bytes);
            over = over.saturating_add(1);
        }
        self.answers.drain(..over);
    }
}

/// Whether the answer to `method` is long and often the one before.
const fn is_remembered(method: &Method) -> bool {
    matches!(
        method,
        Method::About(_) | Method::Past(_) | Method::Words(_) | Method::Comments(_)
    )
}

/// What an answer that crossed as `bytes` is called, by both sides: they are one program in one build,
/// which the greeting makes sure of. Never 0, which is the name of none.
///
/// A name two answers shared would leave the window with the older of the two; a worker that a document
/// has taken over can say that in so many words, so nothing rests on the name being hard to forge.
pub(crate) fn name_of(bytes: &[u8]) -> u64 {
    let mut hasher = std::hash::DefaultHasher::new();
    hasher.write(bytes);
    hasher.finish().max(1)
}

impl Method {
    /// The frame it crosses in, and is answered in.
    pub(crate) const fn frame(&self) -> u8 {
        match self {
            Self::UndoAndRedo(_) => protocol::FRAME_STEPS,
            Self::Allowed(_) => protocol::FRAME_ALLOWED,
            Self::MarkedPages(_) => protocol::FRAME_MARKED_PAGES,
            _ => protocol::FRAME_METHOD,
        }
    }

    /// What that frame holds, where the answer called `known` is held.
    pub(crate) fn payload(&self, known: u64) -> Vec<u8> {
        match self {
            Self::UndoAndRedo(document) => protocol::encode_steps_of(*document),
            Self::Allowed(operation) => protocol::encode_allowed_of(*operation),
            Self::MarkedPages(document) => protocol::encode_marked_pages_of(*document),
            _ => protocol::encode_method(self, known),
        }
    }

    /// Its answer, read: `None` where it is the one that is held.
    fn read(&self, payload: &[u8]) -> Result<Option<Answered>, ProtocolError> {
        Ok(Some(match self {
            Self::UndoAndRedo(_) => {
                Answered::UndoAndRedo(Box::new(protocol::decode_steps(payload)?))
            }
            Self::Allowed(_) => Answered::Allowed(protocol::decode_allowed(payload)?),
            Self::MarkedPages(_) => Answered::MarkedPages(protocol::decode_marked_pages(payload)?),
            _ => return protocol::decode_answered(self, payload),
        }))
    }
}

impl Confined {
    /// Has `methods` go down behind the next command and the questions that do
    /// ([`Self::ask_behind`]), for [`Self::by_method`] to read their answers.
    pub fn ask_methods_behind(&mut self, methods: &[Method]) {
        self.methods_behind.clear();
        self.methods_behind.extend_from_slice(methods);
    }

    /// The frames that ask `methods`.
    pub(crate) fn frames_of(&self, methods: &[Method]) -> Vec<(u8, Vec<u8>)> {
        methods
            .iter()
            .map(|method| {
                (
                    method.frame(),
                    method.payload(self.remembered.known(method)),
                )
            })
            .collect()
    }

    /// The answer to `method`, which may be here already.
    ///
    /// # Errors
    ///
    /// See [`ConfinedError`].
    pub fn by_method(&mut self, method: &Method) -> Result<Answered, ConfinedError> {
        let frame = method.frame();
        let asked = method.payload(self.remembered.known(method));
        let (kind, payload) = match self.take_early(frame, &asked) {
            Some(answer) => answer,
            None => self.exchange(frame, &asked, None)?,
        };
        if kind == protocol::FRAME_REFUSAL {
            return Err(refusal(&payload));
        }
        if kind != frame {
            return Err(ConfinedError::UnrecognisedFrame);
        }
        match method.read(&payload)? {
            Some(answer) => {
                let bytes = protocol::body_of_answered(&payload);
                self.remembered.keep(method, bytes, &answer);
                Ok(answer)
            }
            // That it still stands is said of an answer that is held, or of none at all.
            None => self
                .remembered
                .find(method)
                .map(|(.., answer)| answer.clone())
                .ok_or(ConfinedError::UnrecognisedFrame),
        }
    }
}
