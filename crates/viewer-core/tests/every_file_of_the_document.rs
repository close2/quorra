//! Every file a document carries is in the list of its files once a person sees that list, and nothing
//! goes through the document before (ISO 32000-2 §14.13; ADR 11687).

#![expect(clippy::expect_used, reason = "a test's failure names itself")]

use pdf_syntax::ObjectId;
use viewer_core::{Answer, Command, DocumentId, Edit, Event, PageTarget, Query, Viewer};

#[path = "../../../tools/conformance/test-support/files_everywhere.rs"]
mod files_everywhere;
use files_everywhere::{EVERY_NAME, bytes, held};

const DOCUMENT: DocumentId = DocumentId(1);

/// A viewer on the document, its outline read, its first page not shown yet.
fn opened() -> Viewer {
    let mut viewer = Viewer::new(200, 200, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    while let Some(outline) = viewer.preparation() {
        viewer.prepared(outline.run()).for_each(drop);
    }
    viewer
}

fn names(viewer: &Viewer) -> Vec<String> {
    let Answer::Attachments(files) = viewer.query(Query::Attachments) else {
        return Vec::new();
    };
    files.into_iter().map(|file| file.name).collect()
}

/// A viewer whose list was opened after the first page was shown, and its search taken in.
fn listed() -> Viewer {
    let mut viewer = opened();
    viewer.handle(Command::Presented).for_each(drop);
    viewer.look_at_every_file();
    let search = viewer.preparation().expect("the files are to be found");
    assert!(!search.reads_the_outline());
    let events: Vec<Event> = viewer.prepared(search.run()).collect();
    assert!(
        matches!(events.as_slice(), [Event::AttachmentsChanged { document }] if *document == DOCUMENT),
        "{events:?}"
    );
    viewer
}

#[test]
fn nothing_is_looked_for_before_the_first_page_is_shown_or_before_a_person_asks() {
    let mut viewer = opened();
    viewer.look_at_every_file();
    assert!(!viewer.wants_a_preparation(), "no page was shown");
    viewer.handle(Command::Presented).for_each(drop);
    assert!(!viewer.wants_a_preparation(), "nobody asked since");
    assert_eq!(names(&viewer), ["catalog.txt"]);
}

#[test]
fn every_file_is_listed_once_the_list_is_seen_and_each_can_be_taken_out() {
    let mut viewer = listed();
    assert_eq!(names(&viewer), EVERY_NAME);
    viewer.look_at_every_file();
    assert!(!viewer.wants_a_preparation(), "it is done once");
    for name in EVERY_NAME {
        let taken = viewer
            .handle(Command::Extract {
                name: name.to_owned(),
            })
            .find_map(|event| match event {
                Event::Extracted { bytes, .. } => Some(bytes),
                _ => None,
            });
        assert_eq!(taken, Some(held(name).into_bytes()), "{name}");
    }
    // The page in view goes before the others, and no file stands twice.
    viewer
        .handle(Command::GoTo(PageTarget::Index(2)))
        .for_each(drop);
    assert_eq!(
        names(&viewer),
        [
            "catalog.txt",
            "note.txt",
            "page.txt",
            "form.txt",
            "structure.txt"
        ]
    );
}

#[test]
fn a_file_taken_from_the_document_does_not_come_back_by_the_longer_list() {
    let mut viewer = listed();
    viewer
        .handle(Command::Edit(Edit::Detach {
            name: "catalog.txt".to_owned(),
        }))
        .for_each(drop);
    assert_eq!(names(&viewer), EVERY_NAME[1..]);
    viewer.handle(Command::Undo).for_each(drop);
    assert_eq!(names(&viewer), EVERY_NAME);
}

#[test]
fn a_note_a_person_deleted_takes_its_file_out_of_the_longer_list() {
    let mut viewer = listed();
    viewer
        .handle(Command::Edit(Edit::Delete {
            annotation: ObjectId {
                number: 6,
                generation: 0,
            },
        }))
        .for_each(drop);
    assert_eq!(
        names(&viewer),
        ["catalog.txt", "page.txt", "form.txt", "structure.txt"]
    );
}

#[test]
fn a_search_that_is_stopped_or_lost_leaves_the_shorter_list() {
    let mut viewer = opened();
    viewer.handle(Command::Presented).for_each(drop);
    viewer.look_at_every_file();
    let search = viewer.preparation().expect("the files are to be found");
    search.stopper().stop();
    viewer.prepared(search.run()).for_each(drop);
    assert_eq!(names(&viewer), ["catalog.txt"]);
    assert!(!viewer.wants_a_preparation(), "no second thread is started");
}
