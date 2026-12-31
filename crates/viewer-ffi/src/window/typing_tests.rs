//! The language question through the C ABI's window (`doc/questions/A2092`, ADR 5125): the first
//! save that would state the language the person types in owes the caller a `TYPING_LANGUAGE`
//! record, once, offering the platform's reading; `quorra_window_typing_language`'s answers — a tag,
//! the empty text, null — reach it through the seam that entry point calls, and the C program
//! calls the entry point itself. The reader's word skips the question.

use std::time::{Duration, Instant};

use viewer_host::native_window::NativeWindow as _;
use viewer_host::typing::Typing;

use super::{OwedKind, Window};

#[path = "../../../../tools/conformance/test-support/typed_note.rs"]
mod typed_note;
#[path = "../../../../tools/conformance/test-support/typing_question.rs"]
mod typing_question;

/// A window over a fresh copy of the claiming document, a note typed into it.
fn typed_into(test: &str) -> (Window, crate::scratch_dir::ScratchFile) {
    let document = typing_question::claiming_document(test, &typed_note::part_1_file(""));
    let mut window =
        Window::open(&document, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(400, 400, 1.0).expect("resize");
    let began = Instant::now();
    while window.state.anticipated.is_some() && began.elapsed() < Duration::from_mins(2) {
        window.tick();
        std::thread::sleep(Duration::from_millis(5));
    }
    typing_question::type_a_note(&mut window, "Ein Hinweis");
    assert!(typing_question::dirty(&window), "the note is unsaved");
    let _ = window.take_owed();
    (window, document)
}

/// The lines of every `TYPING_LANGUAGE` record the window owes now.
fn asked(window: &mut Window) -> Vec<Vec<String>> {
    let owed = window.take_owed();
    (0..owed.len())
        .filter(|&index| owed.kind(index) == Some(OwedKind::TypingLanguage))
        .filter_map(|index| owed.text(index).ok().map(str::to_owned))
        .map(|text| text.split('\n').map(str::to_owned).collect())
        .collect()
}

/// The answer `quorra_window_typing_language` gives, through the seam it calls: `None` is its null.
fn answer(window: &mut Window, answer: Option<&str>) {
    match answer {
        Some(answer) => window.typing_language_answered(answer),
        None => window.typing_language_withdrawn(),
    }
}

/// The first stating save owes one record holding the title, the question and the platform's
/// reading; a tag of the wrong shape is owed again with the reason; the tag answered is what the
/// held save states, and a second save states it and owes nothing.
#[test]
fn the_first_stating_save_asks_once_and_a_second_does_not() {
    let (mut window, document) = typed_into("ffi-once");
    window.dispatch(viewer_core::Command::Save);
    let records = asked(&mut window);
    assert_eq!(records.len(), 1, "one question");
    assert_eq!(records[0][0], viewer_host::typing::QUESTION_TITLE);
    assert_eq!(
        records[0][2],
        viewer_host::typing::platform().map_or_default(|tag| tag.as_str().to_owned()),
        "the platform's reading is offered"
    );
    // The first time gives no reason, so a starting text left empty is the host's cue to offer
    // its own platform's reading, Windows' keyboard layout (ADR 5181).
    assert_eq!(records[0][3], "", "no reason the first time");
    assert!(
        typing_question::updates(&document).is_empty(),
        "the save is held"
    );
    answer(&mut window, Some("de AT"));
    let records = asked(&mut window);
    assert_eq!(records.len(), 1, "asked again");
    assert_eq!(records[0][2], "de AT");
    assert!(records[0][3].contains("de AT"), "{:?}", records[0]);
    answer(&mut window, Some("de-AT"));
    let written = typing_question::updates(&document);
    assert_eq!(written.len(), 1, "the held save is made");
    assert!(typed_note::states_lang(&written[0], "de-AT"));

    typing_question::type_a_note(&mut window, "Noch einer");
    let _ = window.take_owed();
    window.dispatch(viewer_core::Command::Save);
    assert!(asked(&mut window).is_empty(), "a second save does not ask");
    let written = typing_question::updates(&document);
    assert_eq!(written.len(), 2);
    assert!(typed_note::states_lang(&written[1], "de-AT"));
}

/// The empty answer states nothing and is remembered; the reader's word skips the question; null
/// withdraws it, nothing is saved, and the next save asks again.
#[test]
fn none_the_word_and_a_closed_question() {
    let (mut window, document) = typed_into("ffi-none");
    window.dispatch(viewer_core::Command::Save);
    assert_eq!(asked(&mut window).len(), 1);
    answer(&mut window, Some(""));
    let written = typing_question::updates(&document);
    assert_eq!(written.len(), 1, "the held save is made");
    assert!(
        !typed_note::holds(&written[0], b"/Lang"),
        "no language is stated"
    );
    assert_eq!(*window.state.preferences.typing_mut(), Typing::Stated(None));

    let (mut window, document) = typed_into("ffi-word");
    window.state.preferences = viewer_host::Preferences::stated(&viewer_host::ReaderWords {
        typing_language: Typing::word("en-GB").expect("a tag"),
        ..viewer_host::ReaderWords::default()
    });
    window.dispatch(viewer_core::Command::Save);
    assert!(asked(&mut window).is_empty(), "the word skips the question");
    let written = typing_question::updates(&document);
    assert_eq!(written.len(), 1);
    assert!(typed_note::states_lang(&written[0], "en-GB"));

    let (mut window, document) = typed_into("ffi-closed");
    window.dispatch(viewer_core::Command::Save);
    assert_eq!(asked(&mut window).len(), 1);
    answer(&mut window, None);
    assert!(
        typing_question::updates(&document).is_empty(),
        "nothing is saved"
    );
    assert!(typing_question::dirty(&window));
    window.dispatch(viewer_core::Command::Save);
    assert_eq!(asked(&mut window).len(), 1, "the next save asks again");
}

/// **The save that waited for the language saves the document it was asked for** (ADR 9993): with
/// another tab brought to the front while the question was up, that one is not saved instead.
#[test]
fn the_answer_saves_no_other_document() {
    let (mut window, first) = typed_into("ffi-two");
    let second = typing_question::claiming_document("ffi-two-other", &typed_note::part_1_file(""));
    window
        .state
        .arrivals
        .wait(viewer_host::Named::file(second.to_path_buf()), true);
    window.open_the_next();
    window.settle();
    assert_eq!(window.state.documents.len(), 2, "control: two documents");
    window.choose_document(1).expect("the second tab");
    window.settle();
    typing_question::type_a_note(&mut window, "Ein anderer Hinweis");
    window.choose_document(0).expect("the first tab");
    window.settle();
    window.dispatch(viewer_core::Command::Save);
    assert_eq!(asked(&mut window).len(), 1);
    window.choose_document(1).expect("the second tab");
    window.settle();
    answer(&mut window, Some("de-AT"));
    assert!(
        typing_question::updates(&second).is_empty(),
        "nobody asked to save this one"
    );
    assert!(
        typing_question::updates(&first).is_empty(),
        "nor is the first saved from behind"
    );
    assert!(
        window.status().starts_with("not saved"),
        "{}",
        window.status()
    );
    window.choose_document(0).expect("the first tab");
    window.settle();
    window.dispatch(viewer_core::Command::Save);
    let written = typing_question::updates(&first);
    assert_eq!(written.len(), 1, "saved where it was asked for again");
    assert!(typed_note::states_lang(&written[0], "de-AT"));
}
