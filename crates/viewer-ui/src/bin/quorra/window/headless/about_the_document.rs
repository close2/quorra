//! *About* in the side panel: what the document says of itself is read there, changed in its row and
//! taken out (ADR 11314).

use viewer_host::Tab;
use winit::keyboard::{Key, NamedKey};

use super::typing_and_its_field::{form, type_in};
use crate::app::App;

/// One page with a line in large letters, and no title.
fn untitled() -> App {
    let content = "BT /Helv 10 Tf 20 350 Td (small) Tj ET BT /Helv 30 Tf 20 300 Td (Large) Tj ET";
    form(
        "about-the-document.pdf",
        "",
        ("3 0 R", 1),
        &[
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Contents 4 0 R /Resources << /Font \
             << /Helv << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >> >> >>",
            &format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            ),
        ],
    )
}

/// The rows of the panel as they stand, once the window has done what it does before a frame.
fn rows(app: &mut App) -> Vec<String> {
    app.follow_what_is_said();
    app.offer_the_title();
    app.fill_the_changes();
    app.panel.take_the_keyboard();
    app.panel_aloud()
        .expect("the keyboard is in the list")
        .parts
        .into_iter()
        .filter_map(|part| match part {
            viewer_accessibility::Part::Row { words, .. } => Some(words),
            _ => None,
        })
        .collect()
}

/// The row that says `words`, reached by the keys and pressed.
fn enter_on(app: &mut App, words: &str) {
    let at = rows(app)
        .iter()
        .position(|row| row == words)
        .unwrap_or_else(|| panic!("{words:?} is a row"));
    app.pressed(&Key::Named(NamedKey::Home));
    for _ in 0..at {
        app.pressed(&Key::Named(NamedKey::ArrowDown));
    }
    app.pressed(&Key::Named(NamedKey::Enter));
}

#[test]
fn a_field_is_typed_in_its_row_and_undone_as_any_edit() {
    let mut app = untitled();
    app.panel.show(Tab::Document);
    assert_eq!(rows(&mut app)[0], "Title:, nothing yet");

    enter_on(&mut app, "Title:, nothing yet");
    assert!(app.panel.is_typed_into());
    // Letters that mean something over the page, and a space, are letters here.
    type_in(&mut app, "o/?");
    app.pressed(&Key::Named(NamedKey::Space));
    type_in(&mut app, "xy");
    app.pressed(&Key::Named(NamedKey::Backspace));
    app.pressed(&Key::Named(NamedKey::Enter));
    assert!(!app.panel.is_typed_into());
    let said = rows(&mut app);
    assert_eq!(said[0], "Title:, o/? x");
    assert!(
        said.iter()
            .any(|row| row.contains("o/? x") && *row != said[0]),
        "What I Changed has it: {said:?}"
    );
    assert_eq!(app.documents.label_of(app.documents.focused()), "o/? x");

    app.dispatch(viewer_core::Command::Undo);
    assert_eq!(rows(&mut app)[0], "Title:, nothing yet");
    assert_eq!(
        app.documents.label_of(app.documents.focused()),
        viewer_host::documents::label(&app.path)
    );
}

#[test]
fn escape_leaves_what_was_said_and_another_place_says_what_was_typed() {
    let mut app = untitled();
    app.panel.show(Tab::Document);
    enter_on(&mut app, "Author:, nothing yet");
    type_in(&mut app, "Ada");
    app.pressed(&Key::Named(NamedKey::Escape));
    assert!(
        rows(&mut app).contains(&"Author:, nothing yet".to_owned()),
        "Escape"
    );

    enter_on(&mut app, "Author:, nothing yet");
    type_in(&mut app, "Ada");
    app.leave_the_line(false);
    assert!(rows(&mut app).contains(&"Author:, Ada".to_owned()));
}

#[test]
fn the_title_of_the_page_is_put_in_the_line_and_a_known_thing_taken_out() {
    let mut app = untitled();
    app.panel.show(Tab::Document);
    enter_on(&mut app, "Take the Title from the Page, Large");
    assert_eq!(
        app.viewer.information_count(app.documents.focused()),
        0,
        "a guess is said by nobody yet"
    );
    app.pressed(&Key::Named(NamedKey::Enter));
    let said = rows(&mut app);
    assert_eq!(said[0], "Title:, Large", "{said:?}");
    assert!(!said.iter().any(|row| row.starts_with("Take the Title")));

    // The heading, the thing, and what takes it out.
    enter_on(&mut app, viewer_host::about::ALL_THAT_IS_KNOWN);
    let at = rows(&mut app)
        .iter()
        .rposition(|row| row == "Title:, Large")
        .expect("the thing known is a row of the list");
    assert!(at > 0, "beside the field of the same name");
    app.pressed(&Key::Named(NamedKey::Home));
    for _ in 0..at {
        app.pressed(&Key::Named(NamedKey::ArrowDown));
    }
    app.pressed(&Key::Named(NamedKey::ArrowRight));
    app.pressed(&Key::Named(NamedKey::ArrowDown));
    app.pressed(&Key::Named(NamedKey::Enter));
    assert_eq!(rows(&mut app)[0], "Title:, nothing yet");
}
