//! The bytes a request and an outcome cross a process boundary as (RFC 0008 section 6.2).

use std::time::Duration;

use pdf_model::action::Trigger as AnnotationTrigger;
use pdf_model::aform::Trigger;
use pdf_model::view::{
    Alignment, AnnotationChange, AnnotationReach, AnnotationState, BorderStyle, Colour, Display,
    DocumentState, DocumentTrigger, FieldState, FieldType, Property, ScriptEdit, ScriptSite,
    TextFlag, WidgetState,
};
use pdf_script::wire::{WireError, decode_outcome, decode_request, encode_outcome, encode_request};
use pdf_script::{Ending, Event, Exceeded, Outcome, Refusal, RefusalKind, Request};

/// A choice field's `/Opt`: a pair, then a text string.
fn options() -> Vec<pdf_model::form::Choice> {
    vec![
        pdf_model::form::Choice {
            export: Some("r".to_owned()),
            label: "Red".to_owned(),
        },
        pdf_model::form::Choice {
            export: None,
            label: "Grün".to_owned(),
        },
    ]
}

/// Two pages as a realm is told of them: one labelled and turned, one neither.
fn pages() -> Vec<pdf_model::view::PageState> {
    vec![
        pdf_model::view::PageState {
            label: Some("iv".to_owned()),
            boxes: [[0.0, 0.0, 612.0, 792.0]; 5],
            rotate: 270,
            words: Some(vec!["Größe,".to_owned(), "word".to_owned()]),
        },
        pdf_model::view::PageState {
            label: None,
            boxes: [[1.5, -2.0, 3.0, 4.0]; 5],
            rotate: 0,
            words: None,
        },
    ]
}

/// Two annotations as a realm is told of them, every member of each stated.
fn annotations() -> Vec<AnnotationState> {
    vec![
        AnnotationState {
            number: 12,
            generation: 1,
            page: 2,
            kind: "Text".to_owned(),
            rect: [1.5, 2.0, 30.0, 40.25],
            name: Some("note".to_owned()),
            contents: "é".to_owned(),
            author: None,
            modified: Some(1_704_465_015_000),
            hidden: true,
            read_only: false,
            reach: AnnotationReach {
                printed: true,
                viewed: false,
                interactive: true,
            },
            popup_open: Some(true),
        },
        AnnotationState {
            number: 13,
            generation: 0,
            page: 2,
            kind: "FreeText".to_owned(),
            rect: [0.0; 4],
            name: None,
            contents: String::new(),
            author: Some("Ann".to_owned()),
            modified: None,
            hidden: false,
            read_only: true,
            reach: AnnotationReach {
                printed: false,
                viewed: true,
                interactive: false,
            },
            popup_open: None,
        },
    ]
}

/// Two outline items, the second a child of the first, bold and italic (ADR 1934).
fn outline() -> Vec<pdf_model::view::BookmarkState> {
    vec![
        pdf_model::view::BookmarkState {
            number: 12,
            generation: 1,
            parent: None,
            name: "Chapter".to_owned(),
            open: true,
            style: 0,
            colour: [0.0; 3],
        },
        pdf_model::view::BookmarkState {
            number: 13,
            generation: 0,
            parent: Some(0),
            name: "Section é".to_owned(),
            open: false,
            style: 3,
            colour: [1.0, 0.5, 0.25],
        },
    ]
}

