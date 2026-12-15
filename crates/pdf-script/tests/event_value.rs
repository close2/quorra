//! `event.value` is text at every event, where `Field.value` of the same field reads as a number
//! (ADR 7653).
//!
//! Adobe's *JavaScript for Acrobat API Reference*, "event properties", gives `value` the type
//! "Various" and states no conversion rule; "Field properties" makes `Field.value` a number where a
//! text field's text is one. The rule pinned here is ADR 7653's documented choice: `event.value` is
//! the field's text at every event, because producers' own scripts read it as text at Format and
//! Validate — `var myString = event.value; … myString.length` — and would stop working if it were
//! a number. Every expected value is the script's own string arithmetic on the text handed.

#![cfg(feature = "engine")]
#![expect(
    clippy::expect_used,
    reason = "test code: an explanatory panic is the intended failure"
)]

use pdf_model::action::Trigger as AnnotationTrigger;
use pdf_model::aform::Trigger;
use pdf_model::view::{
    Alignment, BorderStyle, Display, FieldState, FieldType, ScriptSite, WidgetState,
};
use pdf_script::{Budget, Ending, Event, Outcome, Realm, Request};

/// A text field's state.
fn field(name: &str, value: &str) -> FieldState {
    FieldState {
        name: name.to_owned(),
        kind: FieldType::Text,
        value: value.to_owned(),
        flags: 0,
        char_limit: None,
        page: Some(0),
        widgets: vec![WidgetState {
            display: Display::Visible,
            text_color: None,
            fill_color: None,
            stroke_color: None,
            border_style: BorderStyle::Solid,
            alignment: Alignment::Left,
            line_width: 1.0,
            text_size: None,
            text_font: String::new(),
            rect: [10.0, 10.0, 210.0, 40.0],
            captions: Default::default(),
            on_state: None,
        }],
        options: Vec::new(),
        selected: Vec::new(),
    }
}

/// A request for `script` at `site`, on `field`, telling the realm of `fields`.
fn request(site: ScriptSite, field: &str, script: &str, fields: Vec<FieldState>) -> Request {
    Request {
        site,
        field: field.to_owned(),
        label: "library".to_owned(),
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
        page: 1,
        pages: 4,
        dirty: false,
        document: None,
        view: pdf_model::view::WindowView::default(),
        moment: 1_704_465_015_000,
        utc_offset_seconds: 0,
    }
}

/// Runs `script` at `site` on the field `Amount`, a field of `kind` holding `value`, with
/// `event.value` handed as `value`.
fn run(site: ScriptSite, kind: FieldType, value: &str, script: &str) -> Outcome {
    let mut realm = Realm::new(Budget::FIELD_EVENT).expect("a realm");
    let mut asked = request(
        site,
        "Amount",
        script,
        vec![FieldState {
            kind,
            ..field("Amount", value)
        }],
    );
    value.clone_into(&mut asked.event.value);
    let ran = realm.run(&asked);
    assert_eq!(ran.ending, Ending::Finished, "{ran:?}");
    ran
}

/// Review 2336's S04 test, answered the other way: at a format, `event.value + 1` on `"5"` is
/// string concatenation, since `event.value` is the field's text.
#[test]
fn a_format_concatenates_onto_the_text() {
    let ran = run(
        ScriptSite::Field(Trigger::Format),
        FieldType::Text,
        "5",
        "event.value = event.value + 1;",
    );
    assert_eq!(ran.value.as_deref(), Some("51"), "{ran:?}");
}

/// A validate reads the committed value as text, its `length` and its characters, as a producer's
/// digit-count check does.
#[test]
fn a_validate_reads_text_and_its_length() {
    let ran = run(
        ScriptSite::Field(Trigger::Validate),
        FieldType::Text,
        "012345678",
        r#"var digits = event.value;
           event.rc = typeof digits === "string" && digits.length === 9 && digits.charAt(0) === "0";"#,
    );
    assert!(ran.rc, "{ran:?}");
    assert_eq!(
        ran.value, None,
        "a validate that writes nothing hands back nothing"
    );
}

/// A calculation's `event.value` starts as the field's text too; a script that wants the number
/// asks `Field.value`, which answers one.
#[test]
fn a_calculation_starts_from_the_text_and_field_value_is_the_number() {
    let ran = run(
        ScriptSite::Field(Trigger::Calculate),
        FieldType::Text,
        "2.5",
        r#"event.value = (typeof event.value) + "/" + (typeof this.getField("Amount").value);"#,
    );
    assert_eq!(ran.value.as_deref(), Some("string/number"), "{ran:?}");
}

/// Focus and the keystroke are handed text as well.
#[test]
fn focus_and_keystroke_read_text() {
    for site in [
        ScriptSite::Annotation(AnnotationTrigger::Focus),
        ScriptSite::Field(Trigger::Keystroke),
    ] {
        let ran = run(
            site,
            FieldType::Text,
            "3",
            r#"if (typeof event.value !== "string") throw new Error("not text");"#,
        );
        assert!(ran.rc, "{site:?} {ran:?}");
    }
}

/// A script that reads `event.value` and writes nothing hands back nothing: `"5.00"` stands as it
/// is.
#[test]
fn a_read_value_is_handed_back_as_it_was() {
    let ran = run(
        ScriptSite::Field(Trigger::Format),
        FieldType::Text,
        "5.00",
        "var doubled = event.value * 2;",
    );
    assert_eq!(ran.value, None, "{ran:?}");
}
