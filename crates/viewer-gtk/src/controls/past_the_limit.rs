//! ISO 32000-2 §12.7.5.3, Table 232's `/MaxLen` binds what a person puts in; a value the file
//! states past it, or a Table 199 `/F` displays past it, stands whole in its control (ADR 9929). Run under a
//! display: `xvfb-run -a cargo test -p viewer-gtk --lib past_the_limit`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::prelude::*;
use pdf_model::form::{Control, TextControl};
use pdf_model::view::{FieldName, ShownValue};
use pdf_syntax::ObjectId;
use viewer_core::{FormField, FormWidget};

use super::{FieldChange, build_all, place};

/// A field of at most four characters whose file states eight.
fn field(multiline: bool, displayed: &str) -> FormField {
    FormField {
        name: FieldName {
            qualified: "code".into(),
            alternative: None,
        },
        control: Control::Text(TextControl {
            multiline,
            max_len: Some(4),
            ..TextControl::default()
        }),
        value: Some(ShownValue {
            text: "abcdefgh".to_owned(),
            obscured: false,
        }),
        displayed: Some(displayed.to_owned()),
        read_only: false,
        required: false,
        no_export: false,
        widgets: vec![FormWidget {
            annotation: ObjectId::new(7, 0),
            quad: [0.0, 0.0, 100.0, 0.0, 100.0, 60.0, 0.0, 60.0],
            on_state: None,
            export: None,
            on: false,
            words_turned: false,
        }],
    }
}

/// The text of a one-line or a several-line control.
fn shown(widget: &gtk4::Widget) -> String {
    if let Some(entry) = widget.downcast_ref::<gtk4::Entry>() {
        return entry.text().to_string();
    }
    let buffer = buffer_of(widget);
    let (start, end) = buffer.bounds();
    buffer.text(&start, &end, false).to_string()
}

/// The buffer of a several-line control.
fn buffer_of(widget: &gtk4::Widget) -> gtk4::TextBuffer {
    widget
        .downcast_ref::<gtk4::ScrolledWindow>()
        .and_then(gtk4::ScrolledWindow::child)
        .and_downcast::<gtk4::TextView>()
        .expect("a text view")
        .buffer()
}

/// 3224-S01, 3224-S02: the control holds what the field holds, a refresh finds nothing to write,
/// and a character a person adds to it is refused without an edit.
#[gtk4::test]
fn a_value_past_the_limit_stands_whole_and_takes_no_more() {
    for multiline in [false, true] {
        let suppress = Rc::new(Cell::new(false));
        let sent: Rc<RefCell<Vec<FieldChange>>> = Rc::default();
        let target = Rc::clone(&sent);
        let change: Rc<dyn Fn(FieldChange)> = Rc::new(move |event| target.borrow_mut().push(event));
        let fields = [field(multiline, "abcdefgh")];
        let placed = build_all(&fields, &suppress, &change);
        let widget = &placed[0].widget;
        assert_eq!(shown(widget), "abcdefgh", "multiline {multiline}: as built");
        let framed = widget.downcast_ref::<gtk4::ScrolledWindow>();
        assert_ne!(framed.map(gtk4::ScrolledWindow::has_frame), Some(false));

        let writes = Rc::new(Cell::new(0_u32));
        let counted = Rc::clone(&writes);
        let count = move || counted.set(counted.get().saturating_add(1));
        if multiline {
            buffer_of(widget).connect_changed(move |_| count());
        } else {
            let entry = widget.downcast_ref::<gtk4::Entry>().expect("an entry");
            entry.connect_changed(move |_| count());
        }
        for _ in 0..3 {
            place(&placed, &fields, (1.0, None), &[], &suppress, |_, _| {});
        }
        assert_eq!(writes.get(), 0, "multiline {multiline}: nothing to write");

        if multiline {
            buffer_of(widget).insert_at_cursor("x");
        } else {
            let entry = widget.downcast_ref::<gtk4::Entry>().expect("an entry");
            entry.insert_text("x", &mut 2);
        }
        assert_eq!(shown(widget), "abcdefgh", "multiline {multiline}: refused");
        assert!(sent.borrow().is_empty(), "{:?}", sent.borrow());

        let formatted = [field(multiline, "abcdefgh EUR")];
        place(&placed, &formatted, (1.0, None), &[], &suppress, |_, _| {});
        assert_eq!(
            shown(widget),
            "abcdefgh EUR",
            "multiline {multiline}: as displayed"
        );
    }
}