fn request(site: ScriptSite) -> Request {
    Request {
        site,
        field: "Total.Amount".to_owned(),
        label: "library".to_owned(),
        script: "if (event.willCommit) event.value = 'é';".to_owned(),
        event: Event {
            value: "12".to_owned(),
            change: "€".to_owned(),
            selection_start: 1,
            selection_end: 2,
            will_commit: true,
            commit_key: 0,
            field_full: false,
            change_ex: String::new(),
            source: "Line.1".to_owned(),
            shift: true,
            modifier: false,
            key_down: true,
            rich_value: "<body><p>é</p></body>".to_owned(),
        },
        fields: vec![FieldState {
            name: "Total.Amount".to_owned(),
            kind: FieldType::ComboBox,
            value: "12".to_owned(),
            flags: 1 << 17,
            char_limit: Some(8),
            page: None,
            widgets: vec![
                WidgetState {
                    display: Display::NoPrint,
                    text_color: Some(Colour::Rgb([1.0, 0.0, 0.5])),
                    fill_color: Some(Colour::Transparent),
                    stroke_color: None,
                    border_style: BorderStyle::Underline,
                    alignment: Alignment::Right,
                    line_width: 2.5,
                    text_size: Some(0.0),
                    text_font: "Times-Roman".to_owned(),
                    rect: [1.0, 2.5, 3.0, -4.0],
                    captions: Default::default(),
                    on_state: None,
                },
                WidgetState {
                    display: Display::Hidden,
                    text_color: None,
                    fill_color: Some(Colour::Gray(0.25)),
                    stroke_color: Some(Colour::Cmyk([0.0, 0.5, 1.0, 0.0])),
                    border_style: BorderStyle::Beveled,
                    alignment: Alignment::Center,
                    line_width: 1.0,
                    text_size: None,
                    text_font: String::new(),
                    rect: [10.0, 20.0, 30.0, 40.0],
                    captions: ["Yes".to_owned(), String::new(), "Over".to_owned()],
                    on_state: Some("On".to_owned()),
                },
            ],
            options: options(),
            selected: vec![0, 1],
        }],
        page: 3,
        pages: 9,
        dirty: false,
        document: Some(DocumentState {
            annotations: annotations(),
            pages: pages(),
            layers: vec![pdf_model::view::Layer {
                number: 7,
                generation: 0,
                name: "Both".to_owned(),
                on: true,
                initially_on: false,
                locked: false,
                intent: vec!["View".to_owned(), "Design".to_owned()],
            }],
            outline: Some(outline()),
            fields: Some(vec!["Total.Amount".to_owned(), "Ordre é".to_owned()]),
            ..DocumentState::default()
        }),
        view: WINDOW,
        moment: 1_704_465_015_000,
        utc_offset_seconds: -3600,
    }
}

/// A window drawn at a fixed magnification in Table 29's two-page arrangement (ADR 1736).
const WINDOW: pdf_model::view::WindowView = pdf_model::view::WindowView {
    zoom: Some(133.25),
    zoom_type: pdf_model::view::ZoomType::NoVary,
    layout: pdf_model::viewer_preferences::PageLayout::TwoPageLeft,
};

/// A URL a script asks to have opened, and the submit-form actions it states, with and without a
/// list of fields (ADR 7253).
fn request_edits() -> Vec<ScriptEdit> {
    vec![
        ScriptEdit::Launch {
            url: "https://example.org/".to_owned(),
        },
        ScriptEdit::Submit {
            url: "https://example.org/cgi".to_owned(),
            fields: Some(vec!["name".to_owned(), String::new()]),
            flags: pdf_model::action::SubmitFlags(0b10_0000_0110),
            charset: Some("utf-8".to_owned()),
        },
        ScriptEdit::Submit {
            url: String::new(),
            fields: None,
            flags: pdf_model::action::SubmitFlags(0),
            charset: None,
        },
    ]
}

/// One change of each kind to the window's view (ADR 1736), steps along its history (ADR 2805),
/// and a field's `/Opt` rewritten (ADR 1737).
fn view_and_option_edits() -> Vec<ScriptEdit> {
    use pdf_model::destination::View;
    use pdf_model::view::{ViewChange, ZoomType};
    vec![
        ScriptEdit::View {
            change: ViewChange::Zoom(250.0),
        },
        ScriptEdit::View {
            change: ViewChange::ZoomType(ZoomType::FitVisibleWidth),
        },
        ScriptEdit::View {
            change: ViewChange::Layout(pdf_model::viewer_preferences::PageLayout::OneColumn),
        },
        ScriptEdit::View {
            change: ViewChange::Scroll {
                page: 2,
                x: -1.5,
                y: 800.0,
            },
        },
        // Every form of Table 149's view, a null among them (ADR 1751).
        ScriptEdit::View {
            change: ViewChange::Destination {
                page: 1,
                view: View::Xyz {
                    left: Some(72.0),
                    top: None,
                    zoom: Some(1.5),
                },
            },
        },
        // A run's steps along the history of views, back and forward (ADR 2805).
        ScriptEdit::View {
            change: ViewChange::History(-3),
        },
        ScriptEdit::View {
            change: ViewChange::History(i32::MAX),
        },
        ScriptEdit::View {
            change: ViewChange::Destination {
                page: 0,
                view: View::FitR {
                    rect: [10.0, 20.0, 300.5, 400.0],
                },
            },
        },
    ]
    .into_iter()
    .chain(
        [
            View::Fit,
            View::FitH { top: Some(700.0) },
            View::FitV { left: None },
            View::FitB,
            View::FitBH { top: None },
            View::FitBV { left: Some(3.25) },
        ]
        .map(|view| ScriptEdit::View {
            change: ViewChange::Destination { page: 2, view },
        }),
    )
    .chain([ScriptEdit::Property {
        field: "Colour".to_owned(),
        widget: None,
        property: Property::Options(options()),
    }])
    // The three typographic members and the console's three requests (ADR 1762).
    .chain(
        [
            Property::LineWidth(3.0),
            Property::TextSize(0.0),
            Property::TextFont(pdf_model::view::FontName {
                base: "Times-Roman".to_owned(),
                resource: String::new(),
            }),
        ]
        .map(|property| ScriptEdit::Property {
            field: "Colour".to_owned(),
            widget: Some(0),
            property,
        }),
    )
    .chain(
        [
            pdf_model::view::ConsoleCommand::Show,
            pdf_model::view::ConsoleCommand::Hide,
            pdf_model::view::ConsoleCommand::Clear,
        ]
        .map(ScriptEdit::Console),
    )
    // An outline item executed (ADR 1934).
    .chain([ScriptEdit::Bookmark {
        number: 12,
        generation: 1,
    }])
    .collect()
}

