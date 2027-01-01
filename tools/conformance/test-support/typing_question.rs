//! What every window's test of the language question does through the window's own seam: types a
//! note into a document claiming ISO 14289-1, and reads what the window's saves wrote beside it
//! (`doc/questions/A2092`, ADR 5125). One copy, so that each host's test asks the same of its
//! window and differs only in how its toolkit puts the question.
//!
//! Included beside [`typed_note`](typed_note.rs), which makes the document, in a crate whose root
//! holds [`scratch_dir`](scratch_dir.rs).

use std::path::{Path, PathBuf};

use viewer_core::{Answer, Command, Edit, Query};
use viewer_host::native_window::NativeWindow;

use crate::scratch_dir::ScratchFile;

/// Draws a free text on the first page of the window's focused document and types `text` into
/// it, through the commands a person's pointer and editor send.
pub(crate) fn type_a_note<W: NativeWindow + ?Sized>(window: &mut W, text: &str) {
    let geometry = match window.state().viewer.query(Query::PageGeometry(0)) {
        Answer::Geometry(geometry) => Some(geometry),
        _ => None,
    }
    .expect("the page on the screen has a geometry");
    let point = |x: f32, y: f32| {
        (
            geometry.origin.0 + geometry.page.width * x * geometry.scale,
            geometry.origin.1 + geometry.page.height * y * geometry.scale,
        )
    };
    window.dispatch(Command::Edit(Edit::FreeText {
        from: point(0.2, 0.2),
        to: point(0.6, 0.4),
        colour: [0.0; 3],
    }));
    let middle = Query::FreeTextAt {
        at: point(0.4, 0.3),
    };
    if !window.state().viewer.knows(middle) {
        // A viewer whose documents are read by workers answers at a later turn of the loop.
        window.drain(std::collections::VecDeque::new());
    }
    let annotation = match window.state().viewer.query(middle) {
        Answer::FreeText { annotation, .. } => Some(annotation),
        _ => None,
    }
    .expect("the free text is where it was drawn");
    window.dispatch(Command::Edit(Edit::SetFreeText {
        annotation,
        text: text.to_owned(),
    }));
}

/// Whether the window's focused document holds an edit no save has written.
pub(crate) fn dirty<W: NativeWindow + ?Sized>(window: &W) -> bool {
    matches!(
        window.state().viewer.query(Query::Dirty),
        Answer::Dirty(true)
    )
}

/// The updates the window's saves wrote beside `document`, `<stem>.edited.pdf` and the free names
/// after it, oldest first.
pub(crate) fn updates(document: &Path) -> Vec<Vec<u8>> {
    let directory = document.parent().expect("a document in a directory");
    let mut written: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(directory)
        .expect("the directory reads")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().contains(".edited"))
        })
        .map(|path| {
            let when = std::fs::metadata(&path)
                .and_then(|metadata| metadata.modified())
                .expect("a written file has a time");
            (when, path)
        })
        .collect();
    written.sort();
    written
        .into_iter()
        .map(|(_, path)| std::fs::read(path).expect("a written update reads"))
        .collect()
}

/// A directory of the test's own holding the claiming document, its catalog
/// stating no `/Lang`, so that a typed note's language is the person's or nobody's.
pub(crate) fn claiming_document(test: &str, bytes: &[u8]) -> ScratchFile {
    ScratchFile::holding(
        &format!("quorra-typing-question-{test}"),
        "claiming.pdf",
        bytes,
    )
}
