//! What a confined tab says of work that is not saved, and what it ends, as it closes or its
//! worker goes (ADR 9568).

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::gdk::{Key, ModifierType};
use gtk4::prelude::*;
use pdf_model::view::QualifiedName;
use viewer_core::{Command, Edit, Event};
use viewer_host::unsaved;

use super::super::printing::PrintJob;
use super::archiving::ended;
use super::filling::{a_form, settled};
use super::printing::{Recorded, granted};
use super::{a_window, shown, the_workers_process, turn_until, written};
use crate::confined::{ConfinedWindow, DOCUMENT};
use crate::host::printing::{PrintingWindow as _, Spooling};

/// A window on the form with its page shown and its field `name` filled in, which no save has
/// written.
fn an_edited_window(stem: &str) -> (Rc<RefCell<ConfinedWindow>>, std::path::PathBuf) {
    let path = written(stem, &a_form());
    let window = a_window(&path);
    turn_until(&window, "showed page one", |window| shown(window, 0));
    edit(&window, "Grace");
    (window, path)
}

/// Fills the field `name` with `value`.
fn edit(window: &Rc<RefCell<ConfinedWindow>>, value: &str) {
    window.borrow_mut().dispatch(Command::Edit(Edit::SetField {
        field: QualifiedName::root("name"),
        value: viewer_core::Entered::Text(value.to_owned()),
    }));
    settled(window);
}

/// The toplevel's title.
fn title(window: &Rc<RefCell<ConfinedWindow>>) -> String {
    window
        .borrow()
        .window
        .title()
        .map_or_else(String::new, String::from)
}

/// The last sentence the document said.
fn said(window: &Rc<RefCell<ConfinedWindow>>) -> Option<String> {
    window.borrow().said.clone()
}

/// **An unsaved edit is on the title and is said** (review 3174's H04): the mark every window
/// puts first, and the sentence as it goes on.
#[gtk4::test]
fn an_unsaved_edit_is_marked_and_said() {
    let (window, path) = an_edited_window("unsaved-mark");
    assert!(
        title(&window).starts_with(unsaved::MARK),
        "{}",
        title(&window)
    );
    assert_eq!(said(&window).as_deref(), Some(unsaved::UNSAVED));
    let _ = std::fs::remove_file(&path);
}

/// **A tab or a window that closes over unsaved work says so** (review 3174's H04).
#[gtk4::test]
fn a_close_over_unsaved_work_is_said() {
    let (first, first_path) = an_edited_window("unsaved-first");
    let second_path = written("unsaved-second", &a_form());
    let second = first.borrow().open_beside(&second_path);
    turn_until(&second, "showed page one", |window| shown(window, 0));
    edit(&second, "Ada Lovelace");
    let strip = Rc::clone(&first.borrow().strip);
    assert!(strip.pressed(Key::w, ModifierType::CONTROL_MASK));
    assert_eq!(strip.len(), 1);
    assert_eq!(
        said(&second).as_deref(),
        Some(unsaved::Closing::Tab.unsaved())
    );
    first.borrow_mut().said = None;
    strip.window.close();
    assert_eq!(
        said(&first).as_deref(),
        Some(unsaved::Closing::Window.unsaved())
    );
    let _ = std::fs::remove_file(&first_path);
    let _ = std::fs::remove_file(&second_path);
}

/// **Escape over an idle worker ends nothing**: no wait is said to be long, so the key has its
/// shared meaning, and the worker that holds the edit is still there with it (ADR 9747).
#[gtk4::test]
fn escape_with_nothing_drawing_keeps_the_worker_and_the_edit() {
    let (window, path) = an_edited_window("unsaved-escape");
    let pid = the_workers_process(&window.borrow()).expect("it has a worker");
    window
        .borrow_mut()
        .pressed(Key::Escape, ModifierType::empty());
    settled(&window);
    assert!(
        window.borrow().stopped.is_none(),
        "{:?}",
        window.borrow().stopped
    );
    assert_eq!(the_workers_process(&window.borrow()), Some(pid));
    assert!(window.borrow().edits.unsaved(), "the edit is still there");
    let _ = std::fs::remove_file(&path);
}

