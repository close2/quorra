//! The box a note is written, read and answered in, beside the place it is about (ADRs 10829, 11354).
//!
//! §12.5.6.14's popup window shows what a comment says. This is that window opened by a person: who
//! wrote it and when, what it says, the answers under what they answer, and what a person can do
//! about it. One stands in a window at a time, in place of the popup of the comment it is about.
//!
//! **What is typed stays in the box until it is kept**, and is then one edit: one step of undo in
//! plain words, in the list of what was changed, and with the copy a crash leaves. So a box with
//! nothing in it leaves no note, and nothing on the page is half written. Three ways lead out:
//!
//! - Ctrl+Enter, the button *Keep*, or a press beside the box: the words are kept;
//! - Escape: nothing is written, and the words wait for the next box of the same kind, since Escape
//!   loses nothing (ADR 11126);
//! - the page it is on goes out of sight: as Escape.
//!
//! A window draws [`Noting::shown`] in its own controls and tells what was done; it holds no opinion
//! of its own about any of it.

use pdf_model::popup::Comment;
use pdf_model::view::CommentState;
use pdf_syntax::ObjectId;
use viewer_core::{Command, Edit, PopupWindow, Query};

use crate::answering::Answering;
use crate::preferences::Preferences;
use crate::signature_strip::Of;
use crate::signature_strip::card::Card;

mod in_a_window;
mod place;
pub(crate) mod reading;
#[cfg(test)]
mod tests;

pub use in_a_window::{
    at_the_box, beside_the_popups, carry, clicked, for_a_name, for_a_note, named, note_by_key,
    pressed_beside, shown, tool_by_key,
};
pub use place::{MARGIN, beside, beside_the_marking, free_of};
pub use reading::{Line, state_said, thread};

/// The most characters a person's name takes in the box's head and in the thread.
pub const MOST_OF_A_NAME: usize = 60;

/// What a window asks where a name is wanted and the settings have none.
pub const WHOSE: &str = "Your name, as others will read it on your answers";

/// Said where a state is to be set and no name was given: Table 172's `/T` "shall specify the user".
pub const NAMELESS: &str = "Nothing was set: others have to be able to read whose mark it is, so a \
                            name is needed.";

/// Why nothing can be written where the document's rules, at the level the reader has them, forbid it.
pub const LOCKED: &str = "This document's rules, as you set them, let nobody write on it.";

/// Said where Escape left words behind.
pub const WAITING: &str =
    "Nothing was written. Your words are in the box again when you next open it.";

/// Said while the tool is in the hand.
pub const TOOL_IN_THE_HAND: &str = "Click where the note goes, or press Enter for the middle of the \
                                    page. Escape puts the tool down.";

/// Said where a note was to go beside every page.
pub const BESIDE_THE_PAGE: &str = "A note goes on a page: click on one.";

/// Said where an answer or a state is asked for and no comment's box is open.
pub const NO_BOX: &str = "Click a comment on the page first; its box has this.";

/// What a box is about.
#[derive(Debug, Clone, Copy, PartialEq)]
enum About {
    /// A note not made yet, for this place.
    New(place::OnAPage),
    /// A comment that is there.
    Comment(ObjectId),
    /// Something this window tells of the document's signatures ([`Open::card`]).
    Card,
}

/// What the box's text field is for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Writing {
    /// The words of a new note.
    Note,
    /// The words of a note that is there, changed.
    Words,
    /// An answer.
    Reply,
    /// The name of whoever writes, asked once, and what goes on with it.
    Name(Then),
}

/// What waits for a name.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Then {
    /// An answer is written.
    Reply,
    /// What was asked for is done: one state for one comment, or for all that were chosen
    /// ([`Noting::ask_for_a_name`]).
    Deed,
}

