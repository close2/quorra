//! The box of a note and the bar at the marked words, as this window hands them to Qt (ADRs 11354,
//! 11355).
//!
//! What they say and what a press does is [`viewer_host::noting`]'s and
//! [`viewer_host::marked_bar`]'s; the widgets are `cpp/noting.cpp`'s.

use viewer_host::marked_bar::{self, By};
use viewer_host::menu::ENTRIES;
use viewer_host::native_window::NativeWindow as _;
use viewer_host::noting::{self, Button, Came, MARGIN, Noting};

use crate::bridge::ffi::{QtAnswer, QtBoxButton, QtCommandEntry, QtNoteBox, QtSpot};

use super::Host;

/// Nothing marked changed, for `QtUpdate::marked`.
pub(super) const NOTHING: u8 = 0;
/// Words were marked, and the bar's place is asked for.
const COMES: u8 = 1;
/// The bar goes.
const GOES: u8 = 2;
/// The keyboard goes into the bar.
const ENTERED: u8 = 3;

/// The box's buttons, each at the number Qt knows it by.
const BUTTONS: [Button; 6] = [
    Button::Reply,
    Button::Done,
    Button::Change,
    Button::Keep,
    Button::Close,
    Button::ShowSigned,
];

/// The number of `button`.
fn numbered(button: Button) -> u8 {
    match button {
        Button::Reply => 0,
        Button::Done => 1,
        Button::Change => 2,
        Button::Keep => 3,
        Button::Close => 4,
        Button::ShowSigned => 5,
    }
}

impl Host {
    /// The box as it is now, and whether it stands as the one Qt has.
    pub(crate) fn note_box(&mut self) -> QtNoteBox {
        let shown = noting::shown(&self.state);
        let stands = match (&self.note_box, &shown) {
            (Some(there), Some(now)) => there.stands_as(now),
            (there, now) => there.is_none() && now.is_none(),
        };
        self.note_box.clone_from(&shown);
        let Some(shown) = shown else {
            return QtNoteBox {
                stands,
                ..QtNoteBox::default()
            };
        };
        let more = shown.left_out().unwrap_or_default();
        let field = shown.field;
        QtNoteBox {
            up: true,
            stands,
            name: shown.name,
            who: shown.who,
            when: shown.when,
            words: shown.words,
            states: shown.states,
            thread: shown
                .thread
                .into_iter()
                .map(|line| QtAnswer {
                    depth: u32::try_from(line.depth).unwrap_or(u32::MAX).min(8),
                    who: if line.who.is_empty() {
                        "Answer".to_owned()
                    } else {
                        line.who
                    },
                    when: line.when,
                    words: line.words,
                    states: line.states,
                })
                .collect(),
            more,
            has_field: field.is_some(),
            one_line: field.as_ref().is_some_and(|field| field.one_line),
            field_label: field
                .as_ref()
                .map_or_else(String::new, |field| field.label.clone()),
            field_text: field.map_or_else(String::new, |field| field.text),
            buttons: shown
                .buttons
                .iter()
                .map(|shown| QtBoxButton {
                    which: numbered(shown.button),
                    label: shown.button.label().to_owned(),
                    // not a repair: a button that can be pressed says what it will do.
                    tip: shown.dimmed.unwrap_or(shown.button.tip()).to_owned(),
                    enabled: shown.dimmed.is_none(),
                    ticks: shown.on.is_some(),
                    on: shown.on == Some(true),
                })
                .collect(),
        }
    }

    /// Where a box of this size stands, all in device pixels of the page.
    pub(crate) fn note_box_place(&self, wide: f32, tall: f32) -> QtSpot {
        let Some(shown) = &self.note_box else {
            return QtSpot::default();
        };
        let (x, y) = noting::beside(
            shown.about,
            (wide, tall),
            self.free_of_rows(),
            MARGIN * self.scale,
        );
        QtSpot { stands: true, x, y }
    }

