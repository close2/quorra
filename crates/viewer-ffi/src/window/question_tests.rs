//! Two questions one press raises are owed one after the other, and an answer is spent on the
//! question it names (ADR 9741).

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use viewer_core::{AlertButton, DocumentId, Event, PointerAction};
use viewer_host::PresentationPump;
use viewer_host::native_window::NativeWindow as _;

use super::{OwedKind, Window};
use crate::status::Status;

/// A page that is one link, whose ISO 32000-2 §12.6.2 `/Next` sends the form: §12.6.4.8's URI
/// action first and §12.7.6.2's submission after it, so one press reaches both.
fn document(path: &Path) {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /DA (/Helv 0 Tf 0 g) >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> \
         /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Link /Rect [0 40 200 200] /Border [0 0 0] \
         /A << /S /URI /URI (https://example.org/read) \
         /Next << /S /SubmitForm /F << /FS /URL /F (https://example.net/send) >> /Flags 4 >> >> >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (typed) /V (hello) /Rect [10 10 90 30] /F 4 >>",
    ];
    let mut pdf = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        writeln!(
            pdf,
            "{} 0 obj\n{object}\nendobj",
            index.checked_add(1).expect("five fixture objects")
        )
        .expect("write");
    }
    let start = pdf.len();
    pdf.push_str("xref\n0 6\n0000000000 65535 f \n");
    for offset in offsets {
        writeln!(pdf, "{offset:010} 00000 n ").expect("write");
    }
    write!(
        pdf,
        "trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
    )
    .expect("write");
    std::fs::write(path, pdf).expect("fixture");
}

/// A window on that document at the default levels, which ask about both acts.
fn pressed(name: &str) -> (Window, PathBuf) {
    let path = std::env::temp_dir().join(format!(
        "quorra-questions-{}-{name}.pdf",
        std::process::id()
    ));
    document(&path);
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(400, 400, 1.0).expect("resize");
    let _ = window.take_owed();
    let _ = window.pointer((200.0, 100.0), PointerAction::Pressed);
    let _ = window.pointer((200.0, 100.0), PointerAction::Released);
    (window, path)
}

/// The questions the window owes since it was last asked, by number, and the URLs it hands over.
fn owed(window: &mut Window) -> (Vec<(u64, String)>, Vec<String>) {
    let (questions, opened, _) = everything_owed(window);
    (questions, opened)
}

/// [`owed`], and the sentences said beside them.
fn everything_owed(window: &mut Window) -> (Vec<(u64, String)>, Vec<String>, Vec<String>) {
    let owed = window.take_owed();
    let mut questions = Vec::new();
    let mut opened = Vec::new();
    let mut said = Vec::new();
    for index in 0..owed.len() {
        let text = || owed.text(index).expect("a record with a text").to_owned();
        match owed.kind(index) {
            Some(OwedKind::Question) => {
                questions.push((owed.question(index).expect("a question's number"), text()));
            }
            Some(OwedKind::OpenUri) => opened.push(text()),
            other => {
                assert_eq!(owed.question(index), Err(Status::WrongKind));
                if other == Some(OwedKind::Said) {
                    said.push(text());
                }
            }
        }
    }
    (questions, opened, said)
}

#[test]
fn a_yes_opens_the_link_it_was_asked_about_and_the_submission_is_asked_next() {
    let (mut window, path) = pressed("yes");
    let (asked, opened, said) = everything_owed(&mut window);
    assert!(
        said.iter()
            .any(|said| said == viewer_host::question_queue::BEHIND),
        "the reader is told a second waits: {said:?}"
    );
    let [(link, words)] = asked.as_slice() else {
        panic!(
            "one press put {} questions up at once: {asked:?}",
            asked.len()
        );
    };
    assert!(words.contains("https://example.org/read"), "{words}");
    assert!(opened.is_empty(), "before the answer: {opened:?}");

    window
        .answer_question(*link, true)
        .expect("the link's question waits");
    let (asked, opened) = owed(&mut window);
    assert_eq!(opened, ["https://example.org/read"]);
    let [(submission, words)] = asked.as_slice() else {
        panic!("the submission is asked once the link is answered: {asked:?}");
    };
    assert!(words.contains("https://example.net/send"), "{words}");

    assert_eq!(
        window.answer_question(*link, true),
        Err(Status::NoAnswer),
        "a second answer to the first question is not one to the second"
    );
    let (asked, opened) = owed(&mut window);
    assert!(
        asked.is_empty() && opened.is_empty(),
        "{asked:?} {opened:?}"
    );

    window
        .answer_question(*submission, false)
        .expect("the submission's question still waits");
    let (asked, opened) = owed(&mut window);
    assert!(
        asked.is_empty() && opened.is_empty(),
        "{asked:?} {opened:?}"
    );
    std::fs::remove_file(&path).expect("the fixture is removed");
}