/// The box's buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// Writes an answer.
    Reply,
    /// The tick: the comment is dealt with, or is not.
    Done,
    /// Changes the note's own words.
    Change,
    /// Keeps what was typed.
    Keep,
    /// Opens the document as this signature signed it.
    ShowSigned,
    /// Closes the box and writes nothing.
    Close,
}

impl Button {
    /// What it is called, on it and by a screen reader.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Reply => "Reply",
            Self::Done => "Done",
            Self::Change => "Change",
            Self::Keep => "Keep",
            Self::ShowSigned => "Show What Was Signed",
            Self::Close => "Close",
        }
    }

    /// What it will do.
    #[must_use]
    pub const fn tip(self) -> &'static str {
        match self {
            Self::Reply => "Writes an answer under this comment.",
            Self::Done => "Marks this comment as dealt with, or takes the mark away.",
            Self::Change => "Changes the words of this note.",
            Self::Keep => "Puts what you typed into the document. Ctrl+Enter does the same.",
            Self::ShowSigned => {
                "Opens the document in a tab of its own, as it was when this was signed."
            }
            Self::Close => "Closes the box and writes nothing.",
        }
    }
}

/// A button as the box shows it now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShownButton {
    /// Which.
    pub button: Button,
    /// Whether it is a tick that is on; `None` for one that is no tick.
    pub on: Option<bool>,
    /// Why it can do nothing now.
    pub dimmed: Option<&'static str>,
}

/// The box's text field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    /// What it is for, over it and for a screen reader.
    pub label: String,
    /// What it holds when it is put up.
    pub text: String,
    /// Whether Enter alone keeps it, because it holds one line.
    pub one_line: bool,
}

/// The box as a window draws it.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    /// Which box, and which stage of it: while this stays the same, the field is the same field, and
    /// what stands in it is the person's.
    pub stage: u64,
    /// What a screen reader calls the box: *Note by Ada*.
    pub name: String,
    /// Who wrote the comment; empty where nobody says.
    pub who: String,
    /// When it was last changed; empty where nothing says.
    pub when: String,
    /// What the comment says; empty while its own words are in the field.
    pub words: String,
    /// The states others and the reader gave it, one a line.
    pub states: Vec<String>,
    /// The answers, each under what it answers.
    pub thread: Vec<Line>,
    /// How many answers are more than a box shows.
    pub more: usize,
    /// The text field, where something is being written. It stands under the thread for an answer, and
    /// in place of [`Self::words`] otherwise.
    pub field: Option<Field>,
    /// The buttons, in their order.
    pub buttons: Vec<ShownButton>,
    /// What it is beside, `(left, top, width, height)` in device pixels of the viewport.
    pub about: (f32, f32, f32, f32),
}

impl Shown {
    /// Whether `other` is the same box in the same stage saying the same, so that a window moves what
    /// it has rather than build it again under a person's hands.
    #[must_use]
    pub fn stands_as(&self, other: &Self) -> bool {
        let still = |shown: &Self| Self {
            about: (0.0, 0.0, 0.0, 0.0),
            field: shown.field.clone().map(|field| Field {
                text: String::new(),
                ..field
            }),
            ..shown.clone()
        };
        still(self) == still(other)
    }

    /// [`Self::thread`] as text, for a window that has one label for it.
    #[must_use]
    pub fn thread_text(&self) -> String {
        let mut text = self
            .thread
            .iter()
            .map(Line::text)
            .collect::<Vec<_>>()
            .join("\n");
        if let Some(more) = self.left_out() {
            text.push('\n');
            text.push_str(&more);
        }
        text
    }

    /// The sentence for the answers the box does not show.
    #[must_use]
    pub fn left_out(&self) -> Option<String> {
        (self.more > 0).then(|| match self.more {
            1 => "One more answer is in the document.".to_owned(),
            more => format!("{more} more answers are in the document."),
        })
    }
}

