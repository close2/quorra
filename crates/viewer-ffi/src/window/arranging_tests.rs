//! `e`'s mode in a `quorra_window`, driven through the window's own key and pointer entry points
//! as the Windows host drives them (ADR 8398), against `viewer-host`'s `tests/arranging.rs`'s
//! expectations: a move translates Table 166's `/Rect` (§12.5.2) by the drag, a resize spans the
//! kept corner and the release (§12.5.5), a delete takes the annotation off its page, and none of
//! the presses reaches the page.

use std::fmt::Write as _;

use pdf_syntax::ObjectId;
use viewer_core::{Answer, Holding, PointerAction, Query};
use viewer_host::{Key, Modifiers};

use super::{ActKind, OwedKind, Window};
use crate::Status;

/// The note's object, which the edits name.
const NOTE: ObjectId = ObjectId::new(5, 0);

/// One page of 300 by 300 points with one text note of the producer's over [100 100 160 160].
pub(super) fn document(path: &std::path::Path) {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources << >> /Contents 4 0 R \
         /Annots [5 0 R] >>",
        "<< /Length 0 >>\nstream\n\nendstream",
        "<< /Type /Annot /Subtype /Text /Rect [100 100 160 160] /Contents (a note of its own) \
         /F 0 >>",
    ];
    let mut pdf = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        writeln!(
            pdf,
            "{} 0 obj\n{object}\nendobj",
            index.checked_add(1).expect("five fixture objects")
        )
        .expect("write");
    }
    let start = pdf.len();
    pdf.push_str("xref\n0 6\n0000000000 65535 f \n");
    for offset in offsets {
        writeln!(pdf, "{offset:010} 00000 n ").expect("write");
    }
    write!(
        pdf,
        "trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
    )
    .expect("write");
    std::fs::write(path, pdf).expect("fixture");
}

/// A window on the note's page, sized, with nothing the document restricts.
fn opened(name: &str) -> Window {
    let path = std::env::temp_dir().join(format!(
        "quorra-arranging-{name}-{}.pdf",
        std::process::id()
    ));
    document(&path);
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(400, 400, 1.0).expect("resize");
    window
}

/// Where the note is, as the window's viewer says.
fn quad(window: &Window) -> Option<[f32; 8]> {
    match window
        .state
        .viewer
        .query(Query::Annotation(Holding::Object(NOTE)))
    {
        Answer::Annotation { quad, .. } => Some(quad),
        _ => None,
    }
}

/// `(left, top, right, bottom)` of a quadrilateral.
pub(super) fn bounds(quad: [f32; 8]) -> (f32, f32, f32, f32) {
    let corners = quad.as_chunks::<2>().0;
    corners.iter().fold(
        (
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ),
        |(left, top, right, bottom), [x, y]| {
            (left.min(*x), top.min(*y), right.max(*x), bottom.max(*y))
        },
    )
}

/// Whether two boxes agree to a hundredth of a device pixel.
pub(super) fn agree(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    [(a.0, b.0), (a.1, b.1), (a.2, b.2), (a.3, b.3)]
        .iter()
        .all(|(x, y)| (x - y).abs() < 1e-2)
}

/// Whether the window owes a repaint whose marks changed since it was last asked.
fn marks_owed(window: &mut Window) -> bool {
    let owed = window.take_owed();
    (0..owed.len()).any(|index| {
        owed.kind(index) == Some(OwedKind::Repaint)
            && owed
                .repaint(index)
                .is_ok_and(|repaint| repaint.changed() & super::repainted::Repainted::MARKS != 0)
    })
}

/// `e` through the window's key table, then a press in the note's middle: the window carries the
/// act out itself, the note is held, and its outline is a mark the caller is told to draw.
fn holding(window: &mut Window) -> (f32, f32, f32, f32) {
    let box_ = bounds(quad(window).expect("the note is on the page"));
    let _ = window.take_owed();
    assert!(matches!(
        window.press(Key::E, Modifiers::NONE).0,
        ActKind::Nothing
    ));
    assert!(window.state.showing.annotating.is_arranging());
    let middle = (f32::midpoint(box_.0, box_.2), f32::midpoint(box_.1, box_.3));
    assert!(!window.pointer(middle, PointerAction::Pressed));
    assert!(!window.pointer(middle, PointerAction::Released));
    let (object, outline) = window.held_annotation().expect("the note is held");
    assert_eq!(object, (NOTE.number, NOTE.generation));
    assert_eq!(Some(outline), quad(window));
    assert!(marks_owed(window), "the outline is a mark to draw");
    box_
}

/// A drag from inside is `Edit::Move`; the outline follows it before the release; Delete then
/// deletes the note, and Escape leaves the mode.
#[test]
fn a_note_is_held_moved_and_deleted_through_the_window() {
    let mut window = opened("move");
    let (left, top, right, bottom) = holding(&mut window);
    let from = (f32::midpoint(left, right), f32::midpoint(top, bottom));
    let to = (from.0 + 30.0, from.1 + 12.0);
    window.pointer(from, PointerAction::Pressed);
    window.pointer(to, PointerAction::Dragged);
    let (_, dragged) = window.held_annotation().expect("held while dragged");
    assert!(agree(
        bounds(dragged),
        (left + 30.0, top + 12.0, right + 30.0, bottom + 12.0)
    ));
    assert_eq!(
        quad(&window).map(bounds),
        Some((left, top, right, bottom)),
        "nothing is sent before the release"
    );
    window.pointer(to, PointerAction::Released);
    let moved = bounds(quad(&window).expect("the moved note"));
    let expected = (left + 30.0, top + 12.0, right + 30.0, bottom + 12.0);
    assert!(agree(moved, expected), "{moved:?} against {expected:?}");

    assert!(matches!(
        window.press(Key::Delete, Modifiers::NONE).0,
        ActKind::Nothing
    ));
    assert_eq!(quad(&window), None, "the note left its page");
    assert_eq!(window.held_annotation(), Err(Status::NoAnswer));
    window.press(Key::Delete, Modifiers::NONE);
    assert_eq!(
        window.status(),
        viewer_host::annotating::NOTHING_HELD,
        "a second Delete says nothing is held"
    );
    window.press(Key::Escape, Modifiers::NONE);
    assert!(!window.state.showing.annotating.is_arranging());
}

/// A drag from a corner handle is `Edit::Resize` keeping the opposite corner; a corner pressed and
/// let go where it was pressed resizes nothing.
#[test]
fn a_corner_dragged_resizes_with_the_opposite_corner_kept() {
    let mut window = opened("resize");
    let (left, top, right, bottom) = holding(&mut window);
    let grip = (left + 2.0, top + 2.0);
    window.pointer(grip, PointerAction::Pressed);
    window.pointer(grip, PointerAction::Released);
    assert_eq!(
        quad(&window).map(bounds),
        Some((left, top, right, bottom)),
        "a handle pressed and let go in place resizes nothing"
    );
    let to = (left - 40.0, top - 20.0);
    window.pointer(grip, PointerAction::Pressed);
    window.pointer(to, PointerAction::Dragged);
    window.pointer(to, PointerAction::Released);
    let resized = bounds(quad(&window).expect("the resized note"));
    let expected = (to.0, to.1, right, bottom);
    assert!(agree(resized, expected), "{resized:?} against {expected:?}");
}
