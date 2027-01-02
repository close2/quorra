//! An errand that begins without a document on the screen, and what is offered once one has written a
//! file (ADRs 11130, 11657, 11658).
//!
//! [`Errand::ALL`] is the one table: the tiles of the start page ([`crate::start`]), the word after
//! [`WORD`] on a command line, and the list behind *Next…*. A row is added when its errand can be done,
//! never as a promise. What an errand is called and its picture are its command's in the menus, so that one
//! thing has one name.
//!
//! [`desk`] carries an errand out where no document is open, and [`ending`] is the line at the end.

pub mod desk;
pub mod ending;
pub mod hands;

#[cfg(test)]
mod tests;

/// The word of a command line that begins an errand with the file named after it:
/// `quorra --errand smaller letter.pdf`.
pub const WORD: &str = "--errand";

/// What stands over the tiles.
pub const HEADING: &str = "One Thing with a File";

/// Something a person comes for with a file in the hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Errand {
    /// *Make Smaller…* ([`crate::smaller`]).
    Smaller,
    /// *Make an Archive Copy…* ([`crate::archiving`]).
    Archive,
    /// *Black Out…* ([`crate::blackout`]), for which one has to see the document.
    BlackOut,
}

impl Errand {
    /// Every one, in the order the tiles stand in.
    pub const ALL: [Self; 3] = [Self::Smaller, Self::Archive, Self::BlackOut];

    /// What it is called after [`WORD`].
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Smaller => "smaller",
            Self::Archive => "archive",
            Self::BlackOut => "black-out",
        }
    }

    /// Its command in the menus, which is its name on a tile and the key of its picture
    /// ([`crate::picture::picture`]).
    #[must_use]
    pub const fn command(self) -> &'static str {
        match self {
            Self::Smaller => crate::smaller::COMMAND,
            Self::Archive => "Make an Archive Copy…",
            Self::BlackOut => "Black Out…",
        }
    }

    /// The one sentence under its name.
    #[must_use]
    pub const fn sentence(self) -> &'static str {
        match self {
            Self::Smaller => "See what takes the room in a file, and save a copy with less.",
            Self::Archive => "Save a copy that can still be read in many years (PDF/A).",
            Self::BlackOut => "Remove words or pictures for good, in a new file.",
        }
    }

    /// What the dialogue is called that asks for its file.
    #[must_use]
    pub const fn asks_for(self) -> &'static str {
        match self {
            Self::Smaller => "Which file is to be smaller?",
            Self::Archive => "Which file is to be archived?",
            Self::BlackOut => "In which file is something to be blacked out?",
        }
    }

    /// Whether it is done on the pages, so that the document is opened for it.
    #[must_use]
    pub const fn needs_the_pages(self) -> bool {
        matches!(self, Self::BlackOut)
    }

    /// The one called `word` after [`WORD`].
    ///
    /// # Errors
    ///
    /// The sentence that says which words there are, where it is none of them or none is there.
    pub fn named(word: Option<&str>) -> Result<Self, String> {
        let found = Self::ALL.into_iter().find(|one| Some(one.word()) == word);
        found.ok_or_else(|| {
            let words = Self::ALL.map(Self::word).join(", ");
            format!("{WORD} is followed by one of these, and by a file: {words}")
        })
    }
}

/// What is said of `errand` where documents are read by confined workers: an errand without a window reads its
/// document in the process it is done in (ADR 11701).
#[must_use]
pub fn not_over_workers(errand: Errand) -> String {
    format!(
        "{} is not begun from here while this program reads documents in processes of their own. Open the file, \
         and choose it in the menu there.",
        errand.command()
    )
}

/// `typed` without [`WORD`], the word after it and `file`: what a program was started with besides the
/// errand, for whoever opens a file with it afterwards.
#[must_use]
pub fn without_it(
    typed: &[std::ffi::OsString],
    file: Option<&std::path::Path>,
) -> Vec<std::ffi::OsString> {
    let mut left = Vec::with_capacity(typed.len());
    let mut words = typed.iter();
    while let Some(word) = words.next() {
        if word == WORD {
            let _its_name = words.next();
        } else if file.is_none_or(|file| crate::Named::from_argument(word).path != file) {
            left.push(word.clone());
        }
    }
    left
}
