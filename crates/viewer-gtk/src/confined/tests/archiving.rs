//! ISO 19005's conversion and §7.6's copy encrypted afresh from the confined window: the worker's
//! viewer grants the one and writes the other, and this side runs, chooses and writes as the
//! in-process window does (ADRs 5413, 5414, 5415).

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk4::gdk::{Key, ModifierType};
use gtk4::glib;
use gtk4::prelude::*;
use viewer_core::{Command, Edit};
use viewer_host::archiving::{CHOOSING_TITLE, chosen};

use super::pointer::{both_sides, on_page_one};
use super::saving::descendant;
use super::{a_window, a_window_confined, nothing_restricted, turn_until, written};

#[path = "../../../../../tools/conformance/test-support/keyed_on_no_id.rs"]
mod keyed_on_no_id;

/// The application note `doc/` ships, copied to a file of `name`'s own so that what is written
/// beside it is this test's alone.
fn the_application_note(name: &str) -> PathBuf {
    let note = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN001-BPC.pdf");
    written(
        name,
        &std::fs::read(note).expect("doc/ ships the application note"),
    )
}

/// The toplevel titled `title`, once it is up.
pub(super) fn put_up(title: &str) -> gtk4::Window {
    let began = Instant::now();
    let context = glib::MainContext::default();
    loop {
        context.iteration(false);
        if let Some(window) = gtk4::Window::list_toplevels()
            .into_iter()
            .filter_map(|widget| widget.downcast::<gtk4::Window>().ok())
            .find(|window| window.title().as_deref() == Some(title) && window.is_visible())
        {
            return window;
        }
        assert!(
            began.elapsed() < Duration::from_mins(1),
            "{title:?} was never put up"
        );
    }
}

/// The button labelled `label` in `dialogue`.
pub(super) fn button(dialogue: &gtk4::Window, label: &str) -> gtk4::Button {
    descendant::<gtk4::Button>(dialogue.upcast_ref(), &|button| {
        button.label().as_deref() == Some(label)
    })
    .unwrap_or_else(|| panic!("{label:?} is offered"))
}

/// Whether the window's last sentence begins with `start`.
fn said_starting(window: &super::ConfinedWindow, start: &str) -> bool {
    window
        .said
        .as_deref()
        .is_some_and(|said| said.starts_with(start))
}

/// **Shift+A with nothing chosen puts the in-process chooser, and its choice converts through the
/// worker** (ADR 5413): the worker's viewer grants Table 22's bit 11, the conversion runs in
/// `quorra-transform-worker` over this side's copy of the file, and the file is written beside the
/// document by this side. The choice is the window's for its life.
#[gtk4::test]
fn shift_a_chooses_and_the_grant_converts_beside_the_document() {
    crate::worker_programs::require(&crate::worker_programs::TRANSFORM);
    let document = the_application_note("archive-chosen");
    let target = chosen("2b:at-least-a-scan")
        .expect("a shipped profile")
        .target;
    let _ = std::fs::remove_file(viewer_host::archiving::beside(&document, target));
    let window = a_window(&document);
    super::filling::settled(&window);
    let strip = Rc::clone(&window.borrow().strip);
    assert!(strip.pressed(Key::A, ModifierType::SHIFT_MASK));
    let dialogue = put_up(CHOOSING_TITLE);
    // The chooser opens on the first target, ISO 19005-2's level B, and the first shipped profile.
    button(&dialogue, "Convert").emit_clicked();
    turn_until(&window, "said what the conversion wrote", |window| {
        said_starting(window, "converted to") || said_starting(window, "no ")
    });
    let held = strip.archive.borrow().clone().expect("the choice is kept");
    let beside = viewer_host::archiving::beside(&document, held.target);
    assert!(
        said_starting(&window.borrow(), "converted to"),
        "{:?}",
        window.borrow().said
    );
    let converted = std::fs::read(&beside).expect("the conversion was written beside");
    assert!(converted.starts_with(b"%PDF-"));
    assert_ne!(
        converted,
        std::fs::read(&document).expect("the document reads"),
        "a conversion, not the document"
    );
    let _ = std::fs::remove_file(beside);
}