fn outcome() -> Outcome {
    Outcome {
        rc: false,
        value: Some("$1.00".to_owned()),
        change: None,
        edits: vec![
            ScriptEdit::Value {
                field: "Total".to_owned(),
                value: "3".to_owned(),
            },
            ScriptEdit::Property {
                field: "Total".to_owned(),
                widget: None,
                property: Property::TextColor(Colour::Cmyk([0.0, 0.1, 0.2, 0.3])),
            },
            ScriptEdit::Property {
                field: "Total".to_owned(),
                widget: Some(1),
                property: Property::Display(Display::Hidden),
            },
            ScriptEdit::Reset {
                fields: vec!["A".to_owned(), "B".to_owned()],
            },
            ScriptEdit::Calculate,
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
            ScriptEdit::GoTo { page: 3 },
            ScriptEdit::Annotation {
                number: 12,
                generation: 1,
                change: AnnotationChange::Hidden(false),
            },
            ScriptEdit::Annotation {
                number: 12,
                generation: 1,
                change: AnnotationChange::PopupOpen(true),
            },
            ScriptEdit::Annotation {
                number: 13,
                generation: 0,
                change: AnnotationChange::Contents("retyped".to_owned()),
            },
            ScriptEdit::Choose {
                field: "Colour".to_owned(),
                indices: vec![0, 2],
            },
            ScriptEdit::Destination {
                name: "chapter5".to_owned(),
            },
            ScriptEdit::Calculation { on: false },
        ]
        .into_iter()
        .chain(view_and_option_edits())
        .chain(request_edits())
        .collect(),
        ending: Ending::Exceeded(Exceeded::Wall(Duration::from_millis(100))),
        refusals: vec![
            Refusal {
                member: "app.launchURL".to_owned(),
                kind: RefusalKind::Excluded("leaves the machine".to_owned()),
            },
            Refusal {
                member: "event.commitKey".to_owned(),
                kind: RefusalKind::NotBridged,
            },
        ],
        log: vec!["one".to_owned(), "two".to_owned()],
        notes: vec!["a note".to_owned()],
    }
}

#[test]
fn a_request_and_an_outcome_come_back_as_they_went() {
    for site in [
        ScriptSite::Field(Trigger::Calculate),
        ScriptSite::Annotation(AnnotationTrigger::PageInvisible),
        ScriptSite::Page(pdf_model::action::PageTrigger::Close),
        ScriptSite::OpenAction,
        ScriptSite::Library,
        ScriptSite::Timer,
        ScriptSite::Outline {
            number: 12,
            generation: 1,
        },
    ]
    .into_iter()
    .chain(DocumentTrigger::ALL.map(ScriptSite::Document))
    {
        assert_eq!(
            decode_request(&encode_request(&request(site))).expect("decodes"),
            request(site)
        );
    }
    assert_eq!(
        decode_outcome(&encode_outcome(&outcome())).expect("decodes"),
        outcome()
    );
}

