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

/// In the side panel a click leaves the keyboard in the list, whose arrows then walk it; Enter goes to
/// the page the row is and gives the keyboard back, and Escape gives it back alone.
#[test]
fn enter_in_the_list_of_pages_goes_there_and_gives_the_keyboard_back() {
    let path = temporary("list-of-pages.pdf");
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>";
    std::fs::write(
        &path,
        file_of(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>",
            page,
            page,
            page,
        ]),
    )
    .expect("write the pages");
    let mut app = window_on(&path, ReaderWords::default());
    let _ = std::fs::remove_file(&path);
    let shown = |app: &App| match app.viewer.query(viewer_core::Query::CurrentPage) {
        viewer_core::Answer::Page { index, .. } => index,
        _ => panic!("a document is open"),
    };
    app.panel.show(viewer_host::Tab::Pages);
    app.fill_visible_pages();
    app.page_count = 3;
    app.cursor = (80.0, 60.0);
    app.click_panel();
    assert!(app.panel.has_the_keyboard());
    assert_eq!(shown(&app), 0);

    app.pressed(&Key::Named(NamedKey::End));
    assert_eq!(shown(&app), 0, "the list moved and the page did not");
    app.pressed(&Key::Named(NamedKey::Enter));
    assert_eq!(shown(&app), 2);
    assert!(!app.panel.has_the_keyboard());
    app.pressed(&Key::Named(NamedKey::Home));
    assert_eq!(shown(&app), 0, "the key is the page's again");

    app.panel.take_the_keyboard();
    app.pressed(&Key::Named(NamedKey::Escape));
    assert!(!app.panel.has_the_keyboard());
}
