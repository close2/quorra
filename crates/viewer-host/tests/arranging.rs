//! `e`'s mode as a window drives it: `viewer_host::Annotating` takes the presses, and the edits it
//! hands the window are the core's `Edit::Move`, `Edit::Resize` and `Edit::Delete`, sent and
//! answered by a real viewer with a real document (ADR 8389).
//!
//! Each expected value is a clause's: a move translates Table 166's `/Rect` (§12.5.2) by the drag,
//! a resize spans the kept corner and the release with §12.5.5's Algorithm 8.1 drawing the same
//! appearance into it, a delete takes the annotation off its page, and Table 167's bit 8,
//! `Locked`, refuses by name at the reader's level `on`.

#![expect(
    clippy::panic,
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use pdf_model::restriction::Operation;
use pdf_syntax::ObjectId;
use viewer_core::{
    Answer, Command, DocumentId, Edit, Event, Holding, PageTarget, PointerAction, Query,
    RestrictionLevel, RestrictionPolicy, RestrictionScope, Viewer,
};
use viewer_host::{Annotating, Placed};

const NOTE: ObjectId = ObjectId::new(5, 0);
/// Table 167 bit 8, `Locked`, counted from 1 as the table does.
const LOCKED: i64 = 1 << 7;

/// One page with one text note of the producer's, its `/F` as given.
fn fixture(flags: i64) -> Vec<u8> {
    assembled(&format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << >> /Contents 4 0 R /Annots [5 0 R] >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Annot /Subtype /Text /Rect [100 100 160 160] \
         /Contents (a note of its own) /F {flags} >>\nendobj\n"
    ))
}

