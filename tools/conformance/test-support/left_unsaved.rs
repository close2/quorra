//! Shared test support: a save that asks where it goes (ADR 11288), and the changes behind it that a
//! window ended with, put back by the next one (ADRs 10983, 11293), over any window on
//! `viewer_host::native_window::NativeWindow`.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use viewer_core::{Answer, Command, Committing, Edit, Entered, Query};
use viewer_host::left_unsaved::{Codec, Shelf};
use viewer_host::message_line::{Reply, Subject};
use viewer_host::native_window::NativeWindow;
use viewer_host::saving::SaveTo;

/// A directory of `test`'s own with a form of one field, `name`, in it.
pub(crate) fn a_form(test: &str) -> (PathBuf, PathBuf) {
    let directory = std::env::temp_dir().join(format!("left-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("a directory");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] /DA (/F1 12 Tf 0 g) \
         /DR << /Font << /F1 5 0 R >> >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V (Ada) /F 4 /P 3 0 R \
         /DA (/F1 12 Tf 0 g) /Rect [10 10 210 40] >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ];
    let mut bytes = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (number, object) in (1_u32..).zip(&objects) {
        offsets.push(bytes.len());
        bytes.extend(format!("{number} 0 obj\n{object}\nendobj\n").into_bytes());
    }
    let table = bytes.len();
    let size = objects.len().saturating_add(1);
    bytes.extend(format!("xref\n0 {size}\n0000000000 65535 f \n").into_bytes());
    for offset in offsets {
        bytes.extend(format!("{offset:010} 00000 n \n").into_bytes());
    }
    bytes.extend(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n")
            .into_bytes(),
    );
    let document = directory.join("form.pdf");
    std::fs::write(&document, bytes).expect("the form");
    (directory, document)
}

/// Gives `window` a place for its lists under `directory`.
fn on_the_shelf(window: &mut impl NativeWindow, directory: &Path, codec: Codec) {
    window.state_mut().shelf = Some(Shelf {
        directory: directory.join("state"),
        codec,
    });
}

/// Fills the field with `text`, and leaves it as a window's control does when the keyboard goes elsewhere.
fn fill(window: &mut impl NativeWindow, text: &str) {
    let field = pdf_model::view::QualifiedName::root("name");
    window.dispatch(Command::Edit(Edit::SetField {
        field: field.clone(),
        value: Entered::Text(text.to_owned()),
    }));
    window.dispatch(Command::CommitField {
        field,
        by: Committing::Unstated,
    });
}

/// What the field holds.
fn holds(window: &impl NativeWindow) -> Option<String> {
    match window.state().viewer.query(Query::Fields) {
        Answer::Fields(fields) => fields
            .first()?
            .value
            .as_ref()
            .map(|value| value.text.clone()),
        _ => None,
    }
}

/// Types `title` into the row of the document's title (ADR 11314).
fn entitle(window: &mut impl NativeWindow, title: &str) {
    window.dispatch(Command::Edit(Edit::SetInformation {
        key: "Title".to_owned(),
        value: Some(title.to_owned()),
    }));
}

/// The title the document states as the window has it.
fn is_called(window: &impl NativeWindow) -> Option<String> {
    match window.state().viewer.query(Query::Properties) {
        Answer::Properties { information, .. } => information.title.clone(),
        _ => None,
    }
}

/// Whether something is said about `subject`.
fn is_said(window: &impl NativeWindow, subject: Subject) -> bool {
    let state = window.state();
    let all = state.messages.all(state.documents.focused());
    all.iter().any(|message| message.saying.subject == subject)
}

/// The first window: a save that asks and is answered, a change behind it, and an end nobody asked for.
pub(crate) fn saves_and_ends(window: &mut impl NativeWindow, directory: &Path, codec: Codec) {
    on_the_shelf(window, directory, codec);
    window.state_mut().look.save = SaveTo::Ask;
    window.first_page_seen();
    let document = directory.join("form.pdf");
    let before = std::fs::read(&document).expect("the form");
    fill(window, "Grace");
    entitle(window, "A First Title");
    window.dispatch(Command::Save);
    assert!(is_said(window, Subject::WhereToSave));
    assert_eq!(std::fs::read(&document).expect("the form"), before);
    window.replied(Reply::SaveTo(SaveTo::IntoTheFile));
    let saved = std::fs::read(&document).expect("the form");
    assert!(saved.starts_with(&before) && saved.len() > before.len());
    let written = pdf_syntax::Document::open(saved).expect("what was saved");
    let title = pdf_model::metadata::stating::stated_information(&written)
        .into_iter()
        .find(|entry| entry.key == "Title")
        .and_then(|entry| entry.value);
    assert_eq!(
        title.as_deref(),
        Some("A First Title"),
        "a save writes the title"
    );
    assert_eq!(holds(window).as_deref(), Some("Grace"));

    fill(window, "Hedy");
    entitle(window, "A Second Title");
    std::thread::sleep(viewer_host::left_unsaved::SOON);
    window.take_the_answers();
}

/// The next window over the same document.
pub(crate) fn puts_them_back(window: &mut impl NativeWindow, directory: &Path, codec: Codec) {
    on_the_shelf(window, directory, codec);
    window.first_page_seen();
    let began = Instant::now();
    while !is_said(window, Subject::LeftUnsaved) {
        assert!(
            began.elapsed() < Duration::from_mins(1),
            "nothing was found"
        );
        std::thread::sleep(Duration::from_millis(10));
        window.take_the_answers();
    }
    assert_eq!(holds(window).as_deref(), Some("Grace"));
    assert_eq!(is_called(window).as_deref(), Some("A First Title"));
    window.replied(Reply::PutBack);
    while is_called(window).as_deref() != Some("A Second Title") {
        assert!(began.elapsed() < Duration::from_mins(1), "not put back");
        std::thread::sleep(Duration::from_millis(10));
        window.take_the_answers();
    }
    assert_eq!(holds(window).as_deref(), Some("Hedy"));
    window.dispatch(Command::Undo);
    assert_eq!(is_called(window).as_deref(), Some("A First Title"));
    window.dispatch(Command::Undo);
    assert_eq!(holds(window).as_deref(), Some("Grace"));
    let dirty = window.state().viewer.query(Query::Dirty);
    assert!(matches!(dirty, Answer::Dirty(false)), "as the file is");
}