/// **`z` undoes and `y` does again**, as in every other window (ADR 9748): the worker's log goes
/// back to the file as it was, which has nothing unsaved, and forward to the edit.
#[gtk4::test]
fn undo_and_redo_reach_the_worker() {
    let (window, path) = an_edited_window("unsaved-undo");
    assert!(window.borrow().edits.unsaved(), "control");
    assert!(window.borrow_mut().pressed(Key::z, ModifierType::empty()));
    settled(&window);
    assert!(!window.borrow().edits.unsaved(), "undone");
    assert!(window.borrow_mut().pressed(Key::y, ModifierType::empty()));
    settled(&window);
    assert!(window.borrow().edits.unsaved(), "done again");
    let _ = std::fs::remove_file(&path);
}

/// A key the shared table binds and this window does not carry out is said, not passed over
/// (ADR 9748): `m`, §12.9's measuring.
#[gtk4::test]
fn a_key_this_window_does_not_carry_out_is_said() {
    let (window, path) = an_edited_window("unsaved-measure");
    window.borrow_mut().said = None;
    assert!(window.borrow_mut().pressed(Key::m, ModifierType::empty()));
    let said = said(&window).expect("the window says something");
    assert!(said.contains("does not do"), "{said}");
    let _ = std::fs::remove_file(&path);
}

/// **The abort says what went with the worker** (review 3174's H04), and the mark, which would
/// claim work that is no longer anywhere, comes off.
#[gtk4::test]
fn an_abort_over_unsaved_work_says_it_is_lost() {
    let (window, path) = an_edited_window("unsaved-abort");
    window.borrow_mut().abort();
    assert!(window.borrow().stopped.is_some());
    assert_eq!(said(&window).as_deref(), Some(unsaved::LOST));
    let title = title(&window);
    assert!(!title.starts_with(unsaved::MARK), "{title}");
    assert!(title.contains(unsaved::LOST), "{title}");
    let _ = std::fs::remove_file(&path);
}

/// **A worker's death takes the edits, and the window says so** (review 3170's C06): the tab goes
/// on in another worker with the file as it is on the disk, its title without the mark and with the
/// loss, until there is an edit again.
#[gtk4::test]
fn a_worker_that_dies_over_unsaved_work_is_said_to_have_lost_it() {
    let (window, path) = an_edited_window("unsaved-died");
    let pid = the_workers_process(&window.borrow()).expect("it has a worker");
    let kill = std::process::Command::new("kill")
        .args(["-KILL", &pid.to_string()])
        .status()
        .expect("kill runs");
    assert!(kill.success());
    // An idle worker's death is found, and its process reaped, by the next batch alone, so until one is
    // sent the process may stay a zombie.
    turn_until(&window, "saw the killed worker end", |_| ended(pid));
    window.borrow_mut().dispatch(Command::Report);
    turn_until(&window, "started another worker", |window| {
        window.workers == 2 && window.at.is_some()
    });
    settled(&window);
    let lost = title(&window);
    assert!(!lost.starts_with(unsaved::MARK), "{lost}");
    assert!(lost.contains(unsaved::LOST), "{lost}");
    edit(&window, "Hedy");
    let edited = title(&window);
    assert!(edited.starts_with(unsaved::MARK), "{edited}");
    assert!(!edited.contains(unsaved::LOST), "{edited}");
    let _ = std::fs::remove_file(&path);
}

