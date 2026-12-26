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

use pdf_model::forms_data::FormsData;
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

/// A caret and the strike-out grouped with it, which is how a replacement of text is marked, beside
/// a second pair that says `reply` instead of `Group`: objects 4 and 5, and 6 and 7. The strike-out
/// is object 5 and the caret its primary; a comment, object 8, answers the caret.
fn grouped(flags: &str) -> Vec<u8> {
    assembled(&format!(
        "1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
         2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n\
         3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] \
         /Annots [4 0 R 5 0 R 6 0 R 7 0 R 8 0 R] >> endobj\n\
         4 0 obj << /Type /Annot /Subtype /Caret /Rect [100 100 110 110] {flags} >> endobj\n\
         5 0 obj << /Type /Annot /Subtype /StrikeOut /Rect [60 100 100 110] \
         /QuadPoints [60 110 100 110 60 100 100 100] /IRT 4 0 R /RT /Group /NM (cut) >> endobj\n\
         6 0 obj << /Type /Annot /Subtype /Caret /Rect [100 200 110 210] >> endobj\n\
         7 0 obj << /Type /Annot /Subtype /StrikeOut /Rect [60 200 100 210] \
         /QuadPoints [60 210 100 210 60 200 100 200] /IRT 6 0 R /RT /R >> endobj\n\
         8 0 obj << /Type /Annot /Subtype /Text /Rect [100 100 110 110] /Contents (why) \
         /IRT 4 0 R >> endobj\n"
    ))
}

/// ISO 32000-2 §12.5.6.2: "Operations that manipulate any annotation in a group, such as movement,
/// cut, and copy, shall be treated by interactive PDF processors as acting on the entire group."
/// Moving either member moves both, the subordinate named no less than the primary, and the pair
/// whose `/RT` is `R` — a reply, and no group — moves one at a time. A reply to the group stays.
#[test]
fn a_group_moves_as_one_whichever_member_is_moved() {
    for named in [id(4), id(5)] {
        let bytes = grouped("");
        let document = Document::open(bytes.clone()).expect("the fixture opens");
        let mut view = ViewState::of(&document);
        view.move_annotation(&document, named, [10.0, -5.0])
            .expect("the group moves");
        view.move_annotation(&document, id(7), [10.0, -5.0])
            .expect("the reply moves");
        let reopened = saved(&document, &view, &bytes);
        let rect = |number| numbers(&reopened, id(number), "Rect");
        assert_eq!(rect(4), [110.0, 95.0, 120.0, 105.0], "{named:?}");
        assert_eq!(rect(5), [70.0, 95.0, 110.0, 105.0], "{named:?}");
        assert_eq!(
            numbers(&reopened, id(5), "QuadPoints"),
            [70.0, 105.0, 110.0, 105.0, 70.0, 95.0, 110.0, 95.0]
        );
        assert_eq!(rect(6), [100.0, 200.0, 110.0, 210.0], "answered, not moved");
        assert_eq!(rect(7), [70.0, 195.0, 110.0, 205.0]);
        assert_eq!(
            rect(8),
            [100.0, 100.0, 110.0, 110.0],
            "a reply to the group"
        );
    }
}

/// What is in no group: a widget that writes Table 172's two entries, which that table states for
/// markup annotations alone, and a member another page lists, since the table has both annotations
/// "on the same page". The caret moves, and is deleted, and each of them stays.
#[test]
fn a_widget_and_a_member_on_another_page_are_in_no_group() {
    let bytes = assembled(
        "1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
         2 0 obj << /Type /Pages /Kids [3 0 R 7 0 R] /Count 2 >> endobj\n\
         3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R 5 0 R] >> \
         endobj\n\
         4 0 obj << /Type /Annot /Subtype /Caret /Rect [100 100 110 110] >> endobj\n\
         5 0 obj << /Type /Annot /Subtype /Widget /FT /Tx /T (a) /Rect [60 100 100 110] \
         /IRT 4 0 R /RT /Group >> endobj\n\
         6 0 obj << /Type /Annot /Subtype /Square /Rect [60 100 100 110] /IRT 4 0 R /RT /Group >> \
         endobj\n\
         7 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [6 0 R] >> endobj\n",
    );
    let document = Document::open(bytes.clone()).expect("the fixture opens");
    let mut view = ViewState::of(&document);
    view.move_annotation(&document, id(4), [10.0, 10.0])
        .expect("the caret moves");
    let reopened = saved(&document, &view, &bytes);
    let rect = |number| numbers(&reopened, id(number), "Rect");
    assert_eq!(rect(4), [110.0, 110.0, 120.0, 120.0]);
    for number in [5, 6] {
        assert_eq!(rect(number), [60.0, 100.0, 100.0, 110.0], "object {number}");
    }
    let gone = view
        .remove_annotation(&document, id(4))
        .expect("the caret is deleted");
    assert_eq!(gone, [id(4)], "a deletion takes neither along");
}

