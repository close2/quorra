//! The menu of a right click in the window that draws its own (ADR 11212): there once it is asked for,
//! about what is under the pointer, and gone when a line is chosen or another document comes.

use viewer_core::{Answer, Command, FocusMove, Query, Selection};
use winit::event::ElementState;
use winit::keyboard::{Key, NamedKey};

use super::{at, file_of, temporary, window_on};
use crate::app::App;

/// A page with a word at its top, a link below it, and a field below that.
fn window(name: &str) -> App {
    let content = "BT /F1 24 Tf 20 360 Td (Words) Tj ET";
    let stream = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    let document = temporary(name);
    std::fs::write(
        &document,
        file_of(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] \
             /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 5 0 R >> >> >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R 7 0 R] \
             /Contents 6 0 R /Resources << /Font << /F1 5 0 R >> >> >>",
            "<< /Type /Annot /Subtype /Widget /P 3 0 R /FT /Tx /T (note) /V (kept) \
             /Rect [20 200 220 230] /DA (/Helv 12 Tf 0 g) >>",
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
            &stream,
            "<< /Type /Annot /Subtype /Link /Rect [20 300 220 330] /Dest [3 0 R /Fit] >>",
        ]),
    )
    .expect("write the document");
    let app = window_on(&document, viewer_host::ReaderWords::default());
    let _ = std::fs::remove_file(&document);
    app
}

/// A click of the second button on page point `(x, y)`.
fn right_click(app: &mut App, x: f32, y: f32) {
    let (x, y) = at(app, x, y);
    app.cursor = (f64::from(x), f64::from(y));
    app.other_button();
}

/// What the lines of the open menu say.
fn lines(app: &App) -> Vec<String> {
    app.context_menu
        .iter()
        .flat_map(|open| open.card.lines().map(|line| line.name.to_string()))
        .collect()
}

fn marks(app: &App) -> bool {
    matches!(app.viewer.query(Query::Selection), Answer::Selected(marked) if !marked.quads.is_empty())
}

/// Nothing of it is there until somebody asks; on the page it has the way to every command, which no
/// other place of this window gives a mouse.
#[test]
fn the_page_s_menu_leads_to_every_command() {
    let mut app = window("context-page.pdf");
    assert!(app.context_menu.is_none(), "nobody asked");
    right_click(&mut app, 350.0, 50.0);
    assert_eq!(
        lines(&app),
        [
            "Select All",
            "Note",
            "Text Box",
            "Fit Page",
            "Fit Width",
            "Rotate View Left",
            "Rotate View Right",
            "Find a Command…"
        ]
    );
    assert!(!marks(&app), "the press marked nothing");
    app.pressed(&Key::Named(NamedKey::End));
    app.pressed(&Key::Named(NamedKey::Enter));
    assert!(app.context_menu.is_none());
    assert!(app.commands.search.shown);
}

/// The marking stays under a right click on it, and the menu key asks about it too.
#[test]
fn the_marked_words_are_asked_about() {
    let mut app = window("context-words.pdf");
    app.dispatch(Command::Select(Selection::All));
    let of_the_words = [
        "Copy",
        "Highlight",
        "Underline",
        "Wavy Underline",
        "Strike Out",
        "Note",
        "Find…",
        "Black Out…",
    ];
    right_click(&mut app, 40.0, 368.0);
    assert_eq!(lines(&app), of_the_words);
    app.pressed(&Key::Named(NamedKey::Escape));
    assert!(app.context_menu.is_none());
    assert!(marks(&app), "Escape closed the menu and nothing else");

    app.pressed(&Key::Named(NamedKey::ContextMenu));
    assert_eq!(lines(&app), of_the_words);
    app.pressed(&Key::Named(NamedKey::End));
    app.pressed(&Key::Named(NamedKey::ArrowUp));
    app.pressed(&Key::Named(NamedKey::Enter));
    assert!(app.find.shown);
    assert_eq!(app.find.needle, "Words");
}

/// Shift with F10 on a link asks about the link, and F10 alone about nothing.
#[test]
fn the_link_the_keyboard_is_on_is_asked_about() {
    let mut app = window("context-link.pdf");
    let on_a_link = |app: &App| {
        let Answer::Focus { object, .. } = app.viewer.query(Query::Focus) else {
            return false;
        };
        app.viewer
            .link(viewer_core::Holding::Object(object))
            .is_some()
    };
    for _ in 0..3 {
        if !on_a_link(&app) {
            app.dispatch(Command::Focused(FocusMove::Next));
        }
    }
    assert!(on_a_link(&app));
    app.pressed(&Key::Named(NamedKey::F10));
    assert!(app.context_menu.is_none());
    app.shift = true;
    app.pressed(&Key::Named(NamedKey::F10));
    assert_eq!(lines(&app), ["Follow the Link", "Delete"]);
}

/// A field being typed into has the three lines every program's fields have, and they do what their
/// keys do.
#[test]
fn a_field_being_typed_into_can_be_copied_from() {
    let mut app = window("context-field.pdf");
    let field = at(&app, 120.0, 215.0);
    app.click_page(field, ElementState::Pressed);
    app.click_page(field, ElementState::Released);
    assert!(app.typing.is_some());
    app.shift = true;
    app.pressed(&Key::Named(NamedKey::Home));
    app.shift = false;
    right_click(&mut app, 120.0, 215.0);
    assert_eq!(lines(&app), ["Cut", "Copy", "Paste"]);
    app.pressed(&Key::Named(NamedKey::ArrowDown));
    app.pressed(&Key::Named(NamedKey::Enter));
    assert!(app.typing.is_some(), "the field keeps the keyboard");
    assert!(!app.control);
}

/// The menu goes with the document it was about.
#[test]
fn it_goes_with_its_document() {
    let mut app = window("context-gone.pdf");
    right_click(&mut app, 350.0, 50.0);
    assert!(app.context_menu.is_some());
    app.put_the_keyboard_away();
    assert!(app.context_menu.is_none());
}
