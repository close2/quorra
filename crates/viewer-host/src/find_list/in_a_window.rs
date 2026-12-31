//! The finds in a window that holds its viewer: once for the GTK and the Qt window.

use viewer_core::Matching;

use crate::native_window::{NativeWindow, WindowState};

/// The finds brought up to the words in the bar and the document in front. Whether the window is to show
/// them again.
pub fn attend<W: NativeWindow + ?Sized>(window: &mut W) -> bool {
    let state = window.state_mut();
    if state.waits_for_its_document() || !state.presented {
        return false;
    }
    let document = state.documents.focused();
    let WindowState {
        showing,
        viewer,
        needle,
        ..
    } = state;
    showing.finds.attend(viewer, document, needle)
}

/// A person went to row `at`: the page goes there, and marks it.
pub fn choose<W: NativeWindow + ?Sized>(window: &mut W, at: usize) {
    let state = window.state_mut();
    if let Some(command) = state.showing.finds.choose(at) {
        // What is said of the place names the words looked for now.
        state.showing.search = crate::finding::Search::of(&state.needle);
        window.dispatch_to_the_shown(command);
    }
}

/// The keyboard goes `by` finds on, and the page with it. The row it is on now.
pub fn step<W: NativeWindow + ?Sized>(window: &mut W, by: isize) -> Option<usize> {
    let at = window.state().showing.finds.stepped(by)?;
    choose(window, at);
    Some(at)
}

/// The two switches beside the words.
pub fn match_as<W: NativeWindow + ?Sized>(window: &mut W, matching: Matching) {
    window.state_mut().viewer.match_as(matching);
}
