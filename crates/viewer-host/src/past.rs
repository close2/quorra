//! What a person did, in plain words: one sentence for each edit and where it stands, and the list
//! of them a window shows (ADRs 10840 and 11256).
//!
//! # How a sentence is made
//!
//! From [`viewer_core::Deed`], by a `match` with an arm for every kind and none for the rest, so
//! that a kind added there does not compile here without its words.
//!
//! **What comes from the document or from the person stands in quotation marks**, and what this
//! program says does not. So a field called *Delete* cannot be read as an act, a menu can put a
//! sentence behind *Undo:* with a small letter and change nothing that is somebody's, and a value
//! that ends in the middle is seen to. It is cut at a word, with an ellipsis, and passed through
//! [`crate::untrusted`] as everything of a document's is.
//!
//! **A page has the name the document gives it** (ISO 32000-2 §12.4.2) and else its number, as the
//! page's field at the top of the window says it.

use std::borrow::Cow;

use pdf_model::view::{CommentState, Markup};
use viewer_core::{Deed, DocumentId, HeldBy, Moment, PageName, PastEntry, Step, Thing, Viewer};

use crate::menu::Entry;

/// The most characters of a value, a note's words or marked text in a sentence. Two of them and a
/// page still fit a menu.
const WORDS: usize = 28;

/// The most bytes [`crate::untrusted::said`] is given for them, in any alphabet.
const BYTES: usize = 4 * (WORDS + 1);

/// `text` in quotation marks, no longer than [`WORDS`]: cut after a whole word where there is one
/// in the second half of what fits, and in the middle of a word where one word is all there is.
fn quoted(text: &str) -> String {
    let text = text.trim();
    let Some((past, _)) = text.char_indices().nth(WORDS) else {
        return format!("\"{}\"", crate::untrusted::said(text, BYTES));
    };
    let (fits, rest) = text.split_at(past);
    let kept = if rest.starts_with(char::is_whitespace) {
        fits
    } else {
        fits.rfind(char::is_whitespace)
            .map(|at| fits.split_at(at).0)
            .filter(|kept| kept.chars().count() >= WORDS / 2)
            // not a repair: one long word is cut where the room ends, there being no better place.
            .unwrap_or(fits)
    };
    format!("\"{}…\"", crate::untrusted::said(kept.trim_end(), BYTES))
}

/// A field by its name, or the words for one that has none.
fn field_called(name: &str) -> String {
    if name.trim().is_empty() {
        "a field without a name".to_owned()
    } else {
        quoted(name)
    }
}

/// A space and `text` in quotation marks, or nothing where there is no text.
fn with(text: &str) -> String {
    if text.trim().is_empty() {
        String::new()
    } else {
        format!(" {}", quoted(text))
    }
}

/// What a person calls a page.
fn called(page: &PageName) -> String {
    match &page.label {
        Some(label) if !label.trim().is_empty() => {
            crate::untrusted::said(label.trim(), BYTES).clone()
        }
        _ => page.index.saturating_add(1).to_string(),
    }
}

/// Where: *" on page 4"*, *" on pages 2 to 3"*, or nothing for what is on no page.
fn place(pages: &[PageName]) -> String {
    match pages {
        [] => String::new(),
        [page] => format!(" on page {}", called(page)),
        [first, .., last] => format!(" on pages {} to {}", called(first), called(last)),
    }
}

/// A thing on a page, with a capital: it begins a sentence.
const fn thing(what: Thing) -> &'static str {
    match what {
        Thing::Note => "Note",
        Thing::TextBox => "Text box",
        Thing::Marked(Markup::Highlight) => "Highlight",
        Thing::Marked(Markup::Underline) => "Underline",
        Thing::Marked(Markup::StrikeOut) => "Strike-through",
        Thing::Marked(Markup::Squiggly) => "Wavy underline",
        Thing::Drawing => "Drawing",
        Thing::Stamp => "Stamp",
        Thing::File => "Attached file",
        Thing::Link => "Link",
        Thing::Other => "Comment",
    }
}

/// What was done to marked words.
const fn marked(markup: Markup) -> &'static str {
    match markup {
        Markup::Highlight => "highlighted",
        Markup::Underline => "underlined",
        Markup::StrikeOut => "struck through",
        Markup::Squiggly => "underlined with a wave",
    }
}

