//! What one bridge call costs, against what the file holds (review 2487's H06, ADR 9129).
//!
//! The wall check runs between a script's slices, so a native call that does work in proportion
//! to the document is invisible to it until the call returns. Three did: every write of an
//! annotation's `hidden` copied the document's whole annotation list, every `OCG.state` write the
//! whole layer list, and `setItems` searched the new list once per selected label.
//!
//! Each test compares the loop that writes with the same loop that only reads, or the call over a
//! full selection with the call over none, in one realm, and asks that the first costs within three
//! times the second and 20 ms: a ratio rather than a figure, because what the interpreter costs per
//! step is the machine's (ADR 5927 measured a comb's hit the same way). The budget's wall is
//! widened, because at 20 000 annotations `getAnnots` alone outlasts a field event's 100 ms here;
//! the claim is the bridge's cost, not the interpreter's.

#![cfg(feature = "engine")]
#![expect(
    clippy::expect_used,
    reason = "test code: an explanatory panic is the intended failure"
)]

use std::time::{Duration, Instant};

use pdf_model::aform::Trigger;
use pdf_model::form::Choice;
use pdf_model::view::{
    AnnotationReach, AnnotationState, DocumentState, FieldState, FieldType, Layer, ScriptSite,
};
use pdf_script::{Budget, Ending, Event, Realm, Request};

/// As many annotations, and as many layers, as the review's loop walks.
const MANY: u32 = 20_000;

/// How many of the [`MANY`] the loops below read and write, from the far end: the most edits one
/// run may make (ADR 9885). What each write costs is a matter of how many the document holds, not
/// of how many are written.
const WRITTEN: u32 = 4096;

/// A request for `script` at a field's calculation, telling the realm of `document` and `fields`.
fn request(script: &str, document: Option<DocumentState>, fields: Vec<FieldState>) -> Request {
    Request {
        site: ScriptSite::Field(Trigger::Calculate),
        field: "Total".to_owned(),
        label: String::new(),
        script: script.to_owned(),
        event: Event {
            value: String::new(),
            change: String::new(),
            selection_start: 0,
            selection_end: 0,
            will_commit: false,
            commit_key: 0,
            field_full: false,
            change_ex: String::new(),
            source: String::new(),
            shift: false,
            modifier: false,
            key_down: false,
            rich_value: String::new(),
        },
        fields,
        page: 0,
        pages: 1,
        dirty: false,
        document,
        view: pdf_model::view::WindowView::default(),
        moment: 1_704_465_015_000,
        utc_offset_seconds: 0,
    }
}

/// A field event's budget with its wall, steps and iterations widened past what the loops here
/// cost the interpreter.
const WIDENED: Budget = Budget {
    wall: Duration::from_secs(120),
    steps: 4_000_000_000,
    loop_iterations: 10_000_000,
    ..Budget::FIELD_EVENT
};

/// A realm under [`WIDENED`] told of `document` and `fields`.
fn realm(document: DocumentState, fields: Vec<FieldState>) -> Realm {
    let mut realm = Realm::new(WIDENED).expect("a realm");
    let told = realm.run(&request("", Some(document), fields));
    assert_eq!(told.ending, Ending::Finished, "{told:?}");
    realm
}

/// How long `script` takes in `realm`, which it must finish.
fn timed(realm: &mut Realm, script: &str) -> Duration {
    let start = Instant::now();
    let ran = realm.run(&request(script, None, Vec::new()));
    let took = start.elapsed();
    assert_eq!(ran.ending, Ending::Finished, "{script}: {:?}", ran.ending);
    took
}

/// That `costly` is within three times `control` and 20 ms.
fn within_the_control(costly: Duration, control: Duration, what: &str) {
    println!("{what}: {costly:?} against {control:?}");
    assert!(
        costly
            <= control
                .saturating_mul(3)
                .saturating_add(Duration::from_millis(20)),
        "{what} took {costly:?}, against {control:?} for the control"
    );
}

