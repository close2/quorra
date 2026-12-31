//! A change that whoever certified the document does not allow is asked about at a level of its own,
//! `ask` as delivered, and once in a document (ADRs 10926 and 11520; ISO 32000-2 §12.8.2.2, Table 257).

#![expect(
    clippy::panic,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than pass by \
              doing nothing"
)]

use pdf_model::restriction::Operation;
use viewer_core::{
    Answer, Command, DocumentId, Edit, Event, Query, RestrictionLevel, RestrictionPolicy,
    RestrictionScope, Viewer,
};

/// Certified with Table 257's second level: filling in and signing.
const FILLING_IN: &[u8] = include_bytes!(
    "../../pdf-signature/tests/fixtures/signed/06-certified-form-filled-then-approved.pdf"
);

fn opened(policy: RestrictionPolicy) -> Viewer {
    let mut viewer = Viewer::new(600, 800, 1.0);
    for command in [
        Command::Restrict(RestrictionScope::Window(policy)),
        Command::Open {
            id: DocumentId(1),
            bytes: FILLING_IN.to_vec().into(),
            password: None,
            fragment: None,
        },
    ] {
        viewer.handle(command).for_each(drop);
    }
    viewer
}

/// Puts a text box on the page, and answers which operation was asked about and whether one was refused.
fn text_box(viewer: &mut Viewer) -> (Option<Operation>, bool) {
    let edit = Edit::FreeText {
        from: (200.0, 200.0),
        to: (300.0, 260.0),
        colour: [0.0; 3],
    };
    let (mut asked, mut refused) = (None, false);
    for event in viewer.handle(Command::Edit(edit)) {
        match event {
            Event::Asking { operation, .. } => asked = Some(operation),
            Event::Refused { .. } => refused = true,
            _ => {}
        }
    }
    (asked, refused)
}

fn is_changed(viewer: &Viewer) -> bool {
    match viewer.query(Query::Dirty) {
        Answer::Dirty(dirty) => dirty,
        other => panic!("not whether it is changed: {other:?}"),
    }
}

fn answer(viewer: &mut Viewer, proceed: bool) {
    let document = DocumentId(1);
    viewer
        .handle(Command::Answer { document, proceed })
        .for_each(drop);
}

#[test]
fn a_text_box_is_asked_about_once_and_filling_in_never() {
    let mut viewer = opened(RestrictionPolicy::default());
    let Answer::Fields(fields) = viewer.query(Query::Fields) else {
        panic!("the form is on the page");
    };
    let field = fields.iter().find_map(|field| {
        matches!(field.control, pdf_model::form::Control::Text(_))
            .then(|| field.name.qualified.clone())
    });
    let fill = Edit::SetField {
        field: field.unwrap_or_else(|| panic!("a field to fill in")),
        value: viewer_core::Entered::Text("Ada".to_owned()),
    };
    assert!(
        !viewer
            .handle(Command::Edit(fill))
            .any(|event| matches!(event, Event::Asking { .. })),
        "what is allowed is not asked about"
    );
    viewer.handle(Command::Undo).for_each(drop);
    assert!(!is_changed(&viewer));

    let asked = (Some(Operation::BreakCertification), false);
    assert_eq!(text_box(&mut viewer), asked);
    answer(&mut viewer, false);
    assert!(!is_changed(&viewer), "left as it is");
    assert!(!viewer.went_on_over_a_certification(DocumentId(1)));

    assert_eq!(text_box(&mut viewer), asked, "a no is about one change");
    answer(&mut viewer, true);
    assert!(is_changed(&viewer));
    assert!(viewer.went_on_over_a_certification(DocumentId(1)));
    assert_eq!(text_box(&mut viewer), (None, false), "a yes is about all");
}

/// The four levels are the reader's, as for everything a document forbids.
#[test]
fn the_reader_can_turn_it_off_or_obey() {
    let at = |level| {
        let policy = RestrictionPolicy::default().with(Operation::BreakCertification, level);
        let mut viewer = opened(policy);
        let said = text_box(&mut viewer);
        (said, is_changed(&viewer))
    };
    assert_eq!(at(RestrictionLevel::Off), ((None, false), true));
    assert_eq!(at(RestrictionLevel::Warn), ((None, false), true));
    assert_eq!(at(RestrictionLevel::On), ((None, true), false));
}