/// **A save nobody asked for is not written** (review 3170's C20): the bytes extend the file the
/// worker was handed, so only the count of saves asked for refuses them.
#[gtk4::test]
fn a_saved_document_nobody_asked_for_is_refused() {
    let path = written("unasked-save", &a_form());
    let window = a_window(&path);
    turn_until(&window, "showed page one", |window| shown(window, 0));
    settled(&window);
    let mut bytes = a_form();
    bytes.extend_from_slice(b"% a worker's own idea\n");
    window.borrow_mut().event(Event::Saved {
        document: DOCUMENT,
        bytes: bytes.clone(),
    });
    let beside = path.with_extension("edited.pdf");
    let written = beside.exists();
    let _ = std::fs::remove_file(&beside);
    assert!(!written, "nothing is written");
    assert!(
        said(&window).is_some_and(|said| said.contains("never asked for")),
        "{:?}",
        said(&window)
    );
    // The same for the whole copy §7.6's re-encryption writes, which nobody chose either.
    window.borrow_mut().said = None;
    window.borrow_mut().event(Event::FreshCopy {
        document: DOCUMENT,
        bytes,
    });
    let written = beside.exists();
    let _ = std::fs::remove_file(&beside);
    assert!(!written, "nor is a copy");
    assert!(
        said(&window).is_some_and(|said| said.contains("never asked for")),
        "{:?}",
        said(&window)
    );
    let _ = std::fs::remove_file(&path);
}

/// **An embedded file nobody took out is not written** (ADR 9568): the worker says who asked, and
/// saying it was the person does not make it so.
#[gtk4::test]
fn an_embedded_file_nobody_took_out_is_refused() {
    let path = written("unasked-extraction", &a_form());
    let window = a_window(&path);
    turn_until(&window, "showed page one", |window| shown(window, 0));
    settled(&window);
    let name = format!("viewer-gtk-confined-{}-unasked.txt", std::process::id());
    let target = path.with_file_name(&name);
    window.borrow_mut().event(Event::Extracted {
        document: DOCUMENT,
        asked: viewer_core::Extraction::Asked,
        name,
        bytes: b"a worker's own idea".to_vec(),
        fragment: None,
    });
    let written = target.exists();
    let _ = std::fs::remove_file(&target);
    assert!(!written, "nothing is written");
    assert!(
        said(&window).is_some_and(|said| said.contains("never asked for")),
        "{:?}",
        said(&window)
    );
    let _ = std::fs::remove_file(&path);
}

/// A window whose print job has page one deferred, and the sheet that records what became of it.
fn a_deferred_page(stem: &str) -> (Rc<RefCell<ConfinedWindow>>, Rc<Recorded>) {
    let (window, side) = granted(stem, viewer_host::printing::PrintLosses::Print);
    let sheet = Rc::new(Recorded::default());
    side.draw(Rc::clone(&sheet) as Rc<dyn Spooling>, 0);
    turn_until(&window, "deferred the page", |window| {
        window.print.as_ref().is_some_and(PrintJob::has_deferred)
    });
    (window, sheet)
}

/// **A print job holds the key that closes its tab, and a tab or a window that closes over one
/// ends it** (review 3174's H05): cancelled and then finished, which is what lets GTK's operation
/// end (ADR 5261).
#[gtk4::test]
fn a_close_over_a_print_job_ends_the_job() {
    let (first, sheet) = a_deferred_page("closing-tab");
    let path = written("closing-beside", &a_form());
    let strip = Rc::clone(&first.borrow().strip);
    let _second = strip.open(&path, None, true);
    assert_eq!(strip.len(), 2);
    assert!(strip.pressed(Key::w, ModifierType::CONTROL_MASK));
    assert_eq!(strip.len(), 2, "Ctrl+W is held while the job runs");
    assert_eq!(sheet.done(), ["defer"], "and the job goes on");
    strip.close_the_front();
    assert_eq!(strip.len(), 1);
    assert_eq!(sheet.done(), ["defer", "cancel", "finish"]);

    let (window, sheet) = a_deferred_page("closing-window");
    let toplevel = window.borrow().window.clone();
    toplevel.close();
    assert_eq!(sheet.done(), ["defer", "cancel", "finish"]);
    let _ = std::fs::remove_file(&path);
}