/// What came of something done at the box: messages for the viewer in their order, and a sentence.
#[derive(Debug, Default)]
pub struct Came {
    /// The messages.
    pub send: Vec<Command>,
    /// What the window says.
    pub said: Option<&'static str>,
    /// The signature whose document is to be shown as it was signed, by its place
    /// ([`Command::OpenSignedRevision`]).
    pub show_signed: Option<usize>,
}

/// The box, if one is open.
#[derive(Debug)]
struct Open {
    about: About,
    writing: Option<Writing>,
    text: String,
    /// What the field held when it was put up: the same words kept again are no change.
    held: String,
    /// The comment's popup as the viewer last answered it.
    seen: Option<PopupWindow>,
    /// A box opened by name rather than by a click waits for its popup.
    awaited: bool,
    /// What is done once the name is given, which may be about more comments than this one.
    deed: Option<Edit>,
    /// The new note is about the words that are marked, which stay in sight.
    of_words: bool,
    /// What is told, in a box about [`About::Card`].
    card: Option<Card>,
}

/// The one box of a document in a window. See the [module](self).
#[derive(Debug, Default)]
pub struct Noting {
    open: Option<Open>,
    stage: u64,
    /// The comment a click was on: where its popup opens, the box is put up.
    clicked: Option<ObjectId>,
    /// Where the page was clicked while the viewer had not said what is there, and the popups open then.
    pointed: Option<((f32, f32), Vec<PopupWindow>)>,
    /// Words Escape left, and what for.
    left: Vec<(Left, String)>,
}

/// What words left behind were for.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Left {
    Note,
    Words(ObjectId),
    Reply(ObjectId),
}

/// The most words left behind that are remembered: the oldest go first.
const MOST_LEFT: usize = 16;

/// The annotation a popup shows the words of.
fn owner(window: &PopupWindow) -> ObjectId {
    // not a repair: a popup with no parent stands for itself, as the viewer already answered it.
    window.parent.unwrap_or(window.annotation)
}

impl Noting {
    /// Whether the popups are worth asking for: a box is up, or a click may bring one.
    #[must_use]
    pub const fn looks_for_popups(&self) -> bool {
        self.open.is_some() || self.clicked.is_some() || self.pointed.is_some()
    }

    /// Whether a box is open.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Whether a comment's box is open, whose *Reply*, *Done* and decisions a menu may name.
    #[must_use]
    pub fn is_on_a_comment(&self) -> bool {
        self.open
            .as_ref()
            .is_some_and(|open| matches!(open.about, About::Comment(_)))
    }

    /// Whether something is being written in it.
    #[must_use]
    pub fn is_writing(&self) -> bool {
        self.open
            .as_ref()
            .is_some_and(|open| open.writing.is_some())
    }

    /// A box for a new note at `at`, in device pixels of the viewport; nothing where no page is there.
    pub fn begin(&mut self, viewer: &dyn Answering, at: (f32, f32)) -> Came {
        let Some(place) = place::OnAPage::of(viewer, at) else {
            return Came {
                send: Vec::new(),
                said: Some(BESIDE_THE_PAGE),
                show_signed: None,
            };
        };
        let of_words = beside_the_marking(viewer) == Some(at);
        self.put_up(About::New(place), None, false);
        if let Some(open) = &mut self.open {
            open.of_words = of_words;
        }
        self.write(Writing::Note, String::new());
        Came::default()
    }

    fn put_up(&mut self, about: About, seen: Option<PopupWindow>, awaited: bool) {
        self.stage = self.stage.wrapping_add(1);
        self.clicked = None;
        self.pointed = None;
        self.open = Some(Open {
            about,
            writing: None,
            text: String::new(),
            held: String::new(),
            seen,
            awaited,
            deed: None,
            of_words: false,
            card: None,
        });
    }

    /// The box as a card on the document's signatures, in place of what it was: it is read, and nothing
    /// is written in it.
    pub fn tell(&mut self, card: Card) {
        self.leave_the_words();
        self.put_up(About::Card, None, false);
        if let Some(open) = &mut self.open {
            open.card = Some(card);
        }
    }