    /// The part of the page none of the window's rows lies over, in device pixels.
    fn free_of_rows(&self) -> (f32, f32, f32, f32) {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a window's lengths in pixels, far inside f32's exact integers"
        )]
        let (above, wide, tall) = (
            self.message_row().saturating_add(self.bar_row()) as f32,
            self.state.viewport.0 as f32,
            self.state.viewport.1 as f32,
        );
        (0.0, above, wide, (tall - above).max(0.0))
    }

    /// The box's field says this now.
    pub(crate) fn note_box_typed(&mut self, text: &str) {
        let noting = &mut self.state.showing.noting;
        // The field spells every break one way; those the person did not change are the note's.
        let text = viewer_host::c_text::with_its_breaks(noting.text(), text);
        noting.typed(text);
    }

    /// The box's button of this number was pressed.
    pub(crate) fn note_box_press(&mut self, which: u8) {
        if let Some(&button) = BUTTONS.get(usize::from(which)) {
            self.at_the_note_box(|noting, viewer, preferences| {
                noting.press(viewer, preferences, button)
            });
        }
    }

    /// Escape in the box.
    pub(crate) fn note_box_leave(&mut self) {
        self.at_the_note_box(|noting, _, _| noting.leave());
    }

    /// A comment's window was pressed: its box comes in its place. `number` and `generation` are the
    /// popup's, as [`Self::popups`] named it.
    pub(crate) fn open_note(&mut self, number: u32, generation: u16) {
        let popup = pdf_syntax::ObjectId::new(number, generation);
        if self.popups_in != Some(self.state.showing.sitting()) {
            self.say(viewer_host::in_order::NOT_THERE_ANY_MORE);
            return;
        }
        let comment = self
            .popups_shown
            .iter()
            .find(|window| window.annotation == popup)
            .map(|window| window.parent.unwrap_or(window.annotation));
        if let Some(comment) = comment {
            self.at_the_note_box(|noting, viewer, _| noting.open_on(viewer, comment));
        }
    }

    /// Something done at the box, and the box as it is afterwards.
    pub(super) fn at_the_note_box(
        &mut self,
        done: impl FnOnce(
            &mut Noting,
            &dyn viewer_host::answering::Answering,
            &mut viewer_host::Preferences,
        ) -> Came,
    ) {
        noting::at_the_box(self, done);
        self.mind_the_popups();
    }

    /// The popups and the box as the viewer answers them now.
    pub(super) fn mind_the_popups(&mut self) {
        let popups = viewer_host::popup::open(&self.state.viewer);
        let popups = noting::beside_the_popups(&mut self.state, popups);
        let sitting = Some(self.state.showing.sitting());
        if popups != self.popups_shown || sitting != self.popups_in {
            self.popups_in = sitting;
            self.update.popups = true;
            if !popups.is_empty() || !self.popups_shown.is_empty() {
                self.state.trace.say(
                    viewer_host::trace::Topic::Panel,
                    format_args!(
                        "{} of {} §12.5.6.14 popup window(s) placed",
                        viewer_host::popup::windows(&popups).len(),
                        popups.len()
                    ),
                );
            }
            self.popups_shown = popups;
        }
        self.update.note_box |= self.state.showing.noting.is_open() || self.note_box.is_some();
        self.update.chrome = true;
    }

    /// Words were marked, or a press let go of what was: the bar comes, or goes.
    pub(super) fn words_were_marked(&mut self, by: By) {
        self.state.showing.marked_bar.put_away();
        let comes = !self.state.presenting.full_screen()
            && !marked_bar::offered(&self.state.viewer, &super::context_menu::has).is_empty();
        self.marked_by = comes.then_some(by);
        self.update.marked = if comes { COMES } else { GOES };
    }

    /// The bar's commands, as indices of the command table.
    pub(crate) fn marked_bar(&self) -> Vec<usize> {
        marked_bar::offered(&self.state.viewer, &super::context_menu::has)
    }

    /// What a screen reader calls the bar.
    #[expect(
        clippy::unused_self,
        reason = "a method because the bridge declares every call into the window's `Host` on it"
    )]
    pub(crate) fn marked_bar_name(&self) -> String {
        marked_bar::NAME.to_owned()
    }

    /// The command at `index` as a menu shows it now; none for no such command.
    pub(crate) fn command_at(&self, index: usize) -> Vec<QtCommandEntry> {
        ENTRIES
            .get(index)
            .map(|entry| self.entry_in_a_menu(index, entry))
            .into_iter()
            .collect()
    }

    /// Where a bar of this size stands beside what was marked, all in device pixels of the page; none
    /// where it would cover a marked word.
    pub(crate) fn marked_bar_place(&mut self, wide: f32, tall: f32) -> QtSpot {
        let room = self.free_of_rows();
        let Some(by) = self.marked_by.take() else {
            return QtSpot::default();
        };
        let place = self.state.showing.marked_bar.after_marking(
            &self.state.viewer,
            by,
            (wide, tall),
            room,
            self.scale,
        );
        let Some((x, y)) = place else {
            return QtSpot::default();
        };
        self.state.trace.say(
            viewer_host::trace::Topic::Events,
            format_args!("the bar at the marked words is up at {x:.0} {y:.0}"),
        );
        QtSpot { stands: true, x, y }
    }

    /// The bar goes. Whether it was up.
    pub(super) fn put_the_bar_away(&mut self) -> bool {
        self.marked_by = None;
        let was = self.state.showing.marked_bar.put_away();
        if was {
            self.update.marked = GOES;
        }
        was
    }

    /// A key while the bar is up: Tab goes into it, Escape takes it away and does nothing more, and
    /// any other takes it away and goes on. Whether the key is spent.
    pub(super) fn key_at_the_bar(&mut self, key: viewer_host::Key, plain: bool) -> bool {
        if self.state.showing.marked_bar.place().is_none() {
            return false;
        }
        if plain && key == viewer_host::Key::Tab {
            self.update.marked = ENTERED;
            return true;
        }
        self.put_the_bar_away();
        key == viewer_host::Key::Escape
    }

    /// The pointer moved with no button down.
    pub(super) fn the_pointer_leaves_the_bar(&mut self, at: (f32, f32)) {
        if self.state.showing.marked_bar.pointer_at(at, self.scale) {
            self.update.marked = GOES;
        }
    }

    /// Enter with the *Note* tool in the hand. Whether it was.
    pub(super) fn note_by_enter(&mut self) -> bool {
        let took = noting::tool_by_key(self);
        if took {
            self.mind_the_popups();
        }
        took
    }

    /// `n`, or an act that is about the box.
    pub(super) fn note_act(&mut self, act: viewer_host::WindowAct) {
        if act == viewer_host::WindowAct::Note {
            if let Some(said) = noting::note_by_key(self) {
                self.say(said);
            }
        } else {
            noting::named(self, act);
        }
        self.mind_the_popups();
    }
}
