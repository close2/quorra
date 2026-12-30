//! A note is written, answered and decided in its box, by mouse and by key (ADR 11354).

use viewer_core::Command;
use viewer_host::ReaderWords;
use winit::event::ElementState;
use winit::keyboard::{Key, NamedKey};

use super::{at, file_of, temporary, window_on};
use crate::app::App;

/// One page with a note by Ada near its top left.
fn window(name: &str) -> App {
    let path = temporary(name);
    let bytes = file_of(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> \
         /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Text /Rect [20 160 40 180] /T (Ada) /Contents (Is it so?) >>",
    ]);
    std::fs::write(&path, bytes).expect("the fixture is written");
    let app = window_on(&path, ReaderWords::default());
    let _ = std::fs::remove_file(&path);
    app
}

fn click(app: &mut App, x: f32, y: f32) {
    let place = at(app, x, y);
    app.dispatch(Command::Pointer {
        at: place,
        action: viewer_core::PointerAction::Moved,
    });
    app.click_page(place, ElementState::Pressed);
    app.click_page(place, ElementState::Released);
}

fn write(app: &mut App, words: &str) {
    for letter in words.chars() {
        let letter = letter.to_string();
        app.pressed(&match letter.as_str() {
            " " => Key::Named(NamedKey::Space),
            letter => Key::Character(letter),
        });
    }
}

fn keep(app: &mut App) {
    app.control = true;
    app.pressed(&Key::Named(NamedKey::Enter));
    app.control = false;
}

/// How many steps can be undone.
fn steps(app: &App) -> u64 {
    app.viewer.past_count(app.documents.focused())
}

/// `n`, a click, and the words: letters that are commands elsewhere go into the note, one step puts all
/// of it on the page, and Escape in another leaves none.
#[test]
fn a_note_is_put_down_and_written_at_once() {
    let mut app = window("note-written.pdf");
    app.pressed(&Key::Character("n"));
    assert!(app.arranging.places_a_note());
    click(&mut app, 100.0, 100.0);
    assert!(app.noting.is_writing());
    write(&mut app, "no jump");
    app.pressed(&Key::Named(NamedKey::Backspace));
    keep(&mut app);
    assert!(!app.noting.is_open());
    assert_eq!(steps(&app), 1);
    // A note's icon hangs from the place that was clicked.
    click(&mut app, 102.0, 98.0);
    assert_eq!(
        app.note_shown().map(|shown| shown.words),
        Some("no jum".to_owned())
    );
    app.pressed(&Key::Named(NamedKey::Escape));
    assert!(!app.noting.is_open());
    app.dispatch(Command::Undo);

    app.pressed(&Key::Character("n"));
    click(&mut app, 100.0, 50.0);
    write(&mut app, "gone");
    app.pressed(&Key::Named(NamedKey::Escape));
    assert!(!app.noting.is_open());
    click(&mut app, 102.0, 48.0);
    assert!(!app.noting.is_open(), "nothing was put there");
}

/// A click on a note puts its box up with the keyboard on *Reply*, which Enter presses, and what is
/// written stands beneath the note once a name was given, which is asked for once.
#[test]
fn a_note_is_answered_and_done_by_key() {
    let mut app = window("note-answered.pdf");
    // §12.5.6.4's icon does not grow with the page: it is at its rectangle's top left.
    click(&mut app, 22.0, 178.0);
    assert!(app.noting.is_on_a_comment() && !app.note_takes_the_keys());
    app.pressed(&Key::Named(NamedKey::Enter));
    assert!(app.noting.is_writing());
    write(&mut app, "Bob");
    app.pressed(&Key::Named(NamedKey::Enter));
    write(&mut app, "Yes");
    keep(&mut app);
    let shown = app.note_shown().expect("the box stays up");
    let answers: Vec<_> = shown.thread.iter().map(|line| &*line.words).collect();
    assert_eq!(answers, ["Yes"]);
    // It is the setting's name from now on, as one written on the card of settings is (ADR 11350).
    let bob = viewer_host::kept_settings::Value::Author(Some("Bob".to_owned()));
    assert_eq!(app.keeper.value(bob.name()), bob);
    // Escape leaves the box; the tab key finds the note, Enter opens it, and Tab goes on to *Done*.
    app.pressed(&Key::Named(NamedKey::Escape));
    assert!(!app.noting.is_open());
    app.pressed(&Key::Named(NamedKey::Tab));
    app.pressed(&Key::Named(NamedKey::Enter));
    assert!(app.noting.is_on_a_comment());
    app.pressed(&Key::Named(NamedKey::Tab));
    app.pressed(&Key::Named(NamedKey::Space));
    assert!(!app.noting.is_writing(), "a name is asked for once");
    let shown = app.note_shown().expect("the box stays up");
    assert_eq!(shown.states, ["Done: Bob"]);
    assert_eq!(steps(&app), 2);
}
