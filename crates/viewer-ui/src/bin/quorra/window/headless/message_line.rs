//! The line above the page in the window that draws its own (ADR 11213): nothing before page one, one line
//! at a time, F6 and back, and everything in *Notices*.

use viewer_core::{Command, RotateView};
use viewer_host::message_line::about;
use viewer_ui::chrome::LineDoes;
use winit::keyboard::{Key, NamedKey};

use super::{file_of, temporary, window_on};
use crate::app::App;

/// A window over a page with a field to fill in, whose cross-reference table is lost where `damaged`.
fn window(name: &str, form: &str, damaged: bool) -> App {
    let path = temporary(name);
    let mut bytes = file_of(&[
        &format!("<< /Type /Catalog /Pages 2 0 R {form} >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 900] >>",
        "<< /FT /Tx /T (name) >>",
    ]);
    if damaged {
        let at = bytes
            .windows(9)
            .rposition(|window| window == b"startxref")
            .expect("the file has one");
        bytes.truncate(at);
        bytes.extend_from_slice(b"startxref\n999999\n%%EOF\n");
    }
    std::fs::write(&path, bytes).expect("write the document");
    let app = window_on(&path, viewer_host::ReaderWords::default());
    let _ = std::fs::remove_file(&path);
    app
}

const FORM: &str = "/AcroForm << /Fields [4 0 R] >>";

fn f6(app: &mut App) -> bool {
    app.line_key(&Key::Named(NamedKey::F6))
}

#[test]
fn nothing_stands_before_page_one_and_nothing_over_a_plain_document() {
    let mut app = window("message-early.pdf", FORM, true);
    assert!(app.the_line().is_none(), "page one was not seen yet");
    app.first_page_seen();
    let line = app.the_line().expect("the file is damaged");
    assert!(line.rows[0].sentence.starts_with("This file is damaged"));
    let mut plain = window("message-plain.pdf", "", false);
    plain.first_page_seen();
    assert!(plain.the_line().is_none());
    assert!(!f6(&mut plain), "F6 has nowhere to go");
    assert!(plain.look_at_the_line().is_none(), "no clock runs");
}

/// F6 brings the keyboard to the line; the list holds the other one; hiding one brings the next, and
/// hiding the last gives the keyboard back.
#[test]
fn the_keyboard_opens_the_rest_and_hides_them() {
    let mut app = window("message-keys.pdf", FORM, true);
    app.first_page_seen();
    assert!(f6(&mut app));
    assert!(app.chrome_takes_the_keys());
    let aloud = app.line_aloud().expect("it is read out");
    assert!(aloud.parts.len() > 2);
    let named = |key| Key::Named(key);
    let does = |app: &App| {
        let line = app.the_line()?;
        let at = line.chosen?;
        line.buttons().nth(at).map(|button| button.does)
    };
    let go_to = |app: &mut App, wanted: fn(&LineDoes) -> bool| {
        for _ in 0..8 {
            if does(app).as_ref().is_some_and(wanted) {
                return;
            }
            assert!(app.line_key(&named(NamedKey::Tab)));
        }
        panic!("no such button");
    };
    go_to(&mut app, |does| matches!(does, LineDoes::Rest));
    app.line_key(&named(NamedKey::Enter));
    let rows = app.the_line().expect("it stands").rows;
    assert_eq!(rows.len(), 2);
    assert!(rows[1].sentence.starts_with("This document has fields"));
    for _ in 0..2 {
        go_to(&mut app, |does| matches!(does, LineDoes::Hide(_)));
        app.line_key(&named(NamedKey::Enter));
    }
    assert!(app.the_line().is_none());
    assert!(!app.chrome_takes_the_keys());
}

/// A save that failed is said in the line, and *Notices* has it with the longer words.
#[test]
fn a_save_that_failed_stands_in_the_line_and_among_the_notices() {
    let mut app = window("message-save.pdf", "", false);
    app.first_page_seen();
    app.raise(about::written(Err("the disk is full")));
    assert!(app.the_line().is_some());
    app.show_what_was_said(Some("This was not saved."));
    assert!(app.about.shown);
    let words = app.on_the_card();
    assert!(words.contains("This was not saved.") && words.contains("the disk is full"));
}

/// The first turn of the view says that the file stays as it is, in the line and not again.
#[test]
fn a_turned_view_is_said_once_in_the_line() {
    let mut app = window("message-turned.pdf", "", false);
    app.first_page_seen();
    app.dispatch(Command::RotateView(RotateView::Left));
    let line = app.the_line().expect("it is said");
    assert!(line.rows[0].sentence.starts_with("Only the view is turned"));
    let LineDoes::Hide(number) = line.buttons().last().expect("Hide It").does else {
        panic!("the last button hides the line");
    };
    app.messages.hide(number);
    app.dispatch(Command::RotateView(RotateView::Left));
    assert!(app.the_line().is_none());
}
