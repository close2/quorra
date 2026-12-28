//! The note's editor in the in-process window shows what the note says, whoever changed it (ADR
//! 10546), and what GTK's strings cannot hold (ADR 10547). Built on a display, under `Xvfb` in the
//! gates.

use std::path::PathBuf;

use gtk4::prelude::*;
use pdf_syntax::ObjectId;
use viewer_core::{Answer, Command, Query};

use super::Host;
use super::chrome_tests::{a_window_on, turn_until};
use super::print_losses_tests::written;

/// A page with one open note, object 4, that says `a`, U+0000, `b`.
fn noted(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "viewer-gtk-note-editor-{}-{name}.pdf",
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

/// 3174-H23 and 3174-H24: the U+0000 is shown as a character that stands for it and is still the
/// file's after a key; an undo and a redo the editor did not ask for are shown in it; and the key
/// after them adds to what the note says.
#[gtk4::test]
fn a_note_s_editor_follows_the_note_and_keeps_what_it_cannot_show() {
    let path = noted("follows");
    let host = a_window_on(&path);
    turn_until(&host, "placed the note's window", |host| {
        host.popups_shown.len() == 1
    });
    host.borrow_mut().edit_note(ObjectId::new(4, 0), None);
    let buffer = host
        .borrow()
        .note_editor
        .as_ref()
        .expect("the note has an editor")
        .buffer();
    let shows = || {
        let (start, end) = buffer.bounds();
        buffer.text(&start, &end, false).to_string()
    };
    assert_eq!(shows(), "a\u{1A}b");
    buffer.insert(&mut buffer.end_iter(), "c");
    assert_eq!(says(&host.borrow()), "a\0bc");
    assert_eq!(shows(), "a\u{1A}bc");

    for (command, held, shown) in [
        (Command::Undo, "a\0b", "a\u{1A}b"),
        (Command::Redo, "a\0bc", "a\u{1A}bc"),
        (Command::Undo, "a\0b", "a\u{1A}b"),
    ] {
        host.borrow_mut().dispatch(command);
        turn_until(&host, "showed what the note says", |_| shows() == shown);
        assert_eq!(says(&host.borrow()), held);
    }
    buffer.insert(&mut buffer.end_iter(), "d");
    assert_eq!(says(&host.borrow()), "a\0bd");
    let _ = std::fs::remove_file(path);
}