/// The same sentence for a size, by ADR 9912's choice: the group is scaled as one drawing. The
/// caret doubled about its lower left corner, (100, 100), doubles the strike-out about that corner.
#[test]
fn a_group_is_resized_as_one_drawing() {
    let bytes = grouped("");
    let document = Document::open(bytes.clone()).expect("the fixture opens");
    let mut view = ViewState::of(&document);
    view.resize_annotation(&document, id(4), [100.0, 100.0, 120.0, 120.0])
        .expect("the caret is resized");
    let reopened = saved(&document, &view, &bytes);
    assert_eq!(
        numbers(&reopened, id(4), "Rect"),
        [100.0, 100.0, 120.0, 120.0]
    );
    assert_eq!(
        numbers(&reopened, id(5), "Rect"),
        [20.0, 100.0, 100.0, 120.0]
    );
}

/// The same sentence for a deletion: either member takes the other, and what answers the group goes
/// with it (Table 172's `/IRT`), while a deleted reply leaves the annotation it answers.
#[test]
fn a_group_is_deleted_as_one_whichever_member_is_deleted() {
    for named in [id(4), id(5)] {
        let bytes = grouped("");
        let document = Document::open(bytes.clone()).expect("the fixture opens");
        let mut view = ViewState::of(&document);
        let gone = view
            .remove_annotation(&document, named)
            .expect("the group is deleted");
        assert_eq!(gone.first(), Some(&named), "the one named comes first");
        view.remove_annotation(&document, id(7))
            .expect("the reply is deleted");
        assert_eq!(annots(&saved(&document, &view, &bytes)), [id(6)]);
    }
}

/// Table 167's bit 8 set on one member is asserted against what is done to any, since it is done to
/// all: what a host asks of a move is [`ViewState::removal`]'s list.
#[test]
fn a_locked_member_locks_its_group_in_place() {
    let document = Document::open(grouped("/F 132")).expect("the fixture opens");
    let view = ViewState::of(&document);
    let (_, touched) = view
        .removal(&document, id(5))
        .expect("the strike-out can be deleted");
    assert_eq!(
        locked_in_place(&document, &view, &touched),
        [Restriction::AnnotationPropertiesLocked]
    );
}

/// What the import of the FDF array `annots` leaves of `bytes`: the outcome and the saved document.
fn imported(bytes: &[u8], annots: &str) -> (pdf_model::view::Imported, Document) {
    let document = Document::open(bytes.to_vec()).expect("the fixture opens");
    let mut view = ViewState::of(&document);
    let fdf = Document::open(
        format!(
            "%FDF-1.2\n1 0 obj\n<< /FDF << /Annots [ {annots} ] >> >>\nendobj\n\
             trailer\n<< /Root 1 0 R >>\n%%EOF\n"
        )
        .into_bytes(),
    )
    .expect("an FDF file is opened by the PDF reader");
    let data = FormsData::read(&fdf).expect("an FDF catalog");
    let outcome = view.import(&document, &data);
    let saved = saved(&document, &view, bytes);
    (outcome, saved)
}

/// The annotation `annotation` states Table 172's `/IRT` to be.
fn answers(document: &Document, annotation: ObjectId) -> Option<ObjectId> {
    let dict = document.get(annotation);
    dict.as_dict()?.get("IRT")?.as_reference()
}

/// The primary replaced (ADR 10034): §12.5.6.2's subordinates "shall have an IRT entry that refers
/// to the primary annotation", so that link is no reply. The strike-out stays, and names what
/// arrived.
#[test]
fn an_import_that_replaces_the_primary_leaves_its_group_and_becomes_its_primary() {
    let square = "<< /Type /Annot /Subtype /Square /Page 0 /NM (caret) /Rect [100 100 110 110] >>";
    let (outcome, saved) = imported(&grouped("/NM (caret)"), square);
    assert_eq!(outcome.annotations, 1, "{outcome:?}");
    let left = annots(&saved);
    assert!(!left.contains(&id(4)), "the one it names is replaced");
    assert!(left.contains(&id(5)), "its subordinate stays: {left:?}");
    let arrived = *left.last().expect("the page has annotations");
    assert_eq!(
        saved
            .get(arrived)
            .as_dict()
            .and_then(|dict| dict.get("NM")?.as_string().map(<[u8]>::to_vec)),
        Some(b"caret".to_vec())
    );
    assert_eq!(answers(&saved, id(5)), Some(arrived));
    assert_eq!(
        outcome
            .replaced
            .first()
            .map(|replaced| replaced.gone.clone()),
        Some(vec![id(4), id(8)]),
        "the reply to the caret goes, as Table 172 threads it"
    );
}

