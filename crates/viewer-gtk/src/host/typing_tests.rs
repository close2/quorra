//! The language question in the GTK window (`doc/questions/A2092`, ADR 5125): the first save that
//! would state the language the person types in puts it, once, offering the platform's reading;
//! the reader's word skips it; "State none" states nothing and the document's claim is taken as
//! the empty word takes it (ADR 4957); a dialogue closed saves nothing and the next save asks.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk4::glib;
use gtk4::prelude::*;
use viewer_host::typing::{QUESTION_TITLE, STATE_IT, STATE_NONE, Typing};

use super::Host;
use super::chrome_tests::{a_window_on, click, descendant, dialogue};

#[path = "../../../../tools/conformance/test-support/typed_note.rs"]
pub(crate) mod typed_note;
#[path = "../../../../tools/conformance/test-support/typing_question.rs"]
pub(crate) mod typing_question;

/// A window over a fresh copy of the claiming document, a note typed into it.
fn typed_into(test: &str) -> (Rc<RefCell<Host>>, crate::scratch_dir::ScratchFile) {
    let document = typing_question::claiming_document(test, &typed_note::part_1_file(""));
    let host = a_window_on(&document);
    typing_question::type_a_note(&mut *host.borrow_mut(), "Ein Hinweis");
    assert!(
        typing_question::dirty(&*host.borrow()),
        "the note is unsaved"
    );
    (host, document)
}

/// Whether the question is up now, after the loop has had a moment to show one.
fn asking_now() -> bool {
    let began = Instant::now();
    let context = glib::MainContext::default();
    while began.elapsed() < Duration::from_millis(200) {
        context.iteration(false);
    }
    gtk4::Window::list_toplevels()
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk4::Window>().ok())
        .any(|window| window.title().as_deref() == Some(QUESTION_TITLE) && window.is_visible())
}

/// The first stating save puts the question with the platform's reading in its entry; a tag of
/// the wrong shape puts it again with the reason; the tag answered is what the save states and
/// what a second save states without asking.
#[gtk4::test]
fn the_first_stating_save_asks_once_and_a_second_does_not() {
    let (host, document) = typed_into("gtk-once");
    host.borrow_mut().dispatch(viewer_core::Command::Save);
    let asked = dialogue(&host, QUESTION_TITLE);
    let entry = descendant::<gtk4::Entry>(asked.upcast_ref(), &|_| true).expect("an entry");
    assert_eq!(
        entry.text().as_str(),
        viewer_host::typing::platform().map_or("", |tag| tag.as_str()),
        "the platform's reading is offered"
    );
    assert!(
        typing_question::updates(&document).is_empty(),
        "the save is held"
    );
    entry.set_text("de AT");
    click(&asked, STATE_IT);
    let again = dialogue(&host, QUESTION_TITLE);
    let entry = descendant::<gtk4::Entry>(again.upcast_ref(), &|entry| entry.text() == "de AT")
        .expect("the refused answer is held in the entry");
    entry.set_text("de-AT");
    click(&again, STATE_IT);
    let written = typing_question::updates(&document);
    assert_eq!(written.len(), 1, "the held save is made");
    assert!(typed_note::states_lang(&written[0], "de-AT"));
    assert!(!typing_question::dirty(&*host.borrow()));

    typing_question::type_a_note(&mut *host.borrow_mut(), "Noch einer");
    host.borrow_mut().dispatch(viewer_core::Command::Save);
    assert!(!asking_now(), "a second save does not ask");
    let written = typing_question::updates(&document);
    assert_eq!(written.len(), 2);
    assert!(typed_note::states_lang(&written[1], "de-AT"));
}

