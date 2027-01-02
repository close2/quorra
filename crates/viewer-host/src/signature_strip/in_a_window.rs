//! The strip in a window that holds its viewer: once for the GTK and the Qt window and the C interface's.

use viewer_core::{Command, PageTarget};

use super::{NOTHING_TO_SHOW, Of, Room, Strip, TURNED_OFF, TURNED_ON, card};
use crate::keys::{Hold, WindowAct};
use crate::native_window::{NativeWindow, WindowState};
use crate::noting::Noting;
use crate::signed_changes::Compared;

/// The strip and the card that is up, brought up to the viewer as it stands: called where a window has the
/// popups brought up to it, which is at every frame.
pub(crate) fn follow(state: &mut WindowState) {
    let room = Room {
        viewport: state.viewport,
        scale: state.strip_scale,
        presents: state.presenting.full_screen(),
    };
    let document = state.documents.focused();
    state
        .signed_changes
        .in_view(document, state.viewer.pages_in_sight());
    let compared = state.signed_changes.of(&state.viewer, document);
    state.strip.follow(&mut state.viewer, room, compared);
    if !state.viewer.looks_as_signed() {
        state.messages.looked_enough();
    }
    card_follows(&state.strip, &mut state.showing.noting);
}

/// The card stands where what it is of stands now, and goes with it.
pub fn card_follows(strip: &Strip, noting: &mut Noting) {
    if let Some(of) = noting.told() {
        noting.card_follows(strip.place(of).and_then(|(_, quad)| quad));
    }
}

/// The primary button is let go at `at` on the page. Where that is a click on a signature, or on what only
/// looks like one, its card is put up. Returns where the viewer is to be told the button was let go: beside
/// every page for a click on a link in such a place, which is not followed (ADR 11107, point 7).
pub fn clicked(
    strip: &Strip,
    noting: &mut Noting,
    viewer: &viewer_seat::Seat,
    at: (f32, f32),
) -> (f32, f32) {
    /// No page is here.
    const NOWHERE: (f32, f32) = (-1.0, -1.0);
    // Words marked over the place were what the button was held for.
    if matches!(
        viewer.query(viewer_core::Query::Selection),
        viewer_core::Answer::Selected(selected) if !selected.quads.is_empty()
    ) {
        return at;
    }
    let Some(of) = strip.at(at) else {
        return at;
    };
    let link = viewer.link(viewer_core::Holding::At(at));
    // Whether a link is here may not be said yet. The card comes all the same, and the click goes nowhere:
    // where it might have led is what the card is there to warn of.
    let unsure = viewer.answers_later()
        && link.is_none()
        && (!viewer.knows(viewer_core::Query::LinkAt(at))
            || matches!(
                viewer.query(viewer_core::Query::LinkAt(at)),
                viewer_core::Answer::Link(true)
            ));
    // A link in words that were changed is still a link; the flag beside them says the rest.
    if link.is_some() && of.is_a_flag() {
        return at;
    }
    let address = link.and_then(|link| viewer.address_of(link));
    let Some(card) = strip.card(of, viewer.signed(), address.as_deref()) else {
        return at;
    };
    noting.tell(card);
    if link.is_some() || unsure {
        NOWHERE
    } else {
        at
    }
}

/// A plate was pressed: its card is put up, and its place brought into sight where that is elsewhere in
/// the document.
pub fn pressed<W: NativeWindow + ?Sized>(window: &mut W, of: Of) {
    let state = window.state_mut();
    if of == Of::More {
        state.strip.pass_on();
        follow(state);
        return;
    }
    let page = state
        .strip
        .place(of)
        .filter(|(_, quad)| quad.is_none())
        .and_then(|(page, _)| page);
    if let Some(page) = page {
        window.dispatch_to_the_shown(Command::GoTo(PageTarget::Index(page)));
        follow(window.state_mut());
    }
    if let Some(dy) = window.state().strip.way_to(of) {
        window.dispatch_to_the_shown(Command::Scroll { dx: 0.0, dy });
        follow(window.state_mut());
    }
    let state = window.state_mut();
    if let Some(card) = state.strip.card(of, state.viewer.signed(), None) {
        state.showing.noting.tell(card);
        traced(state);
    }
}

/// The card that was just put up, in the window's trace.
pub(crate) fn traced(state: &WindowState) {
    if let Some(card) = state.showing.noting.card_traced() {
        state
            .trace
            .say(crate::trace::Topic::Events, format_args!("{card}"));
    }
}

