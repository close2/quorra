//! `t`'s free text and a file carried to a page on the confined window, driven as the in-process
//! windows' gesture is (ADRs 4148, 8429): the reader's keys and pointer at the window, the edits
//! sent to the worker, and what the worker then answers compared with an in-process viewer given
//! the same edits.
//!
//! Each expected value is a clause's: §12.5.6.6's free text annotation is made over the rectangle
//! drawn and says what was typed into it (Table 166's `/Contents`), and §12.5.6.15's file attachment
//! annotation is put on the page at the press. The in-process viewer is the second witness that
//! the pipe changed nothing.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use viewer_core::{Answer, AttachHome, Command, Edit, Holding, PointerAction, Query};
use viewer_host::answering::Answering;
use viewer_host::attaching::{self, Files};

use super::arranging::{a_page_with_a_note, agree, bounds, hovered, pointer, press_key};
use super::pointer::{both_sides, on_page_one};
use super::written;
use crate::confined::ConfinedWindow;

/// The free text editor's title, which the shared dialogue gives it.
const EDITOR: &str = "Text Box";

/// The visible dialogue titled `title`, once the loop has put it up.
pub(super) fn dialogue(window: &Rc<RefCell<ConfinedWindow>>, title: &str) -> gtk4::Window {
    let found = RefCell::new(None);
    super::turn_until(window, &format!("put up {title:?}"), |_| {
        let up = gtk4::Window::list_toplevels()
            .into_iter()
            .filter_map(|widget| widget.downcast::<gtk4::Window>().ok())
            .find(|shown| shown.title().as_deref() == Some(title) && shown.is_visible());
        let is_up = up.is_some();
        *found.borrow_mut() = up;
        is_up
    });
    found
        .into_inner()
        .unwrap_or_else(|| panic!("no {title:?} dialogue"))
}

