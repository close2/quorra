//! What the panel shows is the document's in front and its page's in view, however that document
//! came to the front: ISO 32000-2 §12.3.3's outline, §12.3.4's miniatures, §7.11.4's embedded files
//! and the files a page carries (§12.5.6.15, §14.13.4). ADRs 9766, 9767 and 9768.

use viewer_core::{Command, PageTarget};
use viewer_host::ReaderWords;

use super::{file_of, open_beside, temporary, window_on};
use crate::app::App;

/// Two pages and an outline of one item, whose first page is labelled `A-1` (§12.4.2). The second
/// page carries a file on an annotation.
fn outlined() -> Vec<u8> {
    file_of(&[
        "<< /Type /Catalog /Pages 2 0 R /Outlines 5 0 R \
         /PageLabels << /Nums [0 << /S /D /P (A-) >>] >> >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> /Annots [7 0 R] >>",
        "<< /Type /Outlines /First 6 0 R /Last 6 0 R /Count 1 >>",
        "<< /Title (Only in the first) /Parent 5 0 R /Dest [4 0 R /Fit] >>",
        "<< /Type /Annot /Subtype /FileAttachment /Rect [20 20 40 40] /F 4 /FS 8 0 R >>",
        "<< /Type /Filespec /F (notes.txt) /UF (notes.txt) /EF << /F 9 0 R >> >>",
        "<< /Type /EmbeddedFile /Length 5 >>\nstream\nhello\nendstream",
    ])
}

/// One page and nothing beside it.
fn plain() -> Vec<u8> {
    file_of(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> >>",
    ])
}

/// A window on [`plain`]'s document with [`outlined`]'s opened beside it and in front.
fn both(name: &str) -> App {
    let under = temporary(&format!("{name}-plain.pdf"));
    let over = temporary(&format!("{name}-outlined.pdf"));
    std::fs::write(&under, plain()).expect("the fixture is written");
    std::fs::write(&over, outlined()).expect("the fixture is written");
    let mut app = window_on(&under, ReaderWords::default());
    let _ = std::fs::remove_file(&under);
    open_beside(&mut app, &over, false);
    assert_eq!(app.outline.items.len(), 1, "the document in front has one");
    app
}

/// Keeps page one's miniature as the panel does, and answers its label.
fn first_row(app: &mut App) -> String {
    let entry = viewer_host::page_entry(&app.viewer, 0);
    app.pages
        .row(0, || viewer_host::Held {
            label: entry.label,
            picture: entry.thumbnail,
        })
        .label
        .clone()
}

#[test]
fn closing_the_front_document_brings_the_next_ones_lists() {
    let mut app = both("closed");
    app.dispatch(Command::GoTo(PageTarget::Index(1)));
    assert_eq!(app.attachments.len(), 1, "page two carries a file");
    app.close_document();
    assert_eq!(app.documents.len(), 1);
    assert!(!app.lists_due, "nothing is out for them to wait on");
    assert!(app.outline.items.is_empty(), "the one left has no outline");
    assert!(app.attachments.is_empty(), "and no files");
}

#[test]
fn a_miniature_is_its_documents() {
    let mut app = both("miniature");
    assert_eq!(first_row(&mut app), "A-1");
    let under = app.documents.id_at(0).expect("the first tab");
    app.show_document(under);
    let label = viewer_host::page_entry(&app.viewer, 0).label;
    assert_ne!(label, "A-1", "this one states no labels");
    assert_eq!(first_row(&mut app), label, "the other document's page one");
}

#[test]
fn a_files_picture_is_its_documents() {
    let mut app = both("picture");
    let _ = app.previews.picture("notes.txt", || None);
    let under = app.documents.id_at(0).expect("the first tab");
    app.show_document(under);
    assert!(
        app.previews.get("notes.txt").is_none(),
        "a file of that name here is another file"
    );
}

#[test]
fn a_page_turn_brings_the_files_of_the_page_in_view() {
    let mut app = both("turned");
    assert!(app.attachments.is_empty(), "page one carries nothing");
    app.dispatch(Command::GoTo(PageTarget::Index(1)));
    assert_eq!(app.attachments.len(), 1);
    app.dispatch(Command::GoTo(PageTarget::Index(0)));
    assert!(app.attachments.is_empty(), "and it leaves with its page");
}

/// Table 29's `UseNone` asks for no panel, and §12.3.5's collection for its files, in this window
/// as in the others (`viewer_host::Tab::at_opening`, ADR 9772).
#[test]
fn a_collection_opens_on_its_files() {
    let collection = |view: &str| {
        let catalog =
            format!("<< /Type /Catalog /Pages 2 0 R /Collection << /Type /Collection {view} >> >>");
        file_of(&[
            &catalog,
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> >>",
        ])
    };
    for (bytes, files) in [
        (collection(""), true),
        (collection("/View /H"), false),
        (plain(), false),
    ] {
        let path = temporary("collection.pdf");
        std::fs::write(&path, bytes).expect("the fixture is written");
        let app = window_on(&path, ReaderWords::default());
        let _ = std::fs::remove_file(&path);
        assert_eq!(app.panel.shows_files(), files);
    }
}

/// The outline is read beside page one (ADR 1543). Until it is read the list says so, and the moment it is
/// there the list shows it, or says that the document has none and is dimmed (ADR 11250).
#[test]
fn an_outline_read_beside_page_one_ends_the_reading() {
    for (bytes, items) in [(plain(), 0), (outlined(), 1)] {
        let path = temporary(&format!("outline-read-{items}.pdf"));
        std::fs::write(&path, bytes).expect("the fixture is written");
        let mut app = window_on(&path, ReaderWords::default());
        let _ = std::fs::remove_file(&path);
        assert!(app.preparing.is_some(), "it is read beside page one");
        assert_eq!(app.why_no_contents(), None, "not judged yet");
        while app.preparing.is_some() {
            std::thread::yield_now();
            app.take_the_preparation();
        }
        assert_eq!(app.outline.items.len(), items);
        assert_eq!(app.why_no_contents().is_some(), items == 0);
    }
}

#[path = "../../../../../../../tools/conformance/test-support/files_everywhere.rs"]
mod files_everywhere;

/// Every file the document carries is listed once the list of files is in sight, and the document is not
/// gone through before (ADR 11687).
#[test]
fn every_file_is_listed_once_the_list_of_files_is_in_sight() {
    let path = temporary("every-file.pdf");
    std::fs::write(&path, files_everywhere::bytes()).expect("the fixture is written");
    let mut app = window_on(&path, ReaderWords::default());
    let _ = std::fs::remove_file(&path);
    let read = |app: &mut App| {
        while app.preparing.is_some() {
            std::thread::yield_now();
            app.take_the_preparation();
        }
    };
    read(&mut app);
    app.dispatch(Command::Presented);
    read(&mut app);
    assert_eq!(app.attachments.len(), 1, "nobody saw the list");
    app.panel.show(viewer_host::Tab::Files);
    app.look_for_every_file();
    read(&mut app);
    let names: Vec<_> = app.attachments.iter().map(|file| &file.name).collect();
    assert_eq!(names, files_everywhere::EVERY_NAME);
}
