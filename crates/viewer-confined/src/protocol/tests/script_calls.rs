//! The level as a command, and a call on the window's runner and its answer (ADR 5397).

use pdf_model::view::{Resumed, ScriptEdit, ScriptEvent, ScriptResult, ScriptSite};

use super::*;
use crate::protocol::script_calls::{
    Answered, Call, decode_answered, decode_call, encode_answered, encode_call,
};

/// A keystroke into `Price` with a selection past a character two UTF-16 units wide, the arrows
/// held and a commit key, so that every translation `Request::event` undoes is exercised.
fn keystroke() -> pdf_script::Request {
    let fields = [pdf_model::view::FieldState {
        name: "Price".to_owned(),
        kind: pdf_model::view::FieldType::Text,
        value: "𝄞12".to_owned(),
        flags: 0,
        char_limit: None,
        page: Some(0),
        widgets: Vec::new(),
        options: Vec::new(),
        selected: Vec::new(),
    }];
    let event = ScriptEvent {
        site: ScriptSite::Field(pdf_model::aform::Trigger::Keystroke),
        field: "Price",
        label: "",
        script: "event.rc = true;",
        value: "𝄞12",
        change: "3",
        selection: (4, 5),
        will_commit: true,
        commit_key: Some(pdf_model::view::CommitKey::Tab),
        field_full: false,
        change_ex: "",
        source: "",
        fields: &fields,
        page: 0,
        pages: 2,
        dirty: true,
        document: None,
        view: pdf_model::view::WindowView::default(),
        keys: pdf_model::view::Keys {
            shift: true,
            modifier: false,
            arrows: true,
        },
        rich_value: "",
    };
    pdf_script::Request::of(&event, 7, 3600)
}

/// `Request::event` is `Request::of`'s inverse: the window's runner builds from the event it is
/// handed the request the worker's relay sent.
#[test]
fn a_request_s_event_builds_the_same_request() {
    let request = keystroke();
    assert_eq!(pdf_script::Request::of(&request.event(), 7, 3600), request);
}

/// Every call crosses to the window addressed to its runner, and every answer crosses back.
#[test]
fn every_script_call_and_its_answer_round_trip() {
    let calls = [
        Call::Run(Box::new(keystroke())),
        Call::Waiting,
        Call::TakeResumed,
        Call::TakeQuestion,
        Call::Answer(viewer_core::ScriptAnswer::Typed(Some("Ada".to_owned()))),
        Call::Withdrawn,
        Call::Release,
    ];
    for call in calls {
        assert_eq!(decode_call(&encode_call(41, &call)).unwrap(), (41, call));
    }
    let result = ScriptResult {
        rc: false,
        value: Some("12.00".to_owned()),
        change: None,
        edits: vec![ScriptEdit::Value {
            field: "Total".to_owned(),
            value: "24".to_owned(),
        }],
        report: vec!["the script logged: hello".to_owned()],
    };
    let answers = [
        (
            Call::Run(Box::new(keystroke())),
            Answered::Ran(result.clone()),
        ),
        (Call::Waiting, Answered::Waiting(true)),
        (
            Call::TakeResumed,
            Answered::Resumed(Some(Resumed {
                site: ScriptSite::Field(pdf_model::aform::Trigger::Validate),
                field: "Price".to_owned(),
                result,
            })),
        ),
        (Call::TakeResumed, Answered::Resumed(None)),
        (
            Call::TakeQuestion,
            Answered::Question(Some(viewer_core::ScriptQuestion::Alert {
                message: "Submit now?".to_owned(),
                icon: viewer_core::AlertIcon::Question,
                buttons: viewer_core::AlertButtons::YesNoCancel,
                title: None,
            })),
        ),
        (Call::TakeQuestion, Answered::Question(None)),
        (
            Call::Answer(viewer_core::ScriptAnswer::Unanswerable),
            Answered::Taken,
        ),
        (Call::Withdrawn, Answered::Withdrawn(false)),
        (Call::Release, Answered::Released),
    ];
    for (call, answered) in answers {
        for holds_nothing in [false, true] {
            assert_eq!(
                decode_answered(&call, &encode_answered(&answered, holds_nothing)).unwrap(),
                (answered.clone(), holds_nothing)
            );
        }
    }
}

/// An answer to another call than the one waiting is refused, never read as this call's.
#[test]
fn an_answer_to_another_call_is_refused() {
    assert!(matches!(
        decode_answered(
            &Call::Waiting,
            &encode_answered(&Answered::Withdrawn(true), true)
        ),
        Err(ProtocolError::Unrecognised { .. })
    ));
}

/// The level crosses as its arm, never as a runner: `ask` and the levels that run decode to the
/// same arm, holding the worker's relays.
#[test]
fn a_level_that_runs_scripts_crosses_as_its_arm() {
    let maker = crate::relay::Relays::new();
    let ask = Command::Scripts(viewer_core::Scripting::Ask(maker.clone()));
    let run = Command::Scripts(viewer_core::Scripting::Run(maker));
    assert!(matches!(
        decode_command(&encode_command(&ask).unwrap()).unwrap(),
        Command::Scripts(viewer_core::Scripting::Ask(_))
    ));
    assert!(matches!(
        decode_command(&encode_command(&run).unwrap()).unwrap(),
        Command::Scripts(viewer_core::Scripting::Run(_))
    ));
}