#[test]
fn a_no_to_the_link_leaves_the_submission_to_be_asked() {
    let (mut window, path) = pressed("no");
    let (asked, _) = owed(&mut window);
    let number = asked.first().expect("the link's question").0;
    window
        .answer_question(number, false)
        .expect("the link's question waits");
    let (asked, opened) = owed(&mut window);
    assert!(opened.is_empty(), "{opened:?}");
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert!(asked[0].1.contains("https://example.net/send"), "{asked:?}");
    std::fs::remove_file(&path).expect("the fixture is removed");
}

/// An alert whose words are `message`, as `document`'s script raises it.
fn alert(document: u64, message: &str) -> viewer_host::question_queue::Held {
    viewer_host::question_queue::Held::Script {
        document: DocumentId(document),
        number: viewer_core::QuestionNumber::new(document),
        question: viewer_core::ScriptQuestion::Alert {
            message: message.to_owned(),
            icon: viewer_core::AlertIcon::default(),
            buttons: viewer_core::AlertButtons::default(),
            title: None,
        },
    }
}

/// The documents whose scripts' questions the window owes since it was last asked.
fn scripts_owed(window: &mut Window) -> Vec<u64> {
    let owed = window.take_owed();
    (0..owed.len())
        .filter(|&index| owed.kind(index) == Some(OwedKind::Script))
        .map(|index| owed.document(index).expect("a script question's document"))
        .collect()
}

/// Two documents' scripts each ask: the second's question is owed when the first is answered, and
/// a third's when the second's is withdrawn, since either frees the one dialogue.
#[test]
fn a_second_documents_script_asks_once_the_firsts_is_answered_or_withdrawn() {
    let (mut window, path) = pressed("scripts");
    let _ = window.take_owed();
    for (document, message) in [(0, "first"), (7, "second"), (8, "third")] {
        PresentationPump::put_up(&mut window, alert(document, message));
    }
    assert_eq!(scripts_owed(&mut window), [0], "one dialogue");
    window
        .answer_script(0, viewer_core::ScriptAnswer::Pressed(AlertButton::Ok))
        .expect("the first's question waits");
    assert_eq!(scripts_owed(&mut window), [7]);
    window.react(
        Event::ScriptQuestionWithdrawn {
            document: DocumentId(7),
        },
        &mut VecDeque::new(),
    );
    assert_eq!(scripts_owed(&mut window), [8]);
    std::fs::remove_file(&path).expect("the fixture is removed");
}

/// A question is about the file that raised it: once another stands in its tab — §12.6.4.3's jump
/// in place — the one waiting is withdrawn, and a yes to the one on the screen reaches nobody, both
/// said (ADR 9837).
#[test]
fn a_yes_about_a_file_that_was_replaced_opens_nothing() {
    let (mut window, path) = pressed("replaced");
    let (asked, _) = owed(&mut window);
    assert_eq!(asked.len(), 1, "the form's question waits: {asked:?}");
    let link = asked[0].0;
    let document = window.state.documents.focused();
    window.react(Event::Opened { document, pages: 1 }, &mut VecDeque::new());
    let (asked, _, said) = everything_owed(&mut window);
    assert!(asked.is_empty(), "{asked:?}");
    assert!(
        said.contains(&viewer_host::asker::withdrawn(1)),
        "the form's question is withdrawn out loud: {said:?}"
    );
    window
        .answer_question(link, true)
        .expect("the link's question is up");
    let (asked, opened, said) = everything_owed(&mut window);
    assert!(opened.is_empty(), "{opened:?}");
    assert!(asked.is_empty(), "{asked:?}");
    assert!(
        said.contains(&viewer_host::asker::ASKER_GONE.to_owned()),
        "{said:?}"
    );
    std::fs::remove_file(&path).expect("the fixture is removed");
}

/// What a closing document asks outlives its tab: a link needs no open document, and Table 200's
/// `/WC` script asks for one as it goes (ADRs 7253, 9837).
#[test]
fn a_link_a_closed_document_asked_about_is_still_followed() {
    let (mut window, path) = pressed("closed");
    let (asked, _) = owed(&mut window);
    assert_eq!(asked.len(), 1, "the form's question waits: {asked:?}");
    let link = asked[0].0;
    let document = window.state.documents.focused();
    window.react(Event::Closed(document), &mut VecDeque::new());
    window
        .answer_question(link, true)
        .expect("the link's question is up");
    let (_, opened, _) = everything_owed(&mut window);
    assert_eq!(opened, ["https://example.org/read"]);
    std::fs::remove_file(&path).expect("the fixture is removed");
}
