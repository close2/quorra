//! ISO 32000-2 §12.7.5.4: a choice crosses as a position in Table 234's `/Opt`, so a control is made
//! again when a script rewrites the list — and only that control, with what a person had half typed
//! in it (ADR 9750). Run under a display: `xvfb-run -a cargo test -p viewer-gtk --lib made_again`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::prelude::*;
use pdf_model::form::{Choice, ChoiceControl, Control, TextControl};
use pdf_model::view::{FieldName, ShownValue};
use pdf_syntax::ObjectId;
use viewer_core::{FormField, FormWidget};
use viewer_host::form::Remake;

use super::{FieldChange, Placed, build_all, build_at, give_the_keyboard, stale, takes_over};

/// A field with one widget, `number`, holding `value`.
pub(super) fn a_field(name: &str, number: u32, control: Control, value: &str) -> FormField {
    FormField {
        name: FieldName {
            qualified: name.into(),
            alternative: None,
        },
        control,
        value: Some(ShownValue {
            text: value.to_owned(),
            obscured: false,
        }),
        displayed: Some(value.to_owned()),
        read_only: false,
        required: false,
        no_export: false,
        widgets: vec![FormWidget {
            annotation: ObjectId::new(number, 0),
            quad: [0.0, 0.0, 100.0, 0.0, 100.0, 60.0, 0.0, 60.0],
            on_state: None,
            export: None,
            on: false,
            words_turned: false,
        }],
    }
}

/// A text field of at most `limit` characters, and a combo box over `labels`.
fn a_form(limit: Option<u32>, labels: &[&str]) -> [FormField; 2] {
    let choice = ChoiceControl {
        combo: true,
        options: labels
            .iter()
            .map(|label| Choice {
                export: None,
                label: (*label).to_owned(),
            })
            .collect(),
        ..ChoiceControl::default()
    };
    let text = TextControl {
        max_len: limit,
        ..TextControl::default()
    };
    [
        a_field("name", 7, Control::Text(text), "Ada"),
        a_field("pick", 8, Control::Choice(choice), ""),
    ]
}

/// What the controls sent.
pub(super) type Sent = Rc<RefCell<Vec<FieldChange>>>;

/// Where a control sends what a person does.
pub(super) type Sink = Rc<dyn Fn(FieldChange)>;

/// The controls of `fields`, what they send, and where they send it.
pub(super) fn built(fields: &[FormField], suppress: &Rc<Cell<bool>>) -> (Vec<Placed>, Sent, Sink) {
    let sent: Sent = Rc::default();
    let target = Rc::clone(&sent);
    let change: Sink = Rc::new(move |event| target.borrow_mut().push(event));
    let placed = build_all(fields, suppress, &change);
    (placed, sent, change)
}

/// The loop turned until it has nothing to do, so that what waits in an idle has run.
fn turn() {
    let context = gtk4::glib::MainContext::default();
    while context.iteration(false) {}
}

/// 3215-A06: neither the name nor the widget changes when `setItems` rewrites the list.
#[gtk4::test]
fn a_rewritten_option_list_makes_the_control_that_lists_it_again() {
    let suppress = Rc::new(Cell::new(false));
    let (placed, _sent, change) = built(&a_form(None, &["a", "b"]), &suppress);
    assert_eq!(stale(&placed, &a_form(None, &["a", "b"])), Remake::Nothing);
    let now = a_form(None, &["x", "a", "b"]);
    assert_eq!(stale(&placed, &now), Remake::These(vec![1]));
    let made = build_at(&now, 1, &suppress, &change).expect("the combo box");
    let drop = made
        .widget
        .downcast_ref::<gtk4::DropDown>()
        .expect("a combo box that is not editable is a drop-down");
    // The three options, and the row an unanswered field shows.
    assert_eq!(drop.model().map(|model| model.n_items()), Some(4));
}

/// The control a person is typing into, made again under a new limit: the characters, the caret and
/// the keyboard stay, and the field was not left, so nothing is committed.
///
/// A window of another test on the same screen may take the keyboard from this one in the middle, and a
/// field left so is committed, as it should be. Such a run says nothing about the control and is made
/// again.
#[gtk4::test]
fn the_control_made_in_place_of_another_keeps_the_keyboard_and_commits_nothing() {
    assert!(
        (0..50).any(|_| made_in_place_undisturbed()),
        "the window kept losing the keyboard to another one"
    );
}

/// One run of it: `false`, with nothing said of what was sent, where the window came to the front or left it
/// in between.
fn made_in_place_undisturbed() -> bool {
    let suppress = Rc::new(Cell::new(false));
    let (placed, sent, change) = built(&a_form(None, &["a"]), &suppress);
    let page = gtk4::Fixed::new();
    let window = gtk4::Window::new();
    window.set_child(Some(&page));
    let was = &placed[0].widget;
    page.put(was, 0.0, 0.0);
    window.present();
    turn();
    give_the_keyboard(was);
    let entry = was.downcast_ref::<gtk4::Entry>().expect("a text field");
    entry.set_text("Ada L");
    entry.set_position(2);
    turn();
    sent.borrow_mut().clear();
    let disturbed = Rc::new(Cell::new(false));
    let seen = Rc::clone(&disturbed);
    window.connect_is_active_notify(move |_| seen.set(true));

    let made = build_at(&a_form(Some(8), &["a"]), 0, &suppress, &change).expect("the entry");
    page.put(&made.widget, 0.0, 0.0);
    let focused = GtkWindowExt::focus(&window);
    takes_over(&placed[0], &made, focused.as_ref(), &suppress);
    page.remove(was);
    turn();

    let entry = made.widget.downcast_ref::<gtk4::Entry>().expect("an entry");
    assert_eq!(entry.text(), "Ada L");
    assert_eq!(entry.position(), 2);
    let focus = GtkWindowExt::focus(&window).expect("the keyboard is somewhere");
    assert!(focus.is_ancestor(entry), "and that is the new control");
    let undisturbed = !disturbed.get();
    assert!(
        !undisturbed
            || sent
                .borrow()
                .iter()
                .all(|change| matches!(change, FieldChange::Holds { .. })),
        "nothing was typed and nothing left: {:?}",
        sent.borrow()
    );
    window.destroy();
    undisturbed
}
