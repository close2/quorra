//! A control over words that lie turned is unseen until it has the keyboard, and is then as wide as the
//! longer side of its rectangle (ADR 11251). Run under a display:
//! `xvfb-run -a cargo test -p viewer-gtk --lib turned_words`.

use std::cell::Cell;
use std::rc::Rc;

use gtk4::prelude::*;
use pdf_model::form::{Control, TextControl};
use pdf_model::view::{FieldName, ShownValue};
use pdf_syntax::ObjectId;
use viewer_core::{FormField, FormWidget};

use super::{build_all, place};

/// A line of a page turned by a quarter: twenty wide and two hundred tall on the screen.
fn field(name: &str, number: u32, words_turned: bool) -> FormField {
    FormField {
        name: FieldName {
            qualified: name.into(),
            alternative: None,
        },
        control: Control::Text(TextControl::default()),
        value: Some(ShownValue {
            text: "words".to_owned(),
            obscured: false,
        }),
        displayed: None,
        read_only: false,
        required: false,
        no_export: false,
        widgets: vec![FormWidget {
            annotation: ObjectId::new(number, 0),
            quad: [40.0, 210.0, 40.0, 10.0, 60.0, 10.0, 60.0, 210.0],
            on_state: None,
            export: None,
            on: false,
            words_turned,
        }],
    }
}

#[gtk4::test]
fn a_control_over_turned_words_is_seen_while_it_has_the_keyboard() {
    let suppress = Rc::new(Cell::new(false));
    let fields = [field("turned", 7, true), field("upright", 8, false)];
    let placed = build_all(&fields, &suppress, &(Rc::new(|_| {}) as Rc<dyn Fn(_)>));
    let page = gtk4::Fixed::new();
    for control in &placed {
        page.put(&control.widget, 0.0, 0.0);
    }
    let lay = |focused: Option<&gtk4::Widget>| {
        place(&placed, &fields, (1.0, focused), &[], &suppress, |_, _| {});
        let turned = &placed[0].widget;
        (
            turned.opacity(),
            turned.width_request(),
            turned.height_request(),
        )
    };
    assert_eq!(lay(None), (0.0, 20, 200), "the page draws the words");
    assert_eq!(lay(Some(&placed[0].widget)), (1.0, 200, 20), "typed into");
    assert_eq!(
        page.last_child().as_ref(),
        Some(&placed[0].widget),
        "over the control it lies across"
    );
    assert_eq!(lay(Some(&placed[1].widget)), (0.0, 20, 200), "left again");
    assert!((placed[1].widget.opacity() - 1.0).abs() < f64::EPSILON);
}
