//! The box of a note and the bar at the marked words in a `quorra_window`, driven through its keys, its
//! pointer and the two records it owes (ADR 11421). What the box says is `viewer_host::noting`'s and
//! tested there.

use viewer_core::{Answer, PointerAction, Query};
use viewer_host::menu::ENTRIES;
use viewer_host::{Key, Modifiers};

use super::context_menu_tests::opened;
use super::{BarKind, BoxButtonKind, BoxTextKind, OwedKind, Window};
use crate::Status;

const ROOM: (f32, f32, f32, f32) = (0.0, 0.0, 400.0, 400.0);

/// The point `(u, v)` of page one's default user space, in device pixels of the viewport.
fn on_page(window: &Window, (u, v): (f32, f32)) -> (f32, f32) {
    let Answer::Geometry(geometry) = window.state.viewer.query(Query::PageGeometry(0)) else {
        panic!("page one is shown");
    };
    (
        geometry.origin.0 + u * geometry.scale,
        geometry.origin.1 + (geometry.page.height - v) * geometry.scale,
    )
}

fn click(window: &mut Window, at: (f32, f32)) {
    let at = on_page(window, at);
    window.pointer(at, PointerAction::Pressed);
    window.pointer(at, PointerAction::Released);
}

/// Whether the box is owed, and what is owed of the bar.
fn owed(window: &mut Window) -> (bool, Option<BarKind>) {
    let owed = window.take_owed();
    let all = 0..owed.len();
    (
        all.clone()
            .any(|index| owed.kind(index) == Some(OwedKind::NoteBox)),
        all.into_iter()
            .find_map(|index| owed.marked_bar(index).ok()),
    )
}

fn text(window: &Window, part: BoxTextKind) -> String {
    let shown = window.note_box().expect("a box is up");
    shown.text(part, 0).expect("the text")
}

fn write(window: &mut Window, words: &str) {
    window.note_box_typed(words);
    window.note_box_press(BoxButtonKind::Keep);
}

/// The square of the document is a comment: a click brings its box in place of its popup, *Reply* asks
/// once whose answers these are, and the answer then stands in the box.
#[test]
fn a_comment_that_is_clicked_is_answered_in_its_box() {
    let mut window = opened("noting.pdf");
    let _ = owed(&mut window);
    click(&mut window, (250.0, 210.0));
    assert_eq!(owed(&mut window), (true, None));
    assert_eq!(text(&window, BoxTextKind::Name), "Comment");
    assert_eq!(window.popups().expect("popups").len(), 0);
    let before = window.note_box().expect("a box");
    assert_eq!(
        (before.field(), before.answers(), before.depth(0)),
        (0, 0, Err(Status::OutOfRange))
    );
    assert_eq!(before.button(0), Ok((BoxButtonKind::Reply, true, None)));
    assert_eq!(
        before.button(1),
        Ok((BoxButtonKind::Done, true, Some(false)))
    );

    window.note_box_press(BoxButtonKind::Reply);
    assert_eq!(window.note_box().expect("a box").field(), 2);
    write(&mut window, "Ada");
    let writing = window.note_box().expect("a box");
    assert_eq!(writing.field(), 1);
    assert!(!writing.stands_as(&before));
    let _ = owed(&mut window);

    // What is typed changes nothing a caller would build the box again for.
    window.note_box_typed("Yes, it");
    window.tick();
    assert_eq!(owed(&mut window), (false, None));
    assert!(window.note_box().expect("a box").stands_as(&writing));
    write(&mut window, "Yes, it is");
    assert_eq!(text(&window, BoxTextKind::AnswerWho), "Ada");
    assert_eq!(text(&window, BoxTextKind::AnswerWords), "Yes, it is");

    let (x, y) = window.note_box_place((120.0, 80.0), ROOM).expect("a place");
    assert!(x >= 0.0 && y >= 0.0 && x + 120.0 <= 400.0 && y + 80.0 <= 400.0);
    window.press(Key::Escape, Modifiers::default());
    assert!(window.note_box().is_none());
    assert!(owed(&mut window).0);
    assert_eq!(
        window.note_box_place((1.0, 1.0), ROOM),
        Err(Status::NoAnswer)
    );
}

/// A press beside the box keeps what stands in it, and the box goes.
#[test]
fn a_press_beside_the_box_keeps_the_note() {
    let mut window = opened("beside.pdf");
    window.press(Key::N, Modifiers::default());
    window.press(Key::Enter, Modifiers::default());
    assert_eq!(text(&window, BoxTextKind::Name), "New note");
    window.note_box_typed("ask Ada");
    click(&mut window, (20.0, 380.0));
    assert!(window.note_box().is_none());
    let past = viewer_host::past::lines(&window.state.viewer, window.state.documents.focused());
    assert_eq!(past.len(), 1);
}

/// Words that are marked bring the bar; Tab goes into it, Escape takes it away and leaves the words
/// marked, and every other key takes it away and means what it means.
#[test]
fn the_bar_comes_with_the_marking_and_goes_with_a_key() {
    let mut window = opened("bar.pdf");
    let _ = owed(&mut window);
    assert_eq!(window.marked_bar().0.len(), 0);
    let all = Modifiers {
        ctrl: true,
        ..Modifiers::default()
    };
    window.press(Key::A, all);
    assert_eq!(owed(&mut window).1, Some(BarKind::Comes));
    let names: Vec<_> = window
        .marked_bar()
        .0
        .iter()
        .map(|&row| ENTRIES[row].label)
        .collect();
    assert_eq!(names.first(), Some(&"Highlight"));
    assert!(names.contains(&"Note") && names.contains(&"Copy"));
    assert!(window.marked_bar_place((150.0, 30.0), ROOM).is_ok());
    assert_eq!(
        window.marked_bar_place((150.0, 30.0), ROOM),
        Err(Status::NoAnswer)
    );

    window.press(Key::Tab, Modifiers::default());
    assert_eq!(owed(&mut window).1, Some(BarKind::Entered));
    window.press(Key::Escape, Modifiers::default());
    assert_eq!(owed(&mut window).1, Some(BarKind::Goes));
    assert_ne!(window.marked_bar().0.len(), 0);

    window.press(Key::A, all);
    window
        .marked_bar_place((150.0, 30.0), ROOM)
        .expect("a place");
    let _ = owed(&mut window);
    window.press(Key::N, Modifiers::default());
    assert_eq!(owed(&mut window), (true, Some(BarKind::Goes)));
    assert_eq!(text(&window, BoxTextKind::Name), "New note");

    // No bar is squeezed over the words where there is no room beside them.
    window.note_box_leave();
    window.press(Key::A, all);
    assert_eq!(
        window.marked_bar_place((390.0, 390.0), ROOM),
        Err(Status::NoAnswer)
    );
}

/// Words dragged over are marked and bring the bar, and so are words whose drag the caller hears nothing
/// of but its two ends.
#[test]
fn a_drag_over_words_brings_the_bar() {
    for between in [true, false] {
        let mut window = opened("drag.pdf");
        let _ = owed(&mut window);
        let from = on_page(&window, (51.0, 305.0));
        let to = on_page(&window, (150.0, 305.0));
        window.pointer(from, PointerAction::Pressed);
        if between {
            window.pointer(to, PointerAction::Dragged);
        }
        window.pointer(to, PointerAction::Released);
        assert_eq!(owed(&mut window).1, Some(BarKind::Comes), "{between}");
        let marked = window.reads().selection_quads().expect("words are marked");
        assert!(!marked.is_empty(), "{between}");
    }
}
