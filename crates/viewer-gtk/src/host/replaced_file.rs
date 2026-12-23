//! A yes to a file that has left its tab runs nothing in the file that took its place (ADR 9837),
//! at the GTK window, which gives each question a dialogue of its own: the first file's stays up,
//! its words still true of what was asked, beside the second file's.
//!
//! The window is the one `trusted_lists_shift_t` builds: [`Host::open`] on an application that is
//! registered and never run, its questions read from the dialogues' labels and answered by their
//! buttons.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk4::glib;
use gtk4::prelude::*;
use pdf_model::view::WidgetAppearances;
use viewer_host::policy::{Level, Policy, Words};
use viewer_host::trace::Trace;

use super::{Host, Opening};

#[path = "../../../../tools/conformance/test-support/runs_and_replaces.rs"]
mod runs_and_replaces;

/// Every widget under `widget`, depth first.
fn descendants(widget: &gtk4::Widget) -> Vec<gtk4::Widget> {
    let mut found = Vec::new();
    let mut child = widget.first_child();
    while let Some(here) = child {
        child = here.next_sibling();
        found.extend(descendants(&here));
        found.push(here);
    }
    found
}

/// The dialogue over `host`'s window whose words hold `words`, if one is up.
fn the_question(host: &Rc<RefCell<Host>>, words: &str) -> Option<gtk4::Window> {
    let window = host.borrow().ui.window.clone();
    gtk4::Window::list_toplevels()
        .into_iter()
        .filter_map(|toplevel| toplevel.downcast::<gtk4::Window>().ok())
        .filter(|toplevel| {
            toplevel.is_visible()
                && toplevel
                    .transient_for()
                    .is_some_and(|over| &over == window.upcast_ref::<gtk4::Window>())
        })
        .find(|toplevel| {
            descendants(toplevel.upcast_ref())
                .into_iter()
                .filter_map(|widget| widget.downcast::<gtk4::Label>().ok())
                .any(|label| label.text().contains(words))
        })
}

/// [`the_question`], waited for at the window's own loop.
fn put_up(host: &Rc<RefCell<Host>>, words: &str) -> gtk4::Window {
    let began = Instant::now();
    let context = glib::MainContext::default();
    loop {
        if let Some(question) = the_question(host, words) {
            return question;
        }
        assert!(
            began.elapsed() < Duration::from_mins(2),
            "no question says {words:?}"
        );
        if !context.iteration(false) {
            std::thread::sleep(viewer_host::loading::TICK);
        }
    }
}

/// The dialogue's yes, pressed as a click presses it.
fn say_yes(dialogue: &gtk4::Window) {
    descendants(dialogue.upcast_ref())
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk4::Button>().ok())
        .find(|button| button.label().as_deref() == Some(viewer_host::restriction::GO_AHEAD))
        .expect("the question has a yes")
        .emit_clicked();
}

/// The first file's open action asks to run its script and to open the second in its place. The
/// second replaces it, and a yes to the first file's question, still up, is said to reach nothing;
/// the second file's own stays up to be answered.
#[gtk4::test]
fn a_yes_to_a_file_that_was_replaced_is_not_one_to_the_file_in_its_place() {
    let directory = std::env::temp_dir().join(format!("gtk-replaced-{}", std::process::id()));
    let path = runs_and_replaces::written(&directory);
    let mut words = Words::default();
    for policy in [Policy::Scripts, Policy::RemoteDocuments] {
        words.set(policy, Level::Ask).expect("a level it has");
    }
    let opening = Opening::start(
        &path,
        None,
        WidgetAppearances::Delegated,
        words.settings(),
        words.reader().clone(),
    )
    .expect("the document is on disk");
    let app = super::test_application::registered();
    let host = Host::open(&app, opening, Trace::off(Instant::now()));
    host.borrow_mut().resized(400, 400);

    let jump = put_up(&host, "b.pdf");
    let first = put_up(&host, runs_and_replaces::FIRST);
    say_yes(&jump);
    let second = put_up(&host, runs_and_replaces::SECOND);

    let status = || host.borrow().ui.status.text().to_string();
    say_yes(&first);
    assert_eq!(status(), viewer_host::asker::ASKER_GONE);
    assert!(
        the_question(&host, runs_and_replaces::SECOND).is_some(),
        "the second file's question still waits"
    );
    say_yes(&second);
    assert_eq!(status(), viewer_host::scripts_answered(true));
    std::fs::remove_dir_all(&directory).expect("the fixture is removed");
}
