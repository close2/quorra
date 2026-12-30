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
    let popup = host.popups_shown[0].annotation;
    host.open_note(popup.number, popup.generation);
    host.at_the_note_box(|noting, viewer, preferences| {
        noting.press(viewer, preferences, viewer_host::noting::Button::Change)
    });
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

/// The box stays with its document: the copy in front has none, nothing is written into its note, and
/// the words that were being typed are there when the first comes back.
#[test]
fn a_note_s_box_stays_with_its_document() {
    let (mut host, paths) = typing_in_the_first("note-box");
    host.note_box_typed("a note of the first");
    assert!(host.note_box().up);
    let _ = host.take_update();
    host.choose_document(1);
    drawn(&mut host);
    let update = host.take_update();
    assert!(update.popups && update.note_box, "both are placed again");
    assert!(!host.note_box().up);
    assert_eq!(says(&host).as_deref(), Some("a note"));
    host.choose_document(0);
    drawn(&mut host);
    let shown = host.note_box();
    assert_eq!(shown.field_text, "a note of the first");
    host.at_the_note_box(|noting, viewer, preferences| noting.keep(viewer, preferences));
    assert_eq!(says(&host).as_deref(), Some("a note of the first"));
    host.choose_document(1);
    drawn(&mut host);
    assert_eq!(says(&host).as_deref(), Some("a note"));
    for path in paths {
        let _ = std::fs::remove_file(path);
    }
}

/// The name asked for in the box is the setting's from then on: the row of the settings holds it, and it is
/// in the file for the next window (ADR 11350).
#[test]
fn a_name_given_in_the_box_is_the_setting() {
    use viewer_host::kept_settings::{AtLaunch, Name};
    use viewer_host::noting::Button;

    let (mut host, paths) = typing_in_the_first("note-name");
    let folder =
        std::env::temp_dir().join(format!("pdf-viewer-qt-note-name-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder for the settings");
    host.state.keeper = AtLaunch::of(folder.join("settings.txt"), crate::DELIVERED).keeper();
    host.at_the_note_box(|noting, _, _| noting.leave());
    host.at_the_note_box(|noting, viewer, preferences| {
        noting.press(viewer, preferences, Button::Reply)
    });
    host.note_box_typed("Bob");
    let _ = host.take_update();
    host.at_the_note_box(|noting, viewer, preferences| {
        noting.press(viewer, preferences, Button::Keep)
    });
    assert_eq!(host.state.keeper.value(Name::Author).to_string(), "\"Bob\"");
    assert!(
        host.take_update().settings_moved,
        "a dialogue that is up shows it"
    );
    let kept = std::fs::read_to_string(folder.join("settings-more.txt")).expect("it is kept");
    assert!(kept.contains("annotation-author = \"Bob\""), "{kept}");
    drop(std::fs::remove_dir_all(folder));
    drop(paths.map(std::fs::remove_file));
}
