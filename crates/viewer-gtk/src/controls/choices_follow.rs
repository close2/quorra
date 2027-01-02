//! ISO 32000-2 §12.7.5.4: a choice field's control shows the options the field holds now, however
//! the field came to hold them — a second widget of the same field, an undo, a reset, an import, a
//! script — and not the ones it held when the control was built (ADR 9749). Run under a display:
//! `xvfb-run -a cargo test -p viewer-gtk --lib choices_follow`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::prelude::*;
use pdf_model::form::{Choice, ChoiceControl, Control, TextControl};
use pdf_model::view::{FieldName, QualifiedName, ShownValue};
use pdf_syntax::ObjectId;
use viewer_core::{FormField, FormWidget};

use super::{
    FieldChange, Placed, build_all, chosen, list_selection, option_shown, place, rows_behind,
};

/// A field named `pick` with two widgets on the page, holding `value` where its type has a text.
fn a_field(control: Control, value: Option<ShownValue>) -> FormField {
    let widget = |number: u32| FormWidget {
        annotation: ObjectId::new(number, 0),
        quad: [0.0, 0.0, 100.0, 0.0, 100.0, 60.0, 0.0, 60.0],
        on_state: None,
        export: None,
        on: false,
        words_turned: false,
    };
    FormField {
        name: FieldName {
            qualified: "pick".into(),
            alternative: None,
        },
        control,
        displayed: value.as_ref().map(|shown| shown.text.clone()),
        value,
        read_only: false,
        required: false,
        no_export: false,
        widgets: vec![widget(9), widget(10)],
    }
}

/// §12.7.5.4's choice field over Table 234's `/Opt [(a) (b) (c)]`, holding `selected`. A combo
/// box's value is the text of the one it holds, and a list box's is no text at all.
fn a_choice(shape: &ChoiceControl, selected: &[usize]) -> FormField {
    let labels = ["a", "b", "c"];
    let value = shape.combo.then(|| ShownValue {
        text: selected
            .first()
            .map_or_else(String::new, |index| labels[*index].to_owned()),
        obscured: false,
    });
    let options = labels
        .iter()
        .map(|label| Choice {
            export: None,
            label: (*label).to_owned(),
        })
        .collect();
    a_field(
        Control::Choice(ChoiceControl {
            options,
            selected: selected.to_vec(),
            ..shape.clone()
        }),
        value,
    )
}

/// The controls of one field, the flag their writes are held under, and what they sent.
struct Window {
    placed: Vec<Placed>,
    suppress: Rc<Cell<bool>>,
    sent: Rc<RefCell<Vec<FieldChange>>>,
}

impl Window {
    fn over(field: &FormField) -> Self {
        let sent = Rc::new(RefCell::new(Vec::new()));
        let target = Rc::clone(&sent);
        let change: Rc<dyn Fn(FieldChange)> = Rc::new(move |event| target.borrow_mut().push(event));
        let suppress = Rc::new(Cell::new(false));
        let placed = build_all(std::slice::from_ref(field), &suppress, &change);
        assert_eq!(
            placed.len(),
            field.widgets.len(),
            "a control for each widget"
        );
        Self {
            placed,
            suppress,
            sent,
        }
    }

    /// The next frame's answer, as both windows place it.
    fn answered(&self, field: &FormField, unanswered: &[QualifiedName]) {
        let _fit = place(
            &self.placed,
            std::slice::from_ref(field),
            (1.0, None),
            unanswered,
            &self.suppress,
            |_, _| {},
        );
    }

    /// The option each drop-down shows, `None` for the empty row of a field that holds none.
    fn drop_downs(&self) -> Vec<Option<usize>> {
        self.placed
            .iter()
            .map(|placed| {
                let drop = placed
                    .widget
                    .downcast_ref::<gtk4::DropDown>()
                    .expect("a combo box that is not editable is a drop-down");
                option_shown(drop, 3)
            })
            .collect()
    }

    fn lists(&self) -> Vec<Vec<usize>> {
        self.placed
            .iter()
            .map(|placed| chosen(&list_selection(placed).expect("a list box has a selection")))
            .collect()
    }
}

fn combo_box() -> ChoiceControl {
    ChoiceControl {
        combo: true,
        ..ChoiceControl::default()
    }
}