    /// What the card that is up is of, if one is.
    #[must_use]
    pub fn told(&self) -> Option<Of> {
        self.card().and_then(|card| card.of)
    }

    /// The card that is up as a line of a trace: whom it is about and what it begins with.
    #[must_use]
    pub fn card_traced(&self) -> Option<String> {
        let card = self.card()?;
        let first = card.words.split_inclusive('.').next().unwrap_or_default();
        Some(format!("a card is up: {}: {first}", card.who))
    }

    /// The card, if one is up.
    fn card(&self) -> Option<&Card> {
        self.open.as_ref()?.card.as_ref()
    }

    /// Where what the card is about stands now. A card goes with its place: when that leaves the screen,
    /// the card does.
    pub fn card_follows(&mut self, place: Option<[f32; 8]>) {
        let Some(card) = self.open.as_mut().and_then(|open| open.card.as_mut()) else {
            return;
        };
        if card.of.is_some() && card.quad.is_some() && place.is_none() {
            self.open = None;
        } else {
            card.quad = place;
        }
    }

    /// The field put up for `writing`, with `held` in it or what Escape left of the same.
    fn write(&mut self, writing: Writing, held: String) {
        let Some(open) = &mut self.open else {
            return;
        };
        self.stage = self.stage.wrapping_add(1);
        open.writing = Some(writing);
        let earlier = left_of(open.about, writing)
            .and_then(|left| self.left.iter().position(|(of, _)| *of == left))
            .map(|at| self.left.remove(at).1);
        // not a repair: nothing was left behind, so the field begins with what is there.
        open.text = earlier.unwrap_or_else(|| held.clone());
        open.held = held;
    }

    /// The box read and not written in.
    fn read(&mut self) {
        if let Some(open) = &mut self.open {
            self.stage = self.stage.wrapping_add(1);
            open.writing = None;
            open.deed = None;
            open.text.clear();
            open.held.clear();
        }
    }

    /// The page is being clicked on `annotation`, or on none, with these popups `open`: where the click
    /// opens the annotation's, the box is put up, and where it closes it, nothing is.
    pub fn clicked(&mut self, annotation: Option<ObjectId>, open: &[PopupWindow]) {
        self.pointed = None;
        self.clicked = annotation.filter(|&annotation| {
            !open
                .iter()
                .any(|window| owner(window) == annotation || window.annotation == annotation)
        });
    }

    /// [`Self::clicked`] of what is at `at`, which is taken up when the viewer has said what that is
    /// ([`Self::follow`]).
    pub fn clicked_at(&mut self, viewer: &dyn Answering, at: (f32, f32), open: Vec<PopupWindow>) {
        let there = Query::Annotation(viewer_core::Holding::At(at));
        if !viewer.knows(there) {
            self.clicked = None;
            self.pointed = Some((at, open));
            return;
        }
        let comment = match viewer.query(there) {
            viewer_core::Answer::Annotation { annotation, .. } => Some(annotation),
            _ => None,
        };
        self.clicked(comment, &open);
    }

    /// The box of `annotation`, asked for by name: from a menu, or because the keyboard is on it.
    pub fn open_on(&mut self, viewer: &dyn Answering, annotation: ObjectId) -> Came {
        let windows = crate::popup::open(viewer);
        let of_it =
            |window: &&PopupWindow| owner(window) == annotation || window.annotation == annotation;
        if let Some(window) = windows.iter().find(of_it) {
            self.put_up(About::Comment(owner(window)), Some(window.clone()), false);
            return Came::default();
        }
        self.put_up(About::Comment(annotation), None, true);
        Came {
            send: vec![Command::Activate(annotation)],
            said: None,
            show_signed: None,
        }
    }

