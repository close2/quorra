//! Writes the `script_wire` fuzz target's seeds: every shape a run and a reply cross the worker's
//! wire in, encoded by the encoders the host and the worker use, so the seeds follow the format
//! when it moves.
//!
//! ```text
//! cargo run -p pdf-script-worker --example wire_seeds -- <directory>
//! ```
//!
//! A run is written as it crosses, starting with its version byte; a reply as its frame kind
//! followed by its payload, which is how the target reads one (`fuzz/fuzz_targets/script_wire.rs`).
//! Each seed is named by the shape it holds.

#![expect(clippy::print_stdout, reason = "an example prints what it wrote")]

use std::time::Duration;

use pdf_model::action::{PageTrigger, Trigger as AnnotationTrigger};
use pdf_model::aform::Trigger;
use pdf_model::view::{
    Alignment, BorderStyle, Colour, Display, DocumentTrigger, FieldState, FieldType, Property,
    ScriptEdit, ScriptEvent, ScriptSite, TextFlag, ViewChange, WidgetState, WindowView, ZoomType,
};
use pdf_model::viewer_preferences::PageLayout;
use pdf_model::xfa::{Class, FormError, FormLanguage, Occurrence, Scalar, Step};
use pdf_script::{Ending, Exceeded, Outcome, Refusal, RefusalKind, Request};
use pdf_script_worker::form_wire::{
    Done, FormAnswer, FormQuestion, FormRun, encode_answer, encode_form_run, encode_question,
};
use pdf_script_worker::wire::{
    DEFAULT_WALL, MAX_SCRIPT_BYTES, Reply, Run, encode_reply, encode_run,
};

