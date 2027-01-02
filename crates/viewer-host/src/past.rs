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
use viewer_core::{
    Deed, DocumentId, HeldBy, ManyDone, Moment, PageName, PagesDone, PastEntry, Step, Thing,
};
use viewer_seat::Seat;

use crate::menu::Entry;
use crate::panel::{PanelRow, RowAction};

/// The most characters of a value, a note's words or marked text in a sentence. Two of them and a
/// page still fit a menu.
const WORDS: usize = 28;

/// The most characters of the same in the list written out as text, which nobody has to fit
/// anywhere: all a [`Deed`] carries.
const WRITTEN: usize = 160;

/// The most bytes [`crate::untrusted::said`] is given for `most` characters of any alphabet.
const fn bytes(most: usize) -> usize {
    most.saturating_add(1).saturating_mul(4)
}

/// `text` in quotation marks, no longer than `most` characters: cut after a whole word where there is one
/// in the second half of what fits, and in the middle of a word where one word is all there is.
fn quoted(text: &str, most: usize) -> String {
    let text = text.trim();
    let Some((past, _)) = text.char_indices().nth(most) else {
        return format!("\"{}\"", crate::untrusted::said(text, bytes(most)));
    };
    let (fits, rest) = text.split_at(past);
    let kept = if rest.starts_with(char::is_whitespace) {
        fits
    } else {
        fits.rfind(char::is_whitespace)
            .map(|at| fits.split_at(at).0)
            .filter(|kept| kept.chars().count() >= most / 2)
            // not a repair: one long word is cut where the room ends, there being no better place.
            .unwrap_or(fits)
    };
    format!(
        "\"{}…\"",
        crate::untrusted::said(kept.trim_end(), bytes(most))
    )
}

/// A field by its name, or the words for one that has none.
fn field_called(name: &str, most: usize) -> String {
    if name.trim().is_empty() {
        "a field without a name".to_owned()
    } else {
        quoted(name, most)
    }
}

/// A space and `text` in quotation marks, or nothing where there is no text.
fn with(text: &str, most: usize) -> String {
    if text.trim().is_empty() {
        String::new()
    } else {
        format!(" {}", quoted(text, most))
    }
}

/// What a person calls a page.
fn called(page: &PageName) -> String {
    match &page.label {
        Some(label) if !label.trim().is_empty() => {
            crate::untrusted::said(label.trim(), bytes(WORDS))
        }
        _ => page.index.saturating_add(1).to_string(),
    }
}

/// Where: *" on page 4"*, *" on pages 2 to 3"*, or nothing for what is on no page.
fn place(pages: &[PageName]) -> String {
    pages_called(pages).map_or_default(|pages| format!(" on {pages}"))
}

/// *"page 4"* or *"pages 2 to 3"*, or nothing for what is on no page.
fn pages_called(pages: &[PageName]) -> Option<String> {
    match pages {
        [] => None,
        [page] => Some(format!("page {}", called(page))),
        [first, .., last] => Some(format!("pages {} to {}", called(first), called(last))),
    }
}

/// A thing on a page, with a capital: it begins a sentence.
pub(crate) const fn thing(what: Thing) -> &'static str {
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
        Thing::Redaction => "Black-out mark",
        Thing::Other => "Comment",
    }
}

/// What several comments were given at once.
const fn given(state: CommentState) -> &'static str {
    match state {
        CommentState::Marked => "ticked",
        CommentState::Unmarked => "no longer ticked",
        CommentState::Accepted => "accepted",
        CommentState::Rejected => "rejected",
        CommentState::Cancelled => "cancelled",
        CommentState::Completed => "marked as done",
        CommentState::NothingIndicated => "no longer decided",
    }
}

/// `count` comments, in words.
fn comments(count: usize) -> String {
    match count {
        1 => "One comment".to_owned(),
        count => format!("{count} comments"),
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
        CommentState::Marked => "Comment ticked",
        CommentState::Unmarked => "Tick taken off a comment",
        CommentState::Accepted => "Comment accepted",
        CommentState::Rejected => "Comment rejected",
        CommentState::Cancelled => "Comment cancelled",
        CommentState::Completed => "Comment marked as done",
        CommentState::NothingIndicated => "Decision on a comment taken away",
    }
}