    /// The popups now open, at each placement: the box follows its comment, comes where a click
    /// opened one, and goes where its comment is out of sight. Returns whether anything of it
    /// changed.
    ///
    /// A viewer that has not said which popups are open now has closed none, and the box stays.
    pub fn follow(&mut self, viewer: &dyn Answering, windows: &[PopupWindow]) -> bool {
        if let Some((at, open)) = self.pointed.take() {
            self.clicked_at(viewer, at, open);
        }
        if let Some(clicked) = self.clicked
            && let Some(window) = windows
                .iter()
                .find(|window| owner(window) == clicked || window.annotation == clicked)
        {
            self.put_up(About::Comment(owner(window)), Some(window.clone()), false);
            return true;
        }
        let Some(open) = &mut self.open else {
            return false;
        };
        let comment = match open.about {
            About::Comment(comment) => comment,
            About::Card => return false,
            About::New(place) => {
                let gone = place.now(viewer).is_none() && place.is_known(viewer);
                if gone {
                    self.leave_the_words();
                    self.open = None;
                }
                return gone;
            }
        };
        let now = windows
            .iter()
            .find(|window| owner(window) == comment || window.annotation == comment);
        match now {
            Some(window) => {
                open.awaited = false;
                let changed = open.seen.as_ref() != Some(window);
                if changed {
                    open.about = About::Comment(owner(window));
                    open.seen = Some(window.clone());
                }
                changed
            }
            None if !viewer.knows(Query::Popups) => false,
            // What was asked for has no words to show, as a sound has not.
            None if open.awaited => {
                self.open = None;
                true
            }
            None => {
                self.leave_the_words();
                self.open = None;
                true
            }
        }
    }

    /// The popups a window draws beside the box: all but the one the box stands for.
    #[must_use]
    pub fn others(&self, windows: Vec<PopupWindow>) -> Vec<PopupWindow> {
        let Some(About::Comment(comment)) = self.open.as_ref().map(|open| open.about) else {
            return windows;
        };
        windows
            .into_iter()
            .filter(|window| owner(window) != comment && window.annotation != comment)
            .collect()
    }

    /// What the field holds now, as a person typed it.
    pub fn typed(&mut self, text: String) {
        if let Some(open) = &mut self.open {
            open.text = text;
        }
    }

    /// What the field holds.
    #[must_use]
    pub fn text(&self) -> &str {
        self.open.as_ref().map_or("", |open| open.text.as_str())
    }

    /// Whether a press at `at` is on the comment the box is about, whose popup the page then closes
    /// itself.
    fn is_on_its_comment(&self, viewer: &dyn Answering, at: (f32, f32)) -> bool {
        let Some(About::Comment(comment)) = self.open.as_ref().map(|open| open.about) else {
            return false;
        };
        matches!(
            viewer.query(Query::Annotation(viewer_core::Holding::At(at))),
            viewer_core::Answer::Annotation { annotation, .. } if annotation == comment
        )
    }

    /// A press beside the box, at `at` where it was on the page: the words are kept and the box goes.
    pub fn pressed_beside(
        &mut self,
        viewer: &dyn Answering,
        preferences: &mut Preferences,
        at: Option<(f32, f32)>,
    ) -> Came {
        let on_it = at.is_some_and(|at| self.is_on_its_comment(viewer, at));
        let mut came = if self.is_writing() {
            self.keep(viewer, preferences)
        } else {
            Came::default()
        };
        // What waited for a name goes no further than the name.
        if on_it {
            self.leave_the_words();
            self.open = None;
        } else {
            came.send.extend(self.close());
        }
        came
    }