/// What a comment was set to.
const fn state(state: CommentState) -> &'static str {
    match state {
        CommentState::Marked => "Comment marked as done",
        CommentState::Unmarked => "Comment marked as not done",
        CommentState::Accepted => "Comment accepted",
        CommentState::Rejected => "Comment rejected",
        CommentState::Cancelled => "Comment cancelled",
        CommentState::Completed => "Comment completed",
        CommentState::NothingIndicated => "Decision on a comment taken away",
    }
}

/// What was done and where, in one sentence without its full stop.
#[must_use]
pub fn sentence(step: &Step) -> String {
    let on = place(&step.pages);
    match &step.deed {
        Deed::Filled { field, from, to } => {
            let field = field_called(field);
            match (from.is_empty(), to.is_empty()) {
                _ if from == to => format!("{field} filled in{on}"),
                (true, _) => format!("{} in {field}{on}", quoted(to)),
                (false, true) => format!("{} taken out of {field}{on}", quoted(from)),
                (false, false) => format!("{} to {}{on}", quoted(from), quoted(to)),
            }
        }
        Deed::Secret { field } => format!("{} filled in{on}", field_called(field)),
        Deed::Ticked { field, on: true } => format!("{} ticked{on}", field_called(field)),
        Deed::Ticked { field, on: false } => {
            format!("Tick taken out of {}{on}", field_called(field))
        }
        Deed::Picked { field } => format!("Choice in {}{on}", field_called(field)),
        Deed::FileChosen { field, file } => {
            format!("File{} chosen for {}{on}", with(file), field_called(field))
        }
        Deed::GivenUp { field } => format!("Typing in {} given up{on}", field_called(field)),
        Deed::Marked { markup, words } if words.is_empty() => {
            format!("Words {}{on}", marked(*markup))
        }
        Deed::Marked { markup, words } => format!("{} {}{on}", quoted(words), marked(*markup)),
        Deed::TextBox { text } => format!("Text box{}{on}", with(text)),
        Deed::TextBoxText { text } if text.is_empty() => format!("Text box emptied{on}"),
        Deed::TextBoxText { text } => format!("Text box changed to{}{on}", with(text)),
        Deed::Note { text } => format!("Note{}{on}", with(text)),
        Deed::NoteText { text } if text.is_empty() => format!("Note emptied{on}"),
        Deed::NoteText { text } => format!("Note changed to{}{on}", with(text)),
        Deed::Reply { text } => format!("Reply{}{on}", with(text)),
        Deed::State(to) => format!("{}{on}", state(*to)),
        Deed::Deleted(what) => format!("{}{on} deleted", thing(*what)),
        Deed::Moved(what) => format!("{}{on} moved", thing(*what)),
        Deed::Resized(what) => format!("{}{on} made another size", thing(*what)),
        Deed::Attached { file } => format!("File{} attached{on}", with(file)),
        Deed::Detached { file } => format!("File{} taken out of the document", with(file)),
        Deed::Imported => "Form data taken in from a file".to_owned(),
        Deed::ByTheDocument => "Fields changed by the document itself".to_owned(),
        Deed::TakenOut { deed, .. } => {
            let what = Step {
                deed: (**deed).clone(),
                pages: step.pages.clone(),
            };
            format!("Taken out: {}", behind_a_colon(&sentence(&what)))
        }
        Deed::Saved => "Saved".to_owned(),
    }
}

/// A sentence as it stands behind a colon: its first letter small, which is this program's own
/// wherever it is a letter.
fn behind_a_colon(sentence: &str) -> String {
    let mut letters = sentence.chars();
    letters
        .next()
        .map_or_default(|first| first.to_lowercase().chain(letters).collect())
}

/// What *Undo* and *Redo* would do now, each in its sentence, or nothing where there is nothing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Steps {
    /// What an undo takes back.
    pub undo: Option<String>,
    /// What a redo does again.
    pub redo: Option<String>,
}

impl Steps {
    /// What they are for `document` in `viewer`.
    #[must_use]
    pub fn of(viewer: &Viewer, document: DocumentId) -> Self {
        let (undo, redo) = viewer.undo_and_redo(document);
        Self {
            undo: undo.as_ref().map(sentence),
            redo: redo.as_ref().map(sentence),
        }
    }

    /// Puts what would be taken back or done again beneath the two in the list of *Find a
    /// Command*, whose lines count from the first of [`crate::menu::ENTRIES`].
    pub fn beneath(&self, lines: &mut [crate::command_search::Line]) {
        for line in lines {
            if let Some(sentence) = crate::menu::ENTRIES
                .get(line.entry)
                .and_then(|entry| self.behind(entry))
            {
                line.way = format!("{}  ·  {}", line.way, behind_a_colon(sentence));
            }
        }
    }

