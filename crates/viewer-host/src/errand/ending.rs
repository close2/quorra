//! The line at the end of an errand: what was written, how large it is, and what can be done with it
//! (ADR 11130, point 3).

use std::collections::HashMap;
use std::path::PathBuf;

use viewer_core::DocumentId;

use super::Errand;
use super::hands::Hands;
use crate::clean::Copying;
use crate::list_dialogue::{ListAnswer, ListAsked, ListRow, Role};
use crate::message_line::{Act, Reply, Saying};
use crate::saving::NAME_BYTES;
use crate::untrusted::said;

/// What the button says that opens what was written.
pub const OPEN: &str = "Open";

/// What the button says that shows it where it lies.
pub const SHOW_IN_FOLDER: &str = "Show in Folder";

/// What the button says that gives it to the program for mail.
pub const SEND: &str = "Send…";

/// What the button says that offers the next errand.
pub const NEXT: &str = "Next…";

/// What made a file, which says what makes sense after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Made {
    /// *Make Smaller…*.
    Smaller,
    /// *Make an Archive Copy…*.
    Archive,
    /// *Take Out What Is Marked…*.
    BlackedOut,
    /// A copy without its past, without signatures or without a password.
    Plain,
    /// A copy that opens with a password.
    Locked,
    /// A copy that certain people alone can open.
    ForPeople,
}

impl Made {
    /// What makes `copying`.
    #[must_use]
    pub const fn by(copying: &Copying) -> Self {
        match copying {
            Copying::Smaller => Self::Smaller,
            Copying::Archive(_) => Self::Archive,
            Copying::BlackedOut => Self::BlackedOut,
            Copying::Clean(_) | Copying::Unsigned | Copying::Unlocked => Self::Plain,
            Copying::Locked(_) => Self::Locked,
            Copying::For(_) => Self::ForPeople,
        }
    }

    /// The errands that make sense for the file, none of them one that would undo what was done: an
    /// archive file stays one only as it is, an archive file may have no password (ISO 19005-2 section 6.1.3),
    /// and a file for certain people opens here with nobody's key.
    #[must_use]
    pub const fn next(self) -> &'static [Errand] {
        match self {
            Self::Smaller => &[Errand::Archive, Errand::BlackOut],
            Self::BlackedOut => &[Errand::Smaller, Errand::Archive],
            Self::Plain => &[Errand::Smaller, Errand::Archive, Errand::BlackOut],
            Self::Locked => &[Errand::Smaller],
            Self::Archive | Self::ForPeople => &[],
        }
    }
}

/// A file an errand wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// Where it lies.
    pub path: PathBuf,
    /// How many bytes it has.
    pub bytes: usize,
    /// How many the document has it was made of, where that is known.
    pub before: Option<usize>,
    /// What made it.
    pub made: Made,
}

impl Written {
    /// Its name, as the system has it.
    #[must_use]
    pub fn name(&self) -> String {
        let name = self.path.file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    }

    /// *Written: letter-small.pdf, 1.2 MB (was 14 MB).*
    #[must_use]
    pub fn sentence(&self) -> String {
        let size = pdf_transform::smaller::size;
        let name = said(&self.name(), NAME_BYTES);
        match self.before {
            Some(before) => format!(
                "Written: {name}, {} (was {}).",
                size(self.bytes),
                size(before)
            ),
            None => format!("Written: {name}, {}.", size(self.bytes)),
        }
    }

    /// What is offered with it where the window has `hands` for it.
    #[must_use]
    pub fn offers(&self, hands: Hands) -> Vec<Act> {
        let next = hands.goes_on && !self.made.next().is_empty();
        [
            (true, OPEN, Reply::OpenTheNewFile),
            (hands.shows, SHOW_IN_FOLDER, Reply::ShowInFolder),
            (hands.sends, SEND, Reply::SendTheFile),
            (next, NEXT, Reply::NextErrand),
        ]
        .into_iter()
        .filter(|(there, ..)| *there)
        .map(|(_, label, reply)| Act::reply(label, reply))
        .collect()
    }

    /// The short list behind *Next…*.
    #[must_use]
    pub fn next_asked(&self) -> ListAsked {
        let rows = self.made.next().iter().map(|errand| ListRow {
            title: errand.command().to_owned(),
            sentence: errand.sentence().to_owned(),
            role: Role::Choice,
            further: false,
        });
        ListAsked {
            title: "What Next?".to_owned(),
            about: vec![format!("With {}:", said(&self.name(), NAME_BYTES))],
            rows: rows.collect(),
            go: "Go On".to_owned(),
            other: None,
            people: None,
            pages: None,
        }
    }

    /// The errand that `answer` to it chose.
    #[must_use]
    pub fn next_chosen(&self, answer: &ListAnswer) -> Option<Errand> {
        self.made.next().get(answer.row).copied()
    }
}

/// The last file written of each document of a window.
#[derive(Debug, Default)]
pub struct Endings {
    /// What this window can do with a file; looked for when the first is written.
    hands: Option<Hands>,
    written: HashMap<DocumentId, Written>,
}

impl Endings {
    /// A window whose own program does what is offered, as far as `hands` says.
    #[must_use]
    pub fn with(hands: Hands) -> Self {
        Self {
            hands: Some(hands),
            written: HashMap::new(),
        }
    }

    /// `document` was made into `written`: `saying`, with what can be done with it after what it offers
    /// already.
    pub fn ended(&mut self, document: DocumentId, written: Written, mut saying: Saying) -> Saying {
        let hands = *self.hands.get_or_insert_with(Hands::of_this_system);
        let acts: Vec<Act> = saying.acts.iter().flatten().copied().collect();
        let offers = written.offers(hands);
        let mut all = acts.into_iter().chain(offers);
        saying.acts = std::array::from_fn(|_| all.next());
        self.written.insert(document, written);
        saying
    }

    /// The last file written of `document`.
    #[must_use]
    pub fn of(&self, document: DocumentId) -> Option<&Written> {
        self.written.get(&document)
    }

    /// `document` is closed, and a number may come again.
    pub fn forget(&mut self, document: DocumentId) {
        self.written.remove(&document);
    }
}
