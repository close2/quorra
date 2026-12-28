//! `e`'s mode on the confined window, driven as `viewer-host`'s `tests/arranging.rs` drives the
//! gesture (ADRs 8389, 8397): the reader's keys and pointer at the window, the edits sent to the
//! worker, and what the worker then answers about the annotation compared with an in-process
//! viewer given the same edit.
//!
//! Each expected value is a clause's, as there: a move translates Table 166's `/Rect` (§12.5.2) by
//! the drag, a resize spans the kept corner and the release (§12.5.5's Algorithm 8.1 then draws the
//! appearance into it), and a delete takes the annotation off its page. The in-process viewer is
//! the second witness that the pipe changed nothing.

use std::cell::RefCell;
use std::rc::Rc;

use pdf_syntax::ObjectId;
use viewer_core::{Answer, Command, Edit, Holding, PointerAction, Query, Viewer};
use viewer_host::answering::Answering;

use super::pointer::{both_sides, on_page_one};
use super::{turn_until, written};
use crate::confined::ConfinedWindow;

/// The note's object, which the edits name.
const NOTE: ObjectId = ObjectId::new(5, 0);

/// One page of 300 by 300 points with one text note of the producer's over [100 100 160 160].
pub(super) fn a_page_with_a_note() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources << >> /Contents 4 0 R \
         /Annots [5 0 R] >>",
        "<< /Length 0 >>\nstream\n\nendstream",
        "<< /Type /Annot /Subtype /Text /Rect [100 100 160 160] /Contents (a note of its own) \
         /F 0 >>",
    ];
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(
            format!("{} 0 obj\n{body}\nendobj\n", index.saturating_add(1)).as_bytes(),
        );
    }
    let xref = out.len();
    let size = objects.len().saturating_add(1);
    out.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

/// `key` with no modifier, as the reader presses it.
pub(super) fn press_key(window: &Rc<RefCell<ConfinedWindow>>, key: gtk4::gdk::Key) {
    window
        .borrow_mut()
        .pressed(key, gtk4::gdk::ModifierType::empty());
}

/// The pointer at `at` (device pixels) told to the confined window alone, in its logical pixels as
/// GTK would: in `e`'s mode no pointer command reaches either viewer.
pub(super) fn pointer(window: &Rc<RefCell<ConfinedWindow>>, at: (f32, f32), action: PointerAction) {
    let scale = f64::from(window.borrow().viewport.map_or(1.0, |viewport| viewport.2));
    window
        .borrow_mut()
        .pointer(f64::from(at.0) / scale, f64::from(at.1) / scale, action);
}

/// Turns the loop until the worker is idle and `done` holds of what it last answered.
pub(super) fn answered(
    window: &Rc<RefCell<ConfinedWindow>>,
    what: &str,
    done: impl Fn(&ConfinedWindow) -> bool,
) {
    turn_until(window, what, |window| {
        window
            .worker
            .as_ref()
            .is_some_and(|worker| worker.waits_since().is_none())
            && done(window)
    });
}

