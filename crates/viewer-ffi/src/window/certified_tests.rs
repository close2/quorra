//! The question before a change that whoever certified the document does not allow, and the act its
//! third button leaves the caller to do (ADR 11520).

use std::path::Path;

use viewer_core::{Command, Edit};
use viewer_host::native_window::NativeWindow as _;

use super::{ActKind, Window};
use crate::{OwedKind, QuestionLabelKind, Status};

/// The number of the question owed and what its three buttons say, the third first.
fn asked(window: &mut Window) -> Option<(u64, [&'static str; 3])> {
    let owed = window.take_owed();
    let at = (0..owed.len()).find(|at| owed.kind(*at) == Some(OwedKind::Question))?;
    let says = |part| owed.question_label(at, part).expect("a label");
    let parts = [
        QuestionLabelKind::Instead,
        QuestionLabelKind::GoAhead,
        QuestionLabelKind::DoNot,
    ];
    Some((owed.question(at).expect("a number"), parts.map(says)))
}

#[test]
fn the_third_button_asks_for_the_place_of_a_copy_without_signatures() {
    let path = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../pdf-signature/tests/fixtures/signed/06-certified-form-filled-then-approved.pdf"
    ));
    let mut window = Window::open(path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(600, 600, 1.0).expect("resize");
    let _ = window.take_owed();
    let change = Edit::FreeText {
        from: (200.0, 200.0),
        to: (300.0, 260.0),
        colour: [0.0; 3],
    };
    window.dispatch(Command::Edit(change.clone()));
    let (number, says) = asked(&mut window).expect("a question");
    let answers = viewer_host::Subject::Certified.answers();
    let third = answers.instead.expect("a third way");
    assert_eq!(says, [third, answers.yes, answers.no]);

    let next = window.answer_question_instead(number);
    assert_eq!(next, Ok(ActKind::SaveCopy));
    assert!(window.copy_name().ends_with("-unsigned.pdf"));
    assert_eq!(
        window.answer_question_instead(number),
        Err(Status::NoAnswer),
        "one answer to one question"
    );

    window.dispatch(Command::Edit(change.clone()));
    let (number, _) = asked(&mut window).expect("the change was not made, so it is asked again");
    window.answer_question(number, true).expect("an answer");
    window.dispatch(Command::Edit(change));
    assert!(asked(&mut window).is_none(), "once in a document");
}
