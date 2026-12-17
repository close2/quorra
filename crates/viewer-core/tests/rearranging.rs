//! `doc/todo/33` §4's last three verbs as a host sends them: `Edit::Delete`, `Edit::Move` and
//! `Edit::Resize`, each logged, undone, saved by ISO 32000-2 §7.5.6's incremental update and read
//! back, and Table 167's bit 8 asked at the reader's level for annotating (ADRs 8125, 8126, 8166).

#![expect(
    clippy::panic,
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use pdf_model::restriction::Operation;
use pdf_syntax::{Document, Object, ObjectId};
use viewer_core::{
    Answer, Command, DocumentId, Edit, Event, Holding, Query, RestrictionLevel, RestrictionPolicy,
    RestrictionScope, Viewer,
};

const DOCUMENT: DocumentId = DocumentId(1);
const NOTE: ObjectId = ObjectId::new(5, 0);
/// Table 167 bit 8, `Locked`, and bit 10, `LockedContents`, counted from 1 as the table does.
const LOCKED: i64 = 1 << 7;
const LOCKED_CONTENTS: i64 = 1 << 9;

/// One page with one open text note of the producer's, its `/F` as given.
fn fixture(flags: i64) -> Vec<u8> {
    use std::fmt::Write as _;

    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << >> /Contents 4 0 R /Annots [5 0 R] >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Annot /Subtype /Text /Rect [10 260 30 280] \
         /Contents (a note of its own) /Open true /F {flags} >>\nendobj\n"
    );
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

/// A viewer with the document open, at `level` for annotating where one is given and at the
/// host's default otherwise.
fn opened(bytes: Vec<u8>, level: Option<RestrictionLevel>) -> Viewer {
    let mut viewer = Viewer::new(400, 400, 1.0);
    if let Some(level) = level {
        let policy = RestrictionPolicy::default().with(Operation::Annotate, level);
        viewer
            .handle(Command::Restrict(RestrictionScope::Window(policy)))
            .for_each(drop);
    }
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

/// Whether the note's window is listed, which is whether the page still shows the note.
fn shows_the_note(viewer: &Viewer) -> bool {
    let Answer::Popups(windows) = viewer.query(Query::Popups) else {
        panic!("a popup query answers with popups");
    };
    windows.iter().any(|window| window.annotation == NOTE)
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

fn delete(viewer: &mut Viewer) -> Vec<Event> {
    viewer
        .handle(Command::Edit(Edit::Delete { annotation: NOTE }))
        .collect()
}

/// A deletion through the command: the page stops showing the note, an undo brings it back and a
/// redo takes it away again, and the save writes `/Annots` without it, marks it free (§7.5.4) and
/// leaves the producer's bytes in front, byte for byte (§7.5.6).
#[test]
fn a_deleted_note_is_undone_redone_and_saved_without_it() {
    let original = fixture(0);
    let mut viewer = opened(original.clone(), None);
    assert!(shows_the_note(&viewer), "control: the page shows the note");
    delete(&mut viewer);
    assert!(!shows_the_note(&viewer));
    viewer.handle(Command::Undo).for_each(drop);
    assert!(shows_the_note(&viewer), "an undo puts it back");
    viewer.handle(Command::Redo).for_each(drop);
    assert!(!shows_the_note(&viewer), "a redo takes it away again");

    let bytes = saved(&mut viewer);
    assert!(bytes.starts_with(&original), "§7.5.6 appends");
    let reopened = Document::open(bytes).expect("the saved file opens");
    assert_eq!(annots(&reopened), Vec::<ObjectId>::new());
    assert!(reopened.get(NOTE).is_null(), "§7.5.4: marked free");
}

/// Table 167's bit 8 at each of the reader's levels for annotating: `on` refuses, `ask` asks,
/// `off` deletes. And bit 10 alone restricts no deletion even at `on`, its row saying it "does not
/// restrict deletion of the annotation".
#[test]
fn table_167_bit_8_is_the_readers_to_set_and_bit_10_restricts_no_deletion() {
    let mut on = opened(fixture(LOCKED), Some(RestrictionLevel::On));
    let events = delete(&mut on);
    assert!(
        events.iter().any(|event| matches!(
            event,
            Event::Refused {
                operation: Operation::Annotate,
                ..
            }
        )),
        "{events:?}"
    );
    assert!(shows_the_note(&on), "a refused deletion deletes nothing");

    let mut ask = opened(fixture(LOCKED), Some(RestrictionLevel::Ask));
    let events = delete(&mut ask);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Asking { .. })),
        "{events:?}"
    );
    assert!(shows_the_note(&ask), "nothing is deleted before the answer");

    let mut off = opened(fixture(LOCKED), Some(RestrictionLevel::Off));
    delete(&mut off);
    assert!(!shows_the_note(&off), "at off the reader's deletion stands");

    let mut contents = opened(fixture(LOCKED_CONTENTS), Some(RestrictionLevel::On));
    delete(&mut contents);
    assert!(
        !shows_the_note(&contents),
        "bit 10 does not restrict deletion"
    );
}

