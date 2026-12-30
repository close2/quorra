//! What a page shows while its marks are drawn again, and what crosses for a page that has not changed
//! (ADRs 10210, 10211).

use std::sync::Arc;

use gtk4::prelude::*;
use pdf_render::{DisplayList, TargetSpec};
use viewer_confined::{Framed, Payload};

use super::super::{Content, Slot};
use viewer_core::Command;

use super::filling::settled;
use super::*;

/// Page `page` crossing as `list` at `target`, its corner at the viewport's.
fn marks(page: usize, list: &Arc<DisplayList>, target: TargetSpec) -> Vec<Framed> {
    vec![Framed {
        page,
        payload: Payload::List {
            list: Arc::clone(list),
            target,
        },
        bytes: 0,
        again: false,
        origin: (0.0, 0.0),
        declined: false,
    }]
}

/// `target` at `by` times its size.
fn at_times(target: TargetSpec, by: u16) -> TargetSpec {
    let factor = f32::from(by);
    TargetSpec {
        width: target.width.saturating_mul(u32::from(by)),
        height: target.height.saturating_mul(u32::from(by)),
        transform: target
            .transform
            .then(pdf_render::Transform::scale(factor, factor)),
    }
}

/// The one page's slot.
fn slot(window: &ConfinedWindow) -> &Slot {
    let [slot] = window.slots.as_slice() else {
        panic!("one page is in the window");
    };
    slot
}

/// The page's pixels as they are on the screen now, by how large they are, and the extent of the
/// page they were drawn for: `None` where the page shows nothing. The widget and the slot agree.
fn standing(window: &ConfinedWindow) -> Option<(u32, u32)> {
    let shown = slot(window).shown().map(|before| before.of);
    let visible = window
        .pictures
        .iter()
        .filter(|picture| picture.is_visible() && picture.paintable().is_some())
        .count();
    assert_eq!(visible, usize::from(shown.is_some()));
    shown
}

/// A page whose marks crossed and were drawn, its marks and the target they were drawn at, the
/// worker idle.
fn drawn(path: &std::path::Path) -> (Rc<RefCell<ConfinedWindow>>, Arc<DisplayList>, TargetSpec) {
    let window = a_window(path);
    turn_until(&window, "showed page one", |window| shown(window, 0));
    settled(&window);
    turn_until(&window, "drew what it was sent", |window| shown(window, 0));
    let (list, target) = {
        let window = window.borrow();
        let (list, target, _) = slot(&window).drawn_from.as_ref().expect("marks crossed");
        (Arc::clone(list), *target)
    };
    (window, list, target)
}

/// **A page that had a picture has one through every zoom**: the last picture stands, scaled, while
/// the marks are drawn at the new size, through a second zoom while the first draw is out; and what
/// lands is the size wanted last, never the one between.
#[gtk4::test]
fn the_last_picture_stands_until_the_size_wanted_last_is_drawn() {
    let path = written("stands", &a_page_of_each_arm());
    let (window, list, first) = drawn(&path);
    let was = Some((first.width, first.height));
    for by in [2, 3] {
        window
            .borrow_mut()
            .take(marks(0, &list, at_times(first, by)));
        assert!(matches!(
            slot(&window.borrow()).content,
            Content::Drawing(..)
        ));
        assert_eq!(standing(&window.borrow()), was);
    }
    // The window's own loop is not turned here. The worker behind it is a real one and knows nothing of
    // the two sizes above, so a page it sends once more, for a line that came or went above the page,
    // would put the first size back for good. What is waited for is the drawing itself, however long the
    // machine takes over it.
    let wanted = at_times(first, 3);
    while window.borrow().drawing.interval().is_some() {
        std::thread::sleep(Duration::from_millis(2));
        window.borrow_mut().take_the_drawn();
        let now = standing(&window.borrow());
        assert!(now == was || now == Some((wanted.width, wanted.height)));
    }
    assert_eq!(
        standing(&window.borrow()),
        Some((wanted.width, wanted.height))
    );
    assert!(matches!(
        slot(&window.borrow()).content,
        Content::Pixels(..)
    ));
    let _ = std::fs::remove_file(&path);
}

