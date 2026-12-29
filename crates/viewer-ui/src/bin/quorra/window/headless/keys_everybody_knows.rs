//! The chords a window's own code answers rather than the document: the search again with nothing
//! to search for, and the facts of the document (ADR 11148).

use viewer_host::ReaderWords;
use winit::keyboard::{Key, ModifiersState, NamedKey};

use super::{file_of, temporary, window_on};
use crate::app::App;

/// A window on one empty page, whose file is gone again once it is read.
fn window(name: &str) -> App {
    let path = temporary(name);
    std::fs::write(
        &path,
        file_of(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        ]),
    )
    .expect("write the page");
    let app = window_on(&path, ReaderWords::default());
    let _ = std::fs::remove_file(&path);
    app
}

/// With no words yet there is nothing to look for again, so the key asks what to look for.
#[test]
fn find_next_with_nothing_typed_puts_the_find_bar_up() {
    let mut app = window("find-next.pdf");
    assert!(!app.find.shown);
    app.pressed(&Key::Named(NamedKey::F3));
    assert!(app.find.shown);
}

/// Alt+Enter is *Details…* in every window, and in this one it opens the side panel at the facts;
/// the same key alone leaves the panel as it was.
#[test]
fn alt_and_enter_show_the_details_and_enter_alone_does_not() {
    let mut app = window("details.pdf");
    app.panel.shown = false;
    app.pressed(&Key::Named(NamedKey::Enter));
    assert!(!app.panel.shown);
    app.modifiers_changed(ModifiersState::ALT);
    app.pressed(&Key::Named(NamedKey::Enter));
    assert!(app.panel.shown);
}