    /// Escape, the button *Close*, or the document leaving the front: nothing is written. One step at a
    /// time: an answer is left first, then the box.
    pub fn leave(&mut self) -> Came {
        let Some(open) = &self.open else {
            return Came::default();
        };
        let wrote = open.writing.is_some() && open.text != open.held && !open.text.is_empty();
        let named = matches!(open.writing, Some(Writing::Name(_)));
        let back_to_reading = open.writing.is_some() && matches!(open.about, About::Comment(_));
        self.leave_the_words();
        let send = if back_to_reading {
            self.read();
            Vec::new()
        } else {
            self.close()
        };
        Came {
            send,
            said: (wrote && !named).then_some(WAITING),
            show_signed: None,
        }
    }

    /// The box closed at once, its popup with it; what stands in it waits.
    fn close(&mut self) -> Vec<Command> {
        self.leave_the_words();
        let Some(open) = self.open.take() else {
            return Vec::new();
        };
        open.seen
            .map(|window| Command::Activate(window.annotation))
            .into_iter()
            .collect()
    }

    /// What was typed and not kept is put by.
    fn leave_the_words(&mut self) {
        let Some(open) = &mut self.open else {
            return;
        };
        let text = std::mem::take(&mut open.text);
        if text.trim().is_empty() || text == open.held {
            return;
        }
        if let Some(left) = open
            .writing
            .and_then(|writing| left_of(open.about, writing))
        {
            self.left.retain(|(of, _)| *of != left);
            if self.left.len() >= MOST_LEFT {
                self.left.remove(0);
            }
            self.left.push((left, text));
        }
    }

    /// The field kept: a note made, its words changed, an answer written or a name given. Empty, it
    /// leaves nothing behind.
    pub fn keep(&mut self, viewer: &dyn Answering, preferences: &mut Preferences) -> Came {
        let Some(open) = &mut self.open else {
            return Came::default();
        };
        let Some(writing) = open.writing else {
            return Came::default();
        };
        let text = std::mem::take(&mut open.text);
        let empty = text.trim().is_empty();
        let deed = open.deed.take();
        match (writing, open.about) {
            (Writing::Note, About::New(place)) => {
                self.open = None;
                Came {
                    send: place
                        .now(viewer)
                        .filter(|_| !empty)
                        .map(|at| Command::Edit(Edit::Note { at, text }))
                        .into_iter()
                        .collect(),
                    said: None,
                    show_signed: None,
                }
            }
            (Writing::Words, About::Comment(annotation)) => {
                let changed = text != open.held;
                self.read();
                Came {
                    send: changed
                        .then_some(Command::Edit(Edit::SetNoteText { annotation, text }))
                        .into_iter()
                        .collect(),
                    said: None,
                    show_signed: None,
                }
            }
            (Writing::Reply, About::Comment(to)) => {
                self.read();
                Came {
                    send: (!empty)
                        .then_some(Command::Edit(Edit::Reply { to, text }))
                        .into_iter()
                        .collect(),
                    said: None,
                    show_signed: None,
                }
            }
            (Writing::Name(then), About::Comment(_)) => {
                let mut send: Vec<Command> =
                    preferences.name_the_reader(&text).into_iter().collect();
                match then {
                    Then::Reply => {
                        self.write(Writing::Reply, String::new());
                        Came {
                            send,
                            ..Came::default()
                        }
                    }
                    Then::Deed if empty => {
                        self.read();
                        Came {
                            send,
                            said: Some(NAMELESS),
                            show_signed: None,
                        }
                    }
                    Then::Deed => {
                        self.read();
                        send.extend(deed.map(Command::Edit));
                        Came {
                            send,
                            ..Came::default()
                        }
                    }
                }
            }
            // A new note's box writes the note, and a comment's never does.
            (Writing::Note, About::Comment(_)) | (_, About::New(_) | About::Card) => {
                Came::default()
            }
        }
    }

    /// The states of the comment, and whether the reader's own is *done*.
    fn is_done(&self, reader: &str) -> bool {
        self.open
            .as_ref()
            .and_then(|open| open.seen.as_ref().map(|seen| (open.about, seen)))
            .is_some_and(|(about, seen)| {
                let About::Comment(comment) = about else {
                    return false;
                };
                reading::states(&seen.replies)
                    .get(&comment)
                    .into_iter()
                    .flatten()
                    .any(|(who, state)| *who == reader && *state == CommentState::Completed.state())
            })
    }

