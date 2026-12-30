//! *Save a Clean Copy…*: a document sent without what it still says of its past (ADR 11330).
//!
//! `pdf_transform::clean` writes the copy and reads it again, in `quorra-transform-worker` and never
//! in the window's own process. This module holds what a window asks a person first ([`Choosing`])
//! and the run ([`Cleaner`]); what is said of the finished copy is in
//! [`crate::message_line::about`]. A window adds the dialogue and nothing else.
//!
//! The bytes that go to the worker are those a save would write, so the copy holds what the person
//! changed. The document stays unsaved, since nothing was written of it.

mod runner;

use std::path::{Path, PathBuf};

pub use pdf_transform::clean::Without;
use viewer_core::DocumentId;

use crate::list_dialogue::{ListAnswer, ListAsked, ListRow};
use crate::message_line::{Saying, about};

pub use runner::{Cleaner, Finished, Made};

/// What the dialogue is called.
pub const TITLE: &str = "Save a Clean Copy";

/// What its button says: the place is asked for next.
pub const GO: &str = "Choose Where…";

/// What the dialogue for the place is called.
pub const PLACE_TITLE: &str = "Save a clean copy of this document";

/// The command as the one table names it.
pub const COMMAND: &str = "Save a Clean Copy…";

/// Where a copy that was asked for goes, and what it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyTo {
    /// The document it is of.
    pub document: DocumentId,
    /// The place the person chose.
    pub place: PathBuf,
    /// What a clean copy leaves out; `None` for a copy that is the document as a save writes it.
    pub clean: Option<Without>,
}

/// One tick of the dialogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tick {
    /// What it is called.
    pub label: &'static str,
    /// What it does, under the name.
    pub sentence: &'static str,
}

/// The ticks, in the order they stand in: one for each part of [`Without`]. What this program cannot
/// leave out yet has none (ADR 11330).
pub const TICKS: [Tick; 3] = [
    Tick {
        label: "Without notes",
        sentence: "Comments, marks, drawings, stamps and text boxes on the pages are left out.",
    },
    Tick {
        label: "Without who and when",
        sentence: "The author, the programs and the dates are left out, those of the notes too.",
    },
    Tick {
        label: "Smaller pictures",
        sentence: "Pictures with more dots than a screen or a desk printer shows get fewer.",
    },
];

/// The dialogue: what is ticked, and what is said over the ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Choosing {
    ticked: [bool; TICKS.len()],
    signed: bool,
    password: bool,
}

impl Choosing {
    /// The dialogue of a document that is `signed` or not, and was opened with a password or not.
    #[must_use]
    pub const fn of(signed: bool, password: bool) -> Self {
        Self {
            ticked: [false; TICKS.len()],
            signed,
            password,
        }
    }

    /// The sentences over the ticks, each a line of its own.
    #[must_use]
    pub fn about(&self) -> Vec<&'static str> {
        let mut about = vec![
            "The copy shows what this document shows now, with your changes. What it said before, and \
             what no reader shows, is not in it.",
        ];
        if self.signed {
            about.push("Signatures will not hold: the copy has none.");
        }
        if self.password {
            about.push("The password stays: the copy opens with the same one.");
        }
        about.push(
            "Layers that are hidden now stay in it, since a click may be meant to show them, and so do \
             attached files.",
        );
        about
    }

    /// Whether the tick at `index` is set.
    #[must_use]
    pub fn is_ticked(&self, index: usize) -> bool {
        self.ticked.get(index).copied().unwrap_or(false)
    }

    /// Sets the tick at `index`, or takes it away.
    pub fn tick(&mut self, index: usize, on: bool) {
        if let Some(ticked) = self.ticked.get_mut(index) {
            *ticked = on;
        }
    }

    /// The dialogue as a window shows it.
    #[must_use]
    pub fn asked(&self) -> ListAsked {
        ListAsked {
            title: TITLE.to_owned(),
            about: self.about().into_iter().map(str::to_owned).collect(),
            rows: TICKS
                .iter()
                .zip(self.ticked)
                .map(|(tick, ticked)| ListRow {
                    title: tick.label.to_owned(),
                    sentence: tick.sentence.to_owned(),
                    ticked: Some(ticked),
                })
                .collect(),
            go: GO.to_owned(),
        }
    }

    /// What the copy leaves out, as a window's dialogue was answered.
    #[must_use]
    pub fn answered(mut self, answer: &ListAnswer) -> Without {
        for (index, ticked) in answer.ticked.iter().enumerate() {
            self.tick(index, *ticked);
        }
        self.chosen()
    }

    /// What the copy leaves out, as ticked.
    #[must_use]
    pub const fn chosen(&self) -> Without {
        let [notes, who_and_when, picture_dots] = self.ticked;
        Without {
            notes,
            who_and_when,
            picture_dots,
        }
    }
}

