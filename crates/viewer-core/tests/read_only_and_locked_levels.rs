//! A field's `ReadOnly`, an annotation's `ReadOnly` and a layer's `/Locked` at each of the four
//! levels.
//!
//! `CLAUDE.md` principle 3 makes a document's restrictions over its reader the reader's to set,
//! and the owner's `doc/questions/A1156` names these three: ISO 32000-2 §12.7.4.1's Table 227 bit
//! 1, "\[i]f set, an interactive PDF processor shall not allow a user to change the value of the
//! field"; §12.5.3's Table 167 bit 7, "\[i]f set, do not allow the annotation to interact with the
//! user"; and §8.11.4.3's Table 99 `/Locked`, "\[t]he state of a locked group cannot be changed
//! through the user interface of an interactive PDF processor". Each test drives one of them
//! through `off`, `on`, `ask` (answered both ways) and `warn`, and the default the owner chose:
//! `on` for `ReadOnly`, `off` for `/Locked` (ADRs 4007, 4008).
#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::panic,
    reason = "controlled fixtures and public answers must fail loudly"
)]

use pdf_model::restriction::Operation;
use pdf_syntax::ObjectId;
use viewer_core::{
    Answer, Command, DocumentId, Edit, Event, Layer, Query, RestrictionLevel, RestrictionPolicy,
    RestrictionScope, Viewer,
};

const DOCUMENT: DocumentId = DocumentId(1);
const NOTE: ObjectId = ObjectId::new(5, 0);

/// A classic cross-reference table over `body`'s objects, the catalog being object 1.
fn assemble(body: &str) -> Vec<u8> {
    let mut bytes = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(bytes.len());
        bytes.extend_from_slice(object.as_bytes());
    }
    let xref = bytes.len();
    let size = offsets.len() + 1;
    bytes.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for offset in offsets {
        bytes.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    bytes.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    bytes
}

/// One text field, `Total`, whose `/Ff` sets Table 227 bit 1, with its value `before`.
fn read_only_field() -> Vec<u8> {
    assemble(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << >> /Contents 4 0 R /Annots [5 0 R] >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Annot /Subtype /Widget /FT /Tx /T (Total) /Ff 1 /V (before) \
         /DA (/Helv 12 Tf 0 g) /Rect [10 10 200 40] /P 3 0 R >>\nendobj\n",
    )
}

/// One text annotation whose `/F` sets Table 167 bit 7, its popup window open.
fn read_only_note() -> Vec<u8> {
    assemble(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << >> /Contents 4 0 R /Annots [5 0 R] >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Annot /Subtype /Text /Rect [10 260 30 280] \
         /Contents (before) /Open true /F 64 >>\nendobj\n",
    )
}

/// One page and one optional content group, `bolted`, which `/D`'s `/Locked` names and which
/// starts on (Table 99's `/BaseState` default).
fn locked_layer() -> Vec<u8> {
    let content = "/oc1 BDC 1 0 0 rg 0 0 100 100 re f EMC";
    assemble(&format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [5 0 R] \
         /D << /Order [5 0 R] /Locked [5 0 R] >> >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R \
         /Resources << /Properties << /oc1 5 0 R >> >> >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
         5 0 obj\n<< /Type /OCG /Name (bolted) >>\nendobj\n",
        content.len()
    ))
}

/// A viewer with `bytes` open, at `level` for `operation` where one is given and at the default
/// policy otherwise.
fn opened(bytes: Vec<u8>, operation: Operation, level: Option<RestrictionLevel>) -> Viewer {
    let mut viewer = Viewer::new(400, 400, 1.0);
    if let Some(level) = level {
        let policy = RestrictionPolicy::default().with(operation, level);
        viewer
            .handle(Command::Restrict(RestrictionScope::Window(policy)))
            .for_each(drop);
    }
    let parsed = pdf_syntax::Document::open(bytes.clone()).expect("complete PDF fixture");
    assert!(!parsed.was_recovered(), "exact xref offsets");
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer
}