/// **A page whose ink changed keeps its picture only while the new one is on its way.** Other marks
/// under the last picture are what every window shows until the draw lands; a draw that will not come
/// leaves nothing of the old ink on the screen, neither then nor at the next frame; a zoom of the
/// same marks whose draw is stopped keeps the picture, which is still of them. A page never shown
/// shows nothing.
#[gtk4::test]
fn a_picture_of_other_ink_does_not_outlive_the_draw_it_waits_for() {
    let path = written("ink", &a_page_of_each_arm());
    let (window, list, target) = drawn(&path);
    let was = Some((target.width, target.height));
    let mut window = window.borrow_mut();

    // The same marks, another size, the draw taken back: they are still the page's marks.
    window.take(marks(0, &list, at_times(target, 2)));
    window.slots[0].content = Content::Stopped;
    window.present();
    assert_eq!(standing(&window), was);

    // Other marks, the draw out and then taken back.
    let other = Arc::new(DisplayList::clone(&list));
    window.take(marks(0, &other, target));
    assert_eq!(standing(&window), was);
    window.slots[0].content = Content::Stopped;
    window.present();
    assert_eq!(standing(&window), None);
    window.take(marks(0, &other, target));
    assert_eq!(standing(&window), None, "the old ink is not shown again");

    // Other marks that could not be drawn.
    window.slots[0].content = Content::Refused;
    window.present();
    assert_eq!(standing(&window), None);

    // Another page.
    window.take(marks(1, &list, target));
    assert_eq!(standing(&window), None);
    drop(window);
    let _ = std::fs::remove_file(&path);
}

/// **Counted through the worker, on both payload arms**: the reader's own zoom leaves no turn of the
/// window's loop without the page's picture, and a scroll over the still page takes under a hundred
/// bytes of it across the pipe and builds nothing again. A worker that dies takes what it last sent
/// with it: the next one sends the page whole.
#[gtk4::test]
fn a_zoom_leaves_no_turn_bare_and_a_scroll_sends_no_page_again() {
    let path = written("still", &a_page_of_each_arm());
    let window = a_window(&path);
    turn_until(&window, "showed page one", |window| shown(window, 0));
    settled(&window);
    for page in [0, 1] {
        if page == 1 {
            window
                .borrow_mut()
                .dispatch(Command::GoTo(viewer_core::PageTarget::Next));
            turn_until(&window, "turned to page two", |window| shown(window, 1));
            settled(&window);
        }
        let mut before = slot(&window.borrow()).extent;
        for _ in 0..3 {
            window.borrow_mut().dispatch(Command::Zoom {
                zoom: viewer_core::Zoom::In,
                at: None,
            });
            turn_until(&window, "drew the page larger", |window| {
                assert!(standing(window).is_some(), "a turn without page {page}");
                shown(window, page) && slot(window).extent.0 > before.0
            });
            before = slot(&window.borrow()).extent;
        }
        settled(&window);
        turn_until(&window, "drew the page", |window| shown(window, page));
        let origin = slot(&window.borrow()).origin;
        let (sent, held) = {
            let window = window.borrow();
            let held = slot(&window).shown().expect("the page is shown").pixels;
            (window.bytes, held)
        };
        window
            .borrow_mut()
            .dispatch(Command::Scroll { dx: 0.0, dy: 20.0 });
        settled(&window);
        let window = window.borrow();
        assert_ne!(slot(&window).origin, origin, "page {page} moved");
        assert!(
            window.bytes.saturating_sub(sent) < 100,
            "{} bytes of page {page} for a scroll",
            window.bytes.saturating_sub(sent)
        );
        let now = slot(&window).shown().expect("the page is shown").pixels;
        assert!(Arc::ptr_eq(&held, &now), "the pixels are the ones shown");
    }

    let sent = window.borrow().bytes;
    let pid = the_workers_process(&window.borrow()).expect("the worker is running");
    let killed = std::process::Command::new("kill")
        .args(["-KILL", &pid.to_string()])
        .status()
        .expect("kill runs");
    assert!(killed.success());
    window
        .borrow_mut()
        .dispatch(Command::Scroll { dx: 0.0, dy: 20.0 });
    turn_until(&window, "showed page two from another worker", |window| {
        assert!(standing(window).is_some(), "a turn without the page");
        window.workers == 2
            && shown(window, 1)
            && window.held.is_empty()
            && window
                .worker
                .as_ref()
                .is_some_and(|worker| worker.waits_since().is_none())
            && window.bytes.saturating_sub(sent) > 100_000
    });
    assert!(window.borrow().stopped.is_none());
    let _ = std::fs::remove_file(&path);
}
