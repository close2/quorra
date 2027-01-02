//! Errands for a C caller (ADRs 11657 to 11659): the tiles of a window without a document, an errand begun
//! with a file and no page of it on the screen, and what the caller's own program does with the file that
//! was written.
//!
//! **An errand needs no calls of its own once it is begun.** Its window is a `quorra_window` that was never
//! given a size, so it has no frame; the dialogues are owed and answered as those of a window with a page.

use std::path::Path;

use viewer_core::{Answer, Query};
use viewer_host::errand::desk::{ARCHIVING, ONE_AT_A_TIME, STOP};
use viewer_host::errand::ending::Endings;
use viewer_host::errand::hands::Hands;
use viewer_host::errand::{Errand, HEADING};
use viewer_host::native_window::NativeWindow as _;

use super::{Owed, SIZING, Window};
use crate::Status;

/// What is read of an errand: `QUORRA_ERRAND_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum ErrandTextKind {
    /// The sentence under its name.
    Sentence = 0,
    /// What the chooser for its file is called.
    AsksFor = 1,
    /// Its word after `--errand` on a command line.
    Word = 2,
    /// What stands over all of them, whichever is asked about.
    Heading = 3,
    /// What is said while an archive copy is made.
    Works = 4,
    /// What the button says that ends what is being made.
    Stop = 5,
    /// What is said of another errand begun meanwhile.
    OneAtATime = 6,
}

impl ErrandTextKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Sentence,
            1 => Self::AsksFor,
            2 => Self::Word,
            3 => Self::Heading,
            4 => Self::Works,
            5 => Self::Stop,
            6 => Self::OneAtATime,
            _ => return None,
        })
    }

    /// Its words for `errand`.
    #[must_use]
    pub const fn of(self, errand: Errand) -> &'static str {
        match self {
            Self::Sentence => errand.sentence(),
            Self::AsksFor => errand.asks_for(),
            Self::Word => errand.word(),
            Self::Heading => HEADING,
            Self::Works => ARCHIVING,
            Self::Stop => STOP,
            Self::OneAtATime => ONE_AT_A_TIME,
        }
    }
}

/// `QUORRA_HAND_SHOWS`: the caller shows a file where it lies.
pub const HAND_SHOWS: u32 = 1;
/// `QUORRA_HAND_SENDS`: it gives a file to the person's program for mail.
pub const HAND_SENDS: u32 = 2;
/// `QUORRA_HAND_GOES_ON`: it begins an errand with a file in another window.
pub const HAND_GOES_ON: u32 = 4;

/// What a window is making: `QUORRA_WORK_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum WorkKind {
    /// Nothing.
    Nothing = 0,
    /// An archive copy, which no line above the page speaks of.
    Archive = 1,
    /// Another copy, whose line has a button that stops it.
    Copy = 2,
}

/// The errand at `place`.
///
/// # Errors
///
/// [`Status::OutOfRange`] past the last.
pub(crate) fn at(place: usize) -> Result<Errand, Status> {
    Errand::ALL.get(place).copied().ok_or(Status::OutOfRange)
}

/// Where `errand` stands among them.
pub(super) fn place_of(errand: Errand) -> usize {
    let found = Errand::ALL.iter().position(|one| *one == errand);
    // Every errand is in the table it is taken from.
    found.unwrap_or(Errand::ALL.len())
}

/// The row of the menus that is `errand`'s command, which has its name and its picture.
///
/// # Errors
///
/// [`Status::NoAnswer`] where no menu has it.
pub(crate) fn menu_row(errand: Errand) -> Result<usize, Status> {
    let mut rows = crate::menu::rows().iter();
    let row = rows.position(|entry| entry.label == errand.command());
    row.ok_or(Status::NoAnswer)
}

impl Window {
    /// The caller's program does what these bits say with a file, [`HAND_SHOWS`] and those after it, and is owed
    /// it; of a window that was told of none, the line at the end offers the file to be opened only. Said
    /// before the first file is written.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] for a bit that is none of them.
    pub fn hands(&mut self, bits: u32) -> Result<(), Status> {
        if bits & !(HAND_SHOWS | HAND_SENDS | HAND_GOES_ON) != 0 {
            return Err(Status::OutOfRange);
        }
        self.state.endings = Endings::with(Hands {
            shows: bits & HAND_SHOWS != 0,
            sends: bits & HAND_SENDS != 0,
            goes_on: bits & HAND_GOES_ON != 0,
        });
        Ok(())
    }

    /// `errand` begins with the file this window was opened on, before the window has a size. One that is
    /// done on the pages has its tool in the hand once the first is on the screen, which takes a size as
    /// ever; any other begins as soon as the file is read, and no page is drawn: the caller goes on calling
    /// [`Self::tick`].
    ///
    /// # Errors
    ///
    /// [`Status::WrongKind`] for a window that has a size already.
    pub fn begin(&mut self, errand: Errand) -> Result<(), Status> {
        if self.state.sized {
            return Err(Status::WrongKind);
        }
        if errand.needs_the_pages() {
            self.state.errand = Some(errand);
            return Ok(());
        }
        self.begins = Some(errand);
        // No extent, so no page is drawn.
        let _ = self.sized(0, 0, 1.0, SIZING);
        self.settle();
        Ok(())
    }

    /// What is being made, which ends with the window.
    #[must_use]
    pub fn work(&self) -> WorkKind {
        if self.state.converter.is_running() {
            WorkKind::Archive
        } else if self.state.cleaner.is_running() {
            WorkKind::Copy
        } else {
            WorkKind::Nothing
        }
    }

    /// The errand without a page begins once its document is there.
    pub(super) fn begin_what_is_due(&mut self) {
        if self.begins.is_none()
            || self.state.awaiting.is_some()
            || !matches!(
                self.state.viewer.query(Query::CurrentPage),
                Answer::Page { .. }
            )
        {
            return;
        }
        let Some(errand) = self.begins.take() else {
            return;
        };
        // What is said of it is said now: no page of it will be seen.
        let front = self.state.documents.focused();
        self.state.messages.page_seen(front);
        match errand {
            Errand::Smaller => self.smaller_open(),
            // Asked for with this file, so a choice made at launch is where it begins and not its answer.
            Errand::Archive => self.offer_to_archive(),
            Errand::BlackOut => {}
        }
    }

    /// The file at `path` is owed to the caller as `owed`.
    pub(super) fn for_the_hosts_hands(
        &mut self,
        path: &Path,
        owed: impl FnOnce(String) -> Owed,
    ) -> Result<(), String> {
        let path =
            super::opening::path_text(path).map_err(|why| format!("Nothing was done: {why}"))?;
        self.owing.owe(owed(path));
        Ok(())
    }
}