/// `body`'s objects, numbered from 1 in order, as a file with §7.5.4's cross-reference table.
fn assembled(body: &str) -> Vec<u8> {
    use std::fmt::Write as _;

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

fn opened(flags: i64, level: Option<RestrictionLevel>) -> Viewer {
    let mut viewer = Viewer::new(400, 400, 1.0);
    if let Some(level) = level {
        let policy = RestrictionPolicy::default().with(Operation::Annotate, level);
        viewer
            .handle(Command::Restrict(RestrictionScope::Window(policy)))
            .for_each(drop);
    }
    viewer
        .handle(Command::Open {
            id: DocumentId(1),
            bytes: fixture(flags).into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer
}

/// Where the note is now, by object.
fn quad(viewer: &Viewer) -> Option<[f32; 8]> {
    match viewer.query(Query::Annotation(Holding::Object(NOTE))) {
        Answer::Annotation { quad, .. } => Some(quad),
        _ => None,
    }
}

/// `(left, top, right, bottom)` of a quadrilateral.
fn bounds(quad: [f32; 8]) -> (f32, f32, f32, f32) {
    let xs = [quad[0], quad[2], quad[4], quad[6]];
    let ys = [quad[1], quad[3], quad[5], quad[7]];
    (
        xs.iter().copied().fold(f32::INFINITY, f32::min),
        ys.iter().copied().fold(f32::INFINITY, f32::min),
        xs.iter().copied().fold(f32::NEG_INFINITY, f32::max),
        ys.iter().copied().fold(f32::NEG_INFINITY, f32::max),
    )
}

/// `e`, then a press in the middle of the note: it is held, outlined where the core says it is.
fn holding(viewer: &Viewer) -> (Annotating, (f32, f32, f32, f32)) {
    let mut annotating = Annotating::default();
    annotating.toggle_arranging();
    let (left, top, right, bottom) = bounds(quad(viewer).expect("the note is on the page"));
    let middle = (f32::midpoint(left, right), f32::midpoint(top, bottom));
    let placed = annotating.pointer(viewer, middle, PointerAction::Pressed);
    assert!(matches!(placed, Placed::Arranged(None)), "{placed:?}");
    assert_eq!(annotating.held(), Some(NOTE));
    assert_eq!(annotating.outline(viewer), quad(viewer));
    (annotating, (left, top, right, bottom))
}

/// What the gesture hands the window at the release, sent.
fn released(annotating: &mut Annotating, viewer: &mut Viewer, at: (f32, f32)) -> Vec<Event> {
    let placed = annotating.pointer(viewer, at, PointerAction::Released);
    let Placed::Arranged(Some(command)) = placed else {
        panic!("a drag that moved ends with an edit: {placed:?}");
    };
    viewer.handle(command).collect()
}

/// A drag from inside the held note is `Edit::Move`: §12.5.2's `/Rect` translated by the drag, its
/// size unchanged, and the outline follows the drag while it lasts.
#[test]
fn a_drag_from_inside_moves_the_held_annotation_by_the_drag() {
    let mut viewer = opened(0, None);
    let (mut annotating, (left, top, right, bottom)) = holding(&viewer);
    let from = (f32::midpoint(left, right), f32::midpoint(top, bottom));
    annotating.pointer(&viewer, from, PointerAction::Pressed);
    let to = (from.0 + 30.0, from.1 + 12.0);
    annotating.pointer(&viewer, to, PointerAction::Dragged);
    let (l, t, _, _) = bounds(
        annotating
            .outline(&viewer)
            .expect("an outline while dragging"),
    );
    assert!((l - left - 30.0).abs() < 1e-2 && (t - top - 12.0).abs() < 1e-2);
    released(&mut annotating, &mut viewer, to);
    let after = bounds(quad(&viewer).expect("the moved note"));
    let expected = (left + 30.0, top + 12.0, right + 30.0, bottom + 12.0);
    for (got, want) in [
        (after.0, expected.0),
        (after.1, expected.1),
        (after.2, expected.2),
        (after.3, expected.3),
    ] {
        assert!((got - want).abs() < 1e-2, "{after:?} against {expected:?}");
    }
    assert_eq!(annotating.held(), Some(NOTE), "the moved note stays held");
}

/// A drag from a corner handle is `Edit::Resize` spanning the opposite corner, which is kept, and
/// the release (§12.5.5's Algorithm 8.1 then draws the same appearance into the new `/Rect`).
#[test]
fn a_drag_from_a_corner_resizes_with_the_opposite_corner_kept() {
    let mut viewer = opened(0, None);
    let (mut annotating, (left, top, right, bottom)) = holding(&viewer);
    let placed = annotating.pointer(&viewer, (left + 2.0, top + 2.0), PointerAction::Pressed);
    assert!(matches!(placed, Placed::Taken), "{placed:?}");
    let to = (left - 40.0, top - 20.0);
    released(&mut annotating, &mut viewer, to);
    let after = bounds(quad(&viewer).expect("the resized note"));
    let expected = (to.0, to.1, right, bottom);
    for (got, want) in [
        (after.0, expected.0),
        (after.1, expected.1),
        (after.2, expected.2),
        (after.3, expected.3),
    ] {
        assert!((got - want).abs() < 1e-2, "{after:?} against {expected:?}");
    }
}

/// Delete is `Edit::Delete` of the held note, which leaves its page; nothing is held after it, and
/// a second Delete has nothing to send.
#[test]
fn delete_deletes_the_held_annotation() {
    let mut viewer = opened(0, None);
    let (mut annotating, _) = holding(&viewer);
    let command = annotating
        .delete_held(&viewer)
        .expect("a held note to delete");
    assert!(matches!(
        command,
        Command::Edit(Edit::Delete { annotation: NOTE })
    ));
    viewer.handle(command).for_each(drop);
    assert_eq!(quad(&viewer), None, "the note left its page");
    assert_eq!(annotating.held(), None);
    assert!(annotating.delete_held(&viewer).is_none());
    assert!(annotating.let_go(), "Escape leaves the mode");
    assert!(!annotating.is_arranging());
}

/// Table 167's bit 8: "If set, do not allow the annotation to be deleted or its properties
/// (including position and size) to be modified by the user." At the reader's level `on` the core
/// refuses the move by name, and the note stays where it was.
#[test]
fn a_locked_annotation_is_refused_by_name_at_on() {
    let mut viewer = opened(LOCKED, Some(RestrictionLevel::On));
    let before = quad(&viewer);
    let (mut annotating, (left, top, right, bottom)) = holding(&viewer);
    let from = (f32::midpoint(left, right), f32::midpoint(top, bottom));
    annotating.pointer(&viewer, from, PointerAction::Pressed);
    let events = released(&mut annotating, &mut viewer, (from.0 + 30.0, from.1));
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
    assert_eq!(quad(&viewer), before, "a refused move moves nothing");
}

/// A page turned away from the held note takes its outline off the screen, so Delete there has
/// nothing to delete, and the note is still on its page when the person comes back (ADR 9746).
#[test]
fn delete_leaves_a_held_annotation_whose_page_is_no_longer_shown() {
    let mut viewer = Viewer::new(400, 400, 1.0);
    viewer
        .handle(Command::Open {
            id: DocumentId(1),
            bytes: assembled(
                "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
                 2 0 obj\n<< /Type /Pages /Kids [3 0 R 6 0 R] /Count 2 >>\nendobj\n\
                 3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
                 /Resources << >> /Annots [5 0 R] >>\nendobj\n\
                 4 0 obj\nnull\nendobj\n\
                 5 0 obj\n<< /Type /Annot /Subtype /Text /Rect [100 100 160 160] \
                 /Contents (a note of its own) >>\nendobj\n\
                 6 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
                 /Resources << >> >>\nendobj\n",
            )
            .into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let (mut annotating, (left, top, right, bottom)) = holding(&viewer);
    let middle = (f32::midpoint(left, right), f32::midpoint(top, bottom));
    annotating.pointer(&viewer, middle, PointerAction::Released);
    viewer
        .handle(Command::GoTo(PageTarget::Next))
        .for_each(drop);
    assert_eq!(annotating.outline(&viewer), None, "control");

    assert!(annotating.delete_held(&viewer).is_none());
    assert_eq!(annotating.held(), None, "and it is let go of");
    viewer
        .handle(Command::GoTo(PageTarget::Previous))
        .for_each(drop);
    assert!(quad(&viewer).is_some(), "the note is on its page");
}
