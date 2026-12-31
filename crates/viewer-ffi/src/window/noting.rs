//! The box of a note and the bar at the marked words, for a C caller's window (ADR 11421).
//!
//! What they say and what a press does is [`viewer_host::noting`]'s and [`viewer_host::marked_bar`]'s.
//! The window carries it out and owes the caller two records: `QUORRA_OWED_NOTE_BOX`, at which it reads
//! the box as it is now, and `QUORRA_OWED_MARKED_BAR`, at which it puts the bar up, gives it the keyboard
//! or takes it away. Where either stands is asked for the size it came to have.

use pdf_syntax::ObjectId;
use viewer_host::answering::Answering;
use viewer_host::marked_bar::{self, By};
use viewer_host::native_window::NativeWindow as _;
use viewer_host::noting::{self, Button, Came, MARGIN, Noting, Shown as Box};
use viewer_host::{Key, Preferences, WindowAct, c_text};

use super::Window;
use super::owed::Owed;
use crate::{Status, answers::Popups};

/// The words being marked in a window.
#[derive(Debug, Default)]
pub(super) struct Marking {
    /// Where the press that is down on the page was last heard of: its end may have marked words.
    pub(super) pressed: Option<(f32, f32)>,
    /// How the words were marked that a bar is to come for, until its place is asked.
    by: Option<By>,
}

/// What becomes of the bar at the marked words: `QUORRA_MARKED_BAR_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum BarKind {
    /// It goes.
    Goes = 0,
    /// Words were marked: it is made, and its place asked for.
    Comes = 1,
    /// The keyboard goes into it.
    Entered = 2,
}

/// The box's buttons as a caller names them: `QUORRA_BOX_BUTTON_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum BoxButtonKind {
    /// Writes an answer.
    Reply = 0,
    /// Marks the comment as dealt with.
    Done = 1,
    /// Changes the note's own words.
    Change = 2,
    /// Keeps what was typed.
    Keep = 3,
    /// Closes the box.
    Close = 4,
    /// Opens the document as the signature the box is about signed it.
    ShowSigned = 5,
}

impl BoxButtonKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Reply,
            1 => Self::Done,
            2 => Self::Change,
            3 => Self::Keep,
            4 => Self::Close,
            5 => Self::ShowSigned,
            _ => return None,
        })
    }

    const fn of(button: Button) -> Self {
        match button {
            Button::Reply => Self::Reply,
            Button::Done => Self::Done,
            Button::Change => Self::Change,
            Button::Keep => Self::Keep,
            Button::Close => Self::Close,
            Button::ShowSigned => Self::ShowSigned,
        }
    }

    const fn button(self) -> Button {
        match self {
            Self::Reply => Button::Reply,
            Self::Done => Button::Done,
            Self::Change => Button::Change,
            Self::Keep => Button::Keep,
            Self::Close => Button::Close,
            Self::ShowSigned => Button::ShowSigned,
        }
    }
}

/// What is read of a box: `QUORRA_BOX_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum BoxTextKind {
    /// What a screen reader calls the box.
    Name = 0,
    /// Who wrote the comment.
    Who = 1,
    /// When it was last changed.
    When = 2,
    /// What it says.
    Words = 3,
    /// What others and the reader marked it as, a line for each.
    States = 4,
    /// The sentence for the answers that are not shown.
    More = 5,
    /// What the field is for.
    FieldLabel = 6,
    /// What the field holds.
    FieldText = 7,
    /// Who wrote an answer.
    AnswerWho = 8,
    /// When.
    AnswerWhen = 9,
    /// What it says.
    AnswerWords = 10,
    /// What it was marked as, a line for each.
    AnswerStates = 11,
    /// The name of a button.
    ButtonLabel = 12,
    /// What it will do, or why it cannot do it now.
    ButtonTip = 13,
}

impl BoxTextKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Name,
            1 => Self::Who,
            2 => Self::When,
            3 => Self::Words,
            4 => Self::States,
            5 => Self::More,
            6 => Self::FieldLabel,
            7 => Self::FieldText,
            8 => Self::AnswerWho,
            9 => Self::AnswerWhen,
            10 => Self::AnswerWords,
            11 => Self::AnswerStates,
            12 => Self::ButtonLabel,
            13 => Self::ButtonTip,
            _ => return None,
        })
    }
}

/// The box as it was when the caller read it: `quorra_note_box`.
#[derive(Debug)]
pub struct NoteBox(Box);

impl NoteBox {
    /// Whether it writes: 0 without a field, 1 with one of many lines and 2 with one of one line.
    #[must_use]
    pub fn field(&self) -> u32 {
        self.0
            .field
            .as_ref()
            .map_or(0, |field| if field.one_line { 2 } else { 1 })
    }

    /// How many answers it shows.
    #[must_use]
    pub const fn answers(&self) -> usize {
        self.0.thread.len()
    }