#[test]
fn every_cut_of_an_encoding_is_refused_and_nothing_follows_one() {
    let bytes = encode_outcome(&outcome());
    for end in 0..bytes.len() {
        assert!(decode_outcome(bytes.get(..end).expect("a prefix")).is_err());
    }
    let mut longer = bytes;
    longer.push(0);
    assert_eq!(decode_outcome(&longer), Err(WireError::Trailing(1)));
}

#[test]
fn another_version_is_refused_rather_than_misread() {
    let mut bytes = encode_request(&request(ScriptSite::Library));
    if let Some(first) = bytes.first_mut() {
        *first = 1;
    }
    assert_eq!(decode_request(&bytes), Err(WireError::Version(1)));
}

#[test]
fn a_hostile_length_asks_for_nothing() {
    let mut bytes = vec![pdf_script::wire::VERSION, 4];
    bytes.extend_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(decode_request(&bytes), Err(WireError::Truncated));
}

#[test]
fn every_budget_comes_back_as_it_went() {
    for exceeded in [
        Exceeded::Wall(Duration::from_millis(100)),
        Exceeded::Steps(7),
        Exceeded::LoopIterations(8),
        Exceeded::Recursion(9),
        Exceeded::Stack(10),
        Exceeded::Nesting(256),
        Exceeded::Elements {
            asked: 3,
            ceiling: 2,
        },
        Exceeded::StringUnits {
            asked: 5,
            ceiling: 4,
        },
        Exceeded::Edits(4096),
        Exceeded::EditBytes(8 << 20),
    ] {
        let sent = Outcome {
            ending: Ending::Exceeded(exceeded),
            ..outcome()
        };
        assert_eq!(
            decode_outcome(&encode_outcome(&sent)).expect("decodes"),
            sent
        );
    }
}

/// The realm refuses a script a number outside its member's range, and the realm is in the worker:
/// the reader of its answer asks the same, so that no NaN is stored on a field, where §7.3.3 has no
/// syntax to save one.
#[test]
fn a_number_no_script_may_state_is_refused_where_the_answer_is_read() {
    use pdf_model::destination::View;
    use pdf_model::view::ViewChange;

    let property = |property| ScriptEdit::Property {
        field: "Total".to_owned(),
        widget: None,
        property,
    };
    let view = |change| ScriptEdit::View { change };
    let decoded = |edit: ScriptEdit| {
        decode_outcome(&encode_outcome(&Outcome {
            edits: vec![edit],
            ..outcome()
        }))
    };
    let nan = f64::NAN;
    let infinite = f64::INFINITY;
    for refused in [
        property(Property::LineWidth(nan)),
        property(Property::LineWidth(infinite)),
        property(Property::LineWidth(-1.0)),
        property(Property::TextSize(nan)),
        property(Property::TextSize(-1.0)),
        property(Property::TextSize(32768.0)),
        property(Property::FillColor(Colour::Gray(nan))),
        property(Property::StrokeColor(Colour::Rgb([0.0, infinite, 0.0]))),
        property(Property::TextColor(Colour::Cmyk([0.0, 0.0, 0.0, nan]))),
        view(ViewChange::Zoom(nan)),
        view(ViewChange::Zoom(8.0)),
        view(ViewChange::Scroll {
            page: 0,
            x: 1.0,
            y: nan,
        }),
        view(ViewChange::Destination {
            page: 0,
            view: View::FitH {
                top: Some(f32::NAN),
            },
        }),
        view(ViewChange::Destination {
            page: 0,
            view: View::FitR {
                rect: [0.0, 0.0, f32::INFINITY, 1.0],
            },
        }),
    ] {
        let said = format!("{refused:?}");
        assert!(
            matches!(decoded(refused), Err(WireError::Invalid(_))),
            "{said}"
        );
    }
    for admitted in [
        property(Property::LineWidth(0.0)),
        property(Property::LineWidth(12.5)),
        property(Property::TextSize(0.0)),
        property(Property::TextSize(32767.0)),
        property(Property::FillColor(Colour::Rgb([0.0, 0.5, 1.0]))),
        view(ViewChange::Zoom(6400.0)),
        view(ViewChange::Zoom(8.33)),
        view(ViewChange::Destination {
            page: 0,
            view: View::FitH { top: None },
        }),
    ] {
        let read = decoded(admitted.clone()).expect("a number the realm admits");
        assert_eq!(read.edits, vec![admitted]);
    }
}