/// §12.7.4.2 has a field's several widgets "represent the same field value to users", and
/// §12.7.5.4's null value is "no item is currently selected".
#[gtk4::test]
fn both_drop_downs_of_a_field_show_the_option_it_holds_now() {
    let window = Window::over(&a_choice(&combo_box(), &[0]));
    assert_eq!(window.drop_downs(), [Some(0), Some(0)]);
    window.answered(&a_choice(&combo_box(), &[1]), &[]);
    assert_eq!(window.drop_downs(), [Some(1), Some(1)]);
    window.answered(&a_choice(&combo_box(), &[]), &[]);
    assert_eq!(window.drop_downs(), [None, None]);
    assert!(
        window.sent.borrow().is_empty(),
        "what the field holds is not sent back to it: {:?}",
        window.sent.borrow()
    );
}

/// §12.7.5.4: an unanswered drop-down shows no option, so its first can be chosen like any other, and
/// the row that stood for none goes with the choice. The person chooses inside GTK's own signal, and
/// the answer comes back inside it.
#[gtk4::test]
fn the_first_option_of_an_unanswered_drop_down_can_be_chosen() {
    let window = Rc::new(Window::over(&a_choice(&combo_box(), &[])));
    assert_eq!(window.drop_downs(), [None, None]);
    let drop = window.placed[0]
        .widget
        .clone()
        .downcast::<gtk4::DropDown>()
        .expect("a drop-down");
    let answers = Rc::clone(&window);
    drop.connect_selected_notify(move |_| {
        if !answers.suppress.get() {
            answers.answered(&a_choice(&combo_box(), &[0]), &[]);
        }
    });
    drop.set_selected(1);
    assert_eq!(window.drop_downs(), [Some(0), Some(0)]);
    assert_eq!(drop.model().map(|rows| rows.n_items()), Some(3));
    assert_eq!(
        *window.sent.borrow(),
        [FieldChange::Set {
            field: "pick".into(),
            value: viewer_core::Entered::Chosen(vec![0]),
        }]
    );
}

/// Table 233 bit 22 set and clear: the list's whole selection is the field's, and a list box has
/// no text value for the answer to carry.
#[gtk4::test]
fn both_lists_of_a_field_show_the_options_it_holds_now() {
    let several = ChoiceControl {
        multi_select: true,
        ..ChoiceControl::default()
    };
    let window = Window::over(&a_choice(&several, &[0]));
    window.answered(&a_choice(&several, &[1, 2]), &[]);
    assert_eq!(window.lists(), [[1, 2], [1, 2]]);
    window.answered(&a_choice(&several, &[]), &[]);
    assert_eq!(window.lists(), [Vec::<usize>::new(), Vec::new()]);
    assert!(
        window.sent.borrow().is_empty(),
        "{:?}",
        window.sent.borrow()
    );

    let one = ChoiceControl::default();
    let window = Window::over(&a_choice(&one, &[0]));
    window.answered(&a_choice(&one, &[2]), &[]);
    assert_eq!(window.lists(), [[2], [2]]);
    window.answered(&a_choice(&one, &[]), &[]);
    assert_eq!(window.lists(), [Vec::<usize>::new(), Vec::new()]);
    assert!(
        window.sent.borrow().is_empty(),
        "{:?}",
        window.sent.borrow()
    );
}

/// Table 227 bit 1 over a value a script or an import has since changed: what the keyboard moved
/// goes back to the option the field holds, not to the one it held as the control was built.
#[gtk4::test]
fn a_read_only_choice_goes_back_to_what_the_field_holds_now() {
    let read_only = |shape: &ChoiceControl, selected: &[usize]| FormField {
        read_only: true,
        ..a_choice(shape, selected)
    };
    let window = Window::over(&read_only(&combo_box(), &[0]));
    window.answered(&read_only(&combo_box(), &[1]), &[]);
    window.placed[0]
        .widget
        .downcast_ref::<gtk4::DropDown>()
        .expect("a drop-down")
        .set_selected(2);
    assert_eq!(window.drop_downs(), [Some(1), Some(1)]);
    assert!(
        window.sent.borrow().is_empty(),
        "{:?}",
        window.sent.borrow()
    );

    let list = ChoiceControl::default();
    let window = Window::over(&read_only(&list, &[0]));
    window.answered(&read_only(&list, &[1]), &[]);
    list_selection(&window.placed[0])
        .expect("a list")
        .select_item(2, true);
    assert_eq!(window.lists(), [[1], [1]]);
    assert!(
        window.sent.borrow().is_empty(),
        "{:?}",
        window.sent.borrow()
    );
}

