//! When a control over the page is made again (ADR 9750).
//!
//! A control is kept from one frame to the next, because making it again takes the keyboard from a
//! person typing in it. So each window holds beside every control what it was made from, and asks
//! here whether the page still asks for that control. The answer is one for every window: a script
//! that rewrites Table 234's `/Opt` changes neither the field's name nor its widget, and a window
//! comparing those two alone goes on listing options the field no longer has, while the position it
//! sends for one of them is read against the options the field has now.

use pdf_model::form::Control;
use pdf_model::view::FieldName;
use pdf_syntax::ObjectId;
use viewer_core::{FormField, FormWidget};

/// What one control over the page was made from: everything a toolkit is told as it makes the
/// control and is not told again on every frame.
///
/// The value, the selection and the on state are not in it — each frame writes them into the
/// control — and neither is Table 234's `/TI`, which says where a list starts and not where a
/// person has scrolled it to.
#[derive(Debug, Clone, PartialEq)]
pub struct Built {
    name: FieldName,
    annotation: ObjectId,
    /// The field's type, its flags, its limit and its options. The value it carries too is the one
    /// of the moment the control was made, and [`Self::same_control`] does not read it.
    control: Control,
    on_state: Option<String>,
    read_only: bool,
    required: bool,
}

impl Built {
    /// What the control over `widget` is made from, or `None` where no window places one: the page
    /// draws the field itself, which is [`super::ControlKind::is_placed`]'s other answer.
    #[must_use]
    pub fn of(field: &FormField, widget: &FormWidget) -> Option<Self> {
        field.control.is_delegable().then(|| Self {
            name: field.name.clone(),
            annotation: widget.annotation,
            control: field.control.clone(),
            on_state: widget.on_state.clone(),
            read_only: field.read_only,
            required: field.required,
        })
    }

    /// Whether this is the control over the same widget of the same field, whatever became of the
    /// field since.
    fn stands_over(&self, field: &FormField, widget: &FormWidget) -> bool {
        self.annotation == widget.annotation && self.name.qualified == field.name.qualified
    }

    /// Whether a control made now would be the one that was made.
    fn still_what_is_asked(&self, field: &FormField, widget: &FormWidget) -> bool {
        self.read_only == field.read_only
            && self.required == field.required
            && self.name.alternative == field.name.alternative
            && self.on_state == widget.on_state
            && self.same_control(&field.control)
    }

    /// Whether the two are one control, holding whatever they hold.
    fn same_control(&self, now: &Control) -> bool {
        match (&self.control, now) {
            (Control::CheckBox { .. }, Control::CheckBox { .. }) => true,
            (
                Control::RadioButton {
                    no_toggle_to_off: was,
                    ..
                },
                Control::RadioButton {
                    no_toggle_to_off: is,
                    ..
                },
            ) => was == is,
            (Control::Text(was), Control::Text(is)) => was == is,
            (Control::Choice(was), Control::Choice(is)) => {
                was.combo == is.combo
                    && was.editable == is.editable
                    && was.multi_select == is.multi_select
                    && was.commit_on_selection == is.commit_on_selection
                    && was.options == is.options
            }
            _ => false,
        }
    }
}

/// Which of the controls over the page are made again: [`remake`]'s answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Remake {
    /// Every control stays, and is moved and written to.
    Nothing,
    /// These, by their place among the controls, each where the one it replaces stood; every other
    /// control stays, and the keyboard with it.
    These(Vec<usize>),
    /// All of them: the page's fields or their widgets are others.
    Everything,
}

/// Which controls `fields` asks for that are not the ones `built`, in the order both name them.
///
/// Asked on every frame, so the options are compared where they are and no list is copied.
#[must_use]
pub fn remake<'a>(built: impl IntoIterator<Item = &'a Built>, fields: &[FormField]) -> Remake {
    let mut built = built.into_iter();
    let mut these = Vec::new();
    let asked = fields
        .iter()
        .filter(|field| field.control.is_delegable())
        .flat_map(|field| field.widgets.iter().map(move |widget| (field, widget)));
    for (place, (field, widget)) in asked.enumerate() {
        match built.next() {
            Some(was) if was.stands_over(field, widget) => {
                if !was.still_what_is_asked(field, widget) {
                    these.push(place);
                }
            }
            _ => return Remake::Everything,
        }
    }
    if built.next().is_some() {
        return Remake::Everything;
    }
    if these.is_empty() {
        Remake::Nothing
    } else {
        Remake::These(these)
    }
}

