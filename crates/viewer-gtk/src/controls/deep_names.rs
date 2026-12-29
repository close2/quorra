//! Review 2496's B01 in this host's controls: a chain of 4096 text fields, each `/T` one 64 KiB
//! string, each field placed as an entry (ADR 4762). A field's name joins every ancestor's partial
//! name, so a control holding its name as text — its tooltip, its signals' closures — held `d²/2`
//! partial names for the chain, about 512 GiB. Each holds the field tree's link, and the text is
//! made when a person rests the pointer on the control or an edit is addressed.
//! Run under a display: `xvfb-run -a cargo test -p viewer-gtk --lib deep_names`.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "test code: a fixture's numbers are small sums"
)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gtk4::prelude::*;
use pdf_model::form::{Control, TextControl};
use pdf_model::view::{FieldName, QualifiedName};
use pdf_syntax::ObjectId;
use viewer_core::{FormField, FormWidget};

use super::{FieldChange, build, named_aloud, tooltip};

/// The chain's depth, as `pdf-model`'s `tests/hostile_forms.rs` builds it.
const LEVELS: usize = 4096;
/// The short chain's depth, built first: 64 levels written as text are 2016 partial names, 132 MB.
const SHORT: usize = 64;
/// Each level's partial name's length: one 64 KiB `/T`, the same string at every level.
const PARTIAL: usize = 64 << 10;

/// One text field a level, each the child of the one above, each with one widget.
fn chain(levels: usize) -> Vec<FormField> {
    let partial: Arc<str> = Arc::from("a".repeat(PARTIAL));
    let mut name = QualifiedName::root(Arc::clone(&partial));
    let mut fields = Vec::with_capacity(levels);
    for level in 0..levels {
        if level > 0 {
            name = name.child(Arc::clone(&partial));
        }
        fields.push(FormField {
            name: FieldName {
                qualified: name.clone(),
                alternative: None,
            },
            control: Control::Text(TextControl::default()),
            value: None,
            displayed: None,
            read_only: false,
            required: false,
            no_export: false,
            widgets: vec![FormWidget {
                annotation: ObjectId::new(u32::try_from(level + 10).expect("small"), 0),
                quad: [0.0, 0.0, 100.0, 0.0, 100.0, 30.0, 0.0, 30.0],
                on_state: None,
                export: None,
                on: false,
                words_turned: false,
            }],
        });
    }
    fields
}

/// The process's high-water mark, from `/proc`.
fn high_water() -> String {
    std::fs::read_to_string("/proc/self/status")
        .unwrap_or_default()
        .lines()
        .find(|line| line.starts_with("VmHWM"))
        .map_or_default(str::to_owned)
}

/// Every control of the chain is placed holding no name as text, the short chain first so that a
/// control writing its name out fails on 132 MB before the long one asks for half a tebibyte; and
/// what one sends when a person types into it names its field whole.
#[gtk4::test]
fn a_deep_chains_controls_hold_each_name_as_one_link() {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let target = Rc::clone(&seen);
    let change: Rc<dyn Fn(FieldChange)> = Rc::new(move |event| target.borrow_mut().push(event));
    let suppress = Rc::new(Cell::new(false));
    for levels in [SHORT, LEVELS] {
        let fields = chain(levels);
        let started = Instant::now();
        let placed: Vec<_> = fields
            .iter()
            .map(|field| {
                build(field, &field.widgets[0], &suppress, &change)
                    .expect("a text field builds an entry")
            })
            .collect();
        println!(
            "B01 in GTK, {levels} levels: placed in {:?}, {}",
            started.elapsed(),
            high_water()
        );
        assert!(
            placed
                .iter()
                .all(|placed| placed.widget.has_tooltip() && placed.widget.tooltip_text().is_none()),
            "each control asks for its tooltip when it is shown, and holds no text of it"
        );
        let bottom = placed
            .last()
            .and_then(|placed| placed.widget.clone().downcast::<gtk4::Entry>().ok())
            .expect("the bottom field's entry");
        bottom.set_text("v");
        let sent = seen.take();
        let Some(FieldChange::Set { field, .. }) = sent.first() else {
            panic!("typing sends the value: {} change(s)", sent.len());
        };
        assert_eq!(
            field.len(),
            levels * (PARTIAL + 1) - 1,
            "the edit names the field whole, joining every level's"
        );
    }
}