    /// The sentence behind `entry`, where it is one of the two and has something to do.
    fn behind(&self, entry: &Entry) -> Option<&str> {
        match entry.needs {
            crate::menu::Needs::ToUndo => self.undo.as_deref(),
            crate::menu::Needs::ToRedo => self.redo.as_deref(),
            _ => None,
        }
    }
}

impl Entry {
    /// The entry's name in a menu: *Undo: page 3 deleted* where there is something to undo, and its
    /// own name otherwise and for every other entry.
    #[must_use]
    pub fn label_with(&self, steps: &Steps) -> Cow<'static, str> {
        match steps.behind(self) {
            Some(sentence) => Cow::Owned(format!("{}: {}", self.label, behind_a_colon(sentence))),
            None => Cow::Borrowed(self.label),
        }
    }

    /// What the entry's button says under the pointer and to a screen reader: what will be taken
    /// back or done again, and else the entry's own tip.
    #[must_use]
    pub fn tip_with(&self, steps: &Steps) -> Cow<'static, str> {
        let Some(sentence) = steps.behind(self) else {
            return Cow::Borrowed(self.tip);
        };
        let sentence = behind_a_colon(sentence);
        Cow::Owned(if self.needs == crate::menu::Needs::ToUndo {
            format!("Takes back: {sentence}.")
        } else {
            format!("Does again: {sentence}.")
        })
    }
}

/// Whether the document has what a line says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stands {
    /// It has.
    Done,
    /// It is taken back, and pale until something new is done.
    TakenBack,
    /// It was taken out by itself, which is struck through and stays in its place.
    TakenOut,
}

/// One line of *What I Changed*.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// Its name: what `Command::BackTo` takes to keep this line and take back all above it, and
    /// `Command::TakeOut` to take out this one alone.
    pub at: Moment,
    /// What was done and where.
    pub sentence: String,
    /// The page a click on the line goes to, zero-based.
    pub page: Option<usize>,
    /// Whether it is the point of a save, which is drawn as one and takes no click.
    pub saved: bool,
    /// Whether the document has it.
    pub stands: Stands,
    /// Whether *back to here* does anything: the document does not stand there already.
    pub back_to_here: bool,
    /// Why it cannot be taken out by itself, in a sentence, or nothing where it can.
    pub held: Option<String>,
}

/// Everything done to `document`, the newest first.
#[must_use]
pub fn lines(viewer: &Viewer, document: DocumentId) -> Vec<Line> {
    worded(&viewer.past(document))
}

/// [`lines`] of a list.
#[must_use]
pub fn worded(past: &[PastEntry]) -> Vec<Line> {
    // The document stands at the newest line that is not taken back.
    let here = past.iter().find(|entry| !entry.taken_back);
    past.iter()
        .map(|entry| Line {
            at: entry.at,
            sentence: sentence(&entry.step),
            page: entry.step.pages.first().map(|page| page.index),
            saved: entry.step.deed == Deed::Saved,
            stands: match (entry.taken_back, entry.taken_out) {
                (true, _) => Stands::TakenBack,
                (false, true) => Stands::TakenOut,
                (false, false) => Stands::Done,
            },
            back_to_here: here.is_none_or(|here| here.at != entry.at),
            held: entry.held_by.map(|by| held(by, past)),
        })
        .collect()
}

/// Why something cannot be taken out by itself, and what can be done, in words for the person who
/// asked. `past` is the list the entry is in.
#[must_use]
pub fn held(by: HeldBy, past: &[PastEntry]) -> String {
    match by {
        HeldBy::Later(at) => {
            // not a repair: a list that has moved on since names no line, and the reason stands.
            let later = past.iter().find(|entry| entry.at == at).map_or_else(
                || "a later change".to_owned(),
                |entry| behind_a_colon(&sentence(&entry.step)),
            );
            format!("This cannot be taken out alone. This rests on it: {later}.")
        }
        HeldBy::AScript => "This cannot be taken out alone: the document worked out other fields \
                            after it. Go back to before it instead."
            .to_owned(),
        HeldBy::ItsReach => "This cannot be taken out alone: it may have changed any field. Go \
                             back to before it instead."
            .to_owned(),
        HeldBy::NoChange => "This changed nothing that could be taken out.".to_owned(),
        HeldBy::Gone => "This is taken back already.".to_owned(),
    }
}

#[cfg(test)]
mod tests;
