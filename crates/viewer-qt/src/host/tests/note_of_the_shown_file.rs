//! §12.5.6.4's note is typed into in the file its window was opened over (ADR 10348): a copy in another
//! tab has a note of the same number, and Qt's editor is a widget that outlives a change of tab.
//! Drives the host's Rust callbacks as the editor's `textChanged` and `rebuildPopups` call them.

use super::super::Host;
use super::{drawn, opened_under, written};
use pdf_syntax::ObjectId;
use std::path::{Path, PathBuf};
use viewer_host::native_window::NativeWindow as _;

/// A page with one open note, object 4.
fn noted(path: &Path) {
    std::fs::write(
        path,
        written(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>",
            "<< /Type /Annot /Subtype /Text /Rect [10 260 30 280] /Contents (a note) /Open true >>",
        ]),
    )
    .expect("write the document");
}

/// Two copies open, the first in front with its note's editor up.
fn typing_in_the_first(name: &str) -> (Host, [PathBuf; 2]) {
    let paths = ["one", "two"].map(|which| {
        std::env::temp_dir().join(format!(
            "pdf-viewer-qt-{name}-{which}-{}.pdf",
            std::process::id()
        ))
    });
    for path in &paths {
        noted(path);
    }
    let mut host = opened_under(&paths[0], viewer_core::RestrictionLevel::Off);
    host.state
        .arrivals
        .wait(viewer_host::Named::file(paths[1].clone()), true);
    host.open_the_next();
    drawn(&mut host);
    assert_eq!(host.documents().len(), 2, "control: two documents");
    host.choose_document(0);
    drawn(&mut host);
    host.note_editing(4, 0, true, -1);
    (host, paths)
}

/// What the note of the document in front says.
fn says(host: &Host) -> Option<String> {
    match host.state.viewer.query(viewer_core::Query::Popups) {
        viewer_core::Answer::Popups(windows) => windows
            .into_iter()
            .find(|window| window.note == Some(ObjectId::new(4, 0)))
            .and_then(|window| window.text),
        _ => None,
    }
}

/// A letter typed once the copy is in front goes into neither note, and is said.
#[test]
fn a_letter_typed_after_a_change_of_tab_reaches_no_other_note() {
    let (mut host, paths) = typing_in_the_first("note-letter");
    host.set_note(4, 0, "a note of the first");
    assert_eq!(says(&host).as_deref(), Some("a note of the first"));
    host.choose_document(1);
    drawn(&mut host);
    host.set_note(4, 0, "a note of the first, and more");
    assert_eq!(says(&host).as_deref(), Some("a note"));
    assert_eq!(host.status(), viewer_host::annotating::TYPED_FOR_ANOTHER);
    host.choose_document(0);
    drawn(&mut host);
    assert_eq!(says(&host).as_deref(), Some("a note of the first"));
    for path in paths {
        let _ = std::fs::remove_file(path);
    }
}

/// The editor is taken down with its document, and the popups are placed again although a copy's are
/// equal to them.
#[test]
fn the_editor_goes_with_its_document() {
    let (mut host, paths) = typing_in_the_first("note-editor");
    assert!(host.note_stands(4, 0));
    let _ = host.take_update();
    host.choose_document(1);
    drawn(&mut host);
    assert!(host.take_update().popups, "the windows are placed again");
    assert!(!host.note_stands(4, 0));
    host.choose_document(0);
    drawn(&mut host);
    host.note_editing(4, 0, false, -1);
    assert!(!host.note_stands(4, 0), "and the editor was closed");
    for path in paths {
        let _ = std::fs::remove_file(path);
    }
}
