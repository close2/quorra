//! ISO 32000-2 §12.7.4.1, Table 227 bit 1: a processor "shall not allow a user to change the value
//! of the field", and its widgets "should not respond to mouse clicks". A read-only field's control
//! holds its value, takes no pointer, and stays readable — focusable, not dimmed — and says both of
//! Table 227's first two bits to an assistive technology (ADR 8273). Run under a display: `xvfb-run -a cargo test -p viewer-gtk --lib
//! read_only`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::prelude::*;
use pdf_model::form::{Choice, ChoiceControl, Control, TextControl};
use pdf_model::view::FieldName;
use pdf_syntax::ObjectId;
use viewer_core::{FormField, FormWidget};

use super::{FieldChange, build};

fn a_field(control: Control) -> FormField {
    FormField {
        name: FieldName {
            qualified: "held".into(),
            alternative: None,
        },
        control,
        value: None,
        displayed: None,
        read_only: true,
        required: true,
        no_export: false,
        widgets: vec![FormWidget {
            annotation: ObjectId {
                number: 9,
                generation: 0,
            },
            quad: [0.0, 0.0, 100.0, 0.0, 100.0, 60.0, 0.0, 60.0],
            on_state: None,
            export: None,
            on: false,
            words_turned: false,
        }],
    }
}

/// The control placed for `field` and what it sends.
fn placed(field: &FormField) -> (gtk4::Widget, Rc<RefCell<Vec<FieldChange>>>) {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let target = Rc::clone(&seen);
    let change: Rc<dyn Fn(FieldChange)> = Rc::new(move |event| target.borrow_mut().push(event));
    let placed = build(
        field,
        &field.widgets[0],
        &Rc::new(Cell::new(false)),
        &change,
    )
    .expect("the field builds a control");
    (placed.widget, seen)
}

/// A read-only text field is not editable and takes no pointer, and is neither dimmed nor taken
/// out of focus: the clause forbids changing the value and answering a click, not reading it.
#[gtk4::test]
fn a_read_only_text_field_is_not_editable_and_not_dimmed() {
    let (control, _) = placed(&a_field(Control::Text(TextControl::default())));
    let entry = control.downcast::<gtk4::Entry>().expect("an entry");
    assert!(!entry.is_editable(), "Table 227 bit 1: not changed");
    assert!(entry.is_sensitive(), "not drawn as unavailable");
    assert!(
        !entry.can_target(),
        "Table 227 bit 1: no response to mouse clicks"
    );
    // `GtkEntry` hands the keyboard to the `GtkText` inside it, so that is what must take focus.
    assert!(
        entry.can_focus() && entry.delegate().is_some_and(|text| text.is_focusable()),
        "selected and copied from the keyboard"
    );
}

/// A read-only list's selection is put back where it was, and nothing is sent.
#[gtk4::test]
fn a_read_only_lists_selection_is_put_back_and_nothing_is_sent() {
    let option = |label: &str| Choice {
        export: None,
        label: label.to_owned(),
    };
    let field = a_field(Control::Choice(ChoiceControl {
        options: vec![option("5"), option("7"), option("1")],
        ..ChoiceControl::default()
    }));
    let (control, seen) = placed(&field);
    assert!(control.is_sensitive(), "not drawn as unavailable");
    assert!(
        !control.can_target(),
        "Table 227 bit 1: no response to mouse clicks"
    );
    let model = control
        .downcast::<gtk4::ScrolledWindow>()
        .expect("the list sits in a scroller")
        .child()
        .and_downcast::<gtk4::ListView>()
        .expect("a ListView")
        .model()
        .expect("the list's selection model");
    model.select_item(2, true);
    assert!(!model.is_selected(2), "the selection is put back");
    assert!(seen.borrow().is_empty(), "{:?}", seen.borrow());
}
