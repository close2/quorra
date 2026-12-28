//! A field whose value or options hold U+0000, which ends a C string: shown with a character that
//! stands for it, and not cut by the next key (3174-H23, ADR 10547).

use std::cell::Cell;
use std::rc::Rc;

use gtk4::prelude::*;
use pdf_model::form::{Choice, ChoiceControl, Control, TextControl};
use viewer_core::Entered;

use super::made_again::{a_field, built};
use super::{FieldChange, write_back};

#[gtk4::test]
fn a_zero_character_is_shown_and_not_written_over() {
    let suppress = Rc::new(Cell::new(false));
    let choice = |editable| {
        Control::Choice(ChoiceControl {
            combo: true,
            editable,
            options: vec![Choice {
                export: None,
                label: "x\0y".to_owned(),
            }],
            ..ChoiceControl::default()
        })
    };
    let lines = Control::Text(TextControl {
        multiline: true,
        ..TextControl::default()
    });
    let fields = [
        a_field("line", 7, Control::Text(TextControl::default()), "a\0b"),
        a_field("lines", 8, lines, "a\0b"),
        a_field("box", 9, choice(true), "a\0b"),
        a_field("pick", 10, choice(false), "a\0b"),
    ];
    let (placed, sent, _change) = built(&fields, &suppress);
    let last = || match sent.borrow().last() {
        Some(FieldChange::Set {
            value: Entered::Text(text),
            ..
        }) => text.clone(),
        other => panic!("no text was sent: {other:?}"),
    };

    for (at, control) in placed.iter().enumerate().take(3) {
        if let Some(buffer) = super::lines_of(&control.widget) {
            let (start, end) = buffer.bounds();
            assert_eq!(buffer.text(&start, &end, false), "a\u{1A}b");
            buffer.insert(&mut buffer.end_iter(), "c");
        } else {
            let line = super::line_of(&control.widget).expect("a line of text");
            assert_eq!(line.text(), "a\u{1A}b");
            line.insert_text("c", &mut 3);
        }
        assert_eq!(last(), "a\0bc", "control {at}");
        // The value the field then answers is what the control shows, so nothing is written.
        let mut now = fields[at].clone();
        if let Some(value) = now.value.as_mut() {
            value.text = "a\0bc".to_owned();
        }
        write_back(control, &now, &now.widgets[0], true);
        if let Some(line) = super::line_of(&control.widget) {
            assert_eq!(line.text(), "a\u{1A}bc");
        }
    }
    let drop = placed[3]
        .widget
        .downcast_ref::<gtk4::DropDown>()
        .expect("a drop-down");
    let rows = drop
        .model()
        .and_downcast::<gtk4::StringList>()
        .expect("rows");
    assert_eq!(rows.string(0).as_deref(), Some("a\u{1A}b"), "the value");
    assert_eq!(rows.string(1).as_deref(), Some("x\u{1A}y"), "the option");
}