/// Whether the document in front is signed, as far as is known without waiting for the check.
#[must_use]
pub fn is_signed(viewer: &viewer_core::Viewer) -> bool {
    matches!(
        viewer.query(viewer_core::Query::Signatures),
        viewer_core::Answer::Signatures(signatures) if !signatures.is_empty()
    )
}

/// Writes a finished copy at the place the person chose, and answers what is said of it.
#[must_use]
pub fn landed(finished: &Finished) -> Saying {
    let made = match &finished.made {
        Err(why) => return about::no_clean_copy(why),
        Ok(None) => return about::cleaning_stopped(),
        Ok(Some(made)) => made,
    };
    let name = finished
        .place
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    match crate::saving::copied(&finished.place, &made.bytes) {
        Ok(_) => about::clean_copy(&name, made),
        Err(why) => about::no_clean_copy(&why),
    }
}

/// The directory the dialogue for the place opens in, and the name it starts with: beside the
/// document, and never the document's own.
#[must_use]
pub fn begins(path: &Path) -> (Option<PathBuf>, String) {
    let directory = path
        .parent()
        .filter(|directory| !directory.as_os_str().is_empty())
        .map(Path::to_owned);
    (
        directory,
        crate::saving::named_after(path, ".clean.pdf").unwrap_or_default(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each tick sets the part of the plan that its words name, and no other.
    #[test]
    fn a_tick_is_the_part_it_names() {
        let ticked = |index| {
            let mut choosing = Choosing::of(false, false);
            choosing.tick(index, true);
            assert!(choosing.is_ticked(index));
            choosing.chosen()
        };
        let nothing = Without::default();
        let notes = TICKS.iter().position(|tick| tick.label.contains("notes"));
        let who = TICKS.iter().position(|tick| tick.label.contains("who"));
        let pictures = TICKS
            .iter()
            .position(|tick| tick.label.contains("pictures"));
        let [Some(notes), Some(who), Some(pictures)] = [notes, who, pictures] else {
            unreachable!("three ticks")
        };
        assert_eq!(
            [ticked(notes), ticked(who), ticked(pictures)],
            [
                Without {
                    notes: true,
                    ..nothing
                },
                Without {
                    who_and_when: true,
                    ..nothing
                },
                Without {
                    picture_dots: true,
                    ..nothing
                },
            ]
        );
        assert_eq!(Choosing::of(true, true).chosen(), nothing);
    }

    /// What will not hold, and what stays, is said before the copy is made, and only where it is so.
    #[test]
    fn signatures_and_a_password_are_spoken_of_beforehand() {
        let says = |choosing: Choosing, words: &str| {
            choosing.about().iter().any(|line| line.contains(words))
        };
        assert!(says(Choosing::of(true, false), "Signatures will not hold"));
        assert!(!says(Choosing::of(false, true), "Signatures"));
        assert!(says(Choosing::of(false, true), "password stays"));
        assert!(!says(Choosing::of(true, false), "password"));
        assert!(says(Choosing::of(false, false), "hidden"));
    }

    /// The place begins beside the document and not on it.
    #[test]
    fn the_place_begins_beside_the_document() {
        let (directory, name) = begins(Path::new("/home/letters/report.pdf"));
        assert_eq!(directory.as_deref(), Some(Path::new("/home/letters")));
        assert_eq!(name, "report.clean.pdf");
    }
}
