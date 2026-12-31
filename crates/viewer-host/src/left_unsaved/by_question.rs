//! The list for a window whose document is in a confined worker, and which has a card with a yes and a
//! no on it where the others have a line with buttons (ADR 11293).
//!
//! **The worker takes no part in it**: the list is written from what this side sent, and put back by the
//! way a dead worker's changes are made again, in a new worker (ADR 9821). So the protocol carries
//! nothing for it.
//!
//! A close asks nothing in these windows, so it is nobody's leave to throw the changes away: they are
//! written down and offered when the document is opened again.

use std::time::{Duration, Instant};

use super::{Fits, Keeper, LOOK, Shelf, Source};
use crate::kept_edits::KeptEdits;
use crate::message_line::{ActDoes, Reply, Saying};
use crate::open_file::OpenFile;
use crate::restriction::Answers;

/// What a yes goes ahead with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asks {
    /// The changes of an earlier sitting are put back.
    PutBack,
    /// They are thrown away.
    ThrowAway,
    /// What is changed in a document with a password is written down (ADR 11292).
    KeepAnyway,
}

/// What there is to tell the person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Told {
    /// This sentence.
    Said(String),
    /// This question, with what its answers are called.
    Asks(Asks, crate::Question, Answers),
}

/// What an answer comes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answered {
    /// Nothing the window has to do.
    Done,
    /// The next question, with what its answers are called.
    Next(Asks, crate::Question, Answers),
    /// [`ByQuestion::put_back`] is to be called as soon as the worker is free.
    PutBack,
}

/// What a window says as it closes over changes that are written down.
pub const WRITTEN_DOWN: &str = "the window closed with unsaved changes, which are written down: they are \
                                offered when this document is opened again";

/// The list of one document.
#[derive(Debug, Default)]
pub struct ByQuestion {
    /// Where lists are, where this window has a place for them.
    pub shelf: Option<Shelf>,
    /// The list.
    list: Keeper,
    /// Which of the documents that stood in the window it is of ([`KeptEdits::standing`]).
    of: u64,
    /// Whether the person wants the changes back, and the worker is not free yet.
    wanted_back: bool,
}

impl ByQuestion {
    /// One whose lists are on `shelf`; with none, nothing is written and nothing looked for.
    #[must_use]
    pub fn on(lists: Option<Shelf>) -> Self {
        Self {
            shelf: lists,
            ..Self::default()
        }
    }

    /// The worker answered, and `kept` is what was done to the document.
    pub fn changed(&mut self, kept: &KeptEdits) {
        if self.shelf.is_none() {
            return;
        }
        if self.of != kept.standing() {
            self.of = kept.standing();
            self.list = Keeper::default();
            self.wanted_back = false;
        }
        self.list.changed(kept, Instant::now());
    }

    /// When the window looks here again.
    #[must_use]
    pub fn interval(&self) -> Option<Duration> {
        let waits = self.wanted_back.then_some(LOOK);
        let list = self.list.interval(Instant::now());
        list.into_iter().chain(waits).min()
    }

    /// The look itself: a list that is due is written, and what a thread found is told.
    pub fn look(&mut self, kept: &KeptEdits, file: &OpenFile) -> Option<Told> {
        let lists = self.shelf.as_ref()?;
        let saying = self
            .list
            .look(lists, kept, || source(file), Instant::now())?;
        Some(told(&saying))
    }

    /// The document's first page is up: whether an earlier sitting left a list is asked.
    pub fn first_page_is_up(&mut self, file: &OpenFile) {
        if let Some(lists) = &self.shelf {
            self.list.first_page_is_up(lists, || source(file));
        }
    }

