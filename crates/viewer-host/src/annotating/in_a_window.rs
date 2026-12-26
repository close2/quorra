//! [`Annotating`](super::Annotating)'s gesture carried out in a window that holds its viewer: once for
//! the GTK and the Qt window and the C interface's (ADR 10348).
//!
//! **The answer a press is made out of is the document's that is shown.** While a page's read is out
//! the viewer answers as it stood before what waits — for another document, where a tab was chosen
//! meanwhile — and an annotation's number means something in both. So an event the gesture takes has
//! what waits done first, and is passed over, and said, where the page under it has gone.

use pdf_syntax::ObjectId;
use viewer_core::PointerAction;

use super::{NO_FREE_TEXT, NOTHING_HELD, Placed, free_text_at};
use crate::in_order::NOT_THERE_ANY_MORE;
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
    if crate::loading::holds_an_edit_up(&window.state().behind_the_turn) {
        let state = window.state();
        let place = state.showing.annotating.takes(&state.viewer, at, action);
        if place.is_some_and(|place| !window.ready_for_the_click(place)) {
            window.state_mut().showing.annotating.pass_over(action);
            return Pointed::Arranged;
        }
    }
    let state = window.state_mut();
    let placed = state.showing.annotating.pointer(&state.viewer, at, action);
    match placed {
        Placed::Page => Pointed::Page,
        Placed::Taken => Pointed::Taken,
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
        Placed::FreeTextDrawn { command, middle } => {
            window.dispatch(command);
            let made = free_text_at(&window.state().viewer, middle);
            if let Some((annotation, text)) = made {
                return Pointed::Type(OpenedOver::now(window, |_| annotation), text);
            }
            window.say(NO_FREE_TEXT);
            Pointed::Taken
        }
        Placed::Retype { annotation, text } => {
            Pointed::Type(OpenedOver::now(window, |_| annotation), text)
        }
    }
}

/// Delete: the annotation held in the document shown, or the sentence that says why nothing went.
///
/// What is held in a tab that still waits for a page's read has no outline on the screen, so the key
/// deletes nothing there; and what waits is done first, since it may be what takes the held one away.
pub fn delete_the_held<W: NativeWindow + ?Sized>(window: &mut W) {
    if window.state().showing.annotating.held().is_none() {
        window.say(NOTHING_HELD);
        return;
    }
    if window.state().waits_for_its_document() {
        window.say(NOT_THERE_ANY_MORE);
        return;
    }
    let held = OpenedOver::now(window, |_| ());
    window.catch_up();
    if held.take(window, NOT_THERE_ANY_MORE).is_none() {
        return;
    }
    let state = window.state_mut();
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
