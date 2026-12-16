//! `doc/todo/33` §4's last two verbs — delete an annotation and move one — each saved by ISO
//! 32000-2 §7.5.6's incremental update and read back from the file it wrote, and Table 167's bit 8
//! asserted against both (ADRs 8125, 8126).
//!
//! Every expected value is a clause's: §7.5.6 and §7.5.4 for what a deletion writes, Table 172's
//! `/Popup` and `/IRT` and Table 186's `/Parent` for what goes with it, Table 166's `/Rect` and
//! Table 179's `/QuadPoints` for a move, §12.5.5 for the appearance kept, and Table 167 for the
//! flags.

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use pdf_model::restriction::{Operation, Restriction, asserted, locked_in_place};
use pdf_model::view::{RearrangeRefusal, ReplyRefusal, ViewState};
use pdf_syntax::object::ObjectId;
use pdf_syntax::{Document, Object};

const fn id(number: u32) -> ObjectId {
    ObjectId {
        number,
        generation: 0,
    }
}

/// The producer's note, its window, a reply to it, and a reply to that reply.
const NOTE: ObjectId = id(4);
const WINDOW: ObjectId = id(5);
const REPLY: ObjectId = id(6);
const SECOND_REPLY: ObjectId = id(8);
/// A square that sets Table 167's bit 8, `Locked` (`/F 132`: bits 3 and 8).
const LOCKED: ObjectId = id(7);
/// A highlight with its own appearance stream, object 10.
const HIGHLIGHT: ObjectId = id(9);
const APPEARANCE: ObjectId = id(10);

/// One page holding all of the above, its `/Annots` written inline or as an object of its own.
fn fixture(referenced: bool) -> Vec<u8> {
    let (annots, array) = if referenced {
        (
            "11 0 R",
            "11 0 obj [4 0 R 5 0 R 6 0 R 7 0 R 8 0 R 9 0 R] endobj\n",
        )
    } else {
        ("[4 0 R 5 0 R 6 0 R 7 0 R 8 0 R 9 0 R]", "")
    };
    assembled(&format!(
        "1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
         2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n\
         3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots {annots} >> endobj\n\
         4 0 obj << /Type /Annot /Subtype /Text /Rect [100 300 120 320] /Contents (Check this) \
         /Popup 5 0 R >> endobj\n\
         5 0 obj << /Type /Annot /Subtype /Popup /Rect [120 176 336 320] /Parent 4 0 R >> endobj\n\
         6 0 obj << /Type /Annot /Subtype /Text /Rect [100 300 120 320] /Contents (ok) \
         /IRT 4 0 R >> endobj\n\
         7 0 obj << /Type /Annot /Subtype /Square /Rect [10 10 50 50] /F 132 >> endobj\n\
         8 0 obj << /Type /Annot /Subtype /Text /Rect [100 300 120 320] /Contents (agreed) \
         /IRT 6 0 R >> endobj\n\
         9 0 obj << /Type /Annot /Subtype /Highlight /Rect [60 60 160 80] /F 4 \
         /QuadPoints [60 80 160 80 60 60 160 60] /AP << /N 10 0 R >> >> endobj\n\
         10 0 obj << /Type /XObject /Subtype /Form /BBox [60 60 160 80] /Length 0 >> stream\n\
         \nendstream\nendobj\n\
         {array}"
    ))
}