/// "State none" states nothing and is remembered as the answer; the save is made without a
/// language, as the empty word makes it (ADR 4957).
#[gtk4::test]
fn state_none_states_nothing_and_is_not_asked_again() {
    let (host, document) = typed_into("gtk-none");
    host.borrow_mut().dispatch(viewer_core::Command::Save);
    click(&dialogue(&host, QUESTION_TITLE), STATE_NONE);
    let written = typing_question::updates(&document);
    assert_eq!(written.len(), 1, "the held save is made");
    assert!(
        !typed_note::holds(&written[0], b"/Lang"),
        "no language is stated"
    );
    assert_eq!(
        *host.borrow_mut().state.preferences.typing_mut(),
        Typing::Stated(None)
    );
    typing_question::type_a_note(&mut *host.borrow_mut(), "Noch einer");
    host.borrow_mut().dispatch(viewer_core::Command::Save);
    assert!(!asking_now(), "none was the answer");
    assert_eq!(typing_question::updates(&document).len(), 2);
}

/// The reader's word skips the question; a dialogue closed saves nothing and the next save asks
/// again.
#[gtk4::test]
fn the_word_skips_the_question_and_a_closed_one_is_asked_again() {
    let (host, document) = typed_into("gtk-word");
    host.borrow_mut().state.preferences =
        viewer_host::Preferences::stated(&viewer_host::ReaderWords {
            typing_language: Typing::word("en-GB").expect("a tag"),
            ..viewer_host::ReaderWords::default()
        });
    host.borrow_mut().dispatch(viewer_core::Command::Save);
    assert!(!asking_now(), "the word skips the question");
    let written = typing_question::updates(&document);
    assert_eq!(written.len(), 1);
    assert!(typed_note::states_lang(&written[0], "en-GB"));

    let (host, document) = typed_into("gtk-closed");
    host.borrow_mut().dispatch(viewer_core::Command::Save);
    dialogue(&host, QUESTION_TITLE).close();
    assert!(
        typing_question::updates(&document).is_empty(),
        "nothing is saved"
    );
    assert!(typing_question::dirty(&*host.borrow()));
    host.borrow_mut().dispatch(viewer_core::Command::Save);
    assert!(asking_now(), "the next save asks again");
}

/// Review 2470's V01 (ADR 8415): a save the window could not write — its directory not writable —
/// leaves the unsaved mark on, because the mark comes off only at `Command::Written`; the same
/// save into a writable directory takes it off.
#[cfg(unix)]
#[gtk4::test]
fn a_save_the_window_could_not_write_leaves_the_unsaved_mark_on() {
    use std::os::unix::fs::PermissionsExt as _;
    let (host, document) = typed_into("gtk-unwritable");
    host.borrow_mut().state.preferences =
        viewer_host::Preferences::stated(&viewer_host::ReaderWords {
            typing_language: Typing::word("en-GB").expect("a tag"),
            ..viewer_host::ReaderWords::default()
        });
    let directory = document
        .parent()
        .expect("a document in a directory")
        .to_path_buf();
    std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o555))
        .expect("the directory made read-only");
    host.borrow_mut().dispatch(viewer_core::Command::Save);
    let unwritten = typing_question::dirty(&*host.borrow());
    std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o755))
        .expect("the directory made writable again");
    assert!(
        typing_question::updates(&document).is_empty(),
        "nothing was written"
    );
    assert!(unwritten, "a save not written leaves the mark on");
    host.borrow_mut().dispatch(viewer_core::Command::Save);
    assert_eq!(typing_question::updates(&document).len(), 1);
    assert!(
        !typing_question::dirty(&*host.borrow()),
        "a save written takes the mark off"
    );
}

#[path = "../../../../tools/conformance/test-support/left_unsaved.rs"]
mod left_unsaved;

/// **A save asks once where it goes, and what is changed behind it is there in the next window**
/// (ADRs 11288, 10983).
#[gtk4::test]
fn a_save_asks_where_and_what_was_not_saved_is_put_back() {
    let (directory, document) = left_unsaved::a_form("gtk");
    left_unsaved::saves_and_ends(
        &mut *a_window_on(&document).borrow_mut(),
        &directory,
        crate::CODEC,
    );
    left_unsaved::puts_them_back(
        &mut *a_window_on(&document).borrow_mut(),
        &directory,
        crate::CODEC,
    );
    let _ = std::fs::remove_dir_all(&directory);
}
