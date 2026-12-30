//! The box of a note in the in-process window: what it shows, and what its field keeps that GTK's
//! strings cannot hold (ADRs 10547, 11354). Built on a display, under `Xvfb` in the gates.

use std::path::PathBuf;

use gtk4::prelude::*;
use viewer_core::{Answer, Command, Query};
use viewer_host::noting::Button;

use super::Host;
use super::chrome_tests::{a_window_on, turn_until};
use super::print_losses_tests::written;

/// A page with one open note, object 4, that says `a`, U+0000, `b`.
fn noted(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "viewer-gtk-note-box-{}-{name}.pdf",
        std::process::id()
    ));
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Text /Rect [10 260 30 280] /Open true \
         /Contents <FEFF006100000062> >>",
    ];
    std::fs::write(&path, written(&objects)).expect("the temporary directory takes a document");
    path
}

/// What the note says.
fn says(host: &Host) -> String {
    match host.state.viewer.query(Query::Popups) {
        Answer::Popups(windows) => windows.into_iter().find_map(|window| window.text),
        _ => None,
    }
    .unwrap_or_default()
}

/// The box takes the window's place; *Change* gives its words to type in, where a U+0000 is a character
/// that stands for it and is still the file's when the words are kept; one undo takes the change back.
#[gtk4::test]
fn a_note_s_box_changes_its_words_and_keeps_what_it_cannot_show() {
    let path = noted("changes");
    let host = a_window_on(&path);
    turn_until(&host, "placed the note's window", |host| {
        host.popups_shown.len() == 1
    });
    let comment = host.borrow().popups_shown[0].annotation;
    host.borrow_mut()
        .at_the_note_box(|noting, viewer, _| noting.open_on(viewer, comment));
    assert!(host.borrow().note_box.is_some());
    assert!(
        host.borrow().popups_shown.is_empty(),
        "the box stands for it"
    );
    host.borrow_mut()
        .at_the_note_box(|noting, viewer, preferences| {
            noting.press(viewer, preferences, Button::Change)
        });
    let buffer = host
        .borrow()
        .note_box
        .as_ref()
        .and_then(|there| there.field()?.clone().downcast::<gtk4::TextView>().ok())
        .expect("the words have a field")
        .buffer();
    let (start, end) = buffer.bounds();
    assert_eq!(buffer.text(&start, &end, false), "a\u{1A}b");
    buffer.insert(&mut buffer.end_iter(), "c");
    assert_eq!(
        says(&host.borrow()),
        "a\0b",
        "nothing is written while one types"
    );
    host.borrow_mut()
        .at_the_note_box(|noting, viewer, preferences| noting.keep(viewer, preferences));
    assert_eq!(says(&host.borrow()), "a\0bc");
    host.borrow_mut().dispatch(Command::Undo);
    assert_eq!(says(&host.borrow()), "a\0b");
    let _ = std::fs::remove_file(path);
}