/// `act` where it is about the signature layer. Whether it was.
pub fn named<W: NativeWindow + ?Sized>(window: &mut W, act: WindowAct) -> bool {
    match act {
        WindowAct::SignatureLayer => {
            let state = window.state_mut();
            let said = turned(&mut state.strip);
            follow(state);
            let nothing = state.strip.shown().is_none() && state.strip.is_on();
            window.say(if nothing { NOTHING_TO_SHOW } else { said });
        }
        WindowAct::IsThisSigned => {
            let state = window.state_mut();
            let facts = state.viewer.facts(state.documents.focused());
            if let Some(facts) = facts {
                let document = state.documents.focused();
                let compared = state.signed_changes.of(&state.viewer, document);
                let card = asked(&state.strip, &facts, compared);
                state.showing.noting.tell(card);
                traced(state);
            }
        }
        WindowAct::AsSigned(hold) => looked(window, hold),
        WindowAct::ChangedPlace { backward } => {
            follow(window.state_mut());
            let state = window.state_mut();
            let open = state.showing.noting.told();
            if let Some(of) = state.strip.next_change(&state.viewer, open, backward) {
                pressed(window, of);
            } else {
                let state = window.state();
                let document = state.documents.focused();
                let compared = state.signed_changes.of(&state.viewer, document);
                let said = card::no_change(state.viewer.facts(document).as_ref(), compared);
                window.say_why_not(said);
            }
        }
        _ => return false,
    }
    true
}

/// The document in front shown as it was signed, or as it is again.
fn looked<W: NativeWindow + ?Sized>(window: &mut W, hold: Hold) {
    let state = window.state_mut();
    match state
        .strip
        .asks_to_look(&state.viewer, state.showing.noting.told(), hold)
    {
        Look::Not => {}
        Look::AsItIs => {
            window.dispatch_to_the_shown(Command::AsSigned(None));
            window.say(AS_IT_IS);
        }
        Look::AsSigned(signature) => {
            window.dispatch_to_the_shown(Command::AsSigned(Some(signature)));
            let state = window.state_mut();
            if state.viewer.looks_as_signed() {
                let document = state.documents.focused();
                let facts = state.viewer.facts(document);
                let seen = what_is_seen(facts.as_ref(), signature, hold);
                state.messages.looks(document, &seen);
                // No line stands over a presentation.
                if state.presenting.full_screen() {
                    window.say(&seen);
                }
            }
        }
        Look::Nowhere => {
            let state = window.state();
            let document = state.documents.focused();
            let compared = state.signed_changes.of(&state.viewer, document);
            let said = card::no_change(state.viewer.facts(document).as_ref(), compared);
            window.say_why_not(said);
        }
    }
    follow(window.state_mut());
}

/// What a window does for [`WindowAct::AsSigned`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// Nothing: the key repeats itself, or another one was let go.
    Not,
    /// Shows the document as it is.
    AsItIs,
    /// Shows it as this signature signed it ([`Command::AsSigned`]).
    AsSigned(usize),
    /// Says why there is nothing else to see ([`card::no_change`]).
    Nowhere,
}

impl Strip {
    /// Whether the key that shows what was signed is held.
    #[must_use]
    pub const fn is_held(&self) -> bool {
        self.held
    }

    /// What `hold` asks for, with the card of `open` up.
    pub fn asks_to_look(
        &mut self,
        viewer: &viewer_seat::Seat,
        open: Option<Of>,
        hold: Hold,
    ) -> Look {
        let looks = viewer.looks_as_signed();
        let was_held = self.held;
        self.held = hold == Hold::Begun;
        match hold {
            Hold::Begun if was_held || looks => Look::Not,
            Hold::LetGo if was_held => Look::AsItIs,
            Hold::LetGo => Look::Not,
            Hold::Turned if looks => Look::AsItIs,
            Hold::Begun | Hold::Turned => self
                .version(viewer.signed(), open)
                .map_or(Look::Nowhere, Look::AsSigned),
        }
    }
}

/// Said once the document is shown as it is again.
pub const AS_IT_IS: &str = "This is the document as it is now.";

/// What a person sees while the document is shown as `signature` signed it.
#[must_use]
pub fn what_is_seen(facts: Option<&viewer_core::Facts>, signature: usize, hold: Hold) -> String {
    let name = facts
        .and_then(|facts| facts.signatures.as_ref())
        .and_then(|all| all.iter().find(|by| by.place == signature))
        .and_then(|by| by.name.as_ref())
        .map(crate::message_line::about::named);
    let signed = name.map_or_else(
        || "This is what was signed".to_owned(),
        |name| format!("This is what {name} signed"),
    );
    if hold == Hold::Begun {
        format!("{signed}. Let go of V to see the document as it is.")
    } else {
        format!("{signed}. Choose the command again to see the document as it is.")
    }
}

/// The layer turned, and what is said of it.
pub fn turned(strip: &mut Strip) -> &'static str {
    strip.turn();
    if strip.is_on() { TURNED_ON } else { TURNED_OFF }
}

/// The answer to *Is This Signed?*.
#[must_use]
pub fn asked(
    strip: &Strip,
    facts: &viewer_core::Facts,
    compared: Option<Compared<'_>>,
) -> card::Card {
    card::is_this_signed(facts, compared, strip.drawn())
}
