//! §7.5.6's save from the confined window: the worker's update written beside the document by this
//! side, and the language question put once where the document claims ISO 14289 (ADR 5167).

use std::time::{Duration, Instant};

use gtk4::gdk::{Key, ModifierType};
use gtk4::glib;
use gtk4::prelude::*;
use viewer_core::{Answer, Command, Edit, Query};
use viewer_host::typing::{QUESTION_TITLE, STATE_IT};

use super::filling::{a_form, control, give, settled};
use super::pointer::{both_sides, on_page_one};
use super::turn_until;

// The in-process window's test's copy of the shared support, loaded once per crate.
use crate::host::{typed_note, typing_question};

/// The updates written beside `document`, once there are `count` of them.
fn written(
    window: &std::rc::Rc<std::cell::RefCell<super::ConfinedWindow>>,
    document: &std::path::Path,
    count: usize,
) -> Vec<Vec<u8>> {
    turn_until(window, "wrote the update beside the document", |_| {
        typing_question::updates(document).len() == count
    });
    typing_question::updates(document)
}

/// **A filled field is saved beside the document by this side** (ADR 5167): Ctrl+S sends Table
/// 166's clock and `Command::Save` to the worker, the update's bytes cross back on `Event::Appended`,
/// and `viewer_host::saving::appended` writes them after a copy of the document as
/// `<stem>.edited.pdf` — holding the value typed, with the document itself untouched, and the
/// worker never named a path.
#[gtk4::test]
fn a_filled_field_is_saved_beside_the_document_by_this_side() {
    let document = typing_question::claiming_document("confined-filled", &a_form());
    let (window, _viewer) = both_sides(&document);
    let entry = control::<gtk4::Entry>(&window, "name");
    settled(&window);
    entry.set_text("Grace");
    entry.emit_activate();
    turn_until(
        &window,
        "heard the document hold an unsaved edit",
        |window| window.edits.unsaved(),
    );
    let strip = std::rc::Rc::clone(&window.borrow().strip);
    assert!(strip.pressed(Key::s, ModifierType::CONTROL_MASK));
    let updates = written(&window, &document, 1);
    assert!(typed_note::holds(&updates[0], b"(Grace)"));
    assert_eq!(
        std::fs::read(&document).expect("the document reads"),
        a_form(),
        "the document itself is not written over"
    );
    turn_until(
        &window,
        "heard the save leave the document clean",
        |window| !window.edits.unsaved(),
    );
}

/// The language question, once it is up.
fn the_question() -> gtk4::Window {
    let began = Instant::now();
    let context = glib::MainContext::default();
    loop {
        context.iteration(false);
        if let Some(window) = gtk4::Window::list_toplevels()
            .into_iter()
            .filter_map(|widget| widget.downcast::<gtk4::Window>().ok())
            .find(|window| window.title().as_deref() == Some(QUESTION_TITLE) && window.is_visible())
        {
            return window;
        }
        assert!(
            began.elapsed() < Duration::from_secs(60),
            "the language question was never put"
        );
    }
}

/// The first descendant of `root` that is a `W` and answers `wanted`.
pub(super) fn descendant<W: IsA<gtk4::Widget>>(
    root: &gtk4::Widget,
    wanted: &dyn Fn(&W) -> bool,
) -> Option<W> {
    let mut child = root.first_child();
    while let Some(widget) = child {
        if let Some(found) = widget.downcast_ref::<W>().filter(|found| wanted(found)) {
            return Some(found.clone());
        }
        if let Some(found) = descendant(&widget, wanted) {
            return Some(found);
        }
        child = widget.next_sibling();
    }
    None
}

/// **The first save that would state the language asks once, through the worker's answer** (ADR
/// 5167): a note typed into a document claiming ISO 14289-1 through the worker makes the worker's
/// viewer answer that a save reads the language, as the in-process viewer given the same edits
/// answers; Ctrl+S puts the in-process window's question instead of saving, and the tag answered
/// is the language the update states. A second save does not ask.
#[gtk4::test]
fn the_first_stating_save_asks_once_through_the_worker() {
    let document =
        typing_question::claiming_document("confined-typed", &typed_note::part_1_file(""));
    let (window, mut viewer) = both_sides(&document);
    settled(&window);
    let (from, to, inside) = (
        on_page_one(&viewer, (40.0, 160.0)),
        on_page_one(&viewer, (160.0, 100.0)),
        on_page_one(&viewer, (100.0, 130.0)),
    );
    let drawn = || {
        Command::Edit(Edit::FreeText {
            from,
            to,
            colour: [0.0; 3],
        })
    };
    give(&mut viewer, vec![drawn()]);
    let Answer::FreeText { annotation, .. } = viewer.query(Query::FreeTextAt { at: inside }) else {
        panic!("the free text is where it was drawn");
    };
    let typed = || {
        Command::Edit(Edit::SetFreeText {
            annotation,
            text: "Ein Hinweis".to_owned(),
        })
    };
    give(&mut viewer, vec![typed()]);
    assert!(matches!(
        viewer.query(Query::SaveReadsTypingLanguage),
        Answer::SaveReadsTypingLanguage(true)
    ));
    window.borrow_mut().dispatch(drawn());
    window.borrow_mut().dispatch(typed());
    settled(&window);
    assert!(matches!(
        viewer_host::answering::Answering::query(
            &window.borrow().heard,
            Query::SaveReadsTypingLanguage
        ),
        Answer::SaveReadsTypingLanguage(true)
    ));
    let strip = std::rc::Rc::clone(&window.borrow().strip);
    assert!(strip.pressed(Key::s, ModifierType::CONTROL_MASK));
    let asked = the_question();
    assert!(
        typing_question::updates(&document).is_empty(),
        "the save is held"
    );
    let entry = descendant::<gtk4::Entry>(asked.upcast_ref(), &|_| true).expect("an entry");
    entry.set_text("de-AT");
    descendant::<gtk4::Button>(asked.upcast_ref(), &|button| {
        button.label().as_deref() == Some(STATE_IT)
    })
    .expect("the answer that states the tag")
    .emit_clicked();
    let updates = written(&window, &document, 1);
    assert!(typed_note::states_lang(&updates[0], "de-AT"));
    // The answer is the window's for its life: the next save states it without asking.
    window
        .borrow_mut()
        .dispatch(Command::Edit(Edit::SetFreeText {
            annotation,
            text: "Noch einer".to_owned(),
        }));
    settled(&window);
    assert!(strip.pressed(Key::s, ModifierType::CONTROL_MASK));
    let updates = written(&window, &document, 2);
    assert!(typed_note::states_lang(&updates[1], "de-AT"));
}