/// Hiding [`WRITTEN`] annotations of a document of [`MANY`] is one run's work, not [`WRITTEN`]
/// copies of the list.
#[test]
fn hiding_the_annotations_of_a_large_document_is_one_runs_work() {
    let annotations = (1..=MANY)
        .map(|number| AnnotationState {
            number,
            generation: 0,
            page: 0,
            kind: "Square".to_owned(),
            rect: [10.0, 20.0, 110.0, 70.0],
            name: None,
            contents: String::new(),
            author: None,
            modified: None,
            hidden: false,
            read_only: false,
            reach: AnnotationReach {
                printed: true,
                viewed: true,
                interactive: true,
            },
            popup_open: None,
        })
        .collect();
    let mut realm = realm(
        DocumentState {
            annotations,
            ..DocumentState::default()
        },
        Vec::new(),
    );
    timed(&mut realm, "var a = this.getAnnots();");
    let reading = timed(
        &mut realm,
        &format!(
            "for (var i = a.length - {WRITTEN}; i < a.length; i++) {{ var seen = a[i].hidden; }}"
        ),
    );
    let writing = timed(
        &mut realm,
        &format!("for (var i = a.length - {WRITTEN}; i < a.length; i++) {{ a[i].hidden = true; }}"),
    );
    within_the_control(writing, reading, "hiding the annotations");
}

/// Switching off [`WRITTEN`] layers of a document of [`MANY`] is one run's work.
#[test]
fn switching_the_layers_of_a_large_document_is_one_runs_work() {
    let layers = (1..=MANY)
        .map(|number| Layer {
            number,
            generation: 0,
            name: format!("Layer {number}"),
            on: true,
            initially_on: true,
            locked: false,
            intent: vec!["View".to_owned()],
        })
        .collect();
    let mut realm = realm(
        DocumentState {
            layers,
            ..DocumentState::default()
        },
        Vec::new(),
    );
    timed(&mut realm, "var g = this.getOCGs();");
    let reading = timed(
        &mut realm,
        &format!(
            "for (var i = g.length - {WRITTEN}; i < g.length; i++) {{ var seen = g[i].state; }}"
        ),
    );
    let writing = timed(
        &mut realm,
        &format!("for (var i = g.length - {WRITTEN}; i < g.length; i++) {{ g[i].state = false; }}"),
    );
    within_the_control(writing, reading, "switching the layers");
}

/// Rewriting a list of 32 768 options, every one selected, in reverse keeps every selection, and
/// costs what the same rewrite of a list with nothing selected does: the selection is mapped in one
/// pass over the new list rather than a search of it per label.
#[test]
fn set_items_over_a_full_selection_is_linear() {
    const OPTIONS: u32 = 32_768;
    let options: Vec<Choice> = (0..OPTIONS)
        .map(|index| Choice {
            export: None,
            label: format!("o{index}"),
        })
        .collect();
    let list = |name: &str, selected: Vec<u32>| FieldState {
        name: name.to_owned(),
        kind: FieldType::ListBox,
        value: String::new(),
        // Table 233's MultiSelect, bit 22.
        flags: 1 << 21,
        char_limit: None,
        page: Some(0),
        widgets: Vec::new(),
        options: options.clone(),
        selected,
    };
    let mut realm = realm(
        DocumentState::default(),
        vec![
            list("Full", (0..OPTIONS).collect()),
            list("Empty", Vec::new()),
        ],
    );
    timed(
        &mut realm,
        "var items = []; for (var i = 32767; i >= 0; i--) { items.push('o' + i); }",
    );
    let control = timed(&mut realm, "this.getField('Empty').setItems(items);");
    let full = timed(&mut realm, "this.getField('Full').setItems(items);");
    within_the_control(full, control, "rewriting a full selection");
    let ran = realm.run(&request(
        "event.value = String(this.getField('Full').currentValueIndices.length);",
        None,
        Vec::new(),
    ));
    assert_eq!(ran.value.as_deref(), Some("32768"), "every selection kept");
}