/// A field as a realm is told of one.
fn field(name: &str, kind: FieldType, value: &str) -> FieldState {
    FieldState {
        name: name.to_owned(),
        kind,
        value: value.to_owned(),
        flags: 0,
        char_limit: Some(12),
        page: Some(0),
        widgets: vec![WidgetState {
            display: Display::Visible,
            text_color: Some(Colour::Gray(0.0)),
            fill_color: Some(Colour::Rgb([1.0, 1.0, 0.5])),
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
        options: if kind == FieldType::ComboBox {
            vec![
                pdf_model::form::Choice {
                    export: Some("r".to_owned()),
                    label: "Red".to_owned(),
                },
                pdf_model::form::Choice {
                    export: None,
                    label: "Green".to_owned(),
                },
            ]
        } else {
            Vec::new()
        },
        selected: if kind == FieldType::ComboBox {
            vec![1]
        } else {
            Vec::new()
        },
    }
}

/// A request at `site`, with `fields` told and the script left out, as a run carries one.
fn request(site: ScriptSite, fields: &[FieldState], value: &str, change: &str) -> Request {
    let event = ScriptEvent {
        site,
        field: if matches!(
            site,
            ScriptSite::Library | ScriptSite::OpenAction | ScriptSite::Document(_)
        ) {
            ""
        } else {
            "Total"
        },
        label: if site == ScriptSite::Library {
            "Library"
        } else {
            ""
        },
        script: "",
        value,
        change,
        selection: (0, value.len()),
        will_commit: change.is_empty(),
        source: if site == ScriptSite::Field(Trigger::Calculate) {
            "Amount"
        } else {
            ""
        },
        fields,
        page: 0,
        pages: 3,
        commit_key: None,
        field_full: false,
        change_ex: "",
        dirty: false,
        document: None,
        view: WindowView {
            zoom: Some(125.0),
            zoom_type: ZoomType::FitWidth,
            layout: PageLayout::TwoColumnLeft,
        },
        keys: pdf_model::view::Keys {
            shift: true,
            modifier: false,
            arrows: false,
        },
        rich_value: "",
    };
    Request::of(&event, 1_704_465_015_000, -3600)
}

/// A run at every site, with a script crossing and without, and one carrying a script at the
/// wire's bound.
fn runs() -> Vec<(String, Vec<u8>)> {
    let fields = [
        field("Total", FieldType::Text, "12.50"),
        field("Amount", FieldType::Text, "3"),
        field("Agree", FieldType::CheckBox, "Off"),
        field("Choice", FieldType::ComboBox, "é"),
    ];
    let sites = [
        ("keystroke", ScriptSite::Field(Trigger::Keystroke)),
        ("format", ScriptSite::Field(Trigger::Format)),
        ("validate", ScriptSite::Field(Trigger::Validate)),
        ("calculate", ScriptSite::Field(Trigger::Calculate)),
        ("annotation", ScriptSite::Annotation(AnnotationTrigger::Up)),
        ("page", ScriptSite::Page(PageTrigger::Open)),
        ("open-action", ScriptSite::OpenAction),
        ("library", ScriptSite::Library),
        ("will-save", ScriptSite::Document(DocumentTrigger::WillSave)),
    ];
    let mut seeds: Vec<(String, Vec<u8>)> = Vec::new();
    for (name, site) in sites {
        seeds.push((
            format!("run-{name}-new-script-all-fields"),
            encode_run(&Run {
                new_script: Some((0, "event.value = '<' + event.value + '>';".to_owned())),
                script: 0,
                request: request(site, &fields, "12", "x"),
                wall: DEFAULT_WALL,
            }),
        ));
        seeds.push((
            format!("run-{name}-held-script-no-fields"),
            encode_run(&Run {
                new_script: None,
                script: 3,
                request: request(site, &[], "", ""),
                wall: DEFAULT_WALL,
            }),
        ));
    }
    seeds.push((
        "run-script-at-the-bound".to_owned(),
        encode_run(&Run {
            new_script: Some((u32::MAX, "x".repeat(MAX_SCRIPT_BYTES))),
            script: u32::MAX,
            request: request(ScriptSite::Field(Trigger::Format), &fields[..1], "1", ""),
            wall: Duration::from_millis(u64::from(u32::MAX)),
        }),
    ));
    seeds
}

/// A worker's question, the reply that holds a script on a person's answer (ADR 1627).
fn asked() -> (String, Vec<u8>) {
    let (kind, payload) = encode_reply(&Reply::Asked(pdf_script::Question::Alert {
        message: "Reset the form?".to_owned(),
        icon: pdf_script::Icon::Question,
        buttons: pdf_script::Buttons::YesNo,
        title: Some("Form".to_owned()),
    }));
    let mut bytes = vec![kind];
    bytes.extend_from_slice(&payload);
    ("reply-asked".to_owned(), bytes)
}

/// An edit of each kind.
fn edits() -> Vec<ScriptEdit> {
    vec![
        ScriptEdit::Value {
            field: "Amount".to_owned(),
            value: "4".to_owned(),
        },
        ScriptEdit::Property {
            field: "Total".to_owned(),
            widget: None,
            property: Property::FillColor(Colour::Cmyk([0.0, 0.1, 0.2, 0.3])),
        },
        ScriptEdit::Property {
            field: "Total".to_owned(),
            widget: None,
            property: Property::TextFlag(TextFlag::Comb, true),
        },
        ScriptEdit::Focus {
            field: "Total".to_owned(),
            widget: None,
        },
        ScriptEdit::Focus {
            field: "Total".to_owned(),
            widget: Some(1),
        },
        ScriptEdit::Property {
            field: "Send".to_owned(),
            widget: None,
            property: Property::Caption(pdf_model::view::Face::Rollover, "Send it".to_owned()),
        },
        ScriptEdit::Layer {
            number: 12,
            generation: 0,
            on: false,
        },
        ScriptEdit::GoTo { page: 2 },
        ScriptEdit::Choose {
            field: "Colour".to_owned(),
            indices: vec![0, 2],
        },
        ScriptEdit::Destination {
            name: "chapter5".to_owned(),
        },
        ScriptEdit::Calculation { on: false },
        ScriptEdit::View {
            change: ViewChange::Zoom(200.0),
        },
        ScriptEdit::View {
            change: ViewChange::ZoomType(ZoomType::FitVisibleWidth),
        },
        ScriptEdit::View {
            change: ViewChange::Layout(PageLayout::TwoPageRight),
        },
        ScriptEdit::View {
            change: ViewChange::Scroll {
                page: 1,
                x: 306.0,
                y: 396.0,
            },
        },
        ScriptEdit::View {
            change: ViewChange::Destination {
                page: 1,
                view: pdf_model::destination::View::Xyz {
                    left: Some(72.0),
                    top: None,
                    zoom: Some(2.0),
                },
            },
        },
        ScriptEdit::View {
            change: ViewChange::Destination {
                page: 0,
                view: pdf_model::destination::View::FitR {
                    rect: [10.0, 20.0, 300.0, 400.0],
                },
            },
        },
    ]
}

/// A reply of every ending, with every refusal kind and an edit of each kind, and a refusal.
fn replies() -> Vec<(String, Vec<u8>)> {
    let mut seeds = Vec::new();
    let refusals = vec![
        Refusal {
            member: "app.launchURL".to_owned(),
            kind: RefusalKind::Excluded("leaves the machine".to_owned()),
        },
        Refusal {
            member: "event.commitKey".to_owned(),
            kind: RefusalKind::NotBridged,
        },
        Refusal {
            member: "this.getField(\"Elsewhere\")".to_owned(),
            kind: RefusalKind::Unreachable("no such field".to_owned()),
        },
        Refusal {
            member: "AFNumber_Format".to_owned(),
            kind: RefusalKind::Library("two arguments".to_owned()),
        },
    ];
    let edits = edits();
    let endings = [
        ("finished", Ending::Finished),
        (
            "wall",
            Ending::Exceeded(Exceeded::Wall(Duration::from_millis(100))),
        ),
        ("steps", Ending::Exceeded(Exceeded::Steps(40_000_000))),
        ("loops", Ending::Exceeded(Exceeded::LoopIterations(100_000))),
        ("recursion", Ending::Exceeded(Exceeded::Recursion(512))),
        ("stack", Ending::Exceeded(Exceeded::Stack(10_240))),
        (
            "elements",
            Ending::Exceeded(Exceeded::Elements {
                asked: 5_000_000,
                ceiling: 1 << 20,
            }),
        ),
        (
            "units",
            Ending::Exceeded(Exceeded::StringUnits {
                asked: 1 << 30,
                ceiling: 1 << 24,
            }),
        ),
        ("edits", Ending::Exceeded(Exceeded::Edits(1 << 15))),
        ("edit_bytes", Ending::Exceeded(Exceeded::EditBytes(8 << 20))),
        ("threw", Ending::Threw("TypeError: null".to_owned())),
        ("unparsed", Ending::Unparsed("unexpected token".to_owned())),
        ("declined", Ending::Declined("not run".to_owned())),
    ];
    for (name, ending) in endings {
        let outcome = Outcome {
            rc: name != "finished",
            value: Some("$12.50".to_owned()),
            change: (name == "finished").then(|| "1".to_owned()),
            edits: if name == "finished" {
                edits.clone()
            } else {
                Vec::new()
            },
            ending,
            refusals: refusals.clone(),
            log: vec!["one".to_owned(), "two".to_owned()],
            notes: vec!["the script asked app.alert(\"Sure?\") and was cancelled".to_owned()],
        };
        let (kind, payload) = encode_reply(&Reply::Outcome(outcome));
        let mut bytes = vec![kind];
        bytes.extend_from_slice(&payload);
        seeds.push((format!("reply-outcome-{name}"), bytes));
    }
    let (kind, payload) = encode_reply(&Reply::Refused(
        "the run names script 3, which this worker does not hold".to_owned(),
    ));
    let mut bytes = vec![kind];
    bytes.extend_from_slice(&payload);
    seeds.push(("reply-refused".to_owned(), bytes));
    seeds.push(asked());
    seeds
}

/// A form's run in each language, and each question and answer of its conversation: the first byte of a
/// question or an answer is the kind it is framed under, as the target reads it.
fn forms() -> Vec<(String, Vec<u8>)> {
    let step = |name: &str, occurrence| Step {
        name: name.to_owned(),
        occurrence,
    };
    let framed = |(kind, bytes): (u8, Vec<u8>)| {
        let mut out = vec![kind];
        out.extend_from_slice(&bytes);
        out
    };
    vec![
        (
            "form-run".to_owned(),
            encode_form_run(&FormRun {
                node: 3,
                language: FormLanguage::FormCalc,
                steps_left: 100_000,
                wall: DEFAULT_WALL,
                script: "Total = Units * Price".to_owned(),
            }),
        ),
        (
            "form-run-javascript".to_owned(),
            encode_form_run(&FormRun {
                node: 3,
                language: FormLanguage::JavaScript,
                steps_left: 100_000,
                wall: DEFAULT_WALL,
                script: "Units.rawValue * Price.rawValue".to_owned(),
            }),
        ),
        (
            "form-question-resolve-from".to_owned(),
            framed(encode_question(&FormQuestion::ResolveFrom(
                7,
                vec![step("Cell", Occurrence::Every)],
            ))),
        ),
        (
            "form-question-resolve".to_owned(),
            framed(encode_question(&FormQuestion::Resolve(vec![
                step("$", Occurrence::Same),
                step("Row", Occurrence::Every),
                step("Cell", Occurrence::At(-2)),
                step("Next", Occurrence::Relative(1)),
            ]))),
        ),
        (
            "form-question-read".to_owned(),
            framed(encode_question(&FormQuestion::Read(5))),
        ),
        (
            "form-question-write".to_owned(),
            framed(encode_question(&FormQuestion::Write(
                5,
                Scalar::Text("12".to_owned()),
            ))),
        ),
        (
            "form-question-done".to_owned(),
            framed(encode_question(&FormQuestion::Done(Done {
                steps: 9,
                outcome: Ok(Scalar::Number(12.0)),
            }))),
        ),
        (
            "form-question-done-refused".to_owned(),
            framed(encode_question(&FormQuestion::Done(Done {
                steps: 0,
                outcome: Err("refused".to_owned()),
            }))),
        ),
        (
            "form-answer-nodes".to_owned(),
            framed(encode_answer(&FormAnswer::Nodes(Ok(vec![1, 2, 3])))),
        ),
        (
            "form-answer-value".to_owned(),
            framed(encode_answer(&FormAnswer::Value(Ok(Scalar::Number(4.5))))),
        ),
        (
            "form-answer-ack-refused".to_owned(),
            framed(encode_answer(&FormAnswer::Ack(Err(
                FormError::HoldsNoValue {
                    class: Class::Subform,
                },
            )))),
        ),
    ]
}

fn main() {
    let Some(directory) = std::env::args_os().nth(1) else {
        eprintln!("usage: wire_seeds <directory>");
        std::process::exit(2);
    };
    let directory = std::path::PathBuf::from(directory);
    if let Err(error) = std::fs::create_dir_all(&directory) {
        eprintln!("wire_seeds: {}: {error}", directory.display());
        std::process::exit(1);
    }
    let mut written = 0usize;
    for (name, bytes) in runs().iter().chain(&replies()).chain(&forms()) {
        match std::fs::write(directory.join(name), bytes) {
            Ok(()) => written = written.saturating_add(1),
            Err(error) => eprintln!("wire_seeds: {name}: {error}"),
        }
    }
    println!("wire_seeds: {written} seeds in {}", directory.display());
}
