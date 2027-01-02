//! [`Annotating`](super::Annotating)'s gesture carried out in a window that holds its viewer: once for
//! the GTK and the Qt window and the C interface's (ADR 10348).
//!
//! **The answer a press is made out of is the document's that is shown.** While a page's read is out
//! the viewer answers as it stood before what waits — for another document, where a tab was chosen
//! meanwhile — and an annotation's number means something in both. So an event the gesture takes is kept
//! behind what waits ([`Press::Pointer`]) and carried out in its turn, or passed over, and said, where the
//! page under it has gone or was not read in time (ADR 10734).

use pdf_syntax::ObjectId;
use viewer_core::{PointerAction, Query};

use super::{FRAME_BY_KEY, Keyed, NO_FREE_TEXT, NOTHING_HELD, Placed, free_text_at};
use crate::WindowAct;
use crate::in_order::{Given, NOT_THERE_ANY_MORE, Press};
use crate::keys::{Key, Modifiers};
use crate::native_window::{NativeWindow, WindowState};
use crate::opened_for::OpenedOver;

/// What a window has left to do with a pointer event offered to the gesture.
#[derive(Debug)]
pub enum Pointed {
    /// The event is the page's.
    Page,
    /// The gesture took it.
    Taken,
    /// The gesture took it, and what is held or where it is changed: [`held_outline`] is drawn again.
    Arranged,
    /// The gesture took it, and a note's box is up ([`crate::noting`]).
    Noted,
    /// Put the free text editor up on this annotation, which says this now.
    Type(OpenedOver<ObjectId>, String),
}

/// One pointer event at `at`, in device pixels of the viewport, offered to the gesture before the page
/// sees it, and what it comes to carried out.
pub fn pointed<W: NativeWindow + ?Sized>(
    window: &mut W,
    at: (f32, f32),
    action: PointerAction,
) -> Pointed {
    let state = window.state();
    let begun = crate::in_order::the_button_waits(&state.behind_the_turn);
    let waits = crate::loading::holds_an_edit_up(&state.behind_the_turn);
    // A gesture whose press waits goes on behind it, whatever the state it will find is now.
    let annotating = &state.showing.annotating;
    if begun.is_some() && action != PointerAction::Moved
        || waits && annotating.may_take(&state.viewer, at, action)
    {
        // What a drag is of stands where it began; the pointer's way there is about no place.
        let place = match action {
            PointerAction::Pressed => Some(at),
            PointerAction::Released => {
                begun.or_else(|| annotating.takes(&state.viewer, at, action))
            }
            PointerAction::Dragged | PointerAction::Moved => None,
        };
        let given = match place {
            Some(place) => Given::to_a_click(&state.viewer, place),
            None => Given::of_the_tab(&state.viewer, state.documents.focused()),
        };
        window.keep_a_press(Press::Pointer(at, action), given);
        return Pointed::Taken;
    }
    carry_out(window, at, action)
}

/// Enter while the *Text Box* tool is in the hand: a box in the middle of what is seen of the page,
/// made as a drag between its two corners would make it, so that a keyboard alone puts words on a
/// page. `None` where the tool is not in the hand or no page is shown, and the key keeps its other
/// meanings.
pub fn box_by_key<W: NativeWindow + ?Sized>(window: &mut W) -> Option<Pointed> {
    let state = window.state();
    if !state.showing.annotating.draws_a_box() || state.waits_for_its_document() {
        return None;
    }
    let Ok(place) = super::box_in_the_middle(&state.viewer, state.viewport) else {
        window.keep_the_undecided(Key::Enter, Modifiers::NONE);
        return Some(Pointed::Taken);
    };
    let (from, to) = place?;
    let pressed = pointed(window, from, PointerAction::Pressed);
    debug_assert!(
        matches!(pressed, Pointed::Taken),
        "an armed tool takes the press"
    );
    Some(pointed(window, to, PointerAction::Released))
}

