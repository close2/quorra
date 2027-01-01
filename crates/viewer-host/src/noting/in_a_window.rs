//! The box and the tool in a window that holds its viewer: once for the GTK and the Qt window and the
//! C interface's.

use pdf_syntax::ObjectId;
use viewer_core::{Answer, Edit, PointerAction, PopupWindow, Query};

use super::{Came, NO_BOX, Noting, Shown, beside_the_marking};
use crate::answering::{Answering, NotYet};
use crate::keys::{Key, Modifiers, WindowAct};
use crate::native_window::{NativeWindow, WindowState};
use crate::preferences::Preferences;

/// What came of something at the box, sent and said.
pub fn carry<W: NativeWindow + ?Sized>(window: &mut W, came: Came) {
    for command in came.send {
        window.dispatch_to_the_shown(command);
    }
    if let Some(said) = came.said {
        window.say(said);
    }
    if let Some(place) = came.show_signed {
        window.show_as_signed(place);
    }
}

/// Something done at the box, and what comes of it carried out. A name given there is the setting's, and
/// kept as one changed in the dialogue is.
pub fn at_the_box<W: NativeWindow + ?Sized>(
    window: &mut W,
    done: impl FnOnce(&mut Noting, &dyn Answering, &mut Preferences) -> Came,
) {
    let state = window.state_mut();
    let before = state.preferences.author_text();
    let came = done(
        &mut state.showing.noting,
        &state.viewer,
        &mut state.preferences,
    );
    let name = state.preferences.author_text();
    carry(window, came);
    if name != before {
        window.keep(crate::kept_settings::Value::Author(Some(name)));
        window.settings_moved();
    }
}

/// The primary button's press on the page at `at`, or a press on another control of the window: the
/// words in an open box are kept, and it goes. Whether one was open.
pub fn pressed_beside<W: NativeWindow + ?Sized>(window: &mut W, at: Option<(f32, f32)>) -> bool {
    let open = window.state().showing.noting.is_open();
    if open {
        at_the_box(window, |noting, viewer, preferences| {
            noting.pressed_beside(viewer, preferences, at)
        });
    }
    open
}

/// The primary button is let go at `at`, before the viewer is told: where that opens a comment, its box
/// is what comes, and where it is on a signature or on what only looks like one, its card. Returns where
/// the viewer is to be told so ([`crate::signature_strip::clicked`]).
pub fn clicked(state: &mut WindowState, at: (f32, f32)) -> (f32, f32) {
    if state.waits_for_its_document() {
        return at;
    }
    let showing = &mut state.showing;
    let told =
        crate::signature_strip::clicked(&state.strip, &mut showing.noting, &state.viewer, at);
    if showing.noting.told().is_some() {
        crate::signature_strip::traced(state);
        return told;
    }
    let comment = match state
        .viewer
        .query(Query::Annotation(viewer_core::Holding::At(at)))
    {
        Answer::Annotation { annotation, .. } => Some(annotation),
        _ => None,
    };
    let open = crate::popup::open(&state.viewer);
    state.showing.noting.clicked(comment, &open);
    at
}

/// The popups to be drawn now, less the one the box stands for, and the box brought up to them.
#[must_use]
pub fn beside_the_popups(state: &mut WindowState, popups: Vec<PopupWindow>) -> Vec<PopupWindow> {
    if state.waits_for_its_document() {
        return popups;
    }
    crate::signature_strip::follow(state);
    state.showing.noting.follow(&state.viewer, &popups);
    state.showing.noting.others(popups)
}

/// The box of the document in front as it is drawn, or nothing while none is up.
#[must_use]
pub fn shown(state: &WindowState) -> Option<Shown> {
    if state.waits_for_its_document() {
        return None;
    }
    state
        .showing
        .noting
        .shown(&state.viewer, &state.preferences)
}

/// `act` where it is about the box: *Reply*, *Done* and the decisions. Whether it was.
pub fn named<W: NativeWindow + ?Sized>(window: &mut W, act: WindowAct) -> bool {
    if !matches!(act, WindowAct::InTheBox(_) | WindowAct::Decide(_)) {
        return false;
    }
    at_the_box(window, |noting, viewer, preferences| match act {
        _ if !noting.is_on_a_comment() => Came {
            send: Vec::new(),
            said: Some(NO_BOX),
            show_signed: None,
        },
        WindowAct::InTheBox(button) => noting.press(viewer, preferences, button),
        WindowAct::Decide(state) => noting.set(preferences, state),
        _ => Came::default(),
    });
    true
}

/// `act` chosen for `comment` in the menu under the pointer: the comment's box is put up, and the act is
/// done in it.
pub fn for_a_note<W: NativeWindow + ?Sized>(window: &mut W, comment: ObjectId, act: WindowAct) {
    box_of(window, comment);
    named(window, act);
}

/// `deed` was asked of what is chosen in the list, of which `comment` is the first, by a person without a
/// name: that comment's box is put up and asks for it ([`Noting::ask_for_a_name`]).
pub fn for_a_name<W: NativeWindow + ?Sized>(window: &mut W, comment: ObjectId, deed: Edit) {
    box_of(window, comment);
    let came = window.state_mut().showing.noting.ask_for_a_name(deed);
    carry(window, came);
}

/// The box of `comment` is put up.
fn box_of<W: NativeWindow + ?Sized>(window: &mut W, comment: ObjectId) {
    let state = window.state_mut();
    let came = state.showing.noting.open_on(&state.viewer, comment);
    carry(window, came);
    let state = window.state_mut();
    let popups = crate::popup::open(&state.viewer);
    state.showing.noting.follow(&state.viewer, &popups);
}

/// `n`: with words marked, a box for a note beside them; otherwise the tool is taken up, or put down,
/// and what the window says of it.
pub fn note_by_key<W: NativeWindow + ?Sized>(window: &mut W) -> Option<&'static str> {
    let state = window.state_mut();
    if state.waits_for_its_document() {
        return Some(crate::in_order::NOT_THERE_ANY_MORE);
    }
    if let Some(at) = beside_the_marking(&state.viewer) {
        let came = state.showing.noting.begin(&state.viewer, at);
        carry(window, came);
        return None;
    }
    Some(state.showing.annotating.toggle_note())
}

/// Enter while the *Note* tool is in the hand: a note in the middle of what is seen of the page.
/// Whether it was, so that the key keeps its other meanings where it was not.
pub fn tool_by_key<W: NativeWindow + ?Sized>(window: &mut W) -> bool {
    let state = window.state();
    if !state.showing.annotating.places_a_note() || state.waits_for_its_document() {
        return false;
    }
    let (from, to) = match crate::annotating::box_in_the_middle(&state.viewer, state.viewport) {
        Ok(Some(place)) => place,
        Ok(None) => return false,
        Err(NotYet) => {
            window.keep_the_undecided(Key::Enter, Modifiers::NONE);
            return true;
        }
    };
    let middle = (f32::midpoint(from.0, to.0), f32::midpoint(from.1, to.1));
    crate::annotating::pointed(window, middle, PointerAction::Pressed);
    crate::annotating::pointed(window, middle, PointerAction::Released);
    true
}
