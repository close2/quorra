//! Two questions one press raises go up one after the other, in the one dialogue this window has
//! (ADR 9741). Drives the Qt host's Rust callbacks without a `QApplication`, as `mousePressEvent`
//! and the question's dialogue call them.

use viewer_host::ActLevel;
use viewer_host::PresentationPump;
use viewer_host::native_window::{Asked, NativeWindow as _};
use viewer_host::question_queue::Held;

use super::{opened, written};

/// A page that is one link whose ISO 32000-2 §12.6.2 `/Next` sends the form: §12.6.4.8's URI
/// action and then §12.7.6.2's submission.
#[test]
fn the_submission_is_asked_about_once_the_link_is_answered() {
    let path = std::env::temp_dir().join(format!("qt-two-questions-{}.pdf", std::process::id()));
    let document = written(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /DA (/Helv 0 Tf 0 g) >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> \
         /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Link /Rect [0 40 200 200] /Border [0 0 0] \
         /A << /S /URI /URI (https://example.org/read) \
         /Next << /S /SubmitForm /F << /FS /URL /F (https://example.net/send) >> /Flags 4 >> >> >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (typed) /V (hello) /Rect [10 10 90 30] /F 4 >>",
    ]);
    std::fs::write(&path, document).expect("the fixture is written");
    let mut host = opened(&path);
    for level in [
        ActLevel::Links(viewer_host::Links::Ask),
        ActLevel::Submissions(viewer_host::Submissions::Ask),
    ] {
        host.state.restrictions.set(level);
    }
    let _ = host.take_update();
    host.pointer(400.0, 400.0, 1);
    host.pointer(400.0, 400.0, 3);
    assert!(host.take_update().question, "the dialogue is asked for");
    assert!(
        matches!(&host.question, Some((Asked::Link { uri, .. }, _)) if uri == "https://example.org/read"),
        "the first question raised is the one up: {:?}",
        host.question
    );
    assert!(host.question_prompt().contains("https://example.org/read"));

    host.answer_question(false);
    assert!(
        host.take_update().question,
        "the second is put up by the answer"
    );
    assert!(
        matches!(&host.question, Some((Asked::Submit { .. }, _))),
        "{:?}",
        host.question
    );
    assert!(host.question_prompt().contains("https://example.net/send"));

    host.answer_question(false);
    assert!(host.question.is_none(), "{:?}", host.question);
    assert!(!host.take_update().question, "and nothing is left to ask");
    std::fs::remove_file(&path).expect("the fixture is removed");
}

/// A script's question withdrawn from under its dialogue leaves the dialogue on the screen until
/// C++ closes it, so another document's waits for that: put up at once, it would take the first
/// dialogue's answer.
#[test]
fn a_scripts_question_waits_until_the_dialogue_of_one_withdrawn_has_closed() {
    let path = std::env::temp_dir().join(format!("qt-two-scripts-{}.pdf", std::process::id()));
    let document = written(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> >>",
    ]);
    std::fs::write(&path, document).expect("the fixture is written");
    let mut host = opened(&path);
    let (first, second) = (viewer_core::DocumentId(0), viewer_core::DocumentId(7));
    for (document, message) in [(first, "first"), (second, "second")] {
        PresentationPump::put_up(
            &mut host,
            Held::Script {
                document,
                number: viewer_core::QuestionNumber::new(1),
                question: viewer_core::ScriptQuestion::Alert {
                    message: message.to_owned(),
                    icon: viewer_core::AlertIcon::default(),
                    buttons: viewer_core::AlertButtons::default(),
                    title: None,
                },
            },
        );
    }
    assert!(host.take_update().script_question);
    assert_eq!(host.script_question_text(), "first");
    assert_eq!(
        u128::from(host.poll_script_question()),
        viewer_host::script_asks::LOOK_AGAIN.as_millis(),
        "a question still standing is looked for again (ADR 11124)"
    );

    host.react(
        viewer_core::Event::ScriptQuestionWithdrawn { document: first },
        &mut std::collections::VecDeque::new(),
    );
    assert_eq!(
        host.poll_script_question(),
        0,
        "the first dialogue is told to close, not handed the second's question"
    );
    assert!(!host.take_update().script_question);

    host.answer_script_question(-1, "");
    assert!(host.take_update().script_question);
    assert_eq!(host.script_question_text(), "second");
    std::fs::remove_file(&path).expect("the fixture is removed");
}