/// A fixture with §7.5.4's cross-reference table actually written, which §7.5.6's update is
/// defined against. Objects are numbered from 1 in the order written.
fn assembled(objects: &str) -> Vec<u8> {
    use std::fmt::Write as _;

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in objects.split_inclusive("endobj\n") {
        if !object.contains(" 0 obj") {
            continue;
        }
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

fn page_id(document: &Document) -> ObjectId {
    pdf_model::Pages::new(document)
        .get(0)
        .expect("page one")
        .id
        .expect("a page reached through the tree is an object")
}

/// The saved document, after checking §7.5.6's first sentence: the producer's bytes are there,
/// untouched, under what was appended.
fn saved(document: &Document, view: &ViewState, original: &[u8]) -> Document {
    let out = view.save(document).expect("it can be written").bytes;
    assert!(
        out.starts_with(original),
        "§7.5.6 appends: the producer's bytes are untouched underneath"
    );
    Document::open(out).expect("what was written can be read")
}

/// The page's `/Annots` references, resolved through an array object where it is one.
fn annots(document: &Document) -> Vec<ObjectId> {
    let page = document.get(page_id(document));
    let entries = page
        .as_dict()
        .map_or(Object::Null, |dict| document.get_key(dict, "Annots"));
    entries
        .as_array()
        .map_or_default(|entries| entries.iter().filter_map(Object::as_reference).collect())
}

fn numbers(document: &Document, annotation: ObjectId, key: &str) -> Vec<f64> {
    document
        .get(annotation)
        .as_dict()
        .map(|dict| document.get_key(dict, key))
        .and_then(|value| {
            value
                .as_array()
                .map(|entries| entries.iter().filter_map(Object::as_number).collect())
        })
        .unwrap_or_default()
}

/// The deletion the review asked for: a producer's note with a popup and a reply — and a reply to
/// the reply — deleted, saved and reopened. The page's `/Annots` holds none of the four, §7.5.4
/// has each marked free so the reopened file reads none, and the earlier revision, the bytes as
/// they were, still holds all four. Run over both of `/Annots`' places, inline and referenced.
#[test]
fn a_deleted_note_takes_its_window_and_its_thread_and_the_earlier_revision_keeps_them() {
    for referenced in [false, true] {
        let bytes = fixture(referenced);
        let document = Document::open(bytes.clone()).expect("the fixture opens");
        let mut view = ViewState::of(&document);
        let mut gone = view
            .remove_annotation(&document, NOTE)
            .expect("a producer's note is deleted");
        gone.sort_unstable();
        assert_eq!(gone, [NOTE, WINDOW, REPLY, SECOND_REPLY]);

        let reopened = saved(&document, &view, &bytes);
        assert_eq!(
            annots(&reopened),
            [LOCKED, HIGHLIGHT],
            "referenced: {referenced}"
        );
        for deleted in [NOTE, WINDOW, REPLY, SECOND_REPLY] {
            // §7.5.4: "its cross-reference entry shall be marked free", so the newest section
            // reaches no object under the number, which §7.3.10 reads as null.
            assert!(
                reopened.get(deleted).is_null(),
                "{deleted:?} is marked free"
            );
        }
        let earlier = Document::open(bytes).expect("the earlier revision opens");
        assert_eq!(
            annots(&earlier),
            [NOTE, WINDOW, REPLY, LOCKED, SECOND_REPLY, HIGHLIGHT]
        );
    }
}

/// What a deletion refuses, said before anything changes: a popup on its own (Table 186 makes it
/// its parent's window), an annotation already deleted, and a reply to one.
#[test]
fn a_popup_alone_and_an_annotation_already_deleted_are_refused() {
    let document = Document::open(fixture(false)).expect("the fixture opens");
    let mut view = ViewState::of(&document);
    assert_eq!(
        view.remove_annotation(&document, WINDOW),
        Err(RearrangeRefusal::Popup)
    );
    view.remove_annotation(&document, NOTE)
        .expect("the note is deleted");
    assert_eq!(
        view.remove_annotation(&document, NOTE),
        Err(RearrangeRefusal::NotOnAPage)
    );
    assert_eq!(
        view.add_reply(&document, NOTE, "too late"),
        Err(ReplyRefusal::NotOnAPage)
    );
    assert_eq!(
        view.move_refused(&document, NOTE, [1.0, 1.0]),
        Some(RearrangeRefusal::NotOnAPage)
    );
}

/// A note this session placed and then deleted was never in the file, so the save writes nothing
/// at all (§7.5.4's "one or more cross-reference subsections" — an update needs something in it).
#[test]
fn a_note_placed_and_deleted_in_one_session_writes_nothing() {
    let bytes = fixture(false);
    let document = Document::open(bytes.clone()).expect("the fixture opens");
    let mut view = ViewState::of(&document);
    let page = page_id(&document);
    let note = view
        .add_note(&document, page, [200.0, 200.0], "brief")
        .expect("a note is placed");
    let mut gone = view
        .remove_annotation(&document, note)
        .expect("the placed note is deleted");
    gone.sort_unstable();
    assert_eq!(gone.len(), 2, "the note and the window placed with it");
    let written = view.save(&document).expect("it can be written");
    assert!(written.unchanged);
    assert_eq!(written.bytes, bytes);
}

/// A move: Table 166's `/Rect` and Table 179's `/QuadPoints` translated by the same distance in
/// default user space, the appearance the same stream object as before (§12.5.5 maps its `/BBox`
/// onto a rectangle of the same size), and the earlier revision with the rectangle as it was.
#[test]
fn a_moved_highlight_keeps_its_appearance_and_moves_every_coordinate() {
    let bytes = fixture(false);
    let document = Document::open(bytes.clone()).expect("the fixture opens");
    let mut view = ViewState::of(&document);
    view.move_annotation(&document, HIGHLIGHT, [10.0, -5.0])
        .expect("the highlight moves");
    view.move_annotation(&document, HIGHLIGHT, [5.0, 0.0])
        .expect("and moves again");

    let reopened = saved(&document, &view, &bytes);
    assert_eq!(
        numbers(&reopened, HIGHLIGHT, "Rect"),
        [75.0, 55.0, 175.0, 75.0]
    );
    assert_eq!(
        numbers(&reopened, HIGHLIGHT, "QuadPoints"),
        [75.0, 75.0, 175.0, 75.0, 75.0, 55.0, 175.0, 55.0]
    );
    let appearance = reopened
        .get(HIGHLIGHT)
        .as_dict()
        .and_then(|dict| dict.get("AP").cloned())
        .and_then(|ap| ap.as_dict().and_then(|ap| ap.get("N").cloned()));
    assert_eq!(appearance, Some(Object::Reference(APPEARANCE)));
    assert_eq!(annots(&reopened).len(), 6, "a move deletes nothing");
    let earlier = Document::open(bytes).expect("the earlier revision opens");
    assert_eq!(
        numbers(&earlier, HIGHLIGHT, "Rect"),
        [60.0, 60.0, 160.0, 80.0]
    );
}

/// Table 167's bit 8, `Locked`: "do not allow the annotation to be deleted or its properties
/// (including position and size) to be modified by the user". Asserted by `locked_in_place` for
/// the square that sets it and for nothing else, a deletion asking every annotation it takes;
/// never by bit 10's `asserted`, which the row's own "does not restrict changes to the
/// annotation's contents" keeps apart.
#[test]
fn table_167_bit_8_is_asserted_against_a_deletion_or_a_move_and_only_there() {
    let document = Document::open(fixture(false)).expect("the fixture opens");
    let view = ViewState::of(&document);
    assert_eq!(
        locked_in_place(&document, &view, &[LOCKED]),
        [Restriction::AnnotationPropertiesLocked]
    );
    assert_eq!(
        locked_in_place(&document, &view, &[HIGHLIGHT]),
        Vec::<Restriction>::new()
    );
    let (_, thread) = view
        .removal(&document, NOTE)
        .expect("the note can be deleted");
    assert_eq!(
        locked_in_place(&document, &view, &thread),
        Vec::<Restriction>::new()
    );
    assert!(
        !asserted(&document, Operation::Annotate, None, Some(LOCKED))
            .contains(&Restriction::AnnotationLocked),
        "bit 8 is not bit 10"
    );
}