    /// `button` pressed.
    pub fn press(
        &mut self,
        viewer: &dyn Answering,
        preferences: &mut Preferences,
        button: Button,
    ) -> Came {
        match button {
            Button::Keep => self.keep(viewer, preferences),
            Button::ShowSigned => Came {
                show_signed: self.card().and_then(|card| card.shows),
                send: self.close(),
                said: None,
            },
            Button::Close => {
                if self.is_writing() {
                    return self.leave();
                }
                Came {
                    send: self.close(),
                    said: None,
                    show_signed: None,
                }
            }
            Button::Change => {
                let words = self.open.as_ref().and_then(|open| {
                    let seen = open.seen.as_ref()?;
                    // The note may be another than the window's own: a group's words are its first's.
                    seen.note.map(|note| (note, seen.text.clone()))
                });
                if let Some((note, text)) = words
                    && !viewer.refuses(pdf_model::restriction::Operation::Annotate, Some(note))
                {
                    if let Some(open) = &mut self.open {
                        open.about = About::Comment(note);
                    }
                    self.write(Writing::Words, text.unwrap_or_default());
                }
                Came::default()
            }
            Button::Reply => {
                if !matches!(
                    self.open.as_ref().map(|open| open.about),
                    Some(About::Comment(_))
                ) {
                    return Came {
                        send: Vec::new(),
                        said: Some(NO_BOX),
                        show_signed: None,
                    };
                }
                if preferences.asks_for_a_name() {
                    self.write(Writing::Name(Then::Reply), String::new());
                } else {
                    self.write(Writing::Reply, String::new());
                }
                Came::default()
            }
            Button::Done => {
                let state = if self.is_done(&preferences.author_text()) {
                    CommentState::NothingIndicated
                } else {
                    CommentState::Completed
                };
                self.set(preferences, state)
            }
        }
    }

    /// `state` set on the comment the box is about, in the reader's name.
    pub fn set(&mut self, preferences: &mut Preferences, state: CommentState) -> Came {
        let Some(About::Comment(to)) = self.open.as_ref().map(|open| open.about) else {
            return Came {
                send: Vec::new(),
                said: Some(NO_BOX),
                show_signed: None,
            };
        };
        let deed = Edit::State { to, state };
        if preferences.author_text().is_empty() {
            return self.ask_for_a_name(deed);
        }
        Came {
            send: vec![Command::Edit(deed)],
            said: None,
            show_signed: None,
        }
    }

    /// The box asks whose name `deed` is to be in, and does it when the name is kept. `deed` is whole, so
    /// that what was asked of several comments is done to all of them and not to the box's alone.
    pub fn ask_for_a_name(&mut self, deed: Edit) -> Came {
        if !self.is_on_a_comment() {
            return Came {
                send: Vec::new(),
                said: Some(NO_BOX),
                show_signed: None,
            };
        }
        self.write(Writing::Name(Then::Deed), String::new());
        if let Some(open) = &mut self.open {
            open.deed = Some(deed);
        }
        Came::default()
    }