    /// How many buttons it has.
    #[must_use]
    pub const fn buttons(&self) -> usize {
        self.0.buttons.len()
    }

    /// How far the answer at `index` stands in from the comment, 0 for an answer to the comment itself.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the answers.
    pub fn depth(&self, index: usize) -> Result<usize, Status> {
        let line = self.0.thread.get(index).ok_or(Status::OutOfRange)?;
        Ok(line.depth)
    }

    /// The button at `index`: which, whether it can do something now, and whether it is a tick that is
    /// on, `None` for one that is no tick.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the buttons.
    pub fn button(&self, index: usize) -> Result<(BoxButtonKind, bool, Option<bool>), Status> {
        let shown = self.0.buttons.get(index).ok_or(Status::OutOfRange)?;
        let which = BoxButtonKind::of(shown.button);
        Ok((which, shown.dimmed.is_none(), shown.on))
    }

    /// A text of the box, `index` read for one that is an answer's or a button's.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the answers or the buttons.
    pub fn text(&self, part: BoxTextKind, index: usize) -> Result<String, Status> {
        let shown = &self.0;
        let answer = || shown.thread.get(index).ok_or(Status::OutOfRange);
        let button = || shown.buttons.get(index).ok_or(Status::OutOfRange);
        let field = shown.field.as_ref();
        Ok(match part {
            BoxTextKind::Name => shown.name.clone(),
            BoxTextKind::Who => shown.who.clone(),
            BoxTextKind::When => shown.when.clone(),
            BoxTextKind::Words => shown.words.clone(),
            BoxTextKind::States => shown.states.join("\n"),
            BoxTextKind::More => shown.left_out().unwrap_or_default(),
            BoxTextKind::FieldLabel => field.map_or_default(|field| field.label.clone()),
            BoxTextKind::FieldText => field.map_or_default(|field| field.text.clone()),
            BoxTextKind::AnswerWho => match answer()?.who.as_str() {
                "" => "Answer".to_owned(),
                who => who.to_owned(),
            },
            BoxTextKind::AnswerWhen => answer()?.when.clone(),
            BoxTextKind::AnswerWords => answer()?.words.clone(),
            BoxTextKind::AnswerStates => answer()?.states.join("\n"),
            BoxTextKind::ButtonLabel => button()?.button.label().to_owned(),
            BoxTextKind::ButtonTip => {
                let shown = button()?;
                // not a repair: a button that can be pressed says what it will do.
                shown.dimmed.unwrap_or(shown.button.tip()).to_owned()
            }
        })
    }

    /// Whether `other` is this box in the same stage saying the same, so that a caller moves the one it
    /// has and leaves what is being typed in it alone.
    #[must_use]
    pub fn stands_as(&self, other: &Self) -> bool {
        self.0.stands_as(&other.0)
    }
}

/// What of a box a caller was told: whether it is the same one, and at the same place.
fn unchanged(told: Option<&Box>, now: Option<&Box>) -> bool {
    match (told, now) {
        (Some(told), Some(now)) => told.about == now.about && told.stands_as(now),
        (told, now) => told.is_none() && now.is_none(),
    }
}

impl Window {
    /// The box as it is now, or nothing while none is up.
    #[must_use]
    pub fn note_box(&self) -> Option<NoteBox> {
        noting::shown(&self.state).map(NoteBox)
    }

    /// Where a box of `size` stands in `room`, the part of the page nothing of the caller's lies over,
    /// all in device pixels of the viewport.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] while no box is up.
    pub fn note_box_place(
        &self,
        size: (f32, f32),
        room: (f32, f32, f32, f32),
    ) -> Result<(f32, f32), Status> {
        let shown = noting::shown(&self.state).ok_or(Status::NoAnswer)?;
        Ok(noting::beside(shown.about, size, room, MARGIN * self.scale))
    }

    /// The box's field says this now.
    pub fn note_box_typed(&mut self, text: &str) {
        let noting = &mut self.state.showing.noting;
        // The field spells every break one way; those the person did not change are the note's.
        let text = c_text::with_its_breaks(noting.text(), text);
        noting.typed(text);
    }

    /// A button of the box was pressed.
    pub fn note_box_press(&mut self, which: BoxButtonKind) {
        self.at_the_note_box(|noting, viewer, preferences| {
            noting.press(viewer, preferences, which.button())
        });
        self.settle();
    }

    /// Escape in the box: an answer that is being written is left first, then the box.
    pub fn note_box_leave(&mut self) {
        self.at_the_note_box(|noting, _, _| noting.leave());
        self.settle();
    }