fn answer(viewer: &mut Viewer, proceed: bool) {
    viewer
        .handle(Command::Answer {
            document: DOCUMENT,
            proceed,
        })
        .for_each(drop);
}

/// Which of the three restriction events `events` holds for `operation`.
fn verdict(events: &[Event], operation: Operation) -> Option<&'static str> {
    events.iter().find_map(|event| match event {
        Event::Refused {
            operation: named, ..
        } if *named == operation => Some("refused"),
        Event::Asking {
            operation: named, ..
        } if *named == operation => Some("asking"),
        Event::Warned {
            operation: named, ..
        } if *named == operation => Some("warned"),
        _ => None,
    })
}

/// The notes of the restriction event `events` holds, whichever it is.
fn notes(events: &[Event]) -> Vec<String> {
    events
        .iter()
        .find_map(|event| match event {
            Event::Refused { notes, .. }
            | Event::Asking { notes, .. }
            | Event::Warned { notes, .. } => Some(notes.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

fn field_value(viewer: &Viewer) -> String {
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the page has a geometry");
    };
    // The widget's rectangle is `[10 10 200 40]` in default user space.
    let at = (
        geometry.origin.0 + 100.0 * geometry.scale,
        geometry.origin.1 + (geometry.page.height - 25.0) * geometry.scale,
    );
    let Answer::Field { name, value } = viewer.query(Query::FieldAt(at)) else {
        panic!("a field is under the point at every level, read-only or not");
    };
    assert_eq!(name.qualified, "Total");
    value.expect("a text field's value is text").text
}

fn fill(viewer: &mut Viewer, text: &str) -> Vec<Event> {
    viewer
        .handle(Command::Edit(Edit::SetField {
            field: "Total".into(),
            value: pdf_model::view::Entered::Text(text.to_owned()),
        }))
        .collect()
}

#[test]
fn a_read_only_field_is_filled_at_the_readers_level() {
    let field = read_only_field;
    // The default is `on` (A1156): refused, said, and the value unchanged.
    let mut default = opened(field(), Operation::ChangeReadOnly, None);
    let events = fill(&mut default, "typed");
    assert_eq!(verdict(&events, Operation::ChangeReadOnly), Some("refused"));
    assert!(
        notes(&events)
            .iter()
            .any(|note| note.contains("Table 227 bit 1")),
        "{events:?}"
    );
    assert_eq!(field_value(&default), "before");

    let mut on = opened(
        field(),
        Operation::ChangeReadOnly,
        Some(RestrictionLevel::On),
    );
    let events = fill(&mut on, "typed");
    assert_eq!(verdict(&events, Operation::ChangeReadOnly), Some("refused"));
    assert_eq!(field_value(&on), "before");

    let mut off = opened(
        field(),
        Operation::ChangeReadOnly,
        Some(RestrictionLevel::Off),
    );
    let events = fill(&mut off, "typed");
    assert_eq!(
        verdict(&events, Operation::ChangeReadOnly),
        None,
        "{events:?}"
    );
    assert_eq!(field_value(&off), "typed");

    let mut warn = opened(
        field(),
        Operation::ChangeReadOnly,
        Some(RestrictionLevel::Warn),
    );
    let events = fill(&mut warn, "typed");
    assert_eq!(verdict(&events, Operation::ChangeReadOnly), Some("warned"));
    assert_eq!(field_value(&warn), "typed");

    let mut ask = opened(
        field(),
        Operation::ChangeReadOnly,
        Some(RestrictionLevel::Ask),
    );
    let events = fill(&mut ask, "typed");
    assert_eq!(verdict(&events, Operation::ChangeReadOnly), Some("asking"));
    assert_eq!(
        field_value(&ask),
        "before",
        "nothing is done before the answer"
    );
    answer(&mut ask, true);
    assert_eq!(field_value(&ask), "typed");

    let mut declined = opened(
        field(),
        Operation::ChangeReadOnly,
        Some(RestrictionLevel::Ask),
    );
    fill(&mut declined, "typed").into_iter().for_each(drop);
    answer(&mut declined, false);
    assert_eq!(field_value(&declined), "before");
}

/// A fill the reader let past the flag survives a replay after the level was raised: the log
/// holds what happened, not what the new level would allow.
#[test]
fn a_fill_past_read_only_survives_an_undo_after_the_level_rose() {
    let mut viewer = opened(
        read_only_field(),
        Operation::ChangeReadOnly,
        Some(RestrictionLevel::Off),
    );
    fill(&mut viewer, "first").into_iter().for_each(drop);
    fill(&mut viewer, "second").into_iter().for_each(drop);
    let policy = RestrictionPolicy::default().with(Operation::ChangeReadOnly, RestrictionLevel::On);
    viewer
        .handle(Command::Restrict(RestrictionScope::Window(policy)))
        .for_each(drop);
    viewer.handle(Command::Undo).for_each(drop);
    assert_eq!(field_value(&viewer), "first");
}

fn note_text(viewer: &Viewer) -> String {
    let Answer::Popups(windows) = viewer.query(Query::Popups) else {
        panic!("a popup query answers with windows");
    };
    windows
        .iter()
        .find(|window| window.annotation == NOTE)
        .and_then(|window| window.text.as_deref())
        .expect("the text annotation's /Open window exposes its contents")
        .to_owned()
}

fn retype(viewer: &mut Viewer, text: &str) -> Vec<Event> {
    viewer
        .handle(Command::Edit(Edit::SetNoteText {
            annotation: NOTE,
            text: text.to_owned(),
        }))
        .collect()
}

#[test]
fn a_read_only_annotation_is_retyped_at_the_readers_level() {
    let note = read_only_note;
    let mut default = opened(note(), Operation::ChangeReadOnly, None);
    let events = retype(&mut default, "typed");
    assert_eq!(verdict(&events, Operation::ChangeReadOnly), Some("refused"));
    assert!(
        notes(&events)
            .iter()
            .any(|note| note.contains("Table 167 bit 7")),
        "{events:?}"
    );
    assert_eq!(note_text(&default), "before");

    let mut on = opened(
        note(),
        Operation::ChangeReadOnly,
        Some(RestrictionLevel::On),
    );
    let events = retype(&mut on, "typed");
    assert_eq!(verdict(&events, Operation::ChangeReadOnly), Some("refused"));
    assert_eq!(note_text(&on), "before");

    let mut off = opened(
        note(),
        Operation::ChangeReadOnly,
        Some(RestrictionLevel::Off),
    );
    let events = retype(&mut off, "typed");
    assert_eq!(
        verdict(&events, Operation::ChangeReadOnly),
        None,
        "{events:?}"
    );
    assert_eq!(note_text(&off), "typed");

    let mut warn = opened(
        note(),
        Operation::ChangeReadOnly,
        Some(RestrictionLevel::Warn),
    );
    let events = retype(&mut warn, "typed");
    assert_eq!(verdict(&events, Operation::ChangeReadOnly), Some("warned"));
    assert_eq!(note_text(&warn), "typed");

    let mut ask = opened(
        note(),
        Operation::ChangeReadOnly,
        Some(RestrictionLevel::Ask),
    );
    let events = retype(&mut ask, "typed");
    assert_eq!(verdict(&events, Operation::ChangeReadOnly), Some("asking"));
    assert_eq!(note_text(&ask), "before");
    answer(&mut ask, true);
    assert_eq!(note_text(&ask), "typed");

    let mut declined = opened(
        note(),
        Operation::ChangeReadOnly,
        Some(RestrictionLevel::Ask),
    );
    retype(&mut declined, "typed").into_iter().for_each(drop);
    answer(&mut declined, false);
    assert_eq!(note_text(&declined), "before");
}

/// The one group's `(group, on, locked)` as the layer panel's answer gives it.
fn layer(viewer: &Viewer) -> (ObjectId, bool, bool) {
    let Answer::Layers(layers) = viewer.query(Query::Layers) else {
        panic!("the document states an /Order");
    };
    match layers.first() {
        Some(Layer::Group {
            group, on, locked, ..
        }) => (*group, *on, *locked),
        _ => panic!("the /Order names one group"),
    }
}

fn switch_off(viewer: &mut Viewer) -> Vec<Event> {
    let (group, ..) = layer(viewer);
    viewer
        .handle(Command::SetGroup { group, on: false })
        .collect()
}

#[test]
fn a_locked_layer_is_switched_at_the_readers_level() {
    let operation = Operation::SwitchLockedLayer;
    // The default is `off`, like every restriction but two: the switch goes through, nothing is
    // said, and the panel is told the switch is live.
    let mut default = opened(locked_layer(), operation, None);
    assert!(!layer(&default).2, "a host builds a live switch at off");
    let events = switch_off(&mut default);
    assert_eq!(verdict(&events, operation), None, "{events:?}");
    assert!(!layer(&default).1);

    let mut on = opened(locked_layer(), operation, Some(RestrictionLevel::On));
    assert!(layer(&on).2, "a host builds an insensitive switch at on");
    let events = switch_off(&mut on);
    assert_eq!(
        verdict(&events, operation),
        Some("refused"),
        "said, never silent"
    );
    assert!(
        notes(&events).iter().any(|note| note.contains("/Locked")),
        "{events:?}"
    );
    assert!(layer(&on).1, "the locked group keeps its state");

    let mut warn = opened(locked_layer(), operation, Some(RestrictionLevel::Warn));
    assert!(!layer(&warn).2);
    let events = switch_off(&mut warn);
    assert_eq!(verdict(&events, operation), Some("warned"));
    assert!(!layer(&warn).1);

    let mut ask = opened(locked_layer(), operation, Some(RestrictionLevel::Ask));
    assert!(!layer(&ask).2);
    let events = switch_off(&mut ask);
    assert_eq!(verdict(&events, operation), Some("asking"));
    assert!(layer(&ask).1, "nothing is switched before the answer");
    answer(&mut ask, true);
    assert!(!layer(&ask).1);

    let mut declined = opened(locked_layer(), operation, Some(RestrictionLevel::Ask));
    switch_off(&mut declined).into_iter().for_each(drop);
    answer(&mut declined, false);
    assert!(layer(&declined).1);
}

/// Two pages, the first carrying one link whose `/F` sets Table 167 bit 7 (with `Print`) and whose
/// `/Dest` is the second page.
fn read_only_link() -> Vec<u8> {
    assemble(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << >> /Contents 5 0 R /Annots [6 0 R] >>\nendobj\n\
         4 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << >> /Contents 5 0 R >>\nendobj\n\
         5 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         6 0 obj\n<< /Type /Annot /Subtype /Link /Rect [10 10 290 290] /F 68 \
         /Border [0 0 0] /Dest [4 0 R /Fit] >>\nendobj\n",
    )
}

/// A press and a release on the read-only link, with every event they returned, and whether the
/// page turned.
fn press_link(viewer: &mut Viewer) -> (Vec<Event>, bool) {
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the page has a geometry");
    };
    let at = (
        geometry.origin.0 + 150.0 * geometry.scale,
        geometry.origin.1 + 150.0 * geometry.scale,
    );
    let mut events = Vec::new();
    for action in [
        viewer_core::PointerAction::Pressed,
        viewer_core::PointerAction::Released,
    ] {
        events.extend(viewer.handle(Command::Pointer { at, action }));
    }
    let turned = turned(&events);
    (events, turned)
}

fn turned(events: &[Event]) -> bool {
    events
        .iter()
        .any(|event| matches!(event, Event::PageChanged { index: 1, .. }))
}

/// A1376 option 2, ADR 4177: a press on a read-only annotation no fill follows — a link — is
/// the restriction lifted, so `ask` asks before the link is followed and `warn` follows it and
/// says so. `on` withholds it (ADR 3413) and `off` follows it without a word.
#[test]
fn a_press_on_a_read_only_link_is_asked_and_warned() {
    let link = read_only_link;
    let mut on = opened(link(), Operation::ChangeReadOnly, None);
    let (events, moved) = press_link(&mut on);
    assert!(!moved, "the default `on` withholds the link: {events:?}");

    let mut off = opened(
        link(),
        Operation::ChangeReadOnly,
        Some(RestrictionLevel::Off),
    );
    let (events, moved) = press_link(&mut off);
    assert!(moved, "{events:?}");
    assert_eq!(verdict(&events, Operation::ChangeReadOnly), None);

    let mut warn = opened(
        link(),
        Operation::ChangeReadOnly,
        Some(RestrictionLevel::Warn),
    );
    let (events, moved) = press_link(&mut warn);
    assert!(moved, "{events:?}");
    assert_eq!(verdict(&events, Operation::ChangeReadOnly), Some("warned"));
    assert!(
        notes(&events)
            .iter()
            .any(|note| note.contains("Table 167 bit 7")),
        "{events:?}"
    );

    let mut ask = opened(
        link(),
        Operation::ChangeReadOnly,
        Some(RestrictionLevel::Ask),
    );
    let (events, moved) = press_link(&mut ask);
    assert!(!moved, "nothing is followed before the answer: {events:?}");
    assert_eq!(verdict(&events, Operation::ChangeReadOnly), Some("asking"));
    let answered: Vec<Event> = ask
        .handle(Command::Answer {
            document: DOCUMENT,
            proceed: true,
        })
        .collect();
    assert!(turned(&answered), "a yes follows the link: {answered:?}");

    let mut declined = opened(
        link(),
        Operation::ChangeReadOnly,
        Some(RestrictionLevel::Ask),
    );
    press_link(&mut declined);
    let answered: Vec<Event> = declined
        .handle(Command::Answer {
            document: DOCUMENT,
            proceed: false,
        })
        .collect();
    assert!(!turned(&answered), "a no follows nothing: {answered:?}");
}

/// Review 2470's V12, ADR 9199: a `yes` to a held press on a document no longer in front releases
/// nothing, and says so rather than answering a person's `yes` with silence.
#[test]
fn a_yes_to_a_press_on_a_document_turned_away_from_says_it_released_nothing() {
    let mut ask = opened(
        read_only_link(),
        Operation::ChangeReadOnly,
        Some(RestrictionLevel::Ask),
    );
    let (events, _) = press_link(&mut ask);
    assert_eq!(verdict(&events, Operation::ChangeReadOnly), Some("asking"));
    let other = DocumentId(2);
    ask.handle(Command::Open {
        id: other,
        bytes: read_only_link().into(),
        password: None,
        fragment: None,
    })
    .for_each(drop);
    ask.handle(Command::Focus(other)).for_each(drop);
    let answered: Vec<Event> = ask
        .handle(Command::Answer {
            document: DOCUMENT,
            proceed: true,
        })
        .collect();
    assert!(!turned(&answered), "{answered:?}");
    assert!(
        answered.iter().any(|event| matches!(
            event,
            Event::Reported { document: DOCUMENT, notes, .. }
                if notes.iter().any(|note| note.contains("released nothing"))
        )),
        "{answered:?}"
    );
}

/// A widget keeps ADR 4007's single question, on the fill: a press on a read-only field at `ask`
/// asks nothing.
#[test]
fn a_press_on_a_read_only_widget_asks_nothing() {
    let mut ask = opened(
        read_only_field(),
        Operation::ChangeReadOnly,
        Some(RestrictionLevel::Ask),
    );
    let Answer::Geometry(geometry) = ask.query(Query::PageGeometry(0)) else {
        panic!("the page has a geometry");
    };
    let at = (
        geometry.origin.0 + 100.0 * geometry.scale,
        geometry.origin.1 + (geometry.page.height - 25.0) * geometry.scale,
    );
    let mut events = Vec::new();
    for action in [
        viewer_core::PointerAction::Pressed,
        viewer_core::PointerAction::Released,
    ] {
        events.extend(ask.handle(Command::Pointer { at, action }));
    }
    assert_eq!(
        verdict(&events, Operation::ChangeReadOnly),
        None,
        "{events:?}"
    );
}