/// The pointer hovered at `at` until the worker has answered about it and `done` holds.
///
/// The X server's own pointer may lie over the page area, and a crossing it sends — a leave,
/// which forgets the point — moves the window's pointer away from the test's; the hover is then
/// told again, as a person's hand would be, rather than the answer waited for about a point
/// nobody is asked about.
pub(super) fn hovered(
    window: &Rc<RefCell<ConfinedWindow>>,
    at: (f32, f32),
    what: &str,
    done: impl Fn(&ConfinedWindow) -> bool,
) {
    let began = std::time::Instant::now();
    let context = gtk4::glib::MainContext::default();
    loop {
        if window.borrow().pointer != Some(at) {
            pointer(window, at, PointerAction::Moved);
        }
        {
            let shown = window.borrow();
            if shown
                .worker
                .as_ref()
                .is_some_and(|worker| worker.waits_since().is_none())
                && done(&shown)
            {
                return;
            }
        }
        assert!(
            began.elapsed() < std::time::Duration::from_mins(2),
            "the confined window never {what}"
        );
        if !context.iteration(false) {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
}

/// Where the note is, as `answering` says.
fn quad(answering: &dyn Answering) -> Option<[f32; 8]> {
    match answering.query(Query::Annotation(Holding::Object(NOTE))) {
        Answer::Annotation { quad, .. } => Some(quad),
        _ => None,
    }
}

/// `(left, top, right, bottom)`, in device pixels of the viewport.
pub(super) type Bounds = (f32, f32, f32, f32);

/// The [`Bounds`] of a quadrilateral.
pub(super) fn bounds(quad: [f32; 8]) -> Bounds {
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
pub(super) fn agree(a: Bounds, b: Bounds) -> bool {
    [(a.0, b.0), (a.1, b.1), (a.2, b.2), (a.3, b.3)]
        .iter()
        .all(|(x, y)| (x - y).abs() < 1e-2)
}

/// The confined window on the note's page in `e`'s mode, beside an in-process viewer, and the
/// note's box there.
fn arranging(name: &str) -> (Rc<RefCell<ConfinedWindow>>, Viewer, Bounds) {
    let path = written(name, &a_page_with_a_note());
    let (window, viewer) = both_sides(&path);
    press_key(&window, gtk4::gdk::Key::e);
    assert!(window.borrow().arranging.annotating.is_arranging());
    let held = bounds(quad(&viewer).expect("the note is on the in-process page"));
    let corner = on_page_one(&viewer, (100.0, 160.0));
    assert!(
        (held.0 - corner.0).abs() < 1e-2 && (held.1 - corner.1).abs() < 1e-2,
        "the note's top left is its /Rect's (100, 160) on the page: {held:?} against {corner:?}"
    );
    (window, viewer, held)
}

/// **A press that came before the worker's answer about its point waits for it** — the window
/// cannot ask the pipe on GTK's thread — and then holds the note; a drag from inside it is
/// `Edit::Move` (§12.5.2's `/Rect` translated by the drag), sent to the worker, whose answer
/// agrees with the in-process viewer's given the same edit and is outlined on the chrome; Delete
/// is `Edit::Delete`, after which nothing can be held there; Escape leaves the mode.
#[gtk4::test]
fn a_note_is_held_moved_and_deleted_through_the_worker() {
    let (window, mut viewer, (left, top, right, bottom)) = arranging("arranging-move");
    let middle = (f32::midpoint(left, right), f32::midpoint(top, bottom));
    pointer(&window, middle, PointerAction::Pressed);
    pointer(&window, middle, PointerAction::Released);
    answered(&window, "held the note it was pressed on", |window| {
        window.arranging.annotating.held() == Some(NOTE) && window.arranging.press_waiting.is_none()
    });
    let to = (middle.0 + 30.0, middle.1 + 12.0);
    pointer(&window, middle, PointerAction::Pressed);
    pointer(&window, to, PointerAction::Dragged);
    let dragged = window.borrow().chrome.borrow().held();
    let (l, t, _, _) = bounds(dragged.expect("an outline while dragging"));
    assert!((l - left - 30.0).abs() < 1e-2 && (t - top - 12.0).abs() < 1e-2);
    pointer(&window, to, PointerAction::Released);
    let _ = viewer
        .handle(Command::Edit(Edit::Move {
            annotation: NOTE,
            from: middle,
            to,
        }))
        .count();
    let expected = (left + 30.0, top + 12.0, right + 30.0, bottom + 12.0);
    let in_process = bounds(quad(&viewer).expect("the moved note, in process"));
    assert!(
        agree(in_process, expected),
        "{in_process:?} against {expected:?}"
    );
    answered(&window, "answered where the moved note is", |window| {
        quad(&window.heard).is_some_and(|quad| agree(bounds(quad), expected))
    });
    assert_eq!(
        window.borrow().chrome.borrow().held(),
        quad(&window.borrow().heard),
        "the outline is where the worker says the note is"
    );
    assert_eq!(
        window.borrow().arranging.annotating.held(),
        Some(NOTE),
        "the moved note stays held"
    );

    press_key(&window, gtk4::gdk::Key::Delete);
    assert_eq!(window.borrow().arranging.annotating.held(), None);
    // The delete's own exchange, which the test sent, and not an answer about the window's pointer,
    // which a crossing from the display may have taken away meanwhile (ADR 8495).
    super::filling::settled(&window);
    let moved_middle = (middle.0 + 30.0, middle.1 + 12.0);
    hovered(
        &window,
        moved_middle,
        "answered about where the note was",
        |window| window.heard.asked_what_is_held_at(moved_middle),
    );
    assert!(matches!(
        window
            .borrow()
            .heard
            .query(Query::Annotation(Holding::At(moved_middle))),
        Answer::None
    ));
    press_key(&window, gtk4::gdk::Key::Escape);
    assert!(
        !window.borrow().arranging.annotating.is_arranging(),
        "Escape leaves the mode"
    );
    assert_eq!(window.borrow().chrome.borrow().held(), None);
}

/// **A corner dragged is `Edit::Resize` with the opposite corner kept**, after a hover the worker
/// has answered, so the press is played at once: the worker's answer agrees with the in-process
/// viewer's given the same edit, and spans the kept corner and the release.
#[gtk4::test]
fn a_corner_dragged_resizes_through_the_worker_as_in_process() {
    let (window, mut viewer, (left, top, right, bottom)) = arranging("arranging-resize");
    let middle = (f32::midpoint(left, right), f32::midpoint(top, bottom));
    hovered(
        &window,
        middle,
        "answered about the note's middle",
        |window| window.heard.asked_what_is_held_at(middle),
    );
    pointer(&window, middle, PointerAction::Pressed);
    assert!(
        window.borrow().arranging.press_waiting.is_none(),
        "the answer was there"
    );
    pointer(&window, middle, PointerAction::Released);
    assert_eq!(window.borrow().arranging.annotating.held(), Some(NOTE));
    answered(&window, "answered where the held note is", |window| {
        quad(&window.heard).is_some()
    });
    let grip = (left + 2.0, top + 2.0);
    let to = (left - 40.0, top - 20.0);
    pointer(&window, grip, PointerAction::Pressed);
    pointer(&window, to, PointerAction::Dragged);
    pointer(&window, to, PointerAction::Released);
    let _ = viewer
        .handle(Command::Edit(Edit::Resize {
            annotation: NOTE,
            from: (right, bottom),
            to,
        }))
        .count();
    let expected = (to.0, to.1, right, bottom);
    let in_process = bounds(quad(&viewer).expect("the resized note, in process"));
    assert!(
        agree(in_process, expected),
        "{in_process:?} against {expected:?}"
    );
    answered(&window, "answered where the resized note is", |window| {
        quad(&window.heard).is_some_and(|quad| agree(bounds(quad), expected))
    });
}

/// **A press waiting for its answer has its own point asked, whatever the display does
/// meanwhile** (ADR 8495): a press on the note while the worker is busy waits, a leave from the
/// display then forgets the pointer's point — another window opening over this one, as a run of
/// tests on one display does — and the batch that goes when the worker is free still asks about
/// the press's point, so the press holds the note rather than waiting for a motion nobody makes.
#[gtk4::test]
fn a_waiting_press_is_answered_after_the_display_takes_the_pointer_away() {
    let (window, _viewer, (left, top, right, bottom)) = arranging("arranging-left");
    let middle = (f32::midpoint(left, right), f32::midpoint(top, bottom));
    answered(&window, "answered the opening", |_| true);
    // A motion elsewhere puts a batch out, so the press that follows cannot go at once.
    pointer(&window, (left - 30.0, top - 30.0), PointerAction::Moved);
    assert!(
        window
            .borrow()
            .worker
            .as_ref()
            .is_some_and(|worker| worker.busy)
    );
    pointer(&window, middle, PointerAction::Pressed);
    pointer(&window, middle, PointerAction::Released);
    assert!(
        window.borrow().arranging.press_waiting.is_some(),
        "the press waits"
    );
    window.borrow_mut().left();
    assert_eq!(window.borrow().pointer, None);
    answered(&window, "held the note after the pointer left", |window| {
        window.arranging.press_waiting.is_none()
    });
    assert_eq!(window.borrow().arranging.annotating.held(), Some(NOTE));
}
