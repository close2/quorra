//! §14.7's reading through the worker (ADR 5214): what the confined window publishes to AT-SPI is
//! `viewer_accessibility::Reading::of` over the worker's answers, and it equals the reading of the
//! in-process viewer holding the same document — an untagged page's text among it — before and
//! after an assistive technology's click ticks a check box.

use std::cell::RefCell;
use std::rc::Rc;

use pdf_model::view::QualifiedName;
use viewer_core::{Command, Edit, PointerAction, Viewer};

use super::filling::{a_form, give};
use super::pointer::{both_sides, on_page_one};
use super::{turn_until, written};
use crate::confined::ConfinedWindow;

/// The reading the window last published, once it has answered every batch, and the in-process
/// viewer's reading built as the window builds its own, each by its parts.
///
/// **A state, not a moment** (ADR 5293): the answers a reading is built from last one exchange,
/// and any exchange after it — a crossing the shared display sends, another command — replaces
/// them, so the window's answers are not what is compared. What the bridge was given is, and once
/// nothing is out, the last reading given is the one of what the window shows.
fn published_beside(window: &Rc<RefCell<ConfinedWindow>>, viewer: &Viewer) -> (String, String) {
    turn_until(
        window,
        "published a reading and answered every batch",
        |window| {
            window.speaking.published.is_some()
                && window.held.is_empty()
                && window
                    .worker
                    .as_ref()
                    .is_some_and(|worker| worker.waits_since().is_none())
        },
    );
    let window = window.borrow();
    let published = window
        .speaking
        .published
        .as_ref()
        .expect("the wait above holds a published reading");
    let expected = window
        .reading_of(viewer)
        .expect("the window was sized before it published");
    (format!("{published:?}"), format!("{expected:?}"))
}

/// **The confined window's reading is the in-process window's** (ADR 5214): the bridge comes up
/// once page one is shown, the six questions go out with the next exchange and not before, the
/// reading built from their answers equals the in-process viewer's — including the untagged page's
/// text, which crosses with its structure — and a client's click on the check box is decided by
/// the worker's `FieldAt` there, ticks the box as the in-process click does, and the reading
/// published after it is the in-process reading after it.
#[gtk4::test]
fn the_reading_through_the_worker_is_the_in_process_reading() {
    let path = written("speaking", &a_form());
    let (window, mut viewer) = both_sides(&path);
    assert!(
        window.borrow().speaking.is_up(),
        "the bridge comes up once page one is shown"
    );
    window.borrow_mut().speaking.listening = true;
    let (published, expected) = published_beside(&window, &viewer);
    assert_eq!(published, expected);
    {
        let window = window.borrow();
        let drawn = window
            .speaking
            .published
            .as_ref()
            .expect("compared above")
            .drawn();
        assert!(
            drawn
                .iter()
                .flatten()
                .any(|drawn| drawn.lines.iter().any(|line| line.text.contains("Hello"))),
            "the untagged page's text crossed: {drawn:?}"
        );
    }
    // The check box `agree` over [20 20 40 40], at its middle.
    let at = on_page_one(&viewer, (30.0, 30.0));
    let viewer_host::Clicked::Toggles { entered, .. } = viewer_host::clicked(&viewer, at) else {
        panic!("a click on the check box toggles it");
    };
    give(
        &mut viewer,
        vec![
            Command::Edit(Edit::SetField {
                field: QualifiedName::root("agree"),
                value: entered,
            }),
            Command::Pointer {
                at,
                action: PointerAction::Pressed,
            },
            Command::Pointer {
                at,
                action: PointerAction::Released,
            },
        ],
    );
    window.borrow_mut().speaking.published = None;
    window.borrow_mut().clicked_by_a_client(at);
    window.borrow_mut().send_held();
    let (published, expected) = published_beside(&window, &viewer);
    assert_eq!(
        viewer_host::form::fields(&window.borrow().heard),
        viewer_host::form::fields(&viewer),
        "the client's click ticked the box as the in-process click did"
    );
    assert_eq!(published, expected);
    let _ = std::fs::remove_file(&path);
}

/// **Nothing is gathered for nobody** (ADR 8568): with the bridge up and no assistive technology
/// attached, the six questions are never wanted and no reading is published, however many
/// exchanges pass; once one attaches, the page on the screen is read and published.
#[gtk4::test]
fn no_reading_is_gathered_until_an_assistive_technology_attends() {
    let path = written("unattended", &a_form());
    let (window, _viewer) = both_sides(&path);
    let began = std::time::Instant::now();
    let context = gtk4::glib::MainContext::default();
    while began.elapsed() < std::time::Duration::from_secs(3) {
        if !context.iteration(false) {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let window = window.borrow();
        assert!(
            !window.speaking.wanted && window.speaking.published.is_none(),
            "a reading was gathered with nobody listening"
        );
    }
    window.borrow_mut().speaking.listening = true;
    turn_until(&window, "published a reading once attended", |window| {
        window.speaking.published.is_some()
    });
    let _ = std::fs::remove_file(&path);
}

/// **The page itself is told once it is read, whatever was asked in between** (review 3453's C05): the
/// tree of a page still being read says nothing of it, and a pointer's move asks for no tree.
#[gtk4::test]
fn a_page_that_was_still_being_read_is_told_when_it_is_there() {
    use super::three_pages::{Takes, pages_taking};

    let path = written("speaking-unread", &pages_taking(Takes::Long, Takes::NoTime));
    let (window, _viewer) = both_sides(&path);
    window.borrow_mut().speaking.listening = true;
    let tells = |window: &ConfinedWindow, word: &str| {
        window.speaking.published.as_ref().is_some_and(|reading| {
            reading
                .drawn()
                .iter()
                .flatten()
                .any(|drawn| drawn.lines.iter().any(|line| line.text.contains(word)))
        })
    };
    turn_until(&window, "told page one", |window| tells(window, "alpha"));
    window.borrow_mut().speaking.published = None;
    window
        .borrow_mut()
        .pressed(gtk4::gdk::Key::Page_Down, gtk4::gdk::ModifierType::empty());
    turn_until(&window, "told a page still being read", |window| {
        window.at.as_ref().is_some_and(|at| at.0 == 1)
            && window.speaking.published.is_some()
            && window.held.is_empty()
            && window.worker.as_ref().is_some_and(|worker| !worker.busy)
    });
    assert!(
        window
            .borrow()
            .worker
            .as_ref()
            .is_some_and(|worker| worker.reading_since.is_some()),
        "control: page two takes its time"
    );
    window.borrow_mut().dispatch(Command::Pointer {
        at: (30.0, 30.0),
        action: PointerAction::Moved,
    });
    turn_until(&window, "told page two", |window| tells(window, "beta"));
    let _ = std::fs::remove_file(&path);
}