    /// The window of a comment was pressed: its box comes in its place. `popup` is the popup as
    /// [`Self::popups`] named it; nothing happens for one that is not open any more, which is said.
    pub fn open_note(&mut self, popup: ObjectId) {
        let open = viewer_host::popup::open(&self.state.viewer);
        let comment = open
            .iter()
            .find(|window| window.annotation == popup)
            .map(|window| window.parent.unwrap_or(window.annotation));
        match comment {
            Some(comment) => self.open_the_box_of(comment),
            None => self.say(viewer_host::in_order::NOT_THERE_ANY_MORE),
        }
        self.settle();
    }

    /// The popups the caller draws: all but the one the box stands for.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no document is in front.
    pub fn popups(&self) -> Result<Popups, Status> {
        match self.state.viewer.query(viewer_core::Query::Popups) {
            viewer_core::Answer::Popups(windows) => {
                Ok(Popups::new(&self.state.showing.noting.others(windows)))
            }
            _ => Err(Status::NoAnswer),
        }
    }

    /// The box of `comment` put up.
    pub(super) fn open_the_box_of(&mut self, comment: ObjectId) {
        self.at_the_note_box(|noting, viewer, _| noting.open_on(viewer, comment));
    }

    /// Something done at the box, and the box as it is afterwards owed.
    pub(super) fn at_the_note_box(
        &mut self,
        done: impl FnOnce(&mut Noting, &dyn Answering, &mut Preferences) -> Came,
    ) {
        noting::at_the_box(self, done);
        self.owe_what_moved();
    }

    /// The box owed where it is another than the caller was told of, or stands elsewhere.
    pub(super) fn owe_the_box(&mut self) {
        let now = noting::shown(&self.state);
        if !unchanged(self.shown.note_box.as_ref(), now.as_ref()) {
            self.owing.owe(Owed::NoteBox);
        }
        self.shown.note_box = now;
    }

    /// `n`, or an act that is about the box.
    pub(super) fn note_act(&mut self, act: WindowAct) {
        if act == WindowAct::Note {
            if let Some(said) = noting::note_by_key(self) {
                self.say(said);
            }
        } else {
            noting::named(self, act);
        }
        self.owe_what_moved();
    }

    /// The bar's commands, as rows of the menus, and what a screen reader calls the bar.
    #[must_use]
    pub fn marked_bar(&self) -> (Vec<usize>, &'static str) {
        let has = &super::context_menu::has;
        (
            marked_bar::offered(&self.state.viewer, has),
            marked_bar::NAME,
        )
    }

    /// Words were marked, or a press let go of what was: the bar comes, or goes.
    pub(super) fn words_were_marked(&mut self, by: By) {
        let was = self.state.showing.marked_bar.put_away() || self.marking.by.is_some();
        let comes = !self.state.presenting.full_screen() && !self.marked_bar().0.is_empty();
        self.marking.by = comes.then_some(by);
        if comes || was {
            let kind = if comes { BarKind::Comes } else { BarKind::Goes };
            self.owing.owe(Owed::MarkedBar(kind));
        }
    }

    /// Where a bar of `size` stands beside what was marked, in `room`, all as for
    /// [`Self::note_box_place`]; asked once each time it comes.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no bar is asked for, or it would have to cover a marked word.
    pub fn marked_bar_place(
        &mut self,
        size: (f32, f32),
        room: (f32, f32, f32, f32),
    ) -> Result<(f32, f32), Status> {
        let by = self.marking.by.take().ok_or(Status::NoAnswer)?;
        let bar = &mut self.state.showing.marked_bar;
        bar.after_marking(&self.state.viewer, by, size, room, self.scale)
            .ok_or(Status::NoAnswer)
    }

    /// Escape in the bar, or a command of it chosen: it goes.
    pub fn marked_bar_leave(&mut self) {
        self.put_the_bar_away();
    }

    /// The bar goes. Whether it was up.
    pub(super) fn put_the_bar_away(&mut self) -> bool {
        let asked = self.marking.by.take().is_some();
        let was = self.state.showing.marked_bar.put_away();
        if was || asked {
            self.owing.owe(Owed::MarkedBar(BarKind::Goes));
        }
        was
    }

    /// A key while the bar is up: Tab goes into it, Escape takes it away and does nothing more, and any
    /// other takes it away and goes on. Whether the key is spent.
    pub(super) fn key_at_the_bar(&mut self, key: Key, plain: bool) -> bool {
        if self.state.showing.marked_bar.place().is_none() {
            return false;
        }
        if plain && key == Key::Tab {
            self.owing.owe(Owed::MarkedBar(BarKind::Entered));
            return true;
        }
        self.put_the_bar_away();
        key == Key::Escape
    }

    /// The pointer moved with no button down, to `at`.
    pub(super) fn the_pointer_leaves_the_bar(&mut self, at: (f32, f32)) {
        if self.state.showing.marked_bar.pointer_at(at, self.scale) {
            self.owing.owe(Owed::MarkedBar(BarKind::Goes));
        }
    }
}