/// A program that never greets, named as the transform worker: started as the conversion's worker,
/// it is a conversion still running whenever the test looks, which is what a stop is tested
/// against (`viewer_host`'s runner tests use the same one).
///
/// The shipped worker cannot stand in: it converts the application note in well under a second, so
/// a test that waits to see it running can miss the whole conversion between two turns of the
/// loop, and did on CI (ADR 5485).
fn a_worker_that_never_answers(test: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt as _;
    let directory =
        std::env::temp_dir().join(format!("viewer-gtk-confined-{}-{test}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a directory");
    let program = directory.join("quorra-transform-worker");
    std::fs::write(&program, "#!/bin/sh\nexec sleep 600\n").expect("the program");
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("executable");
    program
}

/// Whether `process` has ended: gone, or a zombie its parent has not reaped yet.
pub(super) fn ended(process: u32) -> bool {
    !std::fs::read_to_string(format!("/proc/{process}/stat")).is_ok_and(|stat| {
        stat.rsplit_once(')')
            .is_some_and(|(_, rest)| !rest.trim_start().starts_with('Z'))
    })
}

/// **The `--archive` word converts on Shift+A without asking, and Shift+Escape stops it with nothing
/// written** (ADRs 4442, 5413, 5485): the worker's viewer grants the conversion, it runs as a
/// process that is not this window's, and the stop ends that process. The conversion's worker never
/// answers, so it is running whenever the test looks: the stop is ordered after the start by
/// construction rather than by how fast the loop turns.
#[gtk4::test]
fn shift_escape_stops_the_conversion_and_nothing_is_written() {
    let document = the_application_note("archive-stopped");
    let asked = chosen("2b:at-least-a-scan").expect("a shipped profile");
    let beside = viewer_host::archiving::beside(&document, asked.target);
    let _ = std::fs::remove_file(&beside);
    let mut confining = nothing_restricted();
    confining.reader.archive = Some(asked);
    let window = a_window_confined(&document, None, confining);
    window.borrow_mut().converter =
        viewer_host::archiving::Converter::with_worker(a_worker_that_never_answers("stopped"));
    super::filling::settled(&window);
    let strip = Rc::clone(&window.borrow().strip);
    assert!(strip.pressed(Key::A, ModifierType::SHIFT_MASK));
    // The grant's start holds a worker that never ends by itself, so this state is not one the
    // loop can turn past.
    turn_until(&window, "started the conversion", |window| {
        window.converter.process_id().is_some()
    });
    let process = window
        .borrow()
        .converter
        .process_id()
        .expect("the conversion's worker is running");
    assert_ne!(process, std::process::id(), "not this process");
    assert!(strip.pressed(Key::Escape, ModifierType::SHIFT_MASK));
    turn_until(&window, "stopped the conversion", |window| {
        !window.converter.is_running()
    });
    assert!(
        said_starting(&window.borrow(), "stopped:"),
        "{:?}",
        window.borrow().said
    );
    assert!(
        window.borrow().worker.is_some(),
        "the stop ends the conversion, not the document's worker"
    );
    turn_until(&window, "ended the stopped worker", |_| ended(process));
    assert!(!beside.exists(), "a stopped conversion writes nothing");
}

/// **A save the worker's viewer refuses puts the in-process chooser, and the copy it writes is
/// written beside the document by this side** (ADRs 4219, 5414): a note drawn on a file keyed on
/// no `/ID` cannot take §7.5.6's update, `Event::FreshCopyOffered` crosses, the chooser's default
/// answer sends `Command::SaveFreshCopy`, and `Event::FreshCopy`'s bytes are written as
/// `<stem>.fresh-copy.pdf`, opening with the password the document opened with and carrying the
/// note.
#[gtk4::test]
fn a_refused_save_offers_the_copy_and_this_side_writes_it() {
    let document = written("keyed-on-no-id", &keyed_on_no_id::document());
    let copy = document.with_extension("fresh-copy.pdf");
    let _ = std::fs::remove_file(&copy);
    let (window, viewer) = both_sides(&document);
    window.borrow_mut().dispatch(Command::Edit(Edit::FreeText {
        from: on_page_one(&viewer, (100.0, 600.0)),
        to: on_page_one(&viewer, (300.0, 500.0)),
        colour: [0.0; 3],
    }));
    turn_until(&window, "heard the note make an edit", |window| {
        window.edits.unsaved()
    });
    let strip = Rc::clone(&window.borrow().strip);
    assert!(strip.pressed(Key::s, ModifierType::CONTROL_MASK));
    let chooser = put_up("This file cannot take an update");
    descendant::<gtk4::Button>(chooser.upcast_ref(), &|button| {
        button.has_css_class("suggested-action")
    })
    .expect("the copy under the document's own handler is the default")
    .emit_clicked();
    turn_until(&window, "wrote the copy beside the document", |_| {
        copy.exists()
    });
    let bytes = std::fs::read(&copy).expect("the copy reads");
    let opened = pdf_syntax::Document::open_with_password(bytes, pdf_syntax::Limits::DEFAULT, "")
        .expect("the copy opens with the password the document opened with");
    assert!(
        opened.trailer().get("Encrypt").is_some(),
        "the copy is encrypted"
    );
    assert!(
        std::fs::read(&copy)
            .expect("the copy reads")
            .windows(b"/FreeText".len())
            .any(|name| name == b"/FreeText"),
        "the copy carries the note"
    );
    let _ = std::fs::remove_file(copy);
}

/// **A worker's update that does not begin with the document's own bytes is not written** (review
/// 2385's W01, ADR 5415): §7.5.6 makes every update extend the file, and the worker's answer is
/// checked against the file on disk before anything lands beside it.
#[gtk4::test]
fn an_update_that_does_not_extend_the_document_is_not_written() {
    let document = written("forged-update", &super::a_text_document(&["a line"]));
    let edited = document.with_extension("edited.pdf");
    let _ = std::fs::remove_file(&edited);
    let window = a_window(&document);
    window.borrow_mut().saved(
        (crate::confined::DOCUMENT, viewer_core::SaveNumber::new(1)),
        b"%PDF-1.7\nnot the document's bytes\n",
    );
    assert!(!edited.exists(), "nothing was written");
    assert!(
        window
            .borrow()
            .said
            .as_deref()
            .is_some_and(|said| said.ends_with("nothing was written")),
        "{:?}",
        window.borrow().said
    );
}

/// **A target chosen for one file converts no other** (review 3359's C06): Shift+A puts the chooser up, a
/// link's file takes this tab, and Convert is pressed. The choice is kept, since it is the window's; the
/// file shown now was not what it was made for.
#[gtk4::test]
fn a_target_chosen_over_another_document_converts_nothing() {
    let document = the_application_note("archive-another");
    let window = a_window(&document);
    super::filling::settled(&window);
    let strip = Rc::clone(&window.borrow().strip);
    assert!(strip.pressed(Key::A, ModifierType::SHIFT_MASK));
    let dialogue = put_up(CHOOSING_TITLE);
    let _ = window
        .borrow_mut()
        .kept
        .opened(viewer_host::kept_edits::Shown::Another);
    button(&dialogue, "Convert").emit_clicked();
    turn_until(&window, "said for which file it was chosen", |window| {
        said_starting(window, viewer_host::archiving::CHOSEN_FOR_ANOTHER)
    });
    assert!(
        !window
            .borrow()
            .held
            .iter()
            .any(|command| matches!(command, Command::Archive(_))),
        "nothing waits to be sent either"
    );
    assert!(strip.archive.borrow().is_some(), "the choice is kept");
    let _ = std::fs::remove_file(&document);
}
