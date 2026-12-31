//! The GTK window's half of a search: one step on the idle queue at a time, asked of the document
//! that is in front when it runs (ADR 9765). Built on a display, under `Xvfb` in the gates.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use gtk4::glib;
use gtk4::prelude::*;
use viewer_host::native_window::NativeWindow as _;

use super::Host;
use super::chrome_tests::{a_window_on, turn_until};
use super::print_losses_tests::written;

/// A document of `pages` empty pages on the disk.
fn a_document(name: &str, pages: usize) -> PathBuf {
    let kids: Vec<String> = (0..pages)
        .map(|page| format!("{} 0 R", page.saturating_add(3)))
        .collect();
    let kids = kids.join(" ");
    let tree = format!("<< /Type /Pages /Count {pages} /Kids [{kids}] >>");
    let mut objects = vec!["<< /Type /Catalog /Pages 2 0 R >>", tree.as_str()];
    objects.extend(std::iter::repeat_n(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] >>",
        pages,
    ));
    let path = std::env::temp_dir().join(format!(
        "viewer-gtk-search-{}-{name}.pdf",
        std::process::id()
    ));
    std::fs::write(&path, written(&objects)).expect("the temporary directory takes a document");
    path
}

/// A window with a long document in front, searched for a word it does not hold, and a short one
/// behind it.
fn searching(name: &str) -> Rc<RefCell<Host>> {
    let long = a_document(&format!("{name}-long"), 40);
    let short = a_document(&format!("{name}-short"), 1);
    let host = a_window_on(&long);
    {
        let mut host = host.borrow_mut();
        host.state
            .arrivals
            .wait(viewer_host::Named::file(short.clone()), true);
        host.open_the_next();
    }
    turn_until(&host, "opened the second behind", |host| {
        host.state.documents.len() == 2 && host.state.turning.is_none()
    });
    for path in [long, short] {
        let _ = std::fs::remove_file(path);
    }
    host.borrow_mut().state.needle = "word".to_owned();
    host.borrow_mut().find(false);
    assert!(host.borrow().state.showing.search.runs(), "pages are left");
    assert!(host.borrow().search_posted.get(), "and a step is posted");
    host
}

/// Runs what GTK's loop has to run now, and what follows from it for a moment.
fn settle() {
    let context = glib::MainContext::default();
    for _ in 0..200 {
        if !context.iteration(false) {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

/// A search asked for steps by many updates at once takes them one at a time and comes to its end.
#[gtk4::test]
fn a_search_posts_one_step_at_a_time_and_ends() {
    let host = searching("ends");
    for _ in 0..20 {
        host.borrow_mut().pump_search();
    }
    turn_until(&host, "read every page", |host| {
        !host.state.showing.search.runs()
    });
    settle();
    assert!(!host.borrow().search_posted.get(), "nothing is posted");
}

/// The tab is closed with a step already posted for it: the step finds another document in front,
/// asks nothing of it, and posts no other.
#[gtk4::test]
fn a_tab_closed_with_its_step_posted_ends_the_search() {
    let host = searching("closed");
    host.borrow_mut().close_document();
    assert_eq!(host.borrow().state.documents.len(), 1);
    assert!(!host.borrow().state.showing.search.runs());
    settle();
    assert!(!host.borrow().search_posted.get(), "nothing is posted");
}

/// Enter right after the last letter looks for the whole word, although the bar has not said yet that the
/// letter was typed.
#[gtk4::test]
fn enter_looks_for_what_stands_in_the_bar() {
    let host = searching("typed");
    let entry = host.borrow().ui.find_entry.clone();
    entry.set_text("words");
    assert_eq!(host.borrow().state.needle, "word", "not told yet");
    entry.emit_activate();
    settle();
    assert_eq!(host.borrow().state.needle, "words");
}
