//! Taking something out of a page so that nobody can find it again: its places are marked, what is marked
//! is seen and said (ADRs 11410 to 11413), and a new file is written without it (ADRs 11449 to 11452).
//!
//! **A mark removes nothing**, and people have sent files in which the words still stood under one. So
//! while there are marks a line says so ([`BlackOut::attend`]), and a save and a close each ask
//! ([`BlackOut::holds_a_save`], [`crate::unsaved::question`]).
//!
//! The removal is `pdf_transform`'s, in the process of the clean copy ([`crate::clean`]) and from the bytes
//! a save would write, so the marks of this session and every other change are in what it reads.
//! [`TakingOut`] is what is said before, [`Making`] the dialogue with the new file in it, and `message_line::taken_out` has what is said after.
//!
//! What a mark is and how it looks is `pdf_model`'s; the tool in the hand is [`crate::Annotating`]'s. What
//! is here is what a window remembers of one document's marks, and [`in_a_window`] is what each command
//! does in a window that holds its viewer.

pub mod every_place;
pub mod in_a_window;
mod seen;
mod taking_out;

#[cfg(test)]
mod tests;

use pdf_model::view::MarkFill;
use viewer_core::{Answer, Command, DocumentId, Edit, Marking, Marks, Matching, Query};
use viewer_seat::Seat;

pub use crate::annotating::the_selected;
use crate::answering::Answering;
use crate::clean::{CopyTo, Copying};
use crate::message_line::{Messages, Subject, about};
use every_place::{Came, Found, Search};
pub use seen::Making;
pub use taking_out::TakingOut;

/// A command about the places to be blacked out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// The marked words, or the tool that marks some.
    Mark,
    /// Every place a word stands at, in the whole document.
    EveryPlace,
    /// Taking out what is marked, into a new file.
    TakeOut,
    /// The marks of this session taken back.
    Discard,
    /// What is painted over the places marked from now on.
    Fill(MarkFill),
}

/// Why *Take Out What Is Marked…* can do nothing. A file's own marks are known of the pages that were
/// shown, since no page is read only to light a button.
pub const NOTHING_MARKED: &str = "No place is marked on the pages you have seen. Mark one with Black \
                                  Out… first.";

/// Why *Black Out Every Place…* can do nothing: nobody has said which word.
pub const NO_WORD: &str =
    "Mark the word on the page first, or look for it with Find… in the Edit menu.";

/// Why *Discard the Marks* can do nothing.
pub const NO_MARKS: &str = "You have marked no place to be blacked out.";

/// The commands of the *Edit* menu by their names there, for a line that offers them.
pub(crate) const TAKE_OUT: &str = "Take Out What Is Marked…";
/// See [`TAKE_OUT`].
pub(crate) const DISCARD: &str = "Discard the Marks";

/// What a window's document, its lines and its viewer are to the marks.
#[derive(Debug)]
pub struct Here<'a> {
    /// The viewer that holds the document.
    pub viewer: &'a mut Seat,
    /// The window's lines.
    pub messages: &'a mut Messages,
    /// The document.
    pub document: DocumentId,
    /// What the window calls it.
    pub name: &'a str,
}

/// A save that waits for the person's word.
#[derive(Debug)]
struct HeldSave {
    /// The place it goes to, where it is a copy.
    copy: Option<CopyTo>,
}

/// What a window remembers of the marks of one document.
#[derive(Debug, Default)]
pub struct BlackOut {
    /// The marks as the line has them.
    said: Marks,
    /// The marks a person said a save may leave in the file.
    left_in: Option<Marks>,
    /// The save that waits for that answer.
    held: Option<HeldSave>,
    /// The search for every place of a word, while it runs.
    search: Option<Search>,
    /// What it found, until the person says what becomes of it.
    found: Option<Found>,
}

impl BlackOut {
    /// The marks as they stood at the last [`Self::attend`].
    #[must_use]
    pub const fn marks(&self) -> Marks {
        self.said
    }

    /// Brings the line up to the marks: it stands as long as there are any, and says how many.
    pub fn attend(&mut self, here: &mut Here<'_>) {
        let marks = here.viewer.marks(here.document);
        if std::mem::replace(&mut self.said, marks) == marks {
            return;
        }
        if marks.any() {
            here.messages
                .restate(Some(here.document), here.name, about::marked(marks));
        } else {
            for subject in [Subject::Marks, Subject::SaveWithMarks] {
                here.messages.withdraw(Some(here.document), subject);
            }
        }
    }