/// A key while a tool of the page is in the hand: the frame *Black Out…* puts up, moves and marks with
/// ([`super::Annotating::key`]), and Enter's box ([`box_by_key`]). `None` where no tool takes it.
pub fn tool_key<W: NativeWindow + ?Sized>(
    window: &mut W,
    key: Key,
    held: Modifiers,
) -> Option<Pointed> {
    let state = window.state_mut();
    if state.showing.annotating.blacks_out() {
        if state.waits_for_its_document() {
            return None;
        }
        let keyed = state
            .showing
            .annotating
            .key(&state.viewer, state.viewport, key, held)?;
        match keyed {
            Keyed::Framed { came: true } => window.say(FRAME_BY_KEY),
            Keyed::Framed { came: false } => {}
            Keyed::NotYet => window.keep_the_undecided(key, held),
            Keyed::Marks(command) => window.dispatch(command),
        }
        return Some(Pointed::Arranged);
    }
    if key != Key::Enter || held != Modifiers::NONE {
        return None;
    }
    box_by_key(window)
}

/// [`pointed`], for an event whose turn has come.
pub fn carry_out<W: NativeWindow + ?Sized>(
    window: &mut W,
    at: (f32, f32),
    action: PointerAction,
) -> Pointed {
    let state = window.state_mut();
    state.showing.annotating.hold_ctrl(state.ctrl);
    let placed = state.showing.annotating.pointer(&state.viewer, at, action);
    match placed {
        Placed::Page => Pointed::Page,
        Placed::Taken => Pointed::Taken,
        Placed::NoteAt(place) => {
            let state = window.state_mut();
            let came = state.showing.noting.begin(&state.viewer, place);
            crate::noting::carry(window, came);
            Pointed::Noted
        }
        Placed::Attached(command) => {
            window.dispatch(command);
            Pointed::Taken
        }
        Placed::Arranged(command) => {
            if let Some(command) = command {
                window.dispatch(command);
            }
            Pointed::Arranged
        }
        Placed::BlackedOut(commands) => {
            for command in commands {
                window.dispatch(command);
            }
            Pointed::Arranged
        }
        Placed::FreeTextDrawn { command, middle } => {
            window.dispatch(command);
            type_at(window, middle)
        }
        Placed::Retype { annotation, text } => {
            Pointed::Type(OpenedOver::now(window, |_| annotation), text)
        }
    }
}

/// The editor for the text box that was just drawn around `middle`: kept where the viewer has not said yet
/// what came of the drawing, and decided again when it has ([`Press::Type`]).
pub fn type_at<W: NativeWindow + ?Sized>(window: &mut W, middle: (f32, f32)) -> Pointed {
    let viewer = &window.state().viewer;
    if !viewer.knows(Query::FreeTextAt { at: middle }) {
        let given = Given::to_a_click(viewer, middle);
        window.keep_a_press(Press::Type(middle), given);
        return Pointed::Taken;
    }
    if let Some((annotation, text)) = free_text_at(viewer, middle) {
        return Pointed::Type(OpenedOver::now(window, |_| annotation), text);
    }
    window.say(NO_FREE_TEXT);
    Pointed::Taken
}

/// Delete: the annotation held in the document shown, or the sentence that says why nothing went.
///
/// What is held in a tab that still waits for a page's read has no outline on the screen, so the key
/// deletes nothing there; and the key keeps its turn among what waits, which may be what takes the held one
/// away.
pub fn delete_the_held<W: NativeWindow + ?Sized>(window: &mut W) {
    if window.state().showing.annotating.held().is_none() {
        window.say(NOTHING_HELD);
        return;
    }
    if window.state().waits_for_its_document() {
        window.say(NOT_THERE_ANY_MORE);
        return;
    }
    let state = window.state_mut();
    if !state.behind_the_turn.is_empty() {
        let given = Given::of_the_tab(&state.viewer, state.documents.focused());
        window.keep_a_press(Press::Act(WindowAct::DeleteHeld), given);
        return;
    }
    match state.showing.annotating.delete_held(&state.viewer) {
        Some(command) => window.dispatch(command),
        None => window.say(NOTHING_HELD),
    }
}

/// [`Annotating::outline`](super::Annotating::outline) of what is held in the document shown, or
/// `None` while the viewer's front is another: the number held would be looked up in that one.
#[must_use]
pub fn held_outline(state: &WindowState) -> Option<[f32; 8]> {
    if state.waits_for_its_document() {
        return None;
    }
    state.showing.annotating.outline(&state.viewer)
}
