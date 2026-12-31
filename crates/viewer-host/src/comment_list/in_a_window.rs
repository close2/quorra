//! The list in a window that holds its viewer: once for the GTK and the Qt window.

use super::{Act, Stepped};
use crate::native_window::{NativeWindow, WindowState};
use crate::noting;

/// The list brought up to the document in front, and the page told what is pale. Whether the window is
/// to show it again.
pub fn attend<W: NativeWindow + ?Sized>(window: &mut W) -> bool {
    let state = window.state_mut();
    if state.waits_for_its_document() || !state.presented {
        return false;
    }
    let document = state.documents.focused();
    let changed = state.showing.comments.attend(&state.viewer, document);
    pale(window);
    match window.state_mut().showing.comments.take_step() {
        None => return changed,
        Some(Stepped::To(command)) => window.dispatch_to_the_shown(command),
        Some(Stepped::Nowhere(said)) => window.say(said),
    }
    true
}

/// What the page draws pale, brought up to the search.
fn pale<W: NativeWindow + ?Sized>(window: &mut W) {
    if let Some(command) = window.state_mut().showing.comments.paling() {
        window.dispatch_to_the_shown(command);
    }
}

/// The rows a person chose, and the one the keyboard is on: the page goes there.
pub fn choose<W: NativeWindow + ?Sized>(window: &mut W, rows: &[usize], current: Option<usize>) {
    if let Some(command) = window.state_mut().showing.comments.choose(rows, current) {
        window.dispatch_to_the_shown(command);
    }
}

/// What is typed over the list.
pub fn seek<W: NativeWindow + ?Sized>(window: &mut W, text: &str) {
    window.state_mut().showing.comments.seek(text);
    pale(window);
}

/// The switch *Pale on the page*.
pub fn switch_pale<W: NativeWindow + ?Sized>(window: &mut W, on: bool) {
    window.state_mut().showing.comments.pale(on);
    pale(window);
}

/// One of the acts of the chosen rows.
pub fn act<W: NativeWindow + ?Sized>(window: &mut W, act: Act) {
    let state = window.state_mut();
    let reader = state.preferences.author_text();
    let came = state.showing.comments.act(&state.viewer, &reader, act);
    if let Some((comment, act)) = came.in_the_box {
        noting::for_a_note(window, comment, act);
    }
    if let Some((comment, deed)) = came.for_a_name {
        noting::for_a_name(window, comment, deed);
    }
    for command in came.send {
        window.dispatch_to_the_shown(command);
    }
    if let Some(said) = came.said {
        window.say(&said);
    }
}

/// Enter on a row: the comment's box is put up.
pub fn open<W: NativeWindow + ?Sized>(window: &mut W) {
    let state = window.state_mut();
    let list = &state.showing.comments;
    let Some(comment) = list
        .current()
        .and_then(|at| list.entry(at))
        .map(|entry| entry.annotation)
    else {
        return;
    };
    let came = state.showing.noting.open_on(&state.viewer, comment);
    noting::carry(window, came);
}

/// The box round the comment gone to, for as long as it is ringed.
#[must_use]
pub fn ring(state: &WindowState) -> Option<[f32; 8]> {
    if state.waits_for_its_document() {
        return None;
    }
    state.showing.comments.ring(&state.viewer)
}
