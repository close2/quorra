//! What a person holds of one document is that document's: a tab brought to the front is not
//! edited by a key pressed for an annotation of the tab left (ADR 9746).

use pdf_syntax::ObjectId;
use viewer_core::{Answer, Holding, Query};
use viewer_host::ReaderWords;
use viewer_host::attaching::Files;
use winit::event::ElementState;
use winit::keyboard::{Key, NamedKey};

use super::{at, file_of, open_beside, temporary, window_on};
use crate::app::App;

/// The square of [`square`]'s page.
const SQUARE: ObjectId = ObjectId::new(4, 0);

/// One page whose one annotation is §12.5.6.8's square, object 4: two files written so number
/// their annotations alike, as a document and its edited copy do.
fn square() -> Vec<u8> {
    file_of(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> \
         /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Square /Rect [50 50 150 150] /C [1 0 0] /F 4 >>",
    ])
}

/// Whether the document in front still has its square on the page.
fn has_the_square(app: &App) -> bool {
    matches!(
        app.viewer.query(Query::Annotation(Holding::Object(SQUARE))),
        Answer::Annotation { .. }
    )
}

/// A window with two tabs, each a copy of [`square`]'s file, the first in front.
fn two_copies(name: &str) -> (App, viewer_core::DocumentId, viewer_core::DocumentId) {
    let first = temporary(&format!("{name}-one.pdf"));
    let second = temporary(&format!("{name}-two.pdf"));
    std::fs::write(&first, square()).expect("the fixture is written");
    std::fs::write(&second, square()).expect("the fixture is written");
    let mut app = window_on(&first, ReaderWords::default());
    let _ = std::fs::remove_file(&first);
    open_beside(&mut app, &second, true);
    let (first, second) = (
        app.documents.id_at(0).expect("the first tab"),
        app.documents.id_at(1).expect("the second tab"),
    );
    app.show_document(first);
    (app, first, second)
}

/// `e`, a press on the first document's square, the other tab, Delete: the square of the same
/// object number there stays, and the first document's is held again when its tab comes back.
#[test]
fn delete_in_another_tab_deletes_nothing_there() {
    let (mut app, first, second) = two_copies("held-square");
    app.pressed(&Key::Character("e"));
    let middle = at(&app, 100.0, 100.0);
    app.click_page(middle, ElementState::Pressed);
    app.click_page(middle, ElementState::Released);
    assert_eq!(app.arranging.held(), Some(SQUARE), "control");

    app.show_document(second);
    assert_eq!(app.arranging.held(), None, "nothing is held in this one");
    app.pressed(&Key::Named(NamedKey::Delete));
    assert!(has_the_square(&app), "the second document keeps its square");
    assert!(!app.dirty, "and has nothing unsaved");

    app.show_document(first);
    assert_eq!(app.arranging.held(), Some(SQUARE));
    app.pressed(&Key::Named(NamedKey::Delete));
    assert!(!has_the_square(&app), "deleted where it was held");
}

/// A free text box armed over one document is not drawn on the next, and a line opened for one
/// document's files closes with its turn in front.
#[test]
fn a_box_and_a_file_line_belong_to_the_document_they_were_opened_over() {
    let (mut app, first, second) = two_copies("armed-box");
    app.drawing = Some(crate::typing::Drawing::Armed);
    app.show_document(second);
    assert!(app.drawing.is_none(), "nothing is being drawn here");
    app.show_document(first);
    assert!(app.drawing.is_some(), "the box waits where it was armed");

    app.ask_for_files(Files::AttachToDocument);
    assert!(app.filing.files.is_some(), "control");
    app.show_document(second);
    assert!(app.filing.files.is_none(), "the line was the first's");
}
