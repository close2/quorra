//! What a window decides on and [`viewer_core::Viewer`] answers by a method rather than as a
//! [`viewer_core::Query`], asked across the boundary: beside a command, as a question is, or by itself.
//!
//! Each has a frame of its own ([`crate::Confined::undo_and_redo`] is the first of them, ADR 11283). Here
//! they share one way of going down behind a command, so that a menu's *Undo* costs a typed letter no
//! second wait (ADR 11597).

use pdf_model::restriction::Operation;
use viewer_core::{Allowed, DocumentId, MarkedPage};

use crate::{Confined, ConfinedError, ProtocolError, Steps, protocol, refusal};

/// What is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// What an undo would take back and a redo do again ([`viewer_core::Viewer::undo_and_redo`]).
    UndoAndRedo(DocumentId),
    /// What the document in front says against an operation, and what the reader's level makes of it
    /// ([`viewer_core::Viewer::allowed`]).
    Allowed(Operation),
    /// Every page with a mark for removal on it ([`viewer_core::Viewer::marked_pages`]), which reads each
    /// page's list of annotations.
    MarkedPages(DocumentId),
}

/// What was answered, each to its own [`Method`].
#[derive(Debug, Clone, PartialEq)]
pub enum Answered {
    /// To [`Method::UndoAndRedo`].
    UndoAndRedo(Box<Steps>),
    /// To [`Method::Allowed`].
    Allowed(Allowed),
    /// To [`Method::MarkedPages`].
    MarkedPages(Vec<MarkedPage>),
}

impl Method {
    /// The frame it crosses in, and is answered in.
    pub(crate) const fn frame(self) -> u8 {
        match self {
            Self::UndoAndRedo(_) => protocol::FRAME_STEPS,
            Self::Allowed(_) => protocol::FRAME_ALLOWED,
            Self::MarkedPages(_) => protocol::FRAME_MARKED_PAGES,
        }
    }

    /// What that frame holds.
    pub(crate) fn payload(self) -> Vec<u8> {
        match self {
            Self::UndoAndRedo(document) => protocol::encode_steps_of(document),
            Self::Allowed(operation) => protocol::encode_allowed_of(operation),
            Self::MarkedPages(document) => protocol::encode_marked_pages_of(document),
        }
    }

    /// Its answer, read.
    fn read(self, payload: &[u8]) -> Result<Answered, ProtocolError> {
        Ok(match self {
            Self::UndoAndRedo(_) => {
                Answered::UndoAndRedo(Box::new(protocol::decode_steps(payload)?))
            }
            Self::Allowed(_) => Answered::Allowed(protocol::decode_allowed(payload)?),
            Self::MarkedPages(_) => Answered::MarkedPages(protocol::decode_marked_pages(payload)?),
        })
    }
}

impl Confined {
    /// Has `methods` go down behind the next command and the questions that do
    /// ([`Self::ask_behind`]), for [`Self::by_method`] to read their answers.
    pub fn ask_methods_behind(&mut self, methods: &[Method]) {
        self.methods_behind.clear();
        self.methods_behind.extend_from_slice(methods);
    }

    /// The answer to `method`, which may be here already.
    ///
    /// # Errors
    ///
    /// See [`ConfinedError`].
    pub fn by_method(&mut self, method: Method) -> Result<Answered, ConfinedError> {
        let (frame, asked) = (method.frame(), method.payload());
        let (kind, payload) = match self.take_early(frame, &asked) {
            Some(answer) => answer,
            None => self.exchange(frame, &asked, None)?,
        };
        if kind == frame {
            Ok(method.read(&payload)?)
        } else if kind == protocol::FRAME_REFUSAL {
            Err(refusal(&payload))
        } else {
            Err(ConfinedError::UnrecognisedFrame)
        }
    }
}
