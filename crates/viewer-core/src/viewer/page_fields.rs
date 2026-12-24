//! A page's form fields as its accessibility tree asks for them: by the widget.

use std::cell::Cell;
use std::collections::BTreeMap;

use pdf_model::form::{ChoiceControl, Control, FormField, Widget};
use pdf_model::view::ShownValue;
use pdf_syntax::ObjectId;

use super::geometry::as_displayed;
use crate::accessibility::{FieldFlags, MAX_FIELD_TEXT, MAX_OPTIONS};
use crate::open::Open;

/// The fields with a widget on one page, read once for the elements that name their widgets and for
/// the widgets no element names.
///
/// **Its controls are made as they are asked for**, because each widget of a field shows the whole
/// field: a page of widgets of one long list would otherwise copy the list once for each of them,
/// asked for or not, and what a page publishes of its lists is counted against [`MAX_OPTIONS`]
/// (ADR 9762). Its values are copied the same way and counted against [`MAX_FIELD_TEXT`] (ADR
/// 9934).
pub(crate) struct PageFields {
    fields: Vec<FormField>,
    /// Which of [`Self::fields`] each widget is of, and which of that field's widgets it is.
    of: BTreeMap<ObjectId, (usize, usize)>,
    /// Whether the reader's level lets them change a read-only field ([`Self::flags`]).
    reaches_read_only: bool,
    /// How many more options this page may publish.
    options: Cell<usize>,
    /// Whether a field had more than that left for it.
    options_cut: Cell<bool>,
    /// How many more bytes of its fields' values this page may publish.
    text: Cell<usize>,
    /// Whether a value was longer than that left for it.
    text_cut: Cell<bool>,
}

impl PageFields {
    /// The fields of `page`, with **this view's** state: a check box a person has just ticked
    /// answers `on` here as it does in [`crate::Answer::Fields`].
    pub(crate) fn of(open: &Open, page: &pdf_model::Page) -> Self {
        let mut fields = pdf_model::form::fields(&open.document, page, &open.view);
        as_displayed(open, &mut fields);
        let mut of = BTreeMap::new();
        for (at, field) in fields.iter().enumerate() {
            for (which, widget) in field.widgets.iter().enumerate() {
                of.entry(widget.annotation).or_insert((at, which));
            }
        }
        Self {
            fields,
            of,
            reaches_read_only: open.view.reaches_read_only(),
            options: Cell::new(MAX_OPTIONS),
            options_cut: Cell::new(false),
            text: Cell::new(MAX_FIELD_TEXT),
            text_cut: Cell::new(false),
        }
    }

    /// The field `annotation` is a widget of, and that widget.
    pub(crate) fn widget(&self, annotation: ObjectId) -> Option<(&FormField, &Widget)> {
        let &(at, which) = self.of.get(&annotation)?;
        let field = self.fields.get(at)?;
        Some((field, field.widgets.get(which)?))
    }