/// A move by a drag: the saved `/Rect` is the old one translated, its size as it was, right and
/// down on the screen being +x and −y in default user space on an unrotated page (§8.3.2.3).
/// Undone, the save writes nothing.
#[test]
fn a_dragged_note_is_saved_translated_and_an_undone_one_is_not_written() {
    let original = fixture(0);
    let mut viewer = opened(original.clone(), None);
    viewer
        .handle(Command::Edit(Edit::Move {
            annotation: NOTE,
            from: (100.0, 100.0),
            to: (140.0, 120.0),
        }))
        .for_each(drop);
    let bytes = saved(&mut viewer);
    assert!(bytes.starts_with(&original), "§7.5.6 appends");
    let reopened = Document::open(bytes).expect("the saved file opens");
    let rect: Vec<f64> = reopened
        .get(NOTE)
        .as_dict()
        .map(|note| reopened.get_key(note, "Rect"))
        .and_then(|rect| {
            rect.as_array()
                .map(|edges| edges.iter().filter_map(Object::as_number).collect())
        })
        .expect("the note is still there, with a rectangle");
    assert_eq!(rect.len(), 4, "{rect:?}");
    assert!((rect[2] - rect[0] - 20.0).abs() < 1e-3, "{rect:?}");
    assert!((rect[3] - rect[1] - 20.0).abs() < 1e-3, "{rect:?}");
    assert!(rect[0] > 10.0 && rect[1] < 260.0, "{rect:?}");

    let mut undone = opened(original.clone(), None);
    undone
        .handle(Command::Edit(Edit::Move {
            annotation: NOTE,
            from: (100.0, 100.0),
            to: (140.0, 120.0),
        }))
        .for_each(drop);
    undone.handle(Command::Undo).for_each(drop);
    let events: Vec<_> = undone.handle(Command::Save).collect();
    let Some(Event::Saved { bytes, .. }) = events
        .iter()
        .find(|event| matches!(event, Event::Saved { .. }))
    else {
        panic!("{events:?}")
    };
    assert_eq!(*bytes, original, "nothing left to write");
}

fn resize(viewer: &mut Viewer) -> Vec<Event> {
    viewer
        .handle(Command::Edit(Edit::Resize {
            annotation: NOTE,
            from: (100.0, 100.0),
            to: (160.0, 130.0),
        }))
        .collect()
}

fn saved_rect(bytes: Vec<u8>) -> Vec<f64> {
    let reopened = Document::open(bytes).expect("the saved file opens");
    reopened
        .get(NOTE)
        .as_dict()
        .map(|note| reopened.get_key(note, "Rect"))
        .and_then(|rect| {
            rect.as_array()
                .map(|edges| edges.iter().filter_map(Object::as_number).collect())
        })
        .expect("the note is still there, with a rectangle")
}

/// A resize by a drag: the saved `/Rect` spans the drag's two corners, twice as wide as it is tall
/// as the drag was on an unrotated page (§8.3.2.3), where the note's own was square. Undone, the
/// save writes nothing (ADR 8166).
#[test]
fn a_resized_note_is_saved_at_the_dragged_rectangle_and_an_undone_one_is_not_written() {
    let original = fixture(0);
    let mut viewer = opened(original.clone(), None);
    resize(&mut viewer);
    let bytes = saved(&mut viewer);
    assert!(bytes.starts_with(&original), "§7.5.6 appends");
    let rect = saved_rect(bytes);
    assert_eq!(rect.len(), 4, "{rect:?}");
    let (width, height) = (rect[2] - rect[0], rect[3] - rect[1]);
    assert!(
        (width - 2.0 * height).abs() < 1e-3,
        "the drag's proportions: {rect:?}"
    );
    assert!((width - 20.0).abs() > 1.0, "a new size: {rect:?}");

    let mut undone = opened(original.clone(), None);
    resize(&mut undone);
    undone.handle(Command::Undo).for_each(drop);
    assert_eq!(saved(&mut undone), original, "nothing left to write");
}

