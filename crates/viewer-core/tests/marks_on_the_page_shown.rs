//! A mark lands on the page it was drawn on, and every question about the page's annotations is
//! answered from the page as a person's edits leave it: ISO 32000-2 §12.5.6.6's free text on a page
//! that is on the screen without being the current one, and the free text editor, the files panel
//! and the keyboard's focus after an annotation was moved, deleted or added (ADRs 9744, 9745).

#![expect(
    clippy::panic,
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use pdf_syntax::{Document, Object, ObjectId};
use viewer_core::{Answer, Command, DocumentId, Edit, Event, FocusMove, Holding, Query, Viewer};

const DOCUMENT: DocumentId = DocumentId(1);
/// The one annotation of [`one_page`]'s documents.
const MARK: ObjectId = ObjectId::new(4, 0);

/// `objects`, numbered from 1 in order, as a file with §7.5.4's cross-reference table.
fn assembled(objects: &str) -> Vec<u8> {
    use std::fmt::Write as _;

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in objects.split_inclusive("endobj\n") {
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

/// Two pages of 300 by 300 side by side, by the catalog's own Table 29 `/PageLayout`.
fn two_pages() -> Vec<u8> {
    assembled(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /PageLayout /TwoColumnLeft >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources << >> \
         >>\nendobj\n\
         4 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources << >> \
         >>\nendobj\n",
    )
}

/// One page of 400 by 400 whose one annotation, object 4, is `annotation`; `rest` follows it.
fn one_page(annotation: &str, rest: &str) -> Vec<u8> {
    assembled(&format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Resources << >> \
         /Annots [4 0 R] >>\nendobj\n\
         4 0 obj\n<< /Type /Annot {annotation} >>\nendobj\n{rest}"
    ))
}

fn opened(bytes: Vec<u8>, width: u32, height: u32) -> Viewer {
    let mut viewer = Viewer::new(width, height, 1.0);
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

/// Default user space's (`x`, `y`) on an unrotated page, in device pixels of the viewport.
fn at(viewer: &Viewer, page: usize, (x, y): (f32, f32)) -> (f32, f32) {
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(page)) else {
        panic!("page {page} is on the screen");
    };
    (
        geometry.origin.0 + x * geometry.scale,
        geometry.origin.1 + (geometry.page.height - y) * geometry.scale,
    )
}

/// The free text annotation the editor would open on at a point of a page.
fn free_text(viewer: &Viewer, page: usize, point: (f32, f32)) -> Option<ObjectId> {
    match viewer.query(Query::FreeTextAt {
        at: at(viewer, page, point),
    }) {
        Answer::FreeText { annotation, .. } => Some(annotation),
        _ => None,
    }
}

fn saved(viewer: &mut Viewer) -> Document {
    let events: Vec<_> = viewer.handle(Command::Save).collect();
    let Some(Event::Saved { bytes, .. }) = events
        .iter()
        .find(|event| matches!(event, Event::Saved { .. }))
    else {
        panic!("{events:?}")
    };
    Document::open(bytes.clone()).expect("the saved file opens")
}

/// A page's `/Annots` as the saved file states them.
fn annots(document: &Document, page: usize) -> Vec<ObjectId> {
    let page = pdf_model::Pages::new(document)
        .get(page)
        .expect("the page is still there")
        .dict;
    document
        .get_key(&page, "Annots")
        .as_array()
        .map_or_else(Vec::new, |entries| {
            entries.iter().filter_map(Object::as_reference).collect()
        })
}

fn moved_by(viewer: &mut Viewer, (x, y): (f32, f32)) {
    let (from, to) = (
        at(viewer, 0, (50.0, 50.0)),
        at(viewer, 0, (50.0 + x, 50.0 + y)),
    );
    viewer
        .handle(Command::Edit(Edit::Move {
            annotation: MARK,
            from,
            to,
        }))
        .for_each(drop);
}

/// Table 29's `TwoColumnLeft` puts both pages on the screen with page one the current one. A box
/// drawn on page two is page two's annotation: the question a host asks next, what is at the box's
/// middle, finds it, and the save names it in page two's `/Annots` and leaves page one's empty.
#[test]
fn free_text_drawn_on_a_visible_page_that_is_not_current_is_that_pages() {
    let mut viewer = opened(two_pages(), 800, 400);
    let (from, to) = (
        at(&viewer, 1, (100.0, 200.0)),
        at(&viewer, 1, (200.0, 150.0)),
    );
    viewer
        .handle(Command::Edit(Edit::FreeText {
            from,
            to,
            colour: [0.0, 0.0, 0.0],
        }))
        .for_each(drop);
    let drawn = free_text(&viewer, 1, (150.0, 175.0));
    assert!(drawn.is_some(), "the box is where it was drawn");
    assert_eq!(free_text(&viewer, 0, (150.0, 175.0)), None);
    let written = saved(&mut viewer);
    assert_eq!(annots(&written, 0), Vec::<ObjectId>::new());
    assert_eq!(annots(&written, 1).len(), 1);
}

/// §12.5.2 makes an annotation one page's, so a box with a corner on each of two pages is no
/// annotation: nothing is added, and the reader is told.
#[test]
fn free_text_drawn_over_two_pages_is_refused_and_said() {
    let mut viewer = opened(two_pages(), 800, 400);
    let (from, to) = (
        at(&viewer, 0, (200.0, 200.0)),
        at(&viewer, 1, (100.0, 150.0)),
    );
    let events: Vec<_> = viewer
        .handle(Command::Edit(Edit::FreeText {
            from,
            to,
            colour: [0.0, 0.0, 0.0],
        }))
        .collect();
    assert!(
        events.iter().any(|event| matches!(
            event,
            Event::Reported { notes, .. } if notes.iter().any(|note| note.contains("two pages"))
        )),
        "{events:?}"
    );
    let written = saved(&mut viewer);
    assert_eq!(annots(&written, 0), Vec::<ObjectId>::new());
    assert_eq!(annots(&written, 1), Vec::<ObjectId>::new());
}

/// The free text of the file, moved and then deleted: the editor opens on it where it now is, on
/// nothing where it was, and nowhere once it is gone.
#[test]
fn the_free_text_editor_opens_on_an_annotation_where_it_now_is() {
    let mut viewer = opened(
        one_page(
            "/Subtype /FreeText /Rect [100 100 200 150] /DA (/Helv 12 Tf 0 g) /Contents (words)",
            "",
        ),
        400,
        400,
    );
    assert_eq!(free_text(&viewer, 0, (150.0, 125.0)), Some(MARK), "control");
    moved_by(&mut viewer, (150.0, 200.0));
    assert_eq!(free_text(&viewer, 0, (300.0, 325.0)), Some(MARK));
    assert_eq!(free_text(&viewer, 0, (150.0, 125.0)), None);
    viewer
        .handle(Command::Edit(Edit::Delete { annotation: MARK }))
        .for_each(drop);
    assert_eq!(free_text(&viewer, 0, (300.0, 325.0)), None);
    assert_eq!(free_text(&viewer, 0, (150.0, 125.0)), None);
}

/// §12.5.6.15's file is the annotation's, so the files panel lists it while the page shows the
/// annotation: not after a person deleted it, and again after an undo.
#[test]
fn a_deleted_file_attachment_is_listed_no_more() {
    let names = |viewer: &Viewer| -> usize {
        let Answer::Attachments(files) = viewer.query(Query::Attachments) else {
            panic!("the files panel's question answers with files");
        };
        files.len()
    };
    let mut viewer = opened(
        one_page(
            "/Subtype /FileAttachment /Rect [100 100 120 120] /FS 5 0 R",
            "5 0 obj\n<< /Type /Filespec /F (first.txt) /UF (first.txt) /EF << /F 6 0 R >> \
             >>\nendobj\n\
             6 0 obj\n<< /Type /EmbeddedFile /Length 3 >>\nstream\nabc\nendstream\nendobj\n",
        ),
        400,
        400,
    );
    assert_eq!(names(&viewer), 1, "control");
    viewer
        .handle(Command::Edit(Edit::Delete { annotation: MARK }))
        .for_each(drop);
    assert_eq!(names(&viewer), 0);
    viewer.handle(Command::Undo).for_each(drop);
    assert_eq!(names(&viewer), 1);
}

/// §12.5.1 navigates "through the annotations on a page", and a note a person just put there is
/// one: the keyboard reaches it after the file's own.
#[test]
fn the_keyboard_reaches_a_note_added_this_session() {
    let mut viewer = opened(
        one_page(
            "/Subtype /Text /Rect [10 360 30 380] /Contents (theirs)",
            "",
        ),
        400,
        400,
    );
    let place = at(&viewer, 0, (200.0, 200.0));
    viewer
        .handle(Command::Edit(Edit::Note {
            at: place,
            text: "mine".to_owned(),
        }))
        .for_each(drop);
    let mut reached = Vec::new();
    for _ in 0..2 {
        viewer
            .handle(Command::Focused(FocusMove::Next))
            .for_each(drop);
        let Answer::Focus { object, .. } = viewer.query(Query::Focus) else {
            panic!("the focus is on an annotation of the page");
        };
        reached.push(object);
    }
    assert_eq!(reached.first(), Some(&MARK));
    assert_ne!(reached.get(1), Some(&MARK), "the added note is a stop");
}

/// What the keyboard's focus is on.
fn focused(viewer: &Viewer) -> Option<ObjectId> {
    match viewer.query(Query::Focus) {
        Answer::Focus { object, .. } => Some(object),
        _ => None,
    }
}

/// An undo takes the focus off nothing but what went: an annotation a person added keeps it while
/// the annotation added after it is taken back and put there again, and loses it with its own
/// undoing (3348-C02, ADR 10330).
#[test]
fn an_undo_leaves_the_focus_on_an_added_annotation_that_is_still_there() {
    let mut viewer = opened(one_page("/Subtype /Popup /Rect [0 0 1 1]", ""), 400, 400);
    for (x, text) in [(100.0, "first"), (200.0, "second")] {
        let place = at(&viewer, 0, (x, 200.0));
        viewer
            .handle(Command::Edit(Edit::Note {
                at: place,
                text: text.to_owned(),
            }))
            .for_each(drop);
    }
    viewer
        .handle(Command::Focused(FocusMove::Next))
        .for_each(drop);
    let first = focused(&viewer).expect("the first note is a stop");
    viewer.handle(Command::Undo).for_each(drop);
    assert_eq!(focused(&viewer), Some(first), "the second note was undone");
    viewer.handle(Command::Redo).for_each(drop);
    assert_eq!(focused(&viewer), Some(first), "and done again");
    viewer.handle(Command::Undo).for_each(drop);
    viewer.handle(Command::Undo).for_each(drop);
    assert_eq!(focused(&viewer), None, "the first note is gone");
    viewer.handle(Command::Redo).for_each(drop);
    assert_eq!(focused(&viewer), None, "and nobody put the focus back");
}

/// The other half: the field of a page made from the document's own template (ISO 32000-2
/// §12.7.8.3.3) is an object of the document whether the page is there or not, so an undo that
/// takes the page takes the focus off it.
#[test]
fn an_undo_takes_the_focus_off_a_field_whose_page_went() {
    let widget = ObjectId::new(6, 0);
    let mut viewer = opened(
        assembled(
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [] >> \
             /Names << /Templates << /Names [(stamp) 5 0 R] >> >> >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Resources << >> \
             /Annots [4 0 R] >>\nendobj\n\
             4 0 obj\n<< /Type /Annot /Subtype /Link /Rect [5 5 30 30] /F 4 \
             /A << /S /ImportData /F (pages.fdf) >> >>\nendobj\n\
             5 0 obj\n<< /Type /Template /MediaBox [0 0 400 400] /Resources << >> \
             /Annots [6 0 R] >>\nendobj\n\
             6 0 obj\n<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /Rect [50 50 150 80] \
             /F 4 /DA (/Helv 12 Tf 0 g) \
             /AA << /Bl << /S /URI /URI (http://left.example/) >> >> >>\nendobj\n",
        ),
        400,
        400,
    );
    viewer.handle(Command::Activate(MARK)).for_each(drop);
    viewer
        .handle(Command::Supply {
            purpose: viewer_core::Purpose::ImportData,
            bytes: Some(
                b"%FDF-1.2\n1 0 obj\n<< /FDF << /Pages [<< /Templates [<< /TRef \
                  << /Name (stamp) >> >>] >>] >> >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n"
                    .to_vec(),
            ),
        })
        .for_each(drop);
    assert!(matches!(viewer.query(Query::PageCount), Answer::Count(2)));
    viewer
        .handle(Command::GoTo(viewer_core::PageTarget::Index(1)))
        .for_each(drop);
    viewer
        .handle(Command::Focused(FocusMove::Next))
        .for_each(drop);
    assert_eq!(focused(&viewer), Some(widget));
    let undone: Vec<Event> = viewer.handle(Command::Undo).collect();
    assert!(
        matches!(viewer.query(Query::PageCount), Answer::Count(1)),
        "{undone:?}"
    );
    let left: Vec<Event> = viewer.handle(Command::Focused(FocusMove::Next)).collect();
    assert_eq!(focused(&viewer), Some(MARK));
    // Table 197's `/Bl` is for a widget that loses the focus, and this one lost its page.
    for events in [undone, left] {
        let performed = format!("{events:?}");
        assert!(!performed.contains("left.example"), "{performed}");
    }
}

/// The focus ring is drawn round the annotation where the page shows it, which is where the
/// handles of the same annotation are.
#[test]
fn the_focus_ring_follows_an_annotation_a_person_moved() {
    let mut viewer = opened(
        one_page(
            "/Subtype /Text /Rect [10 360 30 380] /Contents (theirs)",
            "",
        ),
        400,
        400,
    );
    moved_by(&mut viewer, (100.0, -100.0));
    viewer
        .handle(Command::Focused(FocusMove::Next))
        .for_each(drop);
    let Answer::Focus { object, quad: ring } = viewer.query(Query::Focus) else {
        panic!("the focus is on the note");
    };
    let Answer::Annotation { quad: held, .. } =
        viewer.query(Query::Annotation(Holding::Object(object)))
    else {
        panic!("the note is on the page");
    };
    assert_eq!(object, MARK);
    for (drawn, shown) in ring.iter().zip(held) {
        assert!((drawn - shown).abs() < 1e-3, "{ring:?} {held:?}");
    }
    let (left, _) = at(&viewer, 0, (110.0, 280.0));
    assert!(
        ring.iter().step_by(2).all(|x| *x > left - 1.0),
        "the ring is 100 units right of the file's rectangle: {ring:?}"
    );
}