/// Whether something of `past` that stands changed or took away what the file itself says: §7.5.6
/// leaves that in the file, where another program can find it (ADR 11290).
#[must_use]
pub fn leaves_earlier_text(past: &[PastEntry]) -> bool {
    let stands = |entry: &&PastEntry| !entry.taken_back && !entry.taken_out;
    // What the person put there themselves and changed or took away again was never in the file.
    let was_their_own = |at: Moment| {
        past.iter().filter(stands).any(|entry| {
            entry.held_by == Some(HeldBy::Later(at))
                && matches!(
                    entry.step.deed,
                    Deed::Marked { .. }
                        | Deed::TextBox { .. }
                        | Deed::Note { .. }
                        | Deed::Reply { .. }
                        | Deed::Attached { .. }
                )
        })
    };
    past.iter()
        .filter(stands)
        .filter(|entry| !was_their_own(entry.at))
        .any(|entry| match &entry.step.deed {
            Deed::Filled { from, .. } => !from.trim().is_empty(),
            Deed::Information { stated, .. } => *stated,
            Deed::TextBoxText { .. }
            | Deed::MetadataTakenOut { .. }
            | Deed::NoteText { .. }
            | Deed::Deleted(_)
            | Deed::Comments {
                done: ManyDone::Deleted,
                ..
            }
            | Deed::Detached { .. }
            | Deed::Pages {
                done: PagesDone::Deleted,
                ..
            } => true,
            Deed::Secret { .. }
            | Deed::Ticked { .. }
            | Deed::Picked { .. }
            | Deed::FileChosen { .. }
            | Deed::GivenUp { .. }
            | Deed::Marked { .. }
            // A mark takes nothing out: that the words are in the file is what the line says of it.
            | Deed::MarkedOut { .. }
            | Deed::MarksDiscarded { .. }
            | Deed::Pages { .. }
            | Deed::TextBox { .. }
            | Deed::Note { .. }
            | Deed::Reply { .. }
            | Deed::State(_)
            | Deed::Comments { .. }
            | Deed::Moved(_)
            | Deed::Resized(_)
            | Deed::Attached { .. }
            | Deed::Imported
            | Deed::ByTheDocument
            | Deed::TakenOut { .. }
            | Deed::Saved => false,
        })
}

/// What was done and where, in one sentence without its full stop.
#[must_use]
pub fn sentence(step: &Step) -> String {
    within(step, WORDS)
}