    /// Whether no field has a widget on this page.
    pub(crate) fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }

    /// Whether `annotation` is a widget of a field of this page.
    pub(crate) fn holds(&self, annotation: ObjectId) -> bool {
        self.of.contains_key(&annotation)
    }

    /// What control `annotation` is, with its own on state and as many of its options as the page
    /// has left.
    pub(crate) fn control(&self, annotation: ObjectId) -> Option<Control> {
        let (field, widget) = self.widget(annotation)?;
        Some(match &field.control {
            Control::Choice(choice) => Control::Choice(self.within_the_pages_options(choice)),
            other => this_widgets_control(other, widget),
        })
    }

    /// `choice` with the options the page has left for it: all of them, but on a page whose lists
    /// hold more than [`MAX_OPTIONS`] between them.
    fn within_the_pages_options(&self, choice: &ChoiceControl) -> ChoiceControl {
        let kept = choice.options.len().min(self.options.get());
        self.options.set(self.options.get().saturating_sub(kept));
        if kept < choice.options.len() {
            self.options_cut.set(true);
        }
        ChoiceControl {
            combo: choice.combo,
            editable: choice.editable,
            multi_select: choice.multi_select,
            do_not_spell_check: choice.do_not_spell_check,
            commit_on_selection: choice.commit_on_selection,
            options: choice.options.iter().take(kept).cloned().collect(),
            selected: choice
                .selected
                .iter()
                .copied()
                .filter(|option| *option < kept)
                .collect(),
            top: choice.top,
        }
    }

    /// Whether an option was left out of a control this page published.
    pub(crate) fn options_cut(&self) -> bool {
        self.options_cut.get()
    }

    /// What `field` says, for one widget that shows it, with as much of the text as the page has
    /// left: all of it, but on a page whose widgets show more than [`MAX_FIELD_TEXT`] between them.
    pub(crate) fn value(&self, field: &FormField) -> Option<ShownValue> {
        let value = field.value.as_ref()?;
        // The text up to a whole character, so what is kept is the beginning of what the field says.
        let kept = value.text.floor_char_boundary(self.text.get());
        self.text.set(self.text.get().saturating_sub(kept));
        if kept < value.text.len() {
            self.text_cut.set(true);
        }
        Some(ShownValue {
            text: value.text.get(..kept).unwrap_or_default().to_owned(),
            obscured: value.obscured,
        })
    }

    /// Whether part of a value was left out of what this page published.
    pub(crate) fn text_cut(&self) -> bool {
        self.text_cut.get()
    }

    /// Table 227's two flags of a field as an assistive technology is owed them (ADR 7407).
    ///
    /// `ReadOnly` is published where it still binds: the reader's level for
    /// `pdf_model::restriction::Operation::ChangeReadOnly` lifts it as it lifts the refused fill
    /// (ADR 4007), and a field the reader may fill announced as one they may not is the sentence a
    /// screen reader would get wrong. `Required` restricts the export, not the reader, and stands.
    pub(crate) fn flags(&self, field: &FormField) -> FieldFlags {
        FieldFlags {
            read_only: field.read_only && !self.reaches_read_only,
            required: field.required,
        }
    }
}

/// The field's control with §12.7.5.2's on state replaced by **this widget's**.
///
/// **§14.7.5.3's object reference names one widget annotation**, so a node built from it is a
/// button rather than a field — and `pdf_model::form::Control::RadioButton`'s `on` is "\[w]hether
/// any widget of the set is on", which is the field's answer and the wrong one here.
/// `pdf_model::form::Widget::on` is the right one and sits beside it, saying so in its own doc
/// comment: "[`Control::CheckBox`] carries the same fact for the field as a whole; this is the
/// per-widget answer a radio set needs."
///
/// Without it a clause is broken, and it was measured on a real AT-SPI bus (ADR 0630): a screen
/// reader is told **every** button of a set is selected as soon as one of them is. ISO 32000-2
/// §12.7.5.2.4:
///
/// > Like check boxes, individual radio buttons have two states, on and off.
///
/// and §12.7.5.2.3 makes the exclusion a `shall` where Table 229 bit 26 is clear: "at most one
/// radio button in a field shall be set at a time". A tree that says three are is the sharpest
/// form of trap 5 — the person it misleads is the one for whom the picture is no answer.
///
/// The fallback is the one both native hosts already apply to their own buttons: a widget whose
/// `/AP` names no on state at all cannot be on by name, so the field's answer is what is left.
///
/// [`Control::CheckBox`]: pdf_model::form::Control::CheckBox
fn this_widgets_control(control: &Control, widget: &Widget) -> Control {
    match control {
        Control::CheckBox { on } => Control::CheckBox {
            on: widget.on || (*on && widget.on_state.is_none()),
        },
        Control::RadioButton {
            on,
            no_toggle_to_off,
            in_unison,
        } => Control::RadioButton {
            on: widget.on || (*on && widget.on_state.is_none()),
            no_toggle_to_off: *no_toggle_to_off,
            in_unison: *in_unison,
        },
        // Every other type states one value for the field and no widget of its own has another.
        other => other.clone(),
    }
}
