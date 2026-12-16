//! `doc/todo/33` §4's first three verbs as a host sends them: `Edit::Note`, `Edit::Reply` and
//! `Edit::State`, each logged, saved by ISO 32000-2 §7.5.6's incremental update and read back by a
//! viewer that never saw the session (ADR 8069).

#![expect(
    clippy::panic,
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use pdf_syntax::{Document, Object, ObjectId};
use viewer_core::{Answer, Command, DocumentId, Edit, Event, Query, Viewer};

/// The document these tests open.
const DOCUMENT: DocumentId = DocumentId(1);

/// The producer's note, open with the page so that its window is listed.
const NOTE: ObjectId = ObjectId {
    number: 5,
    generation: 0,
};

/// One page with one text note of the producer's, which states no `/Popup` and is shown in the
/// window §12.5.6.4 gives it.
fn fixture() -> Vec<u8> {
    use std::fmt::Write as _;

    let body = "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << >> /Contents 4 0 R /Annots [5 0 R] >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Annot /Subtype /Text /Rect [10 260 30 280] /T (the author) \
         /Contents (a note of its own) /Open true >>\nendobj\n";
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

fn viewer_of(bytes: Vec<u8>) -> Viewer {
    let mut viewer = Viewer::new(400, 400, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer
}

/// The open windows.
fn popup_windows(viewer: &Viewer) -> Vec<viewer_core::PopupWindow> {
    let Answer::Popups(windows) = viewer.query(Query::Popups) else {
        panic!("a popup query answers with popups");
    };
    windows
}

/// The bytes a save writes.
fn saved(viewer: &mut Viewer) -> Vec<u8> {
    let events: Vec<_> = viewer.handle(Command::Save).collect();
    let Some(Event::Saved { bytes, .. }) = events
        .iter()
        .find(|event| matches!(event, Event::Saved { .. }))
    else {
        panic!("{events:?}")
    };
    bytes.clone()
}

/// The page's `/Annots` as the saved file states them.
fn annots(document: &Document) -> Vec<ObjectId> {
    let page = pdf_model::Pages::new(document)
        .get(0)
        .expect("page one")
        .dict;
    document
        .get_key(&page, "Annots")
        .as_array()
        .map_or_else(Vec::new, |entries| {
            entries.iter().filter_map(Object::as_reference).collect()
        })
}

fn text(document: &Document, id: ObjectId, key: &str) -> Option<String> {
    document.get(id).as_dict().and_then(|dict| {
        document
            .get_key(dict, key)
            .as_string()
            .map(pdf_syntax::text_string)
    })
}

/// §12.5.6.4: a note placed at a point is written with Table 172's `/Popup`, and §12.5.1's
/// activation of it opens a window showing its text, before the save and after it.
#[test]
fn a_note_placed_at_a_point_opens_its_window_with_its_text_before_and_after_a_save() {
    let original = fixture();
    let mut viewer = viewer_of(original.clone());
    let geometry = match viewer.query(Query::PageGeometry(0)) {
        Answer::Geometry(geometry) => Some(geometry),
        _ => None,
    }
    .expect("the page on the screen has a geometry");
    let at = (
        geometry.origin.0 + geometry.page.width * 0.5 * geometry.scale,
        geometry.origin.1 + geometry.page.height * 0.5 * geometry.scale,
    );
    viewer
        .handle(Command::Edit(Edit::Note {
            at,
            text: "Hello".to_owned(),
        }))
        .for_each(drop);
    let bytes = saved(&mut viewer);
    assert!(bytes.starts_with(&original), "§7.5.6 appends");
    let document = Document::open(bytes.clone()).expect("the save reads back");
    let added: Vec<ObjectId> = annots(&document)
        .into_iter()
        .filter(|id| *id != NOTE)
        .collect();
    let note = *added
        .iter()
        .find(|id| text(&document, **id, "Contents").as_deref() == Some("Hello"))
        .expect("the note is on the page");
    assert_eq!(added.len(), 2, "the note and its popup: {added:?}");

    for viewer in [&mut viewer, &mut viewer_of(bytes)] {
        let events: Vec<Event> = viewer.handle(Command::Activate(note)).collect();
        let windows = popup_windows(viewer);
        assert!(
            windows
                .iter()
                .any(|window| window.note == Some(note) && window.text.as_deref() == Some("Hello")),
            "the activated note {note:?} shows its text: {windows:?} {events:?}"
        );
    }
}

/// Table 172's reply is threaded into the window of the note it answers, is written with `/IRT`,
/// and comes undone with an undo, as every edit does.
#[test]
fn a_reply_is_threaded_saved_and_undone() {
    let mut viewer = viewer_of(fixture());
    viewer
        .handle(Command::Edit(Edit::Reply {
            to: NOTE,
            text: "ok".to_owned(),
        }))
        .for_each(drop);
    let shows_reply = |viewer: &Viewer| {
        popup_windows(viewer).iter().any(|window| {
            window.annotation == NOTE
                && window
                    .replies
                    .iter()
                    .any(|reply| reply.text.as_deref() == Some("ok"))
        })
    };
    assert!(
        shows_reply(&viewer),
        "§12.5.6.2: shown together with the note"
    );
    let bytes = saved(&mut viewer);
    assert!(shows_reply(&viewer_of(bytes)), "and so in the saved file");
    viewer.handle(Command::Undo).for_each(drop);
    assert!(!shows_reply(&viewer), "an undo takes it back");
}

/// §12.5.6.3: with no author the state is said and nothing is logged; with one, the reply
/// carries `/T`, `/StateModel` and `/State`.
#[test]
fn a_state_needs_an_author_and_is_written_with_one() {
    let mut viewer = viewer_of(fixture());
    let edit = Edit::State {
        to: NOTE,
        state: pdf_model::view::CommentState::Completed,
    };
    let events: Vec<Event> = viewer.handle(Command::Edit(edit.clone())).collect();
    assert!(
        events.iter().any(|event| matches!(
            event,
            Event::Reported { notes, .. } if notes.iter().any(|note| note.contains("§12.5.6.3"))
        )),
        "the refusal names its clause: {events:?}"
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::Dirty { .. })),
        "nothing was logged"
    );

    viewer
        .handle(Command::Author(Some("Ada".to_owned())))
        .for_each(drop);
    viewer.handle(Command::Edit(edit)).for_each(drop);
    let document = Document::open(saved(&mut viewer)).expect("the save reads back");
    let state = annots(&document)
        .into_iter()
        .find(|id| *id != NOTE)
        .expect("the state reply is on the page");
    assert_eq!(text(&document, state, "T").as_deref(), Some("Ada"));
    assert_eq!(
        text(&document, state, "StateModel").as_deref(),
        Some("Review")
    );
    assert_eq!(
        text(&document, state, "State").as_deref(),
        Some("Completed")
    );
    assert_eq!(
        document
            .get(state)
            .as_dict()
            .and_then(|dict| dict.get("IRT"))
            .and_then(Object::as_reference),
        Some(NOTE)
    );
}