/// [`sentence`] with at most `most` characters of each text of the document's or the person's.
fn within(step: &Step, most: usize) -> String {
    let on = place(&step.pages);
    match &step.deed {
        Deed::Filled { field, from, to } => {
            let field = field_called(field, most);
            match (from.is_empty(), to.is_empty()) {
                _ if from == to => format!("{field} filled in{on}"),
                (true, _) => format!("{} in {field}{on}", quoted(to, most)),
                (false, true) => format!("{} taken out of {field}{on}", quoted(from, most)),
                (false, false) => format!("{} to {}{on}", quoted(from, most), quoted(to, most)),
            }
        }
        Deed::Secret { field } => format!("{} filled in{on}", field_called(field, most)),
        Deed::Ticked { field, on: true } => format!("{} ticked{on}", field_called(field, most)),
        Deed::Ticked { field, on: false } => {
            format!("Tick taken out of {}{on}", field_called(field, most))
        }
        Deed::Picked { field } => format!("Choice in {}{on}", field_called(field, most)),
        Deed::FileChosen { field, file } => {
            format!(
                "File{} chosen for {}{on}",
                with(file, most),
                field_called(field, most)
            )
        }
        Deed::GivenUp { field } => format!("Typing in {} given up{on}", field_called(field, most)),
        Deed::Marked { markup, words } if words.is_empty() => {
            format!("Words {}{on}", marked(*markup))
        }
        Deed::Marked { markup, words } => {
            format!("{} {}{on}", quoted(words, most), marked(*markup))
        }
        Deed::MarkedOut { words, count } => {
            let what = if words.is_empty() {
                "A place".to_owned()
            } else {
                quoted(words, most)
            };
            match count {
                0 | 1 => format!("{what} marked to be blacked out{on}"),
                many => format!("{what} marked to be blacked out in {many} places{on}"),
            }
        }
        Deed::Pages { count, done } => pages_done(*count, *done, &step.pages),
        Deed::MarksDiscarded { count: 1 } => format!("Black-out mark{on} discarded"),
        Deed::MarksDiscarded { count } => format!("{count} black-out marks{on} discarded"),
        Deed::TextBox { text } => format!("Text box{}{on}", with(text, most)),
        Deed::TextBoxText { text } if text.is_empty() => format!("Text box emptied{on}"),
        Deed::TextBoxText { text } => format!("Text box changed to{}{on}", with(text, most)),
        Deed::Note { text } => format!("Note{}{on}", with(text, most)),
        Deed::NoteText { text } if text.is_empty() => format!("Note emptied{on}"),
        Deed::NoteText { text } => format!("Note changed to{}{on}", with(text, most)),
        Deed::Reply { text } => format!("Reply{}{on}", with(text, most)),
        Deed::State(to) => format!("{}{on}", state(*to)),
        Deed::Deleted(what) => format!("{}{on} deleted", thing(*what)),
        Deed::Comments { count, done } => match done {
            ManyDone::Coloured => format!("{} given another colour{on}", comments(*count)),
            ManyDone::State(to) => format!("{} {}{on}", comments(*count), given(*to)),
            ManyDone::Deleted => format!("{} deleted{on}", comments(*count)),
        },
        Deed::Moved(what) => format!("{}{on} moved", thing(*what)),
        Deed::Resized(what) => format!("{}{on} made another size", thing(*what)),
        Deed::Attached { file } => format!("File{} attached{on}", with(file, most)),
        Deed::Information { key, value, .. } => {
            let what = crate::about::spoken(key);
            match value {
                Some(value) if !value.is_empty() => {
                    format!("{what} changed to{}", with(value, most))
                }
                _ => format!("{what} taken out"),
            }
        }
        Deed::MetadataTakenOut { name } => {
            format!(
                "{} taken out of what is known about the file",
                crate::about::spoken(name)
            )
        }
        Deed::Detached { file } => format!("File{} taken out of the document", with(file, most)),
        Deed::Imported => "Form data taken in from a file".to_owned(),
        Deed::ByTheDocument => "Fields changed by the document itself".to_owned(),
        Deed::TakenOut { deed, .. } => {
            let what = Step {
                deed: (**deed).clone(),
                pages: step.pages.clone(),
            };
            format!("Taken out: {}", behind_a_colon(&within(&what, most)))
        }
        Deed::Saved => "Saved".to_owned(),
    }
}