    /// Whether a save has to wait, because the text under the marks would be in what it writes: then the
    /// question stands in the line. `copy` is the place of a copy that was asked for, kept with it.
    ///
    /// It is asked once for the marks there are, and again when there are others. The save that hands its
    /// bytes to the removal asks nothing: what is marked goes out of them.
    pub fn holds_a_save(&mut self, here: &mut Here<'_>, copy: &mut Option<CopyTo>) -> bool {
        let marks = here.viewer.marks(here.document);
        let taken_out = copy
            .as_ref()
            .is_some_and(|copy| copy.copying == Some(Copying::BlackedOut));
        if taken_out || !marks.any() || self.left_in == Some(marks) {
            return false;
        }
        self.held = Some(HeldSave { copy: copy.take() });
        here.messages.raise(
            Some(here.document),
            here.name,
            about::save_with_marks(marks),
        );
        true
    }

    /// The answer: whether the save that waited is to be made now, `copy` being its place again.
    pub fn save_answered(
        &mut self,
        here: &mut Here<'_>,
        copy: &mut Option<CopyTo>,
        yes: bool,
    ) -> bool {
        here.messages
            .withdraw(Some(here.document), Subject::SaveWithMarks);
        let Some(held) = self.held.take() else {
            return false;
        };
        if yes {
            self.left_in = Some(here.viewer.marks(here.document));
            *copy = held.copy;
        }
        yes
    }

    /// Looks for every place `word` stands at, read as the find bar's switches have it, which are the
    /// viewer's (ADR 11511). The line says what comes of it.
    pub fn look_for(&mut self, here: &mut Here<'_>, word: &str) {
        self.look_as(here, word, here.viewer.matching());
    }

    fn look_as(&mut self, here: &mut Here<'_>, word: &str, matching: Matching) {
        self.found = None;
        // Dropped before the next one begins, which ends its thread.
        self.search = None;
        let begun = here.viewer.words().map(|reader| {
            Search::begin(
                reader,
                word,
                matching,
                here.viewer.past_count(here.document),
            )
        });
        let saying = match begun {
            Some(Ok(search)) => {
                let saying = about::looking_everywhere(word, matching, search.pages());
                self.search = Some(search);
                saying
            }
            Some(Err(why)) => about::could_not_look(&why.to_string()),
            None => return,
        };
        here.messages.raise(Some(here.document), here.name, saying);
    }

    /// Whether a search runs, which a window looks at again after [`every_place::LOOK`].
    #[must_use]
    pub const fn is_looking(&self) -> bool {
        self.search.is_some()
    }

    /// What the search has come to since: its end is said in the line.
    pub fn look(&mut self, here: &mut Here<'_>) {
        let Some(search) = self.search.as_mut() else {
            return;
        };
        let saying = match search.look() {
            Came::Nothing => return,
            Came::Found(found) => {
                let saying = about::found_everywhere(&found);
                self.found = (!found.places.is_empty() && !found.too_many).then_some(found);
                saying
            }
            Came::Died => about::could_not_look("the search ended before it was through"),
        };
        self.search = None;
        here.messages.raise(Some(here.document), here.name, saying);
    }

    /// The person's answer to what was found: the marks to send, where they are wanted. What was found in
    /// a document that was changed since is looked for again.
    pub fn found_answered(
        &mut self,
        here: &mut Here<'_>,
        fill: MarkFill,
        yes: bool,
    ) -> Option<Command> {
        here.messages
            .withdraw(Some(here.document), Subject::EveryPlace);
        self.search = None;
        let found = self.found.take().filter(|_| yes)?;
        if found.past != here.viewer.past_count(here.document) {
            self.look_as(here, &found.word, found.matching);
            return None;
        }
        Some(Command::Edit(Edit::Redact {
            at: Marking::Places {
                words: found.word,
                places: found.places.into(),
            },
            fill,
        }))
    }
}

/// The word *Black Out Every Place…* looks for: what is marked on the page, or else what was last looked
/// for. Words marked over a line's end are one word after another, as a search takes them.
#[must_use]
pub fn the_word(viewer: &dyn Answering, needle: &str) -> Option<String> {
    let marked = match viewer.query(Query::Selection) {
        Answer::Selected(selected) => selected.text.into_owned(),
        _ => String::new(),
    };
    [marked.as_str(), needle].into_iter().find_map(|words| {
        let word = words.split_whitespace().collect::<Vec<_>>().join(" ");
        (!word.is_empty()).then_some(word)
    })
}