/// Both members replaced in one import, in either order: each arriving annotation takes one place,
/// and nothing is said of a member that is no longer there.
#[test]
fn an_import_that_replaces_a_whole_group_leaves_only_what_arrived() {
    let caret = "<< /Type /Annot /Subtype /Caret /Page 0 /NM (caret) /Rect [100 100 110 110] >>";
    let cut = "<< /Type /Annot /Subtype /StrikeOut /Page 0 /NM (cut) /IRT (caret) /RT /Group \
               /Rect [60 100 100 110] /QuadPoints [60 110 100 110 60 100 100 100] >>";
    for annots_of in [format!("{caret} {cut}"), format!("{cut} {caret}")] {
        let (outcome, saved) = imported(&grouped("/NM (caret)"), &annots_of);
        assert_eq!(outcome.annotations, 2, "{outcome:?}");
        let left = annots(&saved);
        assert!(!left.contains(&id(4)) && !left.contains(&id(5)), "{left:?}");
        let arrived: Vec<ObjectId> = left
            .iter()
            .copied()
            .filter(|at| ![id(6), id(7)].contains(at))
            .collect();
        let linked = arrived.iter().filter_map(|at| answers(&saved, *at));
        assert_eq!(
            linked.filter(|primary| arrived.contains(primary)).count(),
            1,
            "the strike-out that arrived names the caret that arrived: {left:?}"
        );
    }
}

/// An import puts its annotation in the place of the one its `/NM` names (ADR 8357), which is no
/// deletion of the group that one stands in: the strike-out goes and the caret stays.
#[test]
fn an_import_that_replaces_a_member_leaves_the_others_of_its_group() {
    let bytes = grouped("");
    let document = Document::open(bytes.clone()).expect("the fixture opens");
    let mut view = ViewState::of(&document);
    let fdf = Document::open(
        b"%FDF-1.2\n1 0 obj\n<< /FDF << /Annots [ << /Type /Annot /Subtype /Square /Page 0 \
          /NM (cut) /Rect [60 100 100 110] >> ] >> >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n"
            .to_vec(),
    )
    .expect("an FDF file is opened by the PDF reader");
    let data = FormsData::read(&fdf).expect("an FDF catalog");
    let outcome = view.import(&document, &data);
    assert_eq!(outcome.annotations, 1, "{outcome:?}");
    let left = annots(&saved(&document, &view, &bytes));
    assert!(!left.contains(&id(5)), "the one it names is replaced");
    assert!(
        left.contains(&id(4)),
        "its primary is not deleted: {left:?}"
    );
}

/// §7.3.10's NOTE lets an object consist of a reference alone, so a page's `/Annots` may name an
/// annotation by one object and a structure element's object reference by another. The annotation
/// deleted is the one both name: the element loses its reference to it (§14.7.5.3, Table 358's
/// `/Obj` "shall be an indirect reference" to an object there is), and nothing of it stays in use.
#[test]
fn a_deleted_annotation_leaves_the_structure_tree_whichever_object_names_it() {
    for (listed, named) in [(6, 4), (4, 6), (6, 7), (4, 4)] {
        for keyed in ["", "/StructParent 0"] {
            let original = assembled(&format!(
                "1 0 obj << /Type /Catalog /Pages 2 0 R /StructTreeRoot 5 0 R >> endobj\n\
                 2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n\
                 3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] /Annots [{listed} 0 R] >> \
                 endobj\n\
                 4 0 obj << /Type /Annot /Subtype /Square /Rect [1 1 5 5] {keyed} >> endobj\n\
                 5 0 obj << /Type /StructTreeRoot /K 8 0 R /ParentTree << /Nums [0 8 0 R] >> >> \
                 endobj\n\
                 6 0 obj 4 0 R endobj\n\
                 7 0 obj 4 0 R endobj\n\
                 8 0 obj << /Type /StructElem /S /Annot /P 5 0 R /Pg 3 0 R \
                 /K << /Type /OBJR /Obj {named} 0 R >> >> endobj\n"
            ));
            let document = Document::open(original.clone()).expect("the fixture opens");
            let mut view = ViewState::of(&document);
            view.remove_annotation(&document, id(listed))
                .expect("the annotation is on the page");
            let after = saved(&document, &view, &original);
            let element = after.get(id(8));
            let kids = element.as_dict().and_then(|element| element.get("K"));
            assert_eq!(kids, None, "listed as {listed}, named as {named}, {keyed}");
            assert_eq!(after.get(id(4)), Object::Null, "listed as {listed}");
            assert_eq!(annots(&after), [] as [ObjectId; 0]);
        }
    }
}
