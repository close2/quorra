//! The line above the page in the window that draws its own (ADR 11213): nothing before page one, one line
//! at a time, F6 and back, and everything in *Notices*.

use viewer_core::{Answer, Command, DocumentId, Event, Query, RotateView};
use viewer_host::message_line::about;
use viewer_seat::Seat;
use viewer_ui::chrome::LineDoes;
use winit::event::ElementState;
use winit::keyboard::{Key, NamedKey};

use super::{at, file_of, temporary, window_on};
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

/// A name with no place to break it at stays within the card, and C copies the notice that stands first,
/// facts and all.
#[test]
fn a_long_name_is_held_to_the_card_and_a_notice_is_copied_whole() {
    let name = format!("{}.pdf", "n".repeat(190));
    let mut app = window(&name, "", false);
    app.first_page_seen();
    app.raise(about::page_differs(
        0,
        &["a picture was left out".to_owned()],
    ));
    let sentence = "Something on page 1 may not look as it was meant.";
    app.show_what_was_said(Some(sentence));
    let (width, _, scale) = app.window().unwrap_or((800, 600, 1.0));
    let room = viewer_ui::chrome::notice_columns(width, scale);
    let words = app.on_the_card();
    assert!(words.contains("nnnnnnnn"));
    let longest = words.lines().map(|line| line.chars().count()).max();
    assert!(
        longest.is_some_and(|longest| longest <= room),
        "{longest:?} in {room}"
    );
    app.copy_the_first_notice();
    assert!(app.clipboard.contains(sentence));
    assert!(
        app.clipboard.ends_with("A picture was left out."),
        "{}",
        app.clipboard
    );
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

/// The first page of a form drawn while it is read is drawn for the window less the line's row: the
/// drawing is the one the window's first frame asks for (ADR 11214). The read is held until the drawing
/// begins, which a slow page's is by its length, so no speed of a machine decides it.
#[test]
fn the_early_drawing_of_a_forms_first_page_is_the_first_frames() {
    let bytes = file_of(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 800] /Contents 4 0 R >>",
        "<< /Length 16 >>\nstream\n40 40 90 90 re f\nendstream",
        "<< /FT /Tx /T (name) >>",
    ]);
    let row = 40;
    let ahead = crate::drawing_ahead().holding_the_read();
    ahead.window_is(viewer_host::loading::Window {
        width: 800,
        height: 1000,
        inset: 0,
        row: 0,
        line: Some(row),
        scale: 1.0,
    });
    let mut viewer = Seat::here(0, 0, 1.0);
    drop(viewer.handle(Command::Open {
        id: DocumentId(0),
        bytes: bytes.into(),
        password: None,
        fragment: None,
    }));
    drop(ahead.anticipate(&mut viewer));
    let asked = viewer
        .handle(Command::Resize {
            width: 800,
            height: 1000 - row,
            scale: 1.0,
        })
        .into_iter()
        .find_map(|event| match event {
            Event::NeedsRender(request) => Some(request),
            _ => None,
        })
        .expect("page one is asked for");
    let Answer::Geometry(page) = viewer.query(Query::PageGeometry(0)) else {
        panic!("page one is placed");
    };
    let target = crate::surface::in_the_window(asked.target, page.origin, (0.0, 40.0), (800, 1000));
    assert!(ahead.holds(&asked.list, target));
}

/// Ctrl+S while a field is typed into saves the document with the letters typed so far (the string is
/// `Ada`), and the typing goes on.
#[test]
fn control_s_saves_what_is_being_typed() {
    let directory = temporary("control-s");
    std::fs::create_dir_all(&directory).expect("a temporary directory");
    let path = directory.join("form.pdf");
    std::fs::write(
        &path,
        file_of(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] \
             /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 5 0 R >> >> >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R] >>",
            "<< /Type /Annot /Subtype /Widget /P 3 0 R /FT /Tx /T (name) /Rect [20 300 220 330] >>",
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
        ]),
    )
    .expect("write the form");
    let mut app = window_on(&path, viewer_host::ReaderWords::default());
    let field = at(&app, 120.0, 315.0);
    app.click_page(field, ElementState::Pressed);
    app.click_page(field, ElementState::Released);
    for letter in ["A", "d", "a"] {
        app.pressed(&Key::Character(letter));
    }
    app.control = true;
    app.pressed(&Key::Character("s"));
    app.control = false;
    assert!(app.typing.is_some(), "the typing goes on");
    app.pressed(&Key::Character("!"));
    let saved = std::fs::read(directory.join("form.edited.pdf")).expect("it is saved");
    std::fs::remove_dir_all(&directory).expect("the directory is removed");
    let held = b"/V <416461>";
    assert!(saved.windows(held.len()).any(|window| window == held));
}

/// A drag the page began is the page's until the button is let go, over the line as well: kept from it, the
/// button would stay down there.
#[test]
fn a_drag_let_go_over_the_line_ends() {
    let mut app = window("message-drag.pdf", FORM, false);
    app.first_page_seen();
    assert!(app.the_line().is_some());
    app.cursor = (400.0, 500.0);
    app.left_button(ElementState::Pressed);
    assert!(app.dragging);
    app.cursor = (400.0, 10.0);
    app.left_button(ElementState::Released);
    assert!(!app.dragging);
    assert!(app.the_line().is_some(), "and the line heard no press");
}

/// A form with nothing to fill in is expected to be told of until its report found nothing. Another size of
/// the window gives its row back then, as a turned page does.
#[test]
fn another_size_gives_back_the_row_of_a_line_that_never_came() {
    let form = "/AcroForm << /Fields [<< /FT /Tx /T (fixed) /Ff 1 >>] >>";
    let mut app = window("message-row-back.pdf", form, false);
    let document = app.documents.focused();
    assert!(app.messages.wants_room(document), "a line may come");
    app.first_page_seen();
    app.give_the_line_its_row();
    assert!(app.messages.wants_room(document), "the report is not made");
    // The report is asked for once page one was seen, and made without a word reaching this window.
    app.viewer
        .handle(Command::Report)
        .into_iter()
        .for_each(drop);
    app.viewer.report_in_place().into_iter().for_each(drop);
    assert!(app.the_line().is_none());
    // What a new size of the window and a panel that opens or closes ask.
    app.give_the_line_its_row();
    assert!(!app.messages.wants_room(document));
}