/// *"Page 4 deleted"*, or *"3 pages deleted, from page 2 to page 9"*: the pages as they were called then.
fn pages_done(count: usize, done: PagesDone, pages: &[PageName]) -> String {
    let what = match done {
        PagesDone::Deleted => "deleted",
        PagesDone::Turned => "turned",
        PagesDone::Duplicated => "duplicated",
        PagesDone::Moved => "moved",
    };
    match pages {
        [page] => format!("Page {} {what}", called(page)),
        [first, .., last] => format!(
            "{count} pages {what}, from page {} to page {}",
            called(first),
            called(last)
        ),
        [] => format!("{count} pages {what}"),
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

/// Words of this program's with a capital, as they begin a line.
fn capital(words: &str) -> String {
    let mut letters = words.chars();
    letters
        .next()
        .map_or_default(|first| first.to_uppercase().chain(letters).collect())
}

/// What *Undo* and *Redo* would do now, each in its sentence, or nothing where there is nothing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Steps {
    /// What an undo takes back.
    pub undo: Option<String>,
    /// What a redo does again.
    pub redo: Option<String>,
    /// How many pages the commands about pages are for ([`crate::page_choice::PageChoice::for_how_many`]).
    pub pages: usize,
}

impl Steps {
    /// What they are for `document` in `viewer`.
    #[must_use]
    pub fn of(viewer: &Seat, document: DocumentId) -> Self {
        let (undo, redo) = viewer.undo_and_redo(document);
        Self::made_of(undo.as_ref(), redo.as_ref())
    }

    /// The sentences for what an undo takes back and a redo does again, as a viewer in another process
    /// answered them.
    #[must_use]
    pub fn made_of(undo: Option<&Step>, redo: Option<&Step>) -> Self {
        Self {
            undo: undo.map(sentence),
            redo: redo.map(sentence),
            pages: 1,
        }
    }

    /// What they are for the document in front of `window`, with the pages chosen in it.
    #[must_use]
    pub fn now(window: &crate::native_window::WindowState) -> Self {
        Self::of(&window.viewer, window.documents.focused())
            .for_pages(window.showing.choice.for_how_many())
    }

    /// The same where the commands about pages are for `pages` of them.
    #[must_use]
    pub fn for_pages(self, pages: usize) -> Self {
        Self { pages, ..self }
    }

    /// Puts what would be taken back or done again beneath the two in the list of *Find a
    /// Command*, whose lines count from the first of [`crate::menu::ENTRIES`].
    pub fn beneath(&self, lines: &mut [crate::command_search::Line]) {
        for line in lines {
            let entry = crate::menu::ENTRIES.get(line.entry);
            if self.pages > 1 && entry.is_some_and(Entry::is_about_pages) {
                line.way = format!("{}  ·  {} pages", line.way, self.pages);
            }
            if let Some(sentence) = entry.and_then(|entry| self.behind(entry)) {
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
    /// Whether what it is called in a menu depends on what stands before it: [`Self::label_with`].
    #[must_use]
    pub fn is_renamed(&self) -> bool {
        matches!(
            self.needs,
            crate::menu::Needs::ToUndo | crate::menu::Needs::ToRedo
        ) || self.is_about_pages()
    }

    /// Whether it does something to the chosen pages.
    pub(crate) fn is_about_pages(&self) -> bool {
        matches!(self.does, crate::menu::Does::Pages(_)) || self.label == "Delete Pages"
    }

    /// The entry's name in a menu: *Undo: page 3 deleted* where there is something to undo, *Delete 3
    /// Pages* where so many are chosen, and its own name otherwise and for every other entry.
    #[must_use]
    pub fn label_with(&self, steps: &Steps) -> Cow<'static, str> {
        if steps.pages > 1 && self.is_about_pages() {
            let many = format!("{} Pages", steps.pages);
            return Cow::Owned(if self.label.contains("Pages") {
                self.label.replace("Pages", &many)
            } else if self.label.contains("Page") {
                self.label.replace("Page", &many)
            } else {
                format!("{} ({many})", self.label)
            });
        }
        match steps.behind(self) {
            Some(sentence) => Cow::Owned(format!("{}: {}", self.label, behind_a_colon(sentence))),
            None => Cow::Borrowed(self.label),
        }
    }

    /// What the entry's button says under the pointer and to a screen reader: what will be taken
    /// back or done again, and else the entry's own tip.
    #[must_use]
    pub fn tip_with(&self, steps: &Steps) -> Cow<'static, str> {
        if steps.pages > 1 && self.is_about_pages() {
            return Cow::Owned(format!("{} {} are chosen.", self.tip, steps.pages));
        }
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Stands {
    /// It has.
    #[default]
    Done,
    /// It is taken back, and pale until something new is done.
    TakenBack,
    /// It was taken out by itself, which is struck through and stays in its place.
    TakenOut,
}

/// What a row of the panel is where it is a line of *What I Changed*.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Change {
    /// The line's name, by which a window finds it again in a list built anew.
    pub at: Moment,
    /// Whether it is the point of a save, which has the moment of the line beneath it.
    pub saved: bool,
    /// Whether the document has it.
    pub stands: Stands,
    /// Whether a window has a small picture of its place beside it ([`crate::step_pictures`]).
    pub pictured: bool,
}

/// One line of *What I Changed*.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// Its name: what `Command::BackTo` takes to keep this line and take back all above it, and
    /// `Command::TakeOut` to take out this one alone.
    pub at: Moment,
    /// What was done and where.
    pub sentence: String,
    /// What was done, without where: the first line of a narrow panel.
    pub what: String,
    /// Where, as the second: *"Page 4"*.
    pub place: Option<String>,
    /// The page a click on the line goes to, zero-based; nothing where it is on none, or on one that is
    /// not in the document any more.
    pub page: Option<usize>,
    /// Whether it is the point of a save, which is drawn as one and takes no click.
    pub saved: bool,
    /// Whether the document has it.
    pub stands: Stands,
    /// Whether *back to here* does anything: the document does not stand there already.
    pub back_to_here: bool,
    /// Why it cannot be taken out by itself, in a sentence, or nothing where it can.
    pub held: Option<String>,
    /// The same as a second line beneath *Cannot Be Taken Out Alone*, or nothing where it can be or
    /// where there is nothing to take out.
    pub rests: Option<String>,
}

/// What a line says of a page the document has not got any more, for which it has no picture either: in
/// words, so that everybody is told.
const GONE: &str = ", no longer in the document";

/// Everything done to `document`, the newest first.
#[must_use]
pub fn lines(viewer: &Seat, document: DocumentId) -> Vec<Line> {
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
            what: sentence(&Step {
                deed: entry.step.deed.clone(),
                pages: Vec::new(),
            }),
            place: pages_called(&entry.step.pages).map(|pages| {
                let gone = if entry.page_gone { GONE } else { "" };
                format!("{}{gone}", capital(&pages))
            }),
            page: entry
                .step
                .pages
                .first()
                .filter(|_| !entry.page_gone)
                .map(|page| page.index),
            saved: entry.step.deed == Deed::Saved,
            stands: match (entry.taken_back, entry.taken_out) {
                (true, _) => Stands::TakenBack,
                (false, true) => Stands::TakenOut,
                (false, false) => Stands::Done,
            },
            back_to_here: here.is_none_or(|here| here.at != entry.at),
            held: entry.held_by.map(|by| held(by, past)),
            rests: entry.held_by.and_then(|by| rests(by, past)),
        })
        .collect()
}