/// Table 167's bit 8 gates a resize as it gates a move: `on` refuses, `ask` asks, `off` resizes.
#[test]
fn table_167_bit_8_gates_a_resize_at_the_readers_level() {
    let original = fixture(LOCKED);
    let mut on = opened(original.clone(), Some(RestrictionLevel::On));
    let events = resize(&mut on);
    assert!(
        events.iter().any(|event| matches!(
            event,
            Event::Refused {
                operation: Operation::Annotate,
                ..
            }
        )),
        "{events:?}"
    );
    assert_eq!(saved(&mut on), original, "a refused resize writes nothing");

    let mut ask = opened(original.clone(), Some(RestrictionLevel::Ask));
    let events = resize(&mut ask);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Asking { .. })),
        "{events:?}"
    );

    let mut off = opened(original.clone(), Some(RestrictionLevel::Off));
    resize(&mut off);
    let rect = saved_rect(saved(&mut off));
    assert!(
        ((rect[2] - rect[0]) - 20.0).abs() > 1.0,
        "at off the reader's resize stands: {rect:?}"
    );
}

/// Where the note is on the screen, by object.
fn held_quad(viewer: &Viewer) -> Option<[f32; 8]> {
    match viewer.query(Query::Annotation(Holding::Object(NOTE))) {
        Answer::Annotation { annotation, quad } => {
            assert_eq!(annotation, NOTE);
            Some(quad)
        }
        _ => None,
    }
}

/// The middle of a quadrilateral.
fn middle(quad: [f32; 8]) -> (f32, f32) {
    (
        (quad[0] + quad[2] + quad[4] + quad[6]) / 4.0,
        (quad[1] + quad[3] + quad[5] + quad[7]) / 4.0,
    )
}

/// `Query::Annotation` is the way in to the three edits: under a point inside the note's `/Rect`
/// it answers the note, a point beside it answers nothing, and after a move it answers by object
/// with the rectangle translated by the drag — Table 166's `/Rect` as the session shows it, the
/// rectangle §12.5.5's Algorithm 8.1 draws the appearance into (ADR 8389).
#[test]
fn the_annotation_a_host_takes_hold_of_is_answered_where_it_now_is() {
    let mut viewer = opened(fixture(0), None);
    let quad = held_quad(&viewer).expect("the note is on the placed page");
    let centre = middle(quad);
    assert!(matches!(
        viewer.query(Query::Annotation(Holding::At(centre))),
        Answer::Annotation {
            annotation: NOTE,
            ..
        }
    ));
    let beside = (centre.0 + 200.0, centre.1 + 200.0);
    assert!(matches!(
        viewer.query(Query::Annotation(Holding::At(beside))),
        Answer::None
    ));
    viewer
        .handle(Command::Edit(Edit::Move {
            annotation: NOTE,
            from: centre,
            to: (centre.0 + 40.0, centre.1 + 20.0),
        }))
        .for_each(drop);
    let moved = held_quad(&viewer).expect("the moved note is still held");
    for (index, (after, before)) in moved.iter().zip(quad).enumerate() {
        let by = if index % 2 == 0 { 40.0 } else { 20.0 };
        assert!((after - before - by).abs() < 1e-2, "{quad:?} → {moved:?}");
    }
    viewer
        .handle(Command::Edit(Edit::Delete { annotation: NOTE }))
        .for_each(drop);
    assert_eq!(held_quad(&viewer), None, "a deleted note is held nowhere");
}

/// §8.11.3.1, NOTE 2: "Tools to select and move annotations need to honour the current on-screen
/// visibility of annotations". Table 167's bit 2, `Hidden`, takes the note off the screen, so
/// nothing is taken hold of where it is.
#[test]
fn a_hidden_annotation_is_not_taken_hold_of() {
    let shown = opened(fixture(0), None);
    let centre = middle(held_quad(&shown).expect("the shown note is held"));
    let hidden = opened(fixture(1 << 1), None);
    assert!(matches!(
        hidden.query(Query::Annotation(Holding::At(centre))),
        Answer::None
    ));
    assert_eq!(held_quad(&hidden), None);
}