/// The process's high-water mark in kibibytes, from `/proc`; `nextest` runs each test in a process
/// of its own, so a rise across a call is that call's.
fn high_water_kib() -> usize {
    high_water()
        .split_whitespace()
        .nth(1)
        .and_then(|kib| kib.parse().ok())
        .unwrap_or(0)
}

/// With an assistive technology listening, each control is told its field's name as text (ADR 4926): the name bounded at `viewer_accessibility::NAME_BYTES`, so the short
/// chain's 64 controls raise the high-water mark by far less than the 132 MB their names written
/// whole would take, and the whole chain is placed.
#[gtk4::test]
fn a_listened_to_chains_controls_are_named_within_a_bound() {
    let change: Rc<dyn Fn(FieldChange)> = Rc::new(|_| {});
    let suppress = Rc::new(Cell::new(false));
    for levels in [SHORT, LEVELS] {
        let fields = chain(levels);
        let before = high_water_kib();
        let started = Instant::now();
        let placed: Vec<_> = fields
            .iter()
            .map(|field| {
                build(field, &field.widgets[0], &suppress, &change)
                    .expect("a text field builds an entry")
            })
            .collect();
        named_aloud(&placed, &fields);
        let risen = high_water_kib().saturating_sub(before);
        println!(
            "B01 in GTK, {levels} levels named: placed in {:?}, high water up {risen} KiB",
            started.elapsed()
        );
        assert_eq!(placed.len(), levels);
        if levels == SHORT {
            assert!(
                risen < 32 << 10,
                "64 named controls raised the high-water mark {risen} KiB"
            );
        }
    }
}

/// ISO 32000-2 §14.9.3's name reaches an assistive technology as the control's *name*: GTK's
/// accessible label on the control, and on the text inside an entry, which is what has the keyboard
/// (ADR 11121). A control nobody listens to has none, and neither has a field with nothing to be
/// called by. The names' words are `viewer_accessibility::control_name`'s own tests'.
#[gtk4::test]
fn a_control_is_named_on_the_bus_once_somebody_listens() {
    let change: Rc<dyn Fn(FieldChange)> = Rc::new(|_| {});
    let suppress = Rc::new(Cell::new(false));
    let has_a_label = |widget: &gtk4::Widget| {
        gtk4::test_accessible_has_property(widget, gtk4::AccessibleProperty::Label)
    };
    let mut fields = chain(2);
    let placed = super::build_all(&fields, &suppress, &change);
    let entry = placed[1]
        .widget
        .downcast_ref::<gtk4::Entry>()
        .expect("a text field's entry");
    let text = entry
        .delegate()
        .and_then(|text| text.dynamic_cast::<gtk4::Widget>().ok())
        .expect("the text inside it");
    assert!(!has_a_label(&placed[1].widget), "nobody is listening");
    named_aloud(&placed, &fields);
    assert!(has_a_label(&placed[1].widget), "the entry is unnamed");
    assert!(has_a_label(&text), "what has the keyboard is unnamed");

    fields[0].name.alternative = Some(String::new());
    let placed = super::build_all(&fields, &suppress, &change);
    named_aloud(&placed, &fields);
    assert!(
        !has_a_label(&placed[0].widget),
        "an empty /TU names nothing"
    );
}

/// What a person is shown on resting the pointer is §14.9.3's name, the field's whole name where it
/// states no `/TU`, and Table 227 bit 2 beside it.
#[test]
fn a_tooltip_shows_the_whole_name() {
    let top = QualifiedName::root("form");
    let name = FieldName {
        qualified: top.child("total"),
        alternative: None,
    };
    assert_eq!(tooltip(&name, false), "form.total");
    assert_eq!(tooltip(&name, true), "form.total (required)");
    let alternative = FieldName {
        qualified: top.child("total"),
        alternative: Some("Total due".to_owned()),
    };
    assert_eq!(tooltip(&alternative, false), "Total due");
}