/// The entry of `past` that is `at`, in its sentence behind a colon, or words for one it no longer has.
fn later(at: Moment, past: &[PastEntry]) -> String {
    // not a repair: a list that has moved on since names no line, and the reason stands.
    past.iter().find(|entry| entry.at == at).map_or_else(
        || "a later change".to_owned(),
        |entry| behind_a_colon(&sentence(&entry.step)),
    )
}

/// What holds an entry, short enough for a panel's second line.
fn rests(by: HeldBy, past: &[PastEntry]) -> Option<String> {
    match by {
        HeldBy::Later(at) => Some(format!("Rests on it: {}", later(at, past))),
        HeldBy::AScript => Some("Fields were worked out from it".to_owned()),
        HeldBy::ItsReach => Some("It may have changed any field".to_owned()),
        HeldBy::NoChange | HeldBy::Gone => None,
    }
}

/// The rows of *What I Changed* beneath what the panel says about the document, or none where nothing
/// was done (ADR 11280).
///
/// Each line has what can be done with it beneath it, shut, so that a window needs no more for it than
/// its tree has already: a mouse opens it at its arrow, a keyboard with Right, and a screen reader says
/// that there is something to open.
#[must_use]
pub fn rows(lines: &[Line]) -> Vec<PanelRow> {
    if lines.is_empty() {
        return Vec::new();
    }
    let does = |label: &str, action| PanelRow {
        action,
        ..PanelRow::item(label.to_owned())
    };
    let mut rows = vec![
        PanelRow {
            emphasis: true,
            ..PanelRow::item(HEADING.to_owned())
        },
        does("Copy the List", RowAction::CopyChanges),
    ];
    rows.extend(lines.iter().map(|line| {
        let mut under = Vec::new();
        if line.back_to_here {
            under.push(does("Back to Here", RowAction::BackTo(line.at)));
        }
        match (&line.held, &line.rests) {
            (None, _) => under.push(does("Take This One Out", RowAction::TakeOut(line.at))),
            (Some(_), Some(rests)) => under.push(PanelRow {
                detail: Some(rests.clone()),
                ..PanelRow::saying("Cannot Be Taken Out Alone")
            }),
            (Some(_), None) => {}
        }
        PanelRow {
            detail: beneath(line),
            action: if line.page.is_some() {
                RowAction::ShowChange(line.at)
            } else {
                RowAction::Inert
            },
            change: Some(Change {
                at: line.at,
                saved: line.saved,
                stands: line.stands,
                pictured: line.page.is_some(),
            }),
            children: under,
            ..PanelRow::item(line.what.clone())
        }
    }));
    let opened = Moment::default();
    let mut origin = PanelRow {
        change: Some(Change {
            at: opened,
            saved: false,
            stands: Stands::Done,
            pictured: false,
        }),
        ..PanelRow::item("The Document as Opened".to_owned())
    };
    // Where everything is taken back it stands there already. A line of a save made before the first
    // change is at the same moment, and is the way back itself.
    let saved_there = lines.iter().any(|line| line.at == opened);
    if lines.iter().any(|line| line.stands != Stands::TakenBack) && !saved_there {
        origin.children = vec![does("Back to Here", RowAction::BackTo(opened))];
    }
    if !saved_there {
        rows.push(origin);
    }
    rows
}

