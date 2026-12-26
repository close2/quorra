//! What a press and a key wait for in this window, and where a key goes whose field has gone.
//!
//! This window keeps no text of its own and draws its own controls, so every key and every press here is
//! made into a command out of what the viewer answers with. [`viewer_host::in_order`] says why what waits
//! behind a page's read is done first; this is that rule at this window's two doors, the press on the page
//! and the key.

use viewer_core::{Answer, Query};
use viewer_host::in_order::Given;

use super::{Target, Typing};
use crate::app::App;

/// Whether what a person types still goes where they are typing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Keyboard {
    /// Every key goes where the window says the keyboard is.
    #[default]
    Settled,
    /// Keys went into a field while a turn waited that may take the field off the screen.
    BesideATurn,
    /// The field somebody was typing into has gone under their hands. A letter meant for it would be a
    /// command of the page's — `s` saves — so letters are kept from the page until a press or a key that
    /// types nothing says they have seen it.
    Astray,
}

impl App {
    /// Has done first what waits behind a read, for a press at a point of the page's viewport. Answers
    /// whether the same page of the same document still stands there; where it does not, the press is
    /// said and does nothing.
    pub(crate) fn ready_for_the_press(&mut self, at: (f32, f32)) -> bool {
        self.keyboard = Keyboard::Settled;
        if self.behind_the_turn.is_empty() {
            return true;
        }
        let given = Given::to_a_click(&self.viewer, at);
        let to_type = self.takes_typing(at);
        self.catch_up();
        if given.stands(&self.viewer) {
            return true;
        }
        println!("note: {}", viewer_host::in_order::NOT_THERE_ANY_MORE);
        if to_type {
            self.keyboard = Keyboard::Astray;
        }
        false
    }

    /// Whether a command that waited is still to be carried out, behind a read or in the hands of a pump
    /// (`viewer_host::native_window::WindowState::still_waits`).
    pub(crate) fn still_waits(&self) -> bool {
        !self.behind_the_turn.is_empty() || self.order.holds_some()
    }

    /// Whether the tab that was chosen has still to be brought to the viewer's front, so that every
    /// answer is about the document that was left
    /// (`viewer_host::native_window::WindowState::waits_for_its_document`).
    pub(crate) fn waits_for_its_document(&self) -> bool {
        self.still_waits()
            && self
                .viewer
                .in_front()
                .is_some_and(|front| front.document() != self.documents.focused())
    }

    /// Whether a press at a point puts the keyboard in a field or an annotation there.
    fn takes_typing(&self, at: (f32, f32)) -> bool {
        matches!(
            self.viewer.query(Query::FieldAt(at)),
            Answer::Field { value: Some(_), .. }
        ) || matches!(
            self.viewer.query(Query::FreeTextAt { at }),
            Answer::FreeText { .. }
        )
    }

    /// Has done first what a key on the page waits for ([`viewer_host::in_order::key_waits`]), and
    /// answers whether the key is still the page's to answer: not where it was typed for a field that has
    /// gone, nor where the control it was pressed on has lost the focus.
    pub(crate) fn ready_for_the_key(
        &mut self,
        key: viewer_host::Key,
        held: viewer_host::Modifiers,
    ) -> bool {
        use viewer_host::in_order;
        if self.is_typed_astray(key, held) {
            return false;
        }
        if !in_order::key_waits(&self.viewer, key, held, &self.behind_the_turn) {
            return true;
        }
        let given = Given::to_a_key(&self.viewer, key, held);
        self.catch_up();
        let stands = given.stands(&self.viewer);
        if !stands {
            println!("note: {}", in_order::NOT_THERE_ANY_MORE);
        }
        stands
    }

    /// Has done first what a key into a field or an open list waits for: both make an edit out of the
    /// value the field has. Where that takes the field or the list away, the keyboard is
    /// [`Keyboard::Astray`].
    pub(crate) fn ready_for_what_is_typed(&mut self) {
        let (typing, choosing) = (self.typing.is_some(), self.choosing.is_some());
        if !typing && !choosing {
            return;
        }
        let document = self.viewer.in_front();
        self.catch_up_before_an_edit();
        let gone = document != self.viewer.in_front()
            || (typing && !self.typing.is_some_and(|typing| self.stands(typing)))
            || (choosing && self.choices().is_none());
        if gone {
            self.typing = None;
            self.obscured = None;
            self.close_choices();
            self.keyboard = Keyboard::Astray;
        } else if typing && !self.behind_the_turn.is_empty() {
            self.keyboard = Keyboard::BesideATurn;
        }
    }

    /// Whether `key`, which no chrome over the page took, was typed for a field that has gone: it is said
    /// and does nothing. A key that types nothing ends that, and is the page's.
    fn is_typed_astray(&mut self, key: viewer_host::Key, held: viewer_host::Modifiers) -> bool {
        use viewer_host::Key as K;
        if self.keyboard != Keyboard::Astray {
            return false;
        }
        let moves = matches!(
            key,
            K::Escape
                | K::Tab
                | K::Home
                | K::End
                | K::Left
                | K::Right
                | K::Up
                | K::Down
                | K::PageUp
                | K::PageDown
        );
        if moves || held.ctrl {
            self.keyboard = Keyboard::Settled;
            return false;
        }
        println!(
            "note: {} (Escape or a click on the page gives the page its keys back)",
            viewer_host::in_order::NOT_THERE_ANY_MORE
        );
        true
    }

    /// Whether what is being typed into is still on the screen to take a key.
    fn stands(&self, typing: Typing) -> bool {
        matches!(typing.target, Target::Note(_)) || self.aimed(typing).is_some()
    }

    /// After a read was taken in and what waited behind it carried out: letters typed beside a turn go on
    /// coming for a moment after the turn has taken their field away.
    pub(crate) fn mind_the_keyboard(&mut self) {
        if self.keyboard == Keyboard::BesideATurn && self.behind_the_turn.is_empty() {
            self.keyboard = if self.typing.is_some() {
                Keyboard::Settled
            } else {
                Keyboard::Astray
            };
        }
    }
}