    /// The box as a window draws it, or nothing where none is up or its comment is not there yet.
    #[must_use]
    pub fn shown(&self, viewer: &dyn Answering, preferences: &Preferences) -> Option<Shown> {
        use pdf_model::restriction::Operation;
        let open = self.open.as_ref()?;
        let locked = |annotation| {
            viewer
                .refuses(Operation::Annotate, annotation)
                .then_some(LOCKED)
        };
        let field = open.writing.map(|writing| Field {
            label: match writing {
                Writing::Note => "Note".to_owned(),
                Writing::Words => "What the note says".to_owned(),
                Writing::Reply => "Your answer".to_owned(),
                Writing::Name(_) => WHOSE.to_owned(),
            },
            text: open.text.clone(),
            one_line: matches!(writing, Writing::Name(_)),
        });
        let writes = || vec![plain(Button::Keep), plain(Button::Close)];
        let seen = match (&open.about, &open.seen) {
            (About::New(place), _) => {
                let at = place.now(viewer)?;
                return Some(Shown {
                    stage: self.stage,
                    name: "New note".to_owned(),
                    who: String::new(),
                    when: String::new(),
                    words: String::new(),
                    states: Vec::new(),
                    thread: Vec::new(),
                    more: 0,
                    field,
                    buttons: writes(),
                    about: if open.of_words {
                        place::with_the_marking(viewer, at)
                    } else {
                        (at.0, at.1, 0.0, 0.0)
                    },
                });
            }
            (About::Card, _) => return Some(self.card_shown(open.card.as_ref()?, viewer)),
            (About::Comment(_), Some(seen)) => seen,
            (About::Comment(_), None) => return None,
        };
        let comment = owner(seen);
        let who = reading::name(seen.title.as_deref());
        let (thread, more) = thread(comment, &seen.replies);
        let buttons = if open.writing.is_some() {
            writes()
        } else {
            let answers = locked(None);
            let mut buttons = vec![
                ShownButton {
                    button: Button::Reply,
                    on: None,
                    dimmed: answers,
                },
                ShownButton {
                    button: Button::Done,
                    on: Some(self.is_done(&preferences.author_text())),
                    dimmed: answers,
                },
            ];
            if let Some(note) = seen.note {
                buttons.push(ShownButton {
                    button: Button::Change,
                    on: None,
                    dimmed: locked(Some(note)),
                });
            }
            buttons.push(plain(Button::Close));
            buttons
        };
        Some(Shown {
            stage: self.stage,
            name: if who.is_empty() {
                "Comment".to_owned()
            } else {
                format!("Comment by {who}")
            },
            when: reading::when(seen.modified.as_ref()),
            words: if open.writing == Some(Writing::Words) {
                String::new()
            } else {
                // not a repair: a comment without words says nothing, and the box says so by its
                // head and its answers alone.
                reading::words(seen.text.as_deref().unwrap_or_default())
            },
            who,
            states: reading::said_of(&reading::states(&seen.replies), comment),
            thread,
            more,
            field,
            buttons,
            about: place::of_the_comment(viewer, comment, seen),
        })
    }

    /// The box with a card in it, which nobody writes in.
    fn card_shown(&self, card: &Card, viewer: &dyn Answering) -> Shown {
        let shows = card.shows.map(|_| plain(Button::ShowSigned));
        Shown {
            stage: self.stage,
            name: card.who.clone(),
            who: card.who.clone(),
            when: String::new(),
            words: card.words.clone(),
            states: Vec::new(),
            thread: Vec::new(),
            more: 0,
            field: None,
            buttons: shows.into_iter().chain([plain(Button::Close)]).collect(),
            about: card
                .quad
                .map_or_else(|| place::in_the_middle(viewer), crate::geometry::bounds),
        }
    }
}

/// A button that can be pressed and is neither on nor off.
const fn plain(button: Button) -> ShownButton {
    ShownButton {
        button,
        on: None,
        dimmed: None,
    }
}

/// What words left in `writing` would be put back into.
const fn left_of(about: About, writing: Writing) -> Option<Left> {
    match (writing, about) {
        (Writing::Note, About::New(_)) => Some(Left::Note),
        (Writing::Words, About::Comment(comment)) => Some(Left::Words(comment)),
        (Writing::Reply, About::Comment(comment)) => Some(Left::Reply(comment)),
        _ => None,
    }
}

/// Whether `comment` sets a state rather than says something.
fn is_a_state(comment: &Comment) -> bool {
    comment.state.is_some()
}