/// What the part of the panel is called, and the command that shows it.
pub const HEADING: &str = "What I Changed";

/// The second line of a row: where, and whether the document has it, which a person who does not see
/// that the row is pale is told as well.
fn beneath(line: &Line) -> Option<String> {
    let stands = match line.stands {
        Stands::Done => None,
        Stands::TakenBack => Some("taken back"),
        Stands::TakenOut => Some("taken out"),
    };
    match (&line.place, stands) {
        (Some(place), Some(stands)) => Some(format!("{place}, {stands}")),
        (Some(place), None) => Some(place.clone()),
        (None, Some(stands)) => Some(capital(stands)),
        (None, None) => None,
    }
}

/// What was changed in `document`, written out for somebody who has to be told: a line for each change
/// the document has now, in the order they were made (ADR 11280).
///
/// What was taken back or out is no change of the document's, and neither is a save.
#[must_use]
pub fn written_out(viewer: &Seat, document: DocumentId) -> String {
    let past = viewer.past(document);
    let mut text = String::new();
    for entry in past.iter().rev() {
        let changed = !matches!(entry.step.deed, Deed::Saved | Deed::TakenOut { .. });
        if changed && !entry.taken_back && !entry.taken_out {
            text.push_str(&within(&entry.step, WRITTEN));
            text.push('\n');
        }
    }
    text
}

/// What a window says once the list is on the clipboard, or where there is nothing to put there.
#[must_use]
pub fn copied(text: &str) -> String {
    match text.lines().count() {
        0 => "Nothing you changed is in the document, so there is no list to copy.".to_owned(),
        1 => "The list is copied: one change.".to_owned(),
        many => format!("The list is copied: {many} changes."),
    }
}

/// Why something cannot be taken out by itself, and what can be done, in words for the person who
/// asked. `past` is the list the entry is in.
#[must_use]
pub fn held(by: HeldBy, past: &[PastEntry]) -> String {
    match by {
        HeldBy::Later(at) => format!(
            "This cannot be taken out alone. This rests on it: {}.",
            later(at, past)
        ),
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
