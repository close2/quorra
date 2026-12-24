//! A close over work that is in no file asks first, on the card (ADR 10054).

use winit::keyboard::{Key, NamedKey};

use super::typing_and_its_field::one_field;
use crate::app::{App, Pending};

/// Tab into the form's field, and a character.
fn typed_into(app: &mut App) {
    app.pressed(&Key::Named(NamedKey::Tab));
    app.pressed(&Key::Character("x"));
    assert!(app.dirty, "the field was typed into");
}

/// Control + W and the window's button each ask; a no leaves the window as it was, a yes closes it.
#[test]
fn a_close_over_unsaved_work_asks_first() {
    use viewer_host::unsaved::Closing;
    let mut app = one_field("closing-asks.pdf");
    assert!(app.may_close(Closing::Window), "nothing is unsaved yet");
    typed_into(&mut app);
    app.close_document();
    assert!(!app.leaving && app.question.shown, "the card asks");
    assert!(matches!(app.asked, Some(Pending::Close { .. })));
    app.question_answered(false);
    assert!(!app.leaving && app.dirty);
    assert!(!app.may_close(Closing::Window), "the window's button asks");
    app.question_answered(true);
    assert!(app.leaving, "closed without saving");
}
