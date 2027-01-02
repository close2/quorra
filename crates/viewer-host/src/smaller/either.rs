//! The dialogues a window draws from rows: *Make Smaller…*, *Take Out What Is Marked…* and the three steps of
//! *Make an Archive Copy…*.
//! A window holds the one that is up, and asks it the same few things whichever it is (ADR 11667).

use std::path::Path;
use std::time::Duration;

use viewer_core::DocumentId;

use super::{Did, Making, Shown};
use crate::archiving::Wake;
use crate::archiving::steps::Steps;
use crate::blackout;
use crate::clean::Copying;
use crate::errand::ending::Written;
use crate::message_line::Saying;

/// The dialogue that is up.
#[derive(Debug)]
pub enum InRows {
    /// *Make Smaller…*.
    Smaller(Box<Making>),
    /// *Take Out What Is Marked…*.
    BlackOut(Box<blackout::Making>),
    /// The three steps.
    Archive(Box<Steps>),
}

impl InRows {
    /// The document it is about.
    #[must_use]
    pub const fn document(&self) -> DocumentId {
        match self {
            Self::Smaller(making) => making.document(),
            Self::BlackOut(making) => making.document(),
            Self::Archive(steps) => steps.document(),
        }
    }

    /// What a window shows now.
    #[must_use]
    pub fn shown(&self) -> Shown {
        match self {
            Self::Smaller(making) => making.shown(),
            Self::BlackOut(making) => making.shown(),
            Self::Archive(steps) => steps.shown(),
        }
    }

    /// Takes in what a person did.
    pub fn did(&mut self, did: Did) {
        match self {
            Self::Smaller(making) => making.did(did),
            Self::BlackOut(making) => making.did(&did),
            Self::Archive(steps) => steps.did(&did),
        }
    }

    /// The button was pressed that goes on: whether the dialogue itself went on, and the place is not to be
    /// asked for yet.
    pub fn goes_on(&mut self) -> bool {
        match self {
            Self::Smaller(_) | Self::BlackOut(_) => false,
            Self::Archive(steps) => steps.goes_on(),
        }
    }

    /// Goes back from a page that is looked at to the rows; whether one was, and the dialogue is not to be
    /// closed by the key that closes it.
    pub fn goes_back(&mut self) -> bool {
        match self {
            Self::Smaller(making) => making.goes_back(),
            Self::BlackOut(making) => making.goes_back(),
            Self::Archive(steps) => steps.goes_back(),
        }
    }

    /// What the window is to put on the clipboard now, where a person asked for it.
    pub fn for_the_clipboard(&mut self) -> Option<String> {
        match self {
            Self::Smaller(_) | Self::BlackOut(_) => None,
            Self::Archive(steps) => steps.for_the_clipboard(),
        }
    }

    /// Looks for an answer and asks the next question; whether there is something new to show.
    pub fn look(&mut self, wake: impl FnOnce() -> Wake) -> bool {
        match self {
            Self::Smaller(making) => making.look(wake),
            Self::BlackOut(making) => making.look(wake),
            Self::Archive(steps) => steps.look(wake),
        }
    }

    /// How long to wait before looking again, or `None` where nothing is worked out.
    #[must_use]
    pub fn interval(&self) -> Option<Duration> {
        match self {
            Self::Smaller(making) => making.interval(),
            Self::BlackOut(making) => making.interval(),
            Self::Archive(steps) => steps.interval(),
        }
    }

    /// Whether there is a file to save.
    #[must_use]
    pub fn is_ready(&self) -> bool {
        match self {
            Self::Smaller(making) => making.is_ready(),
            Self::BlackOut(making) => making.is_ready(),
            Self::Archive(steps) => steps.is_ready(),
        }
    }

    /// What its file is called among the copies, for its name and the dialogue for its place.
    #[must_use]
    pub const fn copying(&self) -> Copying {
        match self {
            Self::Smaller(_) => Copying::Smaller,
            Self::BlackOut(_) => Copying::BlackedOut,
            Self::Archive(steps) => Copying::Archive(steps.target()),
        }
    }

    /// Writes the file at `place`, and answers what is said of it, and the file where it is written.
    #[must_use]
    pub fn saved(&self, place: &Path) -> (Saying, Option<Written>) {
        match self {
            Self::Smaller(making) => making.saved(place),
            Self::BlackOut(making) => making.saved(place),
            Self::Archive(steps) => steps.saved(place),
        }
    }
}
