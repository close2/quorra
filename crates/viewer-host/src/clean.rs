//! *Save a Clean Copy…*: a document sent without what it still says of its past (ADR 11330).
//!
//! `pdf_transform::clean` writes the copy and reads it again, in `quorra-transform-worker` and never
//! in the window's own process. This module holds what a window asks a person first ([`Choosing`])
//! and the run ([`Cleaner`]), which makes the copies with a password and without one too
//! ([`crate::locked`]); what is said of the finished copy is in
//! [`crate::message_line::about`]. A window adds the dialogue and nothing else.
//!
//! The bytes that go to the worker are those a save would write, so the copy holds what the person
//! changed. The document stays unsaved, since nothing was written of it.

pub(crate) mod runner;

use std::path::{Path, PathBuf};

pub use pdf_transform::clean::Without;
use viewer_core::DocumentId;

use crate::errand::ending::Written;
use crate::for_people::ForPeople;
use crate::list_dialogue::{ListAnswer, ListAsked, ListRow, Role};
use crate::locked::NewLock;
use crate::message_line::{Messages, Saying, Subject, about};

pub use runner::{Cleaner, Finished, Made};

/// What the dialogue is called.
pub const TITLE: &str = "Save a Clean Copy";

/// What its button says: the place is asked for next.
pub const GO: &str = "Choose Where…";

/// What the dialogue for the place is called.
pub const PLACE_TITLE: &str = "Save a clean copy of this document";

/// The command as the one table names it.
pub const COMMAND: &str = "Save a Clean Copy…";

/// What a copy is that the worker makes of the bytes a save would write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Copying {
    /// One without its past, and without what is ticked.
    Clean(Without),
    /// One that opens with a password ([`crate::locked`]).
    Locked(NewLock),
    /// One that needs none, of a document that does.
    Unlocked,
    /// One that certain people alone can open ([`crate::for_people`]).
    For(ForPeople),
    /// One without signatures, to be worked on where whoever certified the document forbids a change
    /// to it (ADR 11520): a clean copy with nothing ticked, under a name of its own.
    Unsigned,
    /// One without what is under the marks ([`crate::blackout`]).
    BlackedOut,
    /// One that takes less room ([`crate::smaller`]). The save that comes first has no place yet: its bytes
    /// open the dialogue, in which the file is made, and the place is asked for that file.
    Smaller,
    /// The archive made in three steps ([`crate::archiving::steps`]), for which as for [`Self::Smaller`] the
    /// file is made before the place is asked for.
    Archive(pdf_archive::Target),
}

impl Copying {
    /// Whether the file is there when its place is asked for, made in the dialogue that is open.
    #[must_use]
    pub const fn is_made_first(&self) -> bool {
        matches!(self, Self::Smaller | Self::BlackedOut | Self::Archive(_))
    }

    /// What the dialogue for the place is called.
    #[must_use]
    pub const fn place_title(&self) -> &'static str {
        match self {
            Self::Clean(_) => PLACE_TITLE,
            Self::Locked(_) => "Save this document with a password",
            Self::Unlocked => "Save this document without a password",
            Self::For(_) => "Save this document for the people you chose",
            Self::Unsigned => "Save this document without its signatures",
            Self::BlackedOut => "Save a new file without what is marked",
            Self::Smaller => crate::smaller::PLACE_TITLE,
            Self::Archive(_) => crate::archiving::steps::PLACE_TITLE,
        }
    }

    /// The directory that dialogue opens in, and the name it starts with: beside the document at
    /// `path`, and never the document's own.
    #[must_use]
    pub fn begins(&self, path: &Path) -> (Option<PathBuf>, String) {
        let of_the_target;
        let ending = match self {
            Self::Clean(_) => ".clean.pdf",
            Self::Locked(_) => ".with-password.pdf",
            Self::Unlocked => ".without-password.pdf",
            Self::For(_) => ".for-certain-people.pdf",
            Self::Unsigned => "-unsigned.pdf",
            Self::BlackedOut => ".blacked-out.pdf",
            Self::Smaller => ".smaller.pdf",
            Self::Archive(target) => {
                of_the_target = crate::archiving::ending(*target);
                &of_the_target
            }
        };
        crate::saving::folder_and_name(path, ending)
    }
}

/// Where a copy that was asked for goes, and what it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyTo {
    /// The document it is of.
    pub document: DocumentId,
    /// The place the person chose; empty where [`Self::has_a_place`] says so.
    pub place: PathBuf,
    /// What the worker makes of it; `None` for a copy that is the document as a save writes it.
    pub copying: Option<Copying>,
}

impl CopyTo {
    /// Whether the place is chosen, as it is for every copy but those made before it is asked for
    /// ([`Copying::is_made_first`]).
    #[must_use]
    pub fn has_a_place(&self) -> bool {
        !self.copying.as_ref().is_some_and(Copying::is_made_first)
    }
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
pub const TICKS: [Tick; 5] = [
    Tick {
        label: "Without notes",
        sentence: "Comments, marks, drawings, stamps and text boxes on the pages are left out.",
    },
    Tick {
        label: "Notes and fields become part of the page",
        sentence: "The pages look the same, and nobody can change, fill or answer anything on them. What a \
                   note says when it is opened is left out.",
    },
    Tick {
        label: "Without who and when",
        sentence: "The author, the programs and the dates are left out, those of the notes too.",
    },
    Tick {
        label: "Without hidden layers",
        sentence: "What is on layers that are off when the document is opened is left out, and cannot be \
                   shown again.",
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
            about.push(NO_SIGNATURES);
        }
        if self.password {
            about.push("The password stays: the copy opens with the same one.");
        }
        about.push(
            "Hidden layers stay in it where that is not ticked, since a click may be meant to show them. \
             Attached files stay in it.",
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
                    role: Role::Tick(ticked),
                    further: false,
                })
                .collect(),
            go: GO.to_owned(),
            other: None,
            people: None,
            pages: None,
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
        let [
            notes,
            notes_and_fields,
            who_and_when,
            hidden_layers,
            picture_dots,
        ] = self.ticked;
        Without {
            notes,
            notes_and_fields,
            who_and_when,
            hidden_layers,
            picture_dots,
        }
    }
}