/// Table 233 bit 19 set: the text box and the row marked in the list behind the button are both
/// the field's value, and a value that is none of the options marks no row.
#[gtk4::test]
fn an_editable_combo_box_shows_the_text_and_the_row_the_field_holds_now() {
    let editable = ChoiceControl {
        editable: true,
        ..combo_box()
    };
    let window = Window::over(&a_choice(&editable, &[0]));
    let shown = || {
        let composed = window.placed[0]
            .widget
            .downcast_ref::<gtk4::Box>()
            .expect("an editable combo box is an entry beside a button");
        let entry = composed
            .first_child()
            .and_downcast::<gtk4::Entry>()
            .expect("the text box");
        let rows = rows_behind(composed).expect("the list behind the button");
        (
            entry.text().to_string(),
            rows.selected_row().map(|row| row.index()),
        )
    };
    assert_eq!(shown(), ("a".to_owned(), Some(0)));
    window.answered(&a_choice(&editable, &[2]), &[]);
    assert_eq!(shown(), ("c".to_owned(), Some(2)));
    let mut typed = a_choice(&editable, &[]);
    typed.value = Some(ShownValue {
        text: "z".to_owned(),
        obscured: false,
    });
    // Table 199's `/F` over the value, which is what a text box without the keyboard shows.
    typed.displayed = Some("<z>".to_owned());
    window.answered(&typed, &[]);
    assert_eq!(shown(), ("<z>".to_owned(), None));
    assert!(
        window.sent.borrow().is_empty(),
        "{:?}",
        window.sent.borrow()
    );
}

/// A change the person made that the answer does not hold yet stays on its control: the
/// worker of a confined document is still at the batch before it.
#[gtk4::test]
fn a_control_changed_since_the_answer_keeps_what_the_person_did() {
    let field = a_choice(&combo_box(), &[0]);
    let window = Window::over(&field);
    let drop = window.placed[0]
        .widget
        .clone()
        .downcast::<gtk4::DropDown>()
        .expect("a drop-down");
    drop.set_selected(2);
    window.answered(&field, std::slice::from_ref(&field.name.qualified));
    assert_eq!(
        drop.selected(),
        2,
        "the older answer does not undo the choice"
    );
    window.answered(&a_choice(&combo_box(), &[2]), &[]);
    assert_eq!(window.drop_downs(), [Some(2), Some(2)]);
}

/// Table 231 bit 14: the echo is never written into the control, and an empty value is no echo —
/// a password field reset to nothing shows nothing.
#[gtk4::test]
fn a_password_field_emptied_empties_its_control() {
    let secret = |echo: &str| {
        a_field(
            Control::Text(TextControl {
                password: true,
                ..TextControl::default()
            }),
            Some(ShownValue {
                text: echo.to_owned(),
                obscured: true,
            }),
        )
    };
    let window = Window::over(&secret(""));
    let entry = window.placed[0]
        .widget
        .clone()
        .downcast::<gtk4::PasswordEntry>()
        .expect("a password entry");
    entry.set_text("abc");
    window.answered(&secret("\u{2022}\u{2022}\u{2022}"), &[]);
    assert_eq!(entry.text(), "abc", "the bullets are not the characters");
    window.answered(&secret(""), &[]);
    assert_eq!(entry.text(), "");
}

/// 3224-S05: a `/V` that is none of Table 234's `/Opt` is the field's value all the same, so the
/// drop-down says it, in a row that chooses nothing, and lets it go with the first choice.
#[gtk4::test]
fn a_drop_down_says_a_value_that_is_none_of_its_options() {
    let words = |window: &Window| -> Vec<String> {
        let drop = window.placed[0].widget.downcast_ref::<gtk4::DropDown>();
        let rows = drop
            .and_then(gtk4::DropDown::model)
            .and_downcast::<gtk4::StringList>()
            .expect("a drop-down over its options");
        (0..rows.n_items())
            .filter_map(|row| rows.string(row))
            .map(String::from)
            .collect()
    };
    let stating = |text: &str| {
        let mut field = a_choice(&combo_box(), &[]);
        field.displayed = Some(text.to_owned());
        field.value = Some(ShownValue {
            text: text.to_owned(),
            obscured: false,
        });
        field
    };
    let window = Window::over(&stating("z"));
    assert_eq!(words(&window), ["z", "a", "b", "c"]);
    assert_eq!(window.drop_downs(), [None, None], "it is no option");
    window.answered(&stating("y"), &[]);
    assert_eq!(words(&window), ["y", "a", "b", "c"]);
    window.answered(&a_choice(&combo_box(), &[1]), &[]);
    assert_eq!(words(&window), ["a", "b", "c"]);
    assert_eq!(window.drop_downs(), [Some(1), Some(1)]);
    assert!(window.sent.borrow().is_empty(), "nobody chose anything");
}