    /// The person answered.
    pub fn answered(&mut self, asked: Asks, yes: bool) -> Answered {
        match (asked, yes) {
            (Asks::PutBack, true) => {
                self.wanted_back = self.list.offers();
                return Answered::PutBack;
            }
            (Asks::PutBack, false) => {
                return Answered::Next(
                    Asks::ThrowAway,
                    question("The changes are not put back.".to_owned(), Asks::ThrowAway),
                    THROW_AWAY,
                );
            }
            (Asks::ThrowAway, true) => self.list.throw_away(),
            (Asks::KeepAnyway, true) => self.list.keep_anyway(Instant::now()),
            (Asks::ThrowAway | Asks::KeepAnyway, false) => {}
        }
        Answered::Done
    }

    /// Whether the person wants the changes back and has not had them yet.
    #[must_use]
    pub const fn is_wanted_back(&self) -> bool {
        self.wanted_back
    }

    /// Puts the changes back, `kept` and `file` taking them: the window lets its worker go, and the one
    /// it starts is handed the file as it was when they were made, and makes them again.
    ///
    /// # Errors
    ///
    /// Why they are not put back, for the person. The list stays where it is.
    pub fn put_back(&mut self, kept: &mut KeptEdits, file: &mut OpenFile) -> Result<(), String> {
        self.wanted_back = false;
        if kept.holds_a_change() {
            return Err(
                "the changes that were not saved are not put back, because this document has been \
                 changed since it was opened: they are offered again when it is opened again"
                    .to_owned(),
            );
        }
        let Some((list, fits)) = self.list.take_back() else {
            return Err("there is nothing to put back any more".to_owned());
        };
        let saved = matches!(fits, Fits::AsSaved(_));
        if let Fits::AsSaved(stands) = fits {
            file.before_a_save(stands)
                .map_err(|problem| format!("the changes were not put back: {problem}"))?;
        }
        kept.put_back_in_a_new_worker(list, saved);
        self.of = kept.standing();
        Ok(())
    }

    /// The window closes over the document. Answers whether what is not saved in it is written down.
    pub fn closes(&mut self, kept: &KeptEdits, file: &OpenFile) -> bool {
        self.shelf
            .as_ref()
            .is_some_and(|lists| self.list.finishes(lists, kept, source(file)))
    }
}

/// The document a list is of: one with a file of its own, which can be found by it again.
fn source(file: &OpenFile) -> Option<Source> {
    let handed = file.handed().filter(|_| !file.is_embedded())?;
    let on_disk = handed.metadata().is_ok_and(|found| found.is_some());
    on_disk.then(|| Source {
        path: file.path().to_owned(),
        file: handed.clone(),
        stands: file.stands().cloned(),
        locked: file.password().is_some(),
    })
}

/// The two answers about throwing the changes away.
const THROW_AWAY: Answers = Answers {
    yes: "Throw Away",
    no: "Keep for Now",
    instead: None,
};

/// `saying`, for a card with two answers: the yes is called what the line's button is.
fn told(saying: &Saying) -> Told {
    let said = format!("{} {}", saying.sentence, saying.longer);
    let asks = [
        (Reply::PutBack, Asks::PutBack, "Not Now"),
        (Reply::KeepAnyway, Asks::KeepAnyway, "Do Not Keep Them"),
        (Reply::ThrowAway, Asks::ThrowAway, THROW_AWAY.no),
    ]
    .into_iter()
    .find_map(|(reply, asks, no)| {
        let mut acts = saying.acts.iter().flatten();
        let act = acts.find(|act| act.does == ActDoes::Reply(reply))?;
        Some((
            asks,
            Answers {
                yes: act.label,
                no,
                instead: None,
            },
        ))
    });
    match asks {
        Some((asks, answers)) => Told::Asks(asks, question(said, asks), answers),
        None => Told::Said(said),
    }
}

/// `said`, and what is to be known before it is answered.
fn question(said: String, asks: Asks) -> crate::Question {
    let choice = match asks {
        Asks::PutBack => "If you do not put this back now, you are asked whether to throw it away.",
        Asks::ThrowAway => {
            "Thrown away, they are gone. Kept, they are offered again when their document is opened again."
        }
        Asks::KeepAnyway => "They are written down without a password.",
    };
    crate::Question {
        reasons: said,
        choice: choice.to_owned(),
    }
}