/// What is said of the signatures before a copy is made of a signed document (ADR 11519).
pub(crate) const NO_SIGNATURES: &str = "The copy has no signatures: they hold only for the file they were made in. Their boxes on the pages are \
     left out too, so that nothing in it looks signed.";

/// Whether the document in front is signed, as far as is known without waiting for the check.
#[must_use]
pub fn is_signed(viewer: &viewer_seat::Seat) -> bool {
    matches!(
        viewer.query(viewer_core::Query::Signatures),
        viewer_core::Answer::Signatures(signatures) if !signatures.is_empty()
    )
}

/// Takes away the lines that `saying`, [`landed`]'s of `copying`, answers: that the copy is being made, and, where a new
/// file is there without what was marked (`written`), that nothing is removed yet. That one comes back with the next
/// change to the marks, which the document still has.
pub fn withdraw_the_answered(
    messages: &mut Messages,
    document: DocumentId,
    copying: &Copying,
    saying: &Saying,
    written: bool,
) {
    messages.withdraw(Some(document), saying.subject);
    if *copying == Copying::BlackedOut && written {
        messages.withdraw(Some(document), Subject::Marks);
    }
}

/// What is said where a copy came to no file; `None` where it came to one.
pub(crate) fn not_made(finished: &Finished) -> Option<Saying> {
    let copying = &finished.copying;
    match &finished.made {
        Err(_) if !finished.account.kept.is_empty() => {
            Some(crate::message_line::taken_out::not_done(&finished.account))
        }
        Err(why) => Some(about::no_copy(copying, why)),
        Ok(None) => Some(about::copy_stopped(copying)),
        Ok(Some(_)) => None,
    }
}

/// Writes a finished copy at the place the person chose, and answers what is said of it, and the file where
/// it is written.
#[must_use]
pub fn landed(finished: &Finished) -> (Saying, Option<Written>) {
    let bytes: &[u8] = match &finished.made {
        Ok(Some(made)) => &made.bytes,
        Ok(None) | Err(_) => &[],
    };
    landed_at(finished, &finished.place, bytes.len(), |place| {
        crate::saving::copied(place, bytes)
    })
}

/// As [`landed`], of a copy of `length` bytes that `write` writes at `place`.
pub(crate) fn landed_at(
    finished: &Finished,
    place: &Path,
    length: usize,
    write: impl FnOnce(&Path) -> Result<String, String>,
) -> (Saying, Option<Written>) {
    let copying = &finished.copying;
    let made = match (&finished.made, not_made(finished)) {
        (Ok(Some(made)), None) => made,
        (_, Some(saying)) => return (saying, None),
        // `not_made` says nothing of a file that is there, and of every other end something.
        (_, None) => return (about::copy_stopped(copying), None),
    };
    let written = Written {
        path: place.to_owned(),
        bytes: length,
        before: Some(made.before),
        made: crate::errand::ending::Made::by(copying),
    };
    match write(place) {
        Ok(_) => {
            let mut saying = about::copy_made(copying, &written, made, &finished.account);
            if let Copying::For(people) = copying
                && let Err(why) = people.keep()
            {
                saying.longer.push(' ');
                saying.longer.push_str(&why);
            }
            (saying, Some(written))
        }
        Err(why) => (about::no_copy(copying, &why), None),
    }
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
        let fields = TICKS.iter().position(|tick| tick.label.contains("fields"));
        let who = TICKS.iter().position(|tick| tick.label.contains("who"));
        let layers = TICKS.iter().position(|tick| tick.label.contains("layers"));
        let pictures = TICKS
            .iter()
            .position(|tick| tick.label.contains("pictures"));
        let [
            Some(notes),
            Some(fields),
            Some(who),
            Some(layers),
            Some(pictures),
        ] = [notes, fields, who, layers, pictures]
        else {
            unreachable!("five ticks")
        };
        assert_eq!(
            [
                ticked(notes),
                ticked(fields),
                ticked(who),
                ticked(layers),
                ticked(pictures)
            ],
            [
                Without {
                    notes: true,
                    ..nothing
                },
                Without {
                    notes_and_fields: true,
                    ..nothing
                },
                Without {
                    who_and_when: true,
                    ..nothing
                },
                Without {
                    hidden_layers: true,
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
        assert!(says(Choosing::of(true, false), "no signatures"));
        assert!(!says(Choosing::of(false, true), "signatures"));
        assert!(says(Choosing::of(false, true), "password stays"));
        assert!(!says(Choosing::of(true, false), "password"));
        assert!(says(Choosing::of(false, false), "Hidden layers stay"));
    }

    /// The place begins beside the document and not on it.
    #[test]
    fn the_place_begins_beside_the_document() {
        let (directory, name) =
            Copying::Clean(Without::default()).begins(Path::new("/home/letters/report.pdf"));
        assert_eq!(directory.as_deref(), Some(Path::new("/home/letters")));
        assert_eq!(name, "report.clean.pdf");
    }
}
