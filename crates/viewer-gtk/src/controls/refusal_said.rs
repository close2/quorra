//! A person's click a field refuses is said through the change sink, which reaches the window's
//! status line, rather than only on standard error: Table 229 bit 15's `NoToggleToOff` keeps the
//! selected radio button on, and the click undone on the screen comes with its reason (review
//! 2393, H05). Run under a display: `xvfb-run -a cargo test -p viewer-gtk --lib refusal_said`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::prelude::*;
use pdf_model::form::Control;
use pdf_model::view::FieldName;
use pdf_syntax::ObjectId;
use viewer_core::{FormField, FormWidget};

use super::{FieldChange, build};

/// The selected button of a `NoToggleToOff` set, clicked off, stays on and says why.
#[gtk4::test]
fn a_selected_radio_button_clicked_off_says_why_it_stays() {
    let field = FormField {
        name: FieldName {
            qualified: "choice".into(),
            alternative: None,
        },
        control: Control::RadioButton {
            on: true,
            no_toggle_to_off: true,
            in_unison: false,
        },
        value: None,
        displayed: None,
        read_only: false,
        required: false,
        no_export: false,
        widgets: vec![FormWidget {
            annotation: ObjectId {
                number: 4,
                generation: 0,
            },
            quad: [0.0, 0.0, 20.0, 0.0, 20.0, 20.0, 0.0, 20.0],
            on_state: Some("A".into()),
            export: None,
            on: true,
            words_turned: false,
        }],
    };
    let seen = Rc::new(RefCell::new(Vec::new()));
    let target = Rc::clone(&seen);
    let change: Rc<dyn Fn(FieldChange)> = Rc::new(move |event| target.borrow_mut().push(event));
    let placed = build(
        &field,
        &field.widgets[0],
        &Rc::new(Cell::new(false)),
        &change,
    )
    .expect("the field builds a control");
    let button = placed
        .widget
        .downcast::<gtk4::CheckButton>()
        .expect("a check button");
    assert!(button.is_active());
    button.set_active(false);
    assert!(button.is_active(), "Table 229 bit 15: the button stays on");
    let said: Vec<String> = seen
        .borrow()
        .iter()
        .filter_map(|change| match change {
            FieldChange::Said(said) => Some(said.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(said.len(), 1, "{:?}", seen.borrow());
    assert!(said[0].contains("choice"), "{said:?}");
}
