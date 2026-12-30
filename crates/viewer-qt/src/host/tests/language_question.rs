//! The language question in the Qt window (`doc/questions/A2092`, ADR 5125): the first save that
//! would state the language the person types in asks C++ for the question, once, offering the
//! platform's reading; the reader's word skips it; "State none" states nothing; a question closed
//! saves nothing and the next save asks.

use viewer_host::typing::Typing;

use super::super::Host;
use super::opened;

#[path = "../../../../../tools/conformance/test-support/typed_note.rs"]
mod typed_note;
#[path = "../../../../../tools/conformance/test-support/typing_question.rs"]
mod typing_question;

/// A host over a fresh copy of the claiming document, a note typed into it.
fn typed_into(test: &str) -> (Host, crate::scratch_dir::ScratchFile) {
    let document = typing_question::claiming_document(test, &typed_note::part_1_file(""));
    let mut host = opened(&document);
    typing_question::type_a_note(&mut host, "Ein Hinweis");
    assert!(typing_question::dirty(&host), "the note is unsaved");
    host.take_update();
    (host, document)
}

/// The first stating save asks C++ for the question with the platform's reading in its entry; a
/// tag of the wrong shape asks again with the reason; the tag answered is what the held save
/// states, and a second save states it without asking.
#[test]
fn the_first_stating_save_asks_once_and_a_second_does_not() {
    let (mut host, document) = typed_into("qt-once");
    host.dispatch(viewer_core::Command::Save);
    assert!(
        host.take_update().typing_language,
        "the question is asked for"
    );
    assert_eq!(
        host.typing_offered(),
        viewer_host::typing::platform().map_or_default(|tag| tag.as_str().to_owned())
    );
    assert!(
        host.typing_question_words()
            .starts_with(viewer_host::typing::QUESTION_TITLE)
    );
    assert!(
        typing_question::updates(&document).is_empty(),
        "the save is held"
    );
    host.typing_language_answered("de AT");
    assert!(host.take_update().typing_language, "asked again");
    assert_eq!(host.typing_offered(), "de AT");
    assert!(
        host.typing_refused().contains("de AT"),
        "{}",
        host.typing_refused()
    );
    host.typing_language_answered("de-AT");
    let written = typing_question::updates(&document);
    assert_eq!(written.len(), 1, "the held save is made");
    assert!(typed_note::states_lang(&written[0], "de-AT"));

    typing_question::type_a_note(&mut host, "Noch einer");
    host.take_update();
    host.dispatch(viewer_core::Command::Save);
    assert!(
        !host.take_update().typing_language,
        "a second save does not ask"
    );
    let written = typing_question::updates(&document);
    assert_eq!(written.len(), 2);
    assert!(typed_note::states_lang(&written[1], "de-AT"));
}

/// "State none" states nothing and is remembered; the reader's word skips the question; a
/// question closed saves nothing and the next save asks again.
#[test]
fn none_the_word_and_a_closed_question() {
    let (mut host, document) = typed_into("qt-none");
    host.dispatch(viewer_core::Command::Save);
    assert!(host.take_update().typing_language);
    host.typing_language_answered("");
    let written = typing_question::updates(&document);
    assert_eq!(written.len(), 1, "the held save is made");
    assert!(
        !typed_note::holds(&written[0], b"/Lang"),
        "no language is stated"
    );
    assert_eq!(*host.state.preferences.typing_mut(), Typing::Stated(None));

    let (mut host, document) = typed_into("qt-word");
    host.state.preferences = viewer_host::Preferences::stated(&viewer_host::ReaderWords {
        typing_language: Typing::word("en-GB").expect("a tag"),
        ..viewer_host::ReaderWords::default()
    });
    host.dispatch(viewer_core::Command::Save);
    assert!(
        !host.take_update().typing_language,
        "the word skips the question"
    );
    let written = typing_question::updates(&document);
    assert_eq!(written.len(), 1);
    assert!(typed_note::states_lang(&written[0], "en-GB"));

    let (mut host, document) = typed_into("qt-closed");
    host.dispatch(viewer_core::Command::Save);
    assert!(host.take_update().typing_language);
    host.typing_language_withdrawn();
    assert!(
        typing_question::updates(&document).is_empty(),
        "nothing is saved"
    );
    assert!(typing_question::dirty(&host));
    host.dispatch(viewer_core::Command::Save);
    assert!(
        host.take_update().typing_language,
        "the next save asks again"
    );
}