#[cfg(test)]
mod tests {
    use super::{Built, Remake, remake};
    use pdf_model::form::{Choice, ChoiceControl, Control, TextControl};
    use pdf_model::view::FieldName;
    use pdf_syntax::ObjectId;
    use viewer_core::{FormField, FormWidget};

    /// A field with one widget, `number`.
    fn a_field(name: &str, number: u32, control: Control) -> FormField {
        FormField {
            name: FieldName {
                qualified: name.into(),
                alternative: None,
            },
            control,
            value: None,
            displayed: None,
            read_only: false,
            required: false,
            no_export: false,
            widgets: vec![FormWidget {
                annotation: ObjectId::new(number, 0),
                quad: [0.0; 8],
                on_state: None,
                export: None,
                on: false,
                words_turned: false,
            }],
        }
    }

    /// §12.7.5.4's combo box over these options, holding `selected`.
    fn a_combo_box(labels: &[&str], selected: &[usize]) -> Control {
        Control::Choice(ChoiceControl {
            combo: true,
            options: labels
                .iter()
                .map(|label| Choice {
                    export: None,
                    label: (*label).to_owned(),
                })
                .collect(),
            selected: selected.to_vec(),
            ..ChoiceControl::default()
        })
    }

    /// A text field and a combo box beside it.
    fn a_form(labels: &[&str], selected: &[usize]) -> [FormField; 2] {
        [
            a_field("name", 7, Control::Text(TextControl::default())),
            a_field("pick", 8, a_combo_box(labels, selected)),
        ]
    }

    fn built_from(fields: &[FormField]) -> Vec<Built> {
        fields
            .iter()
            .flat_map(|field| {
                field
                    .widgets
                    .iter()
                    .filter_map(move |widget| Built::of(field, widget))
            })
            .collect()
    }

    /// ISO 32000-2 §12.7.5.4: `/Opt` is what the control lists and a choice crosses as a position
    /// in it, so a rewritten one is another control. The one beside it is not, and a person may be
    /// typing there.
    #[test]
    fn a_rewritten_option_list_makes_its_own_control_again_and_no_other() {
        let built = built_from(&a_form(&["a", "b"], &[]));
        assert_eq!(
            remake(&built, &a_form(&["x", "a", "b"], &[])),
            Remake::These(vec![1])
        );
    }

    /// A value and a place on the page are written into the control that stands.
    #[test]
    fn a_choice_made_and_a_page_moved_make_nothing_again() {
        let built = built_from(&a_form(&["a", "b"], &[]));
        let mut now = a_form(&["a", "b"], &[1]);
        now[0].widgets[0].quad = [5.0; 8];
        assert_eq!(remake(&built, &now), Remake::Nothing);
    }

    /// Table 227's flags and Table 232's `/MaxLen` are told to the toolkit once, as the control is
    /// made, and a script sets each of them.
    #[test]
    fn a_flag_or_a_limit_a_script_sets_makes_the_control_again() {
        let form = a_form(&["a"], &[]);
        let built = built_from(&form);
        let mut locked = form.clone();
        locked[0].read_only = true;
        let mut required = form.clone();
        required[1].required = true;
        let mut limited = form.clone();
        limited[0].control = Control::Text(TextControl {
            max_len: Some(4),
            ..TextControl::default()
        });
        assert_eq!(remake(&built, &locked), Remake::These(vec![0]));
        assert_eq!(remake(&built, &required), Remake::These(vec![1]));
        assert_eq!(remake(&built, &limited), Remake::These(vec![0]));
    }

    /// Other fields, fewer of them, or the same in another order are another page's controls.
    /// A push-button is no control, so one coming and going makes nothing again.
    #[test]
    fn other_fields_make_every_control_again() {
        let form = a_form(&["a"], &[]);
        let built = built_from(&form);
        assert_eq!(remake(&built, &form[..1]), Remake::Everything);
        assert_eq!(remake(&built[..1], &form), Remake::Everything);
        let turned = [form[1].clone(), form[0].clone()];
        assert_eq!(remake(&built, &turned), Remake::Everything);
        let mut with_a_button = form.to_vec();
        with_a_button.insert(1, a_field("send", 9, Control::PushButton));
        assert_eq!(remake(&built, &with_a_button), Remake::Nothing);
    }
}
