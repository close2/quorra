//! The GTK window's half of a search: one step on the idle queue at a time, asked of the document
//! that is in front when it runs (ADR 9765). Built on a display, under `Xvfb` in the gates.

use crate::scratch_dir::ScratchFile;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gtk4::glib;
use gtk4::prelude::*;
use viewer_core::{Answer, Query};
use viewer_host::native_window::NativeWindow as _;

use super::Host;
use super::chrome_tests::{a_window_on, a_window_opening, turn_until};
use super::print_losses_tests::written;

/// A document of `pages` empty pages on the disk.
fn a_document(name: &str, pages: usize) -> ScratchFile {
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
    let path = ScratchFile::new("viewer-gtk-search", &format!("{name}.pdf"));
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
            .wait(viewer_host::Named::file(short.to_path_buf()), true);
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

/// One key of a person's typing where the keyboard is in `entry`: a character takes the place of what is
/// marked.
fn typed_into(entry: &impl IsA<gtk4::Editable>, text: &str) {
    let inside = entry.delegate().expect("an entry holds a text");
    assert!(
        inside.is_focus() && inside.is_mapped(),
        "the keyboard is in the entry for {text:?}"
    );
    inside.delete_selection();
    inside.emit_by_name::<()>("insert-at-cursor", &[&text]);
}

/// A chord of the window's.
fn chord(host: &Rc<RefCell<Host>>, key: gtk4::gdk::Key) {
    let held = viewer_host::Modifiers {
        ctrl: true,
        ..viewer_host::Modifiers::NONE
    };
    host.borrow_mut().key(key, held);
}

/// Every key of a word typed at once after Ctrl and F is in the find bar, also where the window turns
/// between two of them, and Enter looks for the whole word; Ctrl and F again comes back to the bar from
/// the page and the next word takes the place of the last (ADR 11457).
#[gtk4::test]
fn a_word_typed_at_once_after_the_key_is_looked_for_whole() {
    let document = a_document("at-once", 2);
    let host = a_window_on(&document);
    let (entry, page) = {
        let host = host.borrow();
        (host.ui.find_entry.clone(), host.ui.page_area.clone())
    };
    for word in ["quince", "medlar"] {
        chord(&host, gtk4::gdk::Key::f);
        typed_into(&entry, &word[..1]);
        settle();
        typed_into(&entry, &word[1..]);
        entry.emit_by_name::<()>("activate", &[]);
        assert_eq!(entry.text(), word);
        assert_eq!(host.borrow().state.needle, word, "Enter reads the bar");
        assert!(page.grab_focus(), "the person goes back to the page");
        settle();
    }
}

/// A find bar that is closed takes no row of the window, before it was open and after.
#[gtk4::test]
fn a_closed_find_bar_takes_no_room() {
    let (bar, ..) = super::find::find_bar();
    let window = gtk4::Window::builder().child(&bar).build();
    window.present();
    let tall = || bar.measure(gtk4::Orientation::Vertical, -1).1;
    settle();
    assert_eq!(tall(), 0, "closed from the start");
    bar.set_search_mode(true);
    settle();
    assert!(tall() > 0, "open");
    bar.set_search_mode(false);
    settle();
    assert_eq!(tall(), 0, "closed again");
    window.destroy();
}

/// Both digits of a page typed at once are in the page's field (ADR 11457).
#[gtk4::test]
fn a_page_typed_at_once_after_the_key_is_whole() {
    let document = a_document("digits", 2);
    let host = a_window_on(&document);
    turn_until(&host, "put up its first frame", |host| host.state.presented);
    settle();
    let entry = host
        .borrow()
        .ui
        .tools
        .page_entry()
        .expect("the page's entry");
    chord(&host, gtk4::gdk::Key::l);
    typed_into(&entry, "1");
    settle();
    typed_into(&entry, "2");
    assert_eq!(entry.text(), "12");
}

/// The words of three pages: four places a careless search finds, three whole words, two of them written
/// as they are looked for.
fn a_document_of_words(name: &str) -> ScratchFile {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [4 0 R 6 0 R 8 0 R] /Count 3 >>".to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    for words in ["(needle Needle needles)", "()", "(a needle)"] {
        let line = format!("BT /F 10 Tf 20 100 Td {words} Tj ET");
        let content = objects.len().saturating_add(2);
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Contents {content} 0 R \
             /Resources << /Font << /F 3 0 R >> >> >>"
        ));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{line}\nendstream",
            line.len()
        ));
    }
    let objects: Vec<&str> = objects.iter().map(String::as_str).collect();
    let path = ScratchFile::new("viewer-gtk-search", &format!("{name}.pdf"));
    std::fs::write(&path, written(&objects)).expect("the temporary directory takes a document");
    path
}

/// The number beside the words, the switches and the list are of the same finds, and an arrow in the list
/// takes the page along (ADRs 11479 to 11481).
#[gtk4::test]
fn the_switches_the_number_and_the_list_are_of_the_same_finds() {
    let document = a_document_of_words("finds");
    let host = a_window_on(&document);
    turn_until(&host, "put up its first frame", |host| host.state.presented);
    chord(&host, gtk4::gdk::Key::f);
    let beside = host.borrow().ui.find_beside.clone();
    let entry = host.borrow().ui.find_entry.clone();
    entry.set_text("needle");
    entry.emit_by_name::<()>("activate", &[]);
    let says = |what: &'static str| {
        turn_until(&host, what, |host| host.ui.find_beside.count.text() == what);
    };
    says("1 of 4");
    beside.whole_words.set_active(true);
    says("1 of 3");
    beside.same_capitals.set_active(true);
    says("1 of 2");
    beside.list.emit_clicked();
    turn_until(&host, "showed the list", |host| {
        host.finds
            .as_ref()
            .is_some_and(|panel| panel.has_the_keyboard_on(1))
    });
    host.borrow_mut().step_in_the_finds(1);
    says("2 of 2");
    turn_until(&host, "went on", |host| {
        host.finds
            .as_ref()
            .is_some_and(|panel| panel.has_the_keyboard_on(3))
    });
    let Answer::View(view) = host.borrow().state.viewer.query(Query::View) else {
        panic!("a document is in front");
    };
    assert_eq!(view.page, 2, "the page went with the keyboard");
    host.borrow().ui.find.set_search_mode(false);
    says("");
    assert_eq!(host.borrow().state.showing.finds.rows(), []);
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

/// **A page turned while the document is still being opened is turned once it is there** (ADR 11574). The
/// document is taken in with the window's first size, so the key comes before it at any speed.
#[gtk4::test]
fn a_page_turned_before_the_document_is_there_is_turned() {
    let document = a_document("turned-early", 3);
    let host = a_window_opening(&document);
    host.borrow_mut()
        .key(gtk4::gdk::Key::Page_Down, viewer_host::Modifiers::NONE);
    host.borrow_mut().resized(400, 400);
    turn_until(&host, "turned to the second page", |host| {
        matches!(
            host.state.viewer.query(Query::CurrentPage),
            Answer::Page { index: 1, .. }
        )
    });
}