/// The first widget of type `W` under `root`, depth first, that `wanted` accepts.
pub(super) fn descendant<W: IsA<gtk4::Widget>>(
    root: &gtk4::Widget,
    wanted: &impl Fn(&W) -> bool,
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

/// The editor's text, as the person sees it.
fn editor_text(editor: &gtk4::Window) -> String {
    let view = descendant::<gtk4::TextView>(editor.upcast_ref(), &|_| true)
        .expect("the editor has a text view");
    let buffer = view.buffer();
    let (start, end) = buffer.bounds();
    buffer.text(&start, &end, false).into()
}

/// `text` typed into the editor and OK pressed, as a person accepts it.
fn type_and_accept(editor: &gtk4::Window, text: &str) {
    let view = descendant::<gtk4::TextView>(editor.upcast_ref(), &|_| true)
        .expect("the editor has a text view");
    view.buffer().set_text(text);
    descendant::<gtk4::Button>(editor.upcast_ref(), &|button| {
        button.label().as_deref() == Some("Done")
    })
    .expect("the editor has a Done button")
    .emit_clicked();
}

/// What `answering` says of the free text annotation at `at`.
fn free_text(answering: &dyn Answering, at: (f32, f32)) -> Option<(pdf_syntax::ObjectId, String)> {
    match answering.query(Query::FreeTextAt { at }) {
        Answer::FreeText {
            annotation, text, ..
        } => Some((annotation, text)),
        _ => None,
    }
}

/// **`t` and a drag make §12.5.6.6's annotation over the rectangle, and its editor comes up on
/// it** once the worker has answered which annotation the edit made; OK sends what was typed, the
/// worker's answer is the in-process viewer's given the same two edits, and a press on it puts the
/// editor up again on what it says.
#[gtk4::test]
fn a_free_text_is_drawn_typed_and_typed_again_through_the_worker() {
    let path = written("annotating-free-text", &a_page_with_a_note());
    let (window, mut viewer) = both_sides(&path);
    press_key(&window, gtk4::gdk::Key::t);
    assert!(window.borrow().arranging.annotating.is_armed());
    let from = on_page_one(&viewer, (180.0, 280.0));
    let to = on_page_one(&viewer, (280.0, 200.0));
    let middle = (f32::midpoint(from.0, to.0), f32::midpoint(from.1, to.1));
    pointer(&window, from, PointerAction::Pressed);
    pointer(&window, to, PointerAction::Dragged);
    pointer(&window, to, PointerAction::Released);
    assert!(!window.borrow().arranging.annotating.is_armed());
    let editor = dialogue(&window, EDITOR);
    assert_eq!(
        editor_text(&editor),
        "",
        "a rectangle just drawn says nothing"
    );

    let _ = viewer
        .handle(Command::Edit(Edit::FreeText {
            from,
            to,
            colour: viewer_host::annotating::FREE_TEXT_INK,
        }))
        .count();
    let (annotation, said) = free_text(&viewer, middle).expect("the in-process annotation");
    assert_eq!(said, "");
    type_and_accept(&editor, "written across the pipe");
    let _ = viewer
        .handle(Command::Edit(Edit::SetFreeText {
            annotation,
            text: "written across the pipe".to_owned(),
        }))
        .count();
    assert_eq!(
        free_text(&viewer, middle),
        Some((annotation, "written across the pipe".to_owned()))
    );

    hovered(
        &window,
        middle,
        "answered what the free text says",
        |window| {
            free_text(&window.heard, middle)
                .is_some_and(|(_, text)| text == "written across the pipe")
        },
    );
    assert_eq!(
        free_text(&window.borrow().heard, middle),
        free_text(&viewer, middle),
        "the worker's annotation and words are the in-process viewer's"
    );

    pointer(&window, middle, PointerAction::Pressed);
    pointer(&window, middle, PointerAction::Released);
    let again = dialogue(&window, EDITOR);
    assert_eq!(editor_text(&again), "written across the pipe");
    again.close();
}

/// **A file chosen for a page is carried to the next press, and §12.5.6.15's annotation is put on
/// the page there**: the file is read on this side and its bytes cross, and the annotation the
/// worker holds at the press is where the in-process viewer's is given the same edit.
#[gtk4::test]
fn a_carried_file_is_placed_where_the_next_press_is_through_the_worker() {
    let path = written("annotating-attach", &a_page_with_a_note());
    let (window, mut viewer) = both_sides(&path);
    let file = std::env::temp_dir().join(format!(
        "viewer-gtk-confined-{}-carried.txt",
        std::process::id()
    ));
    std::fs::write(&file, b"carried across the pipe\n").expect("the test's file writes");
    window.borrow_mut().attach_chosen(&file, true);
    assert!(window.borrow().arranging.annotating.is_armed());
    let at = on_page_one(&viewer, (220.0, 60.0));
    pointer(&window, at, PointerAction::Pressed);
    pointer(&window, at, PointerAction::Released);
    assert!(!window.borrow().arranging.annotating.is_armed());
    let name = file
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .expect("the test's file has a name");
    let _ = viewer
        .handle(Command::Edit(Edit::Attach {
            bytes: b"carried across the pipe\n".to_vec().into(),
            name,
            description: None,
            mime: None,
            home: AttachHome::Page { at },
        }))
        .count();
    let _ = std::fs::remove_file(&file);
    // A point inside the icon, whichever way from the press it is drawn.
    let (inside, placed) = [(4.0, 4.0), (4.0, -4.0), (-4.0, 4.0), (-4.0, -4.0)]
        .into_iter()
        .map(|(dx, dy)| (at.0 + dx, at.1 + dy))
        .find_map(
            |inside| match viewer.query(Query::Annotation(Holding::At(inside))) {
                Answer::Annotation { quad, .. } => Some((inside, bounds(quad))),
                _ => None,
            },
        )
        .expect("the in-process icon is at the press");

    press_key(&window, gtk4::gdk::Key::e);
    hovered(
        &window,
        inside,
        "answered what can be held at the icon",
        |window| window.heard.asked_what_is_held_at(inside),
    );
    let Answer::Annotation { quad, .. } = window
        .borrow()
        .heard
        .query(Query::Annotation(Holding::At(inside)))
    else {
        panic!("the worker's page has the icon at the press");
    };
    assert!(
        agree(bounds(quad), placed),
        "{:?} against {placed:?}",
        bounds(quad)
    );
}

/// **A file filed in the document is removed from the worker's list as from the in-process
/// viewer's** (ADR 8493): "Remove an Attached File…" asks the worker for §7.7.4's tree with an
/// exchange, the shared dialogue lists exactly the names the in-process viewer's list gives, and
/// its Remove sends `Edit::Detach`, after which the worker lists what the in-process viewer given
/// the same edit lists — nothing — and the window says so as the in-process window does.
#[gtk4::test]
fn an_attached_file_is_removed_through_the_worker_as_in_process() {
    let path = written("annotating-detach", &a_page_with_a_note());
    let (window, mut viewer) = both_sides(&path);
    let file = std::env::temp_dir().join(format!(
        "viewer-gtk-confined-{}-filed.txt",
        std::process::id()
    ));
    std::fs::write(&file, b"filed across the pipe\n").expect("the test's file writes");
    window.borrow_mut().attach_chosen(&file, false);
    let chosen = attaching::read_to_attach(&file).expect("the test's file reads");
    let _ = std::fs::remove_file(&file);
    let _ = viewer
        .handle(chosen.into_command(AttachHome::Document))
        .count();
    let expected = attaching::detachable(&viewer).expect("a viewer here knows");
    assert_eq!(expected.len(), 1, "the in-process tree holds the file");

    window.borrow_mut().ask_for_files(Files::Detach);
    let shown = dialogue(&window, Files::Detach.title());
    let list = descendant::<gtk4::DropDown>(shown.upcast_ref(), &|_| true)
        .expect("the dialogue lists the files");
    let offered: Vec<String> =
        list.model()
            .and_downcast::<gtk4::StringList>()
            .map_or_else(Vec::new, |names| {
                (0..names.n_items())
                    .filter_map(|index| names.string(index).map(String::from))
                    .collect()
            });
    assert_eq!(offered, expected, "the worker's list is the in-process one");
    descendant::<gtk4::Button>(shown.upcast_ref(), &|button| {
        button.label().as_deref() == Some("Remove")
    })
    .expect("the dialogue's Remove")
    .emit_clicked();
    let _ = viewer
        .handle(Command::Edit(Edit::Detach {
            name: expected.first().cloned().unwrap_or_default(),
        }))
        .count();
    assert_eq!(attaching::detachable(&viewer), Ok(Vec::new()));

    window.borrow_mut().ask_for_files(Files::Detach);
    super::turn_until(&window, "said there is nothing to remove", |window| {
        window.said.as_deref().is_some_and(|said| {
            said.contains(&*viewer_host::plain::plain(attaching::NOTHING_TO_DETACH))
        })
    });
    assert!(!window.borrow().arranging.typing.removal_owed);
}

/// **The editor's text goes to the document it was put up over** (ADR 10348): where another stands here
/// by the time it is accepted, it is said and not sent; and a rectangle armed over the one before is
/// not drawn on this one.
#[gtk4::test]
fn a_free_text_accepted_over_another_document_is_not_sent() {
    let path = written("annotating-another", &a_page_with_a_note());
    let (window, viewer) = both_sides(&path);
    press_key(&window, gtk4::gdk::Key::t);
    let from = on_page_one(&viewer, (180.0, 280.0));
    let to = on_page_one(&viewer, (280.0, 200.0));
    pointer(&window, from, PointerAction::Pressed);
    pointer(&window, to, PointerAction::Released);
    let editor = dialogue(&window, EDITOR);
    press_key(&window, gtk4::gdk::Key::t);
    assert!(window.borrow().arranging.annotating.is_armed(), "control");

    let before = window.borrow().kept.standing();
    let _ = window
        .borrow_mut()
        .kept
        .opened(viewer_host::kept_edits::Shown::Another);
    assert_ne!(window.borrow().kept.standing(), before, "control");
    type_and_accept(&editor, "written for the one before");
    assert_eq!(
        window.borrow().said.as_deref(),
        Some(viewer_host::annotating::TYPED_FOR_ANOTHER)
    );
    pointer(&window, from, PointerAction::Pressed);
    assert!(!window.borrow().arranging.annotating.is_armed());
    let _ = std::fs::remove_file(&path);
}
