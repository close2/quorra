//! §12.7's form, as real GTK4 controls placed over the page.
//!
//! `doc/todo/30`'s second item (ADR 0235): "real controls over `Query::Fields` — a `GtkEntry` for a
//! text field, a `GtkComboBoxText` for §12.7.5.4's combo box, a `GtkCheckButton` for a check box".
//! The combo box is a [`gtk4::DropDown`] here rather than a `GtkComboBoxText`, which GTK deprecated
//! in 4.10.
//!
//! **The page is drawn *without* the widget appearances underneath these controls.** §12.5.5's
//! appearance streams are page content, so otherwise the entry sits on top of the picture of an
//! entry and a person sees the field twice (ADR 0244). [`viewer_core::Command::Delegate`] asks for
//! that page, and [`crate::Host`] sends it on every open (ADR 0245).

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::prelude::*;
use pdf_model::form::Control;
use pdf_model::view::{FieldName, QualifiedName};
use pdf_syntax::ObjectId;
use viewer_core::{Entered, FormField, FormWidget};
use viewer_host::c_text;

use viewer_host::form::{Built, Clicked, ControlKind, Remake, control_kind, remake};

/// The primary button on the controls a window placed over the page, from the press to what it came to.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) enum OnAControl {
    /// It went down on none of them, or it is up again.
    #[default]
    Nothing,
    /// It is down on one, whose release the core is told however far the pointer has moved (ADR 1752).
    Pressed,
    /// It is down on a check box or a radio button, whose turning is what its press and its release
    /// do, so that the core is told of neither (ADR 10147).
    PressedABox,
    /// It came up on that box, here in device pixels of the viewport, and the control has not said yet
    /// what it turned to.
    ClickedABox((f32, f32)),
}

impl OnAControl {
    /// The button went down at `on`, the control there where there is one.
    pub(crate) fn pressed(on: Option<&Placed>) -> Self {
        match on {
            None => Self::Nothing,
            Some(placed) if placed.is_a_box() => Self::PressedABox,
            Some(_) => Self::Pressed,
        }
    }

    /// Whether the button is down on a control.
    pub(crate) const fn is_down(self) -> bool {
        matches!(self, Self::Pressed | Self::PressedABox)
    }

    /// Where the click was that turned a box, answered once.
    pub(crate) fn clicked(&mut self) -> Option<(f32, f32)> {
        match std::mem::take(self) {
            Self::ClickedABox(at) => Some(at),
            Self::Nothing | Self::Pressed | Self::PressedABox => None,
        }
    }
}

/// What a person did to a control, in the vocabulary the viewer takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FieldChange {
    /// [`viewer_core::Edit::SetField`], addressed by §12.7.4.2's fully qualified name.
    Set {
        /// The qualified name, as the field tree's link, which the command the change sends
        /// carries on (ADRs 4762, 4933).
        field: QualifiedName,
        /// The new value: characters, §12.7.5.4's chosen options, or nothing to clear it.
        value: Entered,
    },
    /// A check box or a radio button was turned: [`viewer_host::form::turned`]'s one edit, the value
    /// and the widget activated, as a click on the widget itself is both (ADRs 10109, 10147).
    Turned {
        /// The widget the control stands over.
        annotation: ObjectId,
        /// The qualified name, as [`Self::Set`]'s.
        field: QualifiedName,
        /// The on state, or nothing to clear it.
        value: Entered,
    },
    /// A check box or a radio button was clicked and keeps its value: Table 229's `NoToggleToOff`,
    /// or a widget that names no on state.
    Stayed,
    /// [`viewer_core::Command::CommitField`]: a person finished with the text in a control —
    /// Enter in a single-line entry, or the control losing the keyboard (ADR 1592).
    Commit {
        /// The qualified name, as the field tree's link, which the command the change sends
        /// carries on (ADRs 4762, 4933).
        field: QualifiedName,
        /// Enter, which also hands the keyboard back to the page, so that the control shows what
        /// the field displays rather than the characters it was typed as (ADR 1604).
        enter: bool,
    },
    /// [`viewer_core::Command::CancelField`]: a person pressed Escape in a control, abandoning
    /// what they typed — XFA 3.3 page 402's example of a value "not committed" — and the keyboard
    /// goes back to the page (ADR 2756).
    Cancel {
        /// The qualified name, as the field tree's link, which the command the change sends
        /// carries on (ADRs 4762, 4933).
        field: QualifiedName,
    },
    /// The keyboard came to a control or left it, which decides what a text control shows (ADR 1604)
    /// and whether one over turned words is seen (ADR 11251).
    Holds {
        /// The qualified name, as the field tree's link, which the command the change sends
        /// carries on (ADRs 4762, 4933).
        field: QualifiedName,
    },
    /// A drop-down's list became visible: [`viewer_core::Command::OpenedList`] where the core
    /// granted it, and otherwise taken down again and asked for with
    /// [`viewer_core::Command::OpeningList`], since XFA 3.3 page 392's `preOpen` runs before the
    /// list is displayed (ADR 2791).
    ListShown {
        /// The qualified name, as the field tree's link, which the command the change sends
        /// carries on (ADRs 4762, 4933).
        field: QualifiedName,
    },
    /// An arrow key is making the selection the next [`FieldChange::Set`] carries (`true`), or
    /// made it (`false`): what Adobe's `event.keyDown` reads at the field's Table 199 `/K`, which
    /// runs when a person "modifies the selection in a scrollable list box" (ADRs 1762, 1786).
    Arrows {
        /// Whether the arrow is down.
        held: bool,
    },
    /// A sentence for the window to say: a person's click the field refused — Table 227 bit 1's
    /// read-only field, Table 229 bit 15's `NoToggleToOff` — so that the click undone on the
    /// screen comes with its reason where the person is looking, as `viewer-qt` says it (review
    /// 2393, H05).
    Said(String),
}

/// What the window and a choice control's signals share.
#[derive(Default)]
struct Held {
    /// Which entries of Table 234's `/Opt` the field holds, as the window last read them: what its
    /// drop-down or list shows, and what a read-only one goes back to when the keyboard moves it.
    options: RefCell<Vec<usize>>,
    /// The option a drop-down shows, written before the drop-down is and before a choice is sent.
    /// GTK reports the selected row once more after the answer to a choice has moved it
    /// ([`show_the_option`]), and that is no second choice.
    shown: Cell<Option<usize>>,
    /// What the field displays where it holds none of its options, which a drop-down's own row
    /// shows: empty for a field that holds nothing.
    outside: RefCell<String>,
    /// The text a text control stands for, which it shows as [`c_text::shown`] has it: what a
    /// person's change is read against, so that it writes over nothing they did not change.
    text: RefCell<String>,
}

impl Held {
    /// What `typed`, now in the control, makes of the text it stood for, which it stands for next.
    fn typed(&self, typed: &str) -> Entered {
        let text = c_text::typed_over(&self.text.borrow(), typed);
        self.text.replace(text.clone());
        Entered::Text(text)
    }
}

/// A control on the screen, and enough to know whether the next frame may keep it.
pub(crate) struct Placed {
    /// §12.7.4.2's qualified name and the widget annotation, which together name this control.
    pub(crate) key: (QualifiedName, ObjectId),
    /// The widget, so that the next frame can move it rather than rebuild it.
    pub(crate) widget: gtk4::Widget,
    /// What it is, so that a value read back after a keystroke goes to the right place.
    pub(crate) kind: ControlKind,
    /// The options a choice field holds, which [`write_back`] keeps current; empty for every other
    /// control.
    held: Rc<Held>,
    /// What it was made from, which decides whether the next frame may keep it (ADR 9750).
    built: Built,
    /// Whether [`named_aloud`] has been over this control.
    named: Cell<bool>,
}

impl Placed {
    /// Whether it is a check box or a radio button.
    const fn is_a_box(&self) -> bool {
        matches!(
            self.kind,
            ControlKind::Check { .. } | ControlKind::Radio { .. }
        )
    }

    /// Whether this control and the one made in its place list other options, so that a position in
    /// one list is another option in the other.
    pub(crate) fn lists_other_options_than(&self, made: &Self) -> bool {
        listed(&self.kind) != listed(&made.kind)
    }
}

/// The labels a choice control lists, and none for any other control.
fn listed(kind: &ControlKind) -> &[String] {
    match kind {
        ControlKind::Combo { options, .. } | ControlKind::List { options, .. } => options,
        _ => &[],
    }
}

impl std::fmt::Debug for Placed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Placed")
            .field("key", &self.key)
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

/// Builds one control per widget of one field, or nothing where the field is not a control.
///
/// The suppression flag is what keeps a value read back after a keystroke from looking like a
/// second keystroke: `viewer-core` answers with what the field *took* (§12.7.5.3's truncation,
/// ADR 0197), so a host writes that back into its entry, and an entry whose text changes emits
/// the same signal a person's typing does. An assistive technology is told the control's name by
/// [`named_aloud`], once one is listening.
pub(crate) fn build(
    field: &FormField,
    widget: &FormWidget,
    suppress: &Rc<Cell<bool>>,
    change: &Rc<dyn Fn(FieldChange)>,
) -> Option<Placed> {
    let kind = control_kind(&field.control);
    let held = Rc::new(Held {
        options: RefCell::new(options_held(field).to_vec()),
        shown: Cell::default(),
        outside: RefCell::new(outside_the_options(field).to_owned()),
        text: RefCell::new(
            field
                .value
                .as_ref()
                .map_or_default(|shown| shown.text.clone()),
        ),
    });
    let control: gtk4::Widget = match &kind {
        ControlKind::Entry {
            multiline,
            password,
            max_len,
            // Table 231 bit 21 changes what the text *means* rather than what the control is: a
            // file-select control is an entry a person types a path into, and
            // `viewer_host::TypedPaths` reads the file at its commit (ADR 1216, ADR 3041).
            file_select,
        } => entry(
            field,
            (*multiline, *password, *max_len),
            // Table 231 bit 21 changes what the text *means* rather than what the control is: a
            // file-select control is an entry a person types a path into, and
            // `viewer_host::TypedPaths` reads the file at its commit (ADR 1216, ADR 3041). What
            // it adds to the control is a way to *choose* one, asked of the policy rather than of
            // the flag, so that this window and `commit_of` cannot disagree (ADR 1240).
            *file_select && viewer_host::may_choose_file(Some(&kind)).is_ok(),
            &held,
            suppress,
            change,
        ),
        ControlKind::Check { on } => toggle(field, widget, *on, false, suppress, change),
        ControlKind::Radio {
            on,
            no_toggle_to_off,
        } => toggle(field, widget, *on, *no_toggle_to_off, suppress, change),
        ControlKind::Combo {
            options, editable, ..
        } => combo(field, options, &held, *editable, suppress, change),
        ControlKind::List {
            options,
            multi,
            top,
            ..
        } => list(field, options, &held, *multi, *top, suppress, change),
        // `ControlKind::is_placed`'s three: the page draws each one's own appearance, because
        // `pdf_model::form::Control::is_delegable` leaves it there. A push-button's `/AP` is the
        // producer's whole statement of what it looks like, and a toolkit button labelled with
        // the field's name would be marks the producer did not draw; its click is the pointer's
        // and its key is `viewer_host::pressed`'s (ADR 1357). §12.7.5.5's signature has no
        // control to build and Table 226's absent `/FT` names none.
        ControlKind::Push | ControlKind::Signature | ControlKind::Unstated => return None,
    };
    states_its_flags(&control, field);
    names_itself(&control, field);
    if !matches!(kind, ControlKind::Check { .. } | ControlKind::Radio { .. }) {
        placed_as_the_keyboard_moves(&control, &field.name.qualified, change);
    }
    Some(Placed {
        key: (field.name.qualified.clone(), widget.annotation),
        widget: control,
        kind,
        held,
        built: Built::of(field, widget)?,
        named: Cell::new(false),
    })
}

/// Which entries of Table 234's `/Opt` the field holds, and none for a field that is no choice.
fn options_held(field: &FormField) -> &[usize] {
    match &field.control {
        Control::Choice(choice) => &choice.selected,
        _ => &[],
    }
}

/// What a choice field displays: the words a drop-down shows where they are none of its options.
fn outside_the_options(field: &FormField) -> &str {
    field
        .displayed
        .as_deref()
        .or(field.value.as_ref().map(|shown| shown.text.as_str()))
        .unwrap_or_default()
}

/// Table 227's bit 1 as the control takes no pointer, and bits 1 and 2 as GTK's accessibility tree
/// states them (ADR 8273).
///
/// ISO 32000-2 §12.7.4.1, Table 227 bit 1:
///
/// > If set, an interactive PDF processor shall not allow a user to change the value of the field.
/// > Additionally, any associated widget annotations should not interact with the user; that is,
/// > they should not respond to mouse clicks nor change their appearance in response to mouse
/// > motions.
///
/// **Neither sentence makes the field unavailable.** An insensitive control drew the producer's
/// value in the theme's disabled style, an appearance the clause does not ask for, and left
/// keyboard focus, so a screen reader following focus could not land on it. So the control takes
/// no pointer — the second sentence — and keeps its look and its focus; each control holds its
/// value against the keyboard where it is built — a text control is not editable ([`entry`],
/// [`editable_combo`]), a toggle's change is refused and put back ([`toggle`], by
/// [`viewer_host::toggling`]), and a selection is put back where it was ([`combo`], [`list`]) —
/// and this says both bits to an assistive technology as the properties they are, where the
/// tooltip alone said only the second.
fn states_its_flags(control: &gtk4::Widget, field: &FormField) {
    control.set_can_target(!field.read_only);
    control.update_property(&[
        gtk4::accessible::Property::ReadOnly(field.read_only),
        gtk4::accessible::Property::Required(field.required),
    ]);
}

/// §14.9.3's name, and Table 227 bit 2 beside it. ISO 32000-2 §14.9.3:
///
/// > An alternative name may be specified for an interactive form field (see 12.7, "Forms")
/// > which, if present, shall be used in place of the actual field name when an interactive PDF
/// > processor identifies the field in a user-interface.
///
/// A tooltip is where a control that has no room for a label puts it, and a control placed over
/// the page has none: the page is already showing whatever caption the document drew.
///
/// **The text is made when it is shown** (ADR 4762): GTK asks for a tooltip as the pointer rests on
/// the control, and the name is written then. A field's name joins every ancestor's partial name,
/// so text made for every control as it is placed held `d²/2` partial names for a chain `d` deep —
/// about 512 GiB on review 2496's B01 chain — where the closure holds one link a control.
///
/// GTK hands an assistive technology nothing of a tooltip asked for on demand, so its half of the
/// name is [`named_aloud`]'s.
fn names_itself(control: &gtk4::Widget, field: &FormField) {
    if is_nameless(&field.name) {
        return;
    }
    let name = field.name.clone();
    let required = field.required;
    control.set_has_tooltip(true);
    control.connect_query_tooltip(move |_, _, _, _, shown| {
        shown.set_text(Some(&c_text::shown(&tooltip(&name, required))));
        true
    });
}

/// Whether §14.9.3 leaves nothing to call the field by.
fn is_nameless(name: &FieldName) -> bool {
    name.alternative
        .as_deref()
        .map_or_else(|| name.qualified.is_empty(), str::is_empty)
}

/// Tells an assistive technology which field each control is (§14.9.3), for a window one is
/// listening to; a control told already is passed over.
///
/// The name is GTK's accessible *label*, the property a control's name on the bus is read from: a
/// description is a second sentence about a control that has a name, and a placed control has no
/// caption to take one from, so a check box was announced as a check box and nothing else (ADR
/// 11121). It is set on the controls as they stand, since one made again takes the keyboard from
/// whoever is typing in it. It is set for every control at once, so it is the name bounded
/// ([`viewer_accessibility::control_name()`], ADR 4926).
pub(crate) fn named_aloud(placed: &[Placed], fields: &[FormField]) {
    for control in placed.iter().filter(|control| !control.named.get()) {
        let Some(field) = fields
            .iter()
            .find(|field| field.name.qualified == control.key.0)
        else {
            continue;
        };
        control.named.set(true);
        if is_nameless(&field.name) {
            continue;
        }
        let name = viewer_accessibility::control_name(&field.name, field.required);
        let name = c_text::shown(&name);
        control
            .widget
            .update_property(&[gtk4::accessible::Property::Label(&name)]);
        // A drop-down is labelled by the choice it shows, by GTK's own relation, and that stands over
        // the property: which field it is goes beside it.
        if control.widget.is::<gtk4::DropDown>() {
            control
                .widget
                .update_property(&[gtk4::accessible::Property::Description(&name)]);
        }
        if let Some(inner) = takes_the_keyboard_for(&control.widget) {
            inner.update_property(&[gtk4::accessible::Property::Label(&name)]);
        }
    }
}

/// The widget inside a control that has the keyboard when the control does, where that is another
/// one: an entry's `GtkText`, and what a scroller scrolls.
fn takes_the_keyboard_for(control: &gtk4::Widget) -> Option<gtk4::Widget> {
    if let Some(editable) = control.dynamic_cast_ref::<gtk4::Editable>() {
        return editable
            .delegate()
            .and_then(|delegate| delegate.dynamic_cast::<gtk4::Widget>().ok());
    }
    control
        .downcast_ref::<gtk4::ScrolledWindow>()
        .and_then(gtk4::ScrolledWindow::child)
}

/// The words of a control's tooltip: §14.9.3's name, and Table 227 bit 2 beside it.
fn tooltip(name: &FieldName, required: bool) -> String {
    let shown = name.shown();
    if required {
        return format!("{shown} (required)");
    }
    shown.into_owned()
}

/// ISO 32000-2 §12.7.5.3, Table 232's `/MaxLen`:
///
/// > The maximum length of the field's text, in characters.
///
/// The control enforces it on what a person puts in, which is what a native one is for, and it
/// does so for every kind of text control the field can be shown as — single-line, password and
/// multiline alike, since the entry sets no exception by flag. A person who cannot type the
/// eleventh character is better served than one whose eleventh character disappears. A limit of
/// zero refuses every insertion (ADR 2816).
///
/// **What the window writes is not held to it** (`suppress`): the file may state a `/V` longer
/// than its `/MaxLen`, and a Table 199 `/F` may display more than the field holds. A control that
/// cut either would show less than the field, and differ from it at every refresh. So GTK's own
/// `max-length`, which cuts whatever is written, is not used (ADR 9929).
fn limits_the_line(editable: &impl IsA<gtk4::Editable>, max: u32, suppress: &Rc<Cell<bool>>) {
    // The characters are inserted into the delegate `GtkText`, which is the one widget a
    // `GtkEntry` and a `GtkPasswordEntry` share and the one whose insertion can be replaced.
    let Some(text) = editable
        .as_ref()
        .delegate()
        .and_then(|delegate| delegate.downcast::<gtk4::Text>().ok())
    else {
        return;
    };
    let max = usize::try_from(max).unwrap_or(usize::MAX);
    let suppress = Rc::clone(suppress);
    text.connect_insert_text(move |text, inserted, at| {
        if suppress.get() {
            return;
        }
        let held = text.text().chars().count();
        let Some(fits) = fitting(inserted, max.saturating_sub(held)) else {
            return;
        };
        text.stop_signal_emission_by_name("insert-text");
        if !fits.is_empty() {
            // The nested insertion re-enters this handler and fits, so it goes through.
            text.insert_text(fits, at);
        }
    });
}

/// [`limits_the_line`] for a multiline control, whose `GtkTextBuffer` is its own editable.
fn limits_the_buffer(buffer: &gtk4::TextBuffer, max: u32, suppress: &Rc<Cell<bool>>) {
    let max = usize::try_from(max).unwrap_or(usize::MAX);
    let suppress = Rc::clone(suppress);
    buffer.connect_insert_text(move |buffer, at, inserted| {
        if suppress.get() {
            return;
        }
        let held = usize::try_from(buffer.char_count()).unwrap_or(0);
        let Some(fits) = fitting(inserted, max.saturating_sub(held)) else {
            return;
        };
        buffer.stop_signal_emission_by_name("insert-text");
        if !fits.is_empty() {
            // The nested insertion re-enters this handler and fits, so it goes through; it also
            // moves `at` past what it inserted, which is where the default handler would have.
            buffer.insert(at, fits);
        }
    });
}

/// The prefix of `inserted` that `room` more characters admit, or `None` when all of it fits.
fn fitting(inserted: &str, room: usize) -> Option<&str> {
    match inserted.char_indices().nth(room) {
        Some((cut, _)) => Some(&inserted[..cut]),
        None => None,
    }
}

/// §12.7.5.3's text field.
fn entry(
    field: &FormField,
    (multiline, password, max_len): (bool, bool, Option<u32>),
    choose_a_file: bool,
    held: &Rc<Held>,
    suppress: &Rc<Cell<bool>>,
    change: &Rc<dyn Fn(FieldChange)>,
) -> gtk4::Widget {
    let value = c_text::shown(&held.text.borrow()).into_owned();
    let name = field.name.qualified.clone();
    if multiline {
        // Table 231 bit 13: "the field may contain multiple lines of text". A `GtkEntry` cannot
        // hold one, which is why the clause's flag decides the *control* and not a property of it.
        let view = gtk4::TextView::new();
        view.buffer().set_text(&value);
        // Table 227 bit 1 (ADR 8273): not editable, and still focusable, selectable and copied.
        view.set_editable(!field.read_only);
        if let Some(max) = max_len {
            limits_the_buffer(&view.buffer(), max, suppress);
        }
        commits_on_leaving(&view, &name, suppress, change);
        abandons_on_escape(&view, &name, change);
        let held = Rc::clone(held);
        let suppress = Rc::clone(suppress);
        let change = Rc::clone(change);
        view.buffer().connect_changed(move |buffer| {
            if suppress.get() {
                return;
            }
            let (start, end) = buffer.bounds();
            change(FieldChange::Set {
                field: name.clone(),
                value: held.typed(&buffer.text(&start, &end, false)),
            });
        });
        let scroller = gtk4::ScrolledWindow::new();
        // As every other text control has one: a text view draws none of its own, so nothing would
        // say where on the page the field begins and ends.
        scroller.set_has_frame(true);
        scroller.set_child(Some(&view));
        return scroller.upcast();
    }
    if password {
        // Table 231 bit 14: "intended for entering a secure password that should not be echoed
        // visibly to the screen". GTK4 has a control *for* that rather than an entry with a mask,
        // and it is the one to use — a native host that drew bullets itself would be reproducing
        // what the platform already knows how to do.
        //
        // **This is the one control whose characters are not read back** — an empty value is, which
        // is no echo of anything — and the reason is a fact about the boundary rather than about
        // GTK: `Answer::Field` answers a password field with
        // Table 231 bit 14's bullets rather than with its characters, so writing the answer into
        // the control would replace what a person typed with a row of dots and send *those* as
        // the next value. ADR 0244 found it; since ADR 0247 `write_back` refuses it on the
        // answer's own `ShownValue::obscured` rather than on this control's kind.
        let secure = gtk4::PasswordEntry::new();
        secure.set_show_peek_icon(true);
        secure.set_editable(!field.read_only);
        if let Some(max) = max_len {
            limits_the_line(&secure, max, suppress);
        }
        let name = field.name.qualified.clone();
        commits_on_enter(&secure, &name, change);
        commits_on_leaving(&secure, &name, suppress, change);
        abandons_on_escape(&secure, &name, change);
        let suppress = Rc::clone(suppress);
        let typed = Rc::clone(change);
        secure.connect_changed(move |secure| {
            if suppress.get() {
                return;
            }
            typed(FieldChange::Set {
                field: name.clone(),
                value: Entered::Text(secure.text().to_string()),
            });
        });
        return secure.upcast();
    }
    let entry = gtk4::Entry::new();
    entry.set_text(&value);
    entry.set_editable(!field.read_only);
    if let Some(max) = max_len {
        limits_the_line(&entry, max, suppress);
    }
    let writing = Rc::clone(suppress);
    let typed = Rc::clone(change);
    let held = Rc::clone(held);
    let commits = name.clone();
    entry.connect_changed(move |entry| {
        if writing.get() {
            return;
        }
        typed(FieldChange::Set {
            field: name.clone(),
            value: held.typed(&entry.text()),
        });
    });
    commits_on_enter(&entry, &commits, change);
    commits_on_leaving(&entry, &commits, suppress, change);
    abandons_on_escape(&entry, &commits, change);
    if choose_a_file && !field.read_only {
        offer_a_chooser(&entry, &commits, change);
    }
    entry.upcast()
}

/// Enter in a single-line entry commits its field: Table 231 bit 13 clear restricts the text "to a
/// single line", so the key is no character there (ADR 1592) — and the keyboard goes back to the
/// page, which Adobe's event model counts among the ways a field loses the focus (ADR 1604).
fn commits_on_enter(
    entry: &impl IsA<gtk4::Widget>,
    field: &QualifiedName,
    change: &Rc<dyn Fn(FieldChange)>,
) {
    // `GtkEntry` and `GtkPasswordEntry` both state an `activate` signal, which is Enter, and
    // neither shares a trait that carries it.
    let field = field.clone();
    let change = Rc::clone(change);
    entry.as_ref().connect_local("activate", false, move |_| {
        change(FieldChange::Commit {
            field: field.clone(),
            enter: true,
        });
        None
    });
}

/// A control losing the keyboard commits its field, which is Table 197's `/Bl` for a focus this
/// crate's toolkit moved rather than the page's (ADR 1592).
///
/// From an idle rather than in the signal: GTK takes the keyboard away while it rebuilds or
/// destroys a control, which can be inside this host's own borrow, and a commit there would be an
/// action dropped. A field already committed by the page's own focus move commits nothing, and so
/// does a control whose keyboard goes to the one made in its place ([`takes_over`]).
fn commits_on_leaving(
    control: &impl IsA<gtk4::Widget>,
    field: &QualifiedName,
    suppress: &Rc<Cell<bool>>,
    change: &Rc<dyn Fn(FieldChange)>,
) {
    let focus = gtk4::EventControllerFocus::new();
    let field = field.clone();
    let suppress = Rc::clone(suppress);
    let change = Rc::clone(change);
    focus.connect_leave(move |focus| {
        if suppress.get() {
            return;
        }
        let field = field.clone();
        let change = Rc::clone(&change);
        let control = focus.widget().map(|control| control.downgrade());
        gtk4::glib::idle_add_local_once(move || {
            // GTK says that a drop-down was left as its own list takes the keyboard.
            if control
                .and_then(|control| control.upgrade())
                .is_some_and(|control| has_the_keyboard_in_its_list(&control))
            {
                return;
            }
            change(FieldChange::Commit {
                field,
                enter: false,
            });
        });
    });
    control.add_controller(focus);
}

/// Escape in a text control abandons what was typed into its field: XFA 3.3 page 402 names the
/// key as its example of a value "not committed", and it is the key every program uses to mean
/// *not that* (`viewer_host::keys`). The control has the keyboard, so the key is the field's
/// before it is the page's (ADR 2756).
///
/// From an idle for [`commits_on_leaving`]'s reason.
fn abandons_on_escape(
    control: &impl IsA<gtk4::Widget>,
    field: &QualifiedName,
    change: &Rc<dyn Fn(FieldChange)>,
) {
    let keys = gtk4::EventControllerKey::new();
    let field = field.clone();
    let change = Rc::clone(change);
    keys.connect_key_pressed(move |_, key, _, _| {
        if key != gtk4::gdk::Key::Escape {
            return gtk4::glib::Propagation::Proceed;
        }
        let field = field.clone();
        let change = Rc::clone(&change);
        gtk4::glib::idle_add_local_once(move || change(FieldChange::Cancel { field }));
        gtk4::glib::Propagation::Stop
    });
    control.add_controller(keys);
}

/// A control taking the keyboard or losing it is placed again: a text control shows the field's
/// characters while it holds it and what the field displays otherwise (ADR 1604), and one over words
/// that lie turned is seen while it holds it and not otherwise (ADR 11251).
///
/// From an idle for [`commits_on_leaving`]'s reason, and because the host reads which widget has
/// the keyboard: GTK has moved it once the idle runs.
fn placed_as_the_keyboard_moves(
    control: &gtk4::Widget,
    field: &QualifiedName,
    change: &Rc<dyn Fn(FieldChange)>,
) {
    let focus = gtk4::EventControllerFocus::new();
    let moved = {
        let field = field.clone();
        let change = Rc::clone(change);
        move || {
            let field = field.clone();
            let change = Rc::clone(&change);
            gtk4::glib::idle_add_local_once(move || change(FieldChange::Holds { field }));
        }
    };
    let entered = moved.clone();
    focus.connect_enter(move |_| entered());
    focus.connect_leave(move |_| moved());
    control.add_controller(focus);
}

/// §12.7.5.3's file-select control, given a way to choose the file rather than spell it.
///
/// Table 231 bit 21 makes the field's text "the pathname of a file whose contents shall be
/// submitted as the value of the field", so the control is still an entry holding a path and the
/// chooser only fills it in: the text changes and the signal the entry already has fires. A
/// chooser's answer is a commit in itself, so the field is then committed, and
/// `viewer_host::TypedPaths` reads the file there, by the route a typed path takes at its own
/// commit (ADR 1216, ADR 3041). Nothing about the edit is this function's.
///
/// **An icon on the entry rather than a button beside it**, and the reason is trap 19: the
/// widget's rectangle is the *document*'s — §12.5.2's `/Rect` — so a second control next to it
/// would be this window resizing something the file sized. An icon sits inside the entry.
///
/// A window that has not been realised yet has no toplevel to be modal against, which GTK
/// permits: the dialogue is then a window of its own rather than a refusal.
fn offer_a_chooser(entry: &gtk4::Entry, field: &QualifiedName, change: &Rc<dyn Fn(FieldChange)>) {
    entry.set_icon_from_icon_name(
        gtk4::EntryIconPosition::Secondary,
        Some("document-open-symbolic"),
    );
    entry.set_icon_activatable(gtk4::EntryIconPosition::Secondary, true);
    entry.set_icon_tooltip_text(
        gtk4::EntryIconPosition::Secondary,
        Some("Choose the file this field submits"),
    );
    let field = field.clone();
    let change = Rc::clone(change);
    entry.connect_icon_release(move |entry, position| {
        if position != gtk4::EntryIconPosition::Secondary {
            return;
        }
        let dialog = gtk4::FileDialog::new();
        dialog.set_title("Choose the file this field submits");
        dialog.set_modal(true);
        let parent = entry.root().and_downcast::<gtk4::Window>();
        let filled = entry.clone();
        let field = field.clone();
        let change = Rc::clone(&change);
        dialog.open(
            parent.as_ref(),
            gtk4::gio::Cancellable::NONE,
            move |chosen| match chooser_answered(chosen) {
                Ok(Some(path)) => {
                    filled.set_text(&path.to_string_lossy());
                    change(FieldChange::Commit {
                        field: field.clone(),
                        enter: false,
                    });
                }
                // A person who dismissed the chooser has said nothing, so the field keeps
                // whatever it held.
                Ok(None) => {}
                Err(said) => change(FieldChange::Said(said)),
            },
        );
    });
}

/// What a `GtkFileDialog`'s answer is: a local path, nothing where the person dismissed it, or the
/// sentence to say where it failed or answered a file with no path on this machine (review 2393,
/// H12).
///
/// **A dismissal and a failure are two answers.** `gtk::DialogError::Dismissed` and `Cancelled`
/// are a person saying no, and are said nowhere; `Failed` is a portal or backend that did not
/// answer, which a person who picked a file would otherwise see as nothing happening. A remote
/// location with no FUSE mount answers a file whose `path()` is `None`, and nothing on this
/// machine can open it, so that is said too.
pub(crate) fn chooser_answered(
    chosen: Result<gtk4::gio::File, gtk4::glib::Error>,
) -> Result<Option<std::path::PathBuf>, String> {
    match chosen {
        Ok(file) => file.path().map(Some).ok_or_else(|| {
            format!(
                "the chooser answered {}, which is not a file on this machine, so nothing was \
                 opened",
                file.uri()
            )
        }),
        Err(error)
            if error.matches(gtk4::DialogError::Dismissed)
                || error.matches(gtk4::DialogError::Cancelled) =>
        {
            Ok(None)
        }
        Err(error) => Err(format!("the file chooser failed: {}", error.message())),
    }
}

/// §12.7.5.2.3's check box and §12.7.5.2.4's radio button, which are one control with two rules.
///
/// **What the rules *are* is [`viewer_host::toggling`]** (ADR 0630), shared with `viewer-qt`, with
/// `viewer-ui` and with this host's own accessibility click, so no copy here can drift. It asks
/// Table 227 bit 1 too: that an insensitive control cannot be clicked is true of a person's click
/// and not of the two other ways one arrives.
///
/// **And a refused click puts the button back.** `connect_toggled` fires *after* GTK has flipped
/// the widget, so returning without an edit used to leave a `GtkCheckButton` showing a state the
/// field does not hold — a radio button of a set with `NoToggleToOff` unchecked itself on the
/// screen while `/V` still named it, which is the opposite of what Table 229 bit 15 requires.
fn toggle(
    field: &FormField,
    widget: &FormWidget,
    on: bool,
    no_toggle_to_off: bool,
    suppress: &Rc<Cell<bool>>,
    change: &Rc<dyn Fn(FieldChange)>,
) -> gtk4::Widget {
    let button = gtk4::CheckButton::new();
    button.set_active(widget.on || (on && widget.on_state.is_none()));
    let name = field.name.clone();
    let read_only = field.read_only;
    let on_state = widget.on_state.clone();
    let annotation = widget.annotation;
    let suppress = Rc::clone(suppress);
    let change = Rc::clone(change);
    button.connect_toggled(move |button| {
        if suppress.get() {
            return;
        }
        let clicked = viewer_host::toggling(
            &name,
            annotation,
            read_only,
            button.is_active(),
            no_toggle_to_off,
            on_state.as_deref(),
        );
        // `false`: the click reached the control — it *is* the control's signal — so there is
        // nothing about a page coordinate to report.
        if let Some(said) = clicked.note() {
            change(FieldChange::Said(said));
        }
        match clicked {
            Clicked::Toggles { name, entered, .. } => change(FieldChange::Turned {
                annotation,
                field: name.qualified,
                value: entered,
            }),
            // Undo what GTK already did to the picture. Written as the inverse of what the button
            // now shows rather than as the field's own state, because the field is exactly what
            // this click did not change.
            Clicked::ReadOnly { .. }
            | Clicked::Stays { .. }
            | Clicked::Unnamed { .. }
            | Clicked::Pointed { .. }
            | Clicked::Aimed { .. }
            | Clicked::Page => {
                suppress.set(true);
                button.set_active(!button.is_active());
                suppress.set(false);
                change(FieldChange::Stayed);
            }
        }
    });
    button.upcast()
}

/// Which of a selection model's items are selected, as indices into Table 234's `/Opt`.
///
/// Asked position by position rather than through `GtkBitset`, because the two selection models
/// this host builds answer the same way and the list is as long as `/Opt` — 10 list-box widgets
/// over 8 corpus documents, and no `/Opt` in any of them is long enough for the difference to be
/// measurable.
fn chosen(selection: &gtk4::SelectionModel) -> Vec<usize> {
    (0..selection.n_items())
        .filter(|position| selection.is_selected(*position))
        .filter_map(|position| usize::try_from(position).ok())
        .collect()
}

/// Sends a selection in a choice control, and commits it at once where Table 233 bit 27 says so.
///
/// ISO 32000-2 §12.7.5.4, Table 233 bit 27 (`CommitOnSelChange`):
///
/// > If set, the new value shall be committed as soon as a selection is made (commonly with the
/// > pointing device).
///
/// and "\[i]f clear, the new value is not committed until the user exits the field", which is
/// the commit [`commits_on_leaving`] sends. Either commit runs the field's `/V` validation, so a
/// selection is validated whichever way it was made (ADR 2816).
fn selects(change: &dyn Fn(FieldChange), field: &QualifiedName, chosen: Vec<usize>, commits: bool) {
    change(FieldChange::Set {
        field: field.clone(),
        value: Entered::Chosen(chosen),
    });
    if commits {
        change(FieldChange::Commit {
            field: field.clone(),
            enter: false,
        });
    }
}

/// Whether the keyboard is in the list a control has open.
fn has_the_keyboard_in_its_list(control: &gtk4::Widget) -> bool {
    control
        .root()
        .and_then(|root| root.focus())
        .and_then(|focus| focus.ancestor(gtk4::Popover::static_type()))
        .is_some_and(|list| list.is_ancestor(control))
}

/// Table 233 bit 27 of a choice field, false for any other.
fn commits_on_selection(field: &FormField) -> bool {
    matches!(&field.control, Control::Choice(choice) if choice.commit_on_selection)
}

/// §12.7.5.4's combo box, which Table 233 bit 18 distinguishes from a list.
///
/// **Table 233 bit 19 decides which of two controls this is, and it binds both ways** (ISO 32000-2
/// §12.7.5.4). If the bit is set the combo box "shall include an editable text box as well as a
/// drop-down list", and if it is clear it shall include only a drop-down list.
///
/// So a clear flag is not the absence of a requirement: only a drop-down list is what a
/// [`gtk4::DropDown`] is, and that is the control below. A set flag asks for two things at once,
/// and GTK4 has no single widget that is both (ADR 0509 section 3).
///
/// **It is not a floor, and ADR 0508's rule is what found that: call the API before writing that
/// something is blocked on it.** The floor was read off the *widget list* — `GtkDropDown` has no
/// entry and `GtkComboBoxText` is deprecated in the release this crate binds — and the clause does
/// not ask for a widget. It asks for an editable text box *and* a drop-down list, which
/// [`gtk4::Entry`] beside a [`gtk4::MenuButton`] over a [`gtk4::ListBox`] is, in one `linked` box,
/// with nothing deprecated and the `v4_10` feature floor untouched. The composition is what GTK's
/// own migration note points at, and it is the same answer ADR 0508 reached one entry further up
/// this file: a toolkit that will not hand over a *widget* has usually not withheld the
/// *capability*.
fn combo(
    field: &FormField,
    options: &[String],
    held: &Rc<Held>,
    editable: bool,
    suppress: &Rc<Cell<bool>>,
    change: &Rc<dyn Fn(FieldChange)>,
) -> gtk4::Widget {
    if editable {
        return editable_combo(field, options, held, suppress, change);
    }
    let shown: Vec<Cow<'_, str>> = options.iter().map(|option| c_text::shown(option)).collect();
    let shown: Vec<&str> = shown.iter().map(AsRef::as_ref).collect();
    let drop = gtk4::DropDown::from_strings(&shown);
    let count = options.len();
    show_the_option(&drop, count, held);
    let name = field.name.qualified.clone();
    if let Some(popover) = descendant_popover(drop.upcast_ref()) {
        reports_shown(&popover, &name, change);
    }
    let arrow = arrows_choose(&drop, suppress);
    commits_on_leaving(&drop, &name, suppress, change);
    let commits = commits_on_selection(field);
    let read_only = field.read_only;
    let held = Rc::clone(held);
    let suppress = Rc::clone(suppress);
    let change = Rc::clone(change);
    drop.connect_selected_notify(move |drop| {
        let option = option_shown(drop, count);
        if suppress.get() || option == held.shown.get() {
            return;
        }
        if read_only {
            // Table 227 bit 1 (ADR 8273): the choice is put back, as a refused toggle is.
            suppress.set(true);
            show_the_option(drop, count, &held);
            suppress.set(false);
            return;
        }
        held.shown.set(option);
        let Some(index) = option else {
            return;
        };
        let arrows = arrow.get();
        if arrows {
            change(FieldChange::Arrows { held: true });
        }
        // §12.7.5.4's item, named by its position in Table 234's `/Opt` rather than by the label
        // `/V` will hold. The clause makes the label the value — of a two-element `/Opt` entry it
        // is the second element — and the position is what says *which* label, where two entries
        // carry the same one. A drop-down list has no other value to send, which is Table 233 bit
        // 19 clear stated as a control rather than reported: there is nowhere here to type.
        selects(&*change, &name, vec![index], commits);
        if arrows {
            change(FieldChange::Arrows { held: false });
        }
    });
    drop.upcast()
}

/// Shows in a drop-down of `count` options the first one a field holds, which is what `viewer_host`
/// makes a combo box's, or a row of its own where the field holds none.
///
/// ISO 32000-2 §12.7.5.4: "The default value of V is null , indicating that no item is currently
/// selected." A `GtkDropDown` cannot say so itself: over a list with a row in it one is always
/// selected, and `GTK_INVALID_LIST_POSITION` changes nothing. So a row stands above the options for
/// as long as the field holds none of them, and goes with the first choice (ADR 9749). It is empty
/// for a field that holds nothing, and otherwise says the value the file states, which is no option
/// of the list and which the person would not learn from an empty box (ADR 9929).
fn show_the_option(drop: &gtk4::DropDown, count: usize, held: &Held) {
    let first = held.options.borrow().first().copied();
    held.shown.set(first);
    let Some(rows) = drop.model().and_downcast::<gtk4::StringList>() else {
        return;
    };
    let option = first.and_then(|index| u32::try_from(index).ok());
    match (option, has_a_row_of_its_own(drop, count)) {
        (None, stands) => {
            let outside = held.outside.borrow();
            let outside = c_text::shown(&outside);
            if !stands || rows.string(0).as_deref() != Some(outside.as_ref()) {
                rows.splice(0, u32::from(stands), &[outside.as_ref()]);
            }
        }
        (Some(_), true) => rows.remove(0),
        (Some(_), false) => {}
    }
    let row = option.unwrap_or(0);
    if drop.selected() != row {
        drop.set_selected(row);
    }
}

/// The option of its `count` a drop-down shows, or `None` while it shows [`show_the_option`]'s own
/// row.
fn option_shown(drop: &gtk4::DropDown, count: usize) -> Option<usize> {
    let row = usize::try_from(drop.selected()).ok()?;
    let option = row.checked_sub(usize::from(has_a_row_of_its_own(drop, count)))?;
    (option < count).then_some(option)
}

/// Whether [`show_the_option`]'s own row stands above a drop-down's `count` options.
fn has_a_row_of_its_own(drop: &gtk4::DropDown, count: usize) -> bool {
    drop.model()
        .and_then(|rows| usize::try_from(rows.n_items()).ok())
        .is_some_and(|rows| rows > count)
}

/// Makes `held` the whole of a list's selection.
///
/// A single selection is told its position, and no position empties it: its `unselect_all` changes
/// nothing in GTK 4.14, so an emptied field would go on showing an option there. In a multiple
/// selection the first item clears what was selected and the rest add to it.
fn select_only(selection: &gtk4::SelectionModel, held: &[usize]) {
    if let Some(one) = selection.downcast_ref::<gtk4::SingleSelection>() {
        let position = held.last().and_then(|index| u32::try_from(*index).ok());
        one.set_selected(position.unwrap_or(gtk4::INVALID_LIST_POSITION));
        return;
    }
    selection.unselect_all();
    for (nth, index) in held.iter().enumerate() {
        if let Ok(index) = u32::try_from(*index) {
            selection.select_item(index, nth == 0);
        }
    }
}

/// An arrow in a `GtkDropDown`'s open list selects the option it moves to, as it does in
/// [`list`], and the answer says while an arrow is down (ADR 1799).
///
/// **The drop-down alone would never say so.** Its own `selected` changes only when a row of its
/// popover is activated — a click, or Enter — while the arrows move the popover's list's
/// selection, a second model the drop-down copies from at the activation. So an arrow is marked on
/// that list, and where the list's selection moves under a marked arrow the drop-down is given the
/// same option at once: its `notify::selected` then runs inside the key press, reads the mark, and
/// sends the edit between the arrows going down and up, which is what Table 199's `/K` reads as
/// Adobe's `event.keyDown`. The Enter that closes the list afterwards activates what is already
/// selected, which GTK does not notify, so the selection is sent once.
///
/// The list's selection also follows the pointer as it passes over the rows, because the template
/// sets `single-click-activate`; a move with no arrow down is that, and selects nothing. A
/// drop-down whose list is not found has no mark that is ever set, and behaves as it did.
fn arrows_choose(drop: &gtk4::DropDown, suppress: &Rc<Cell<bool>>) -> Rc<Cell<bool>> {
    let Some(view) = list_view_under(drop.upcast_ref()) else {
        return Rc::new(Cell::new(false));
    };
    let arrow = marks_arrows(&view);
    if let Some(popup) = view.model() {
        let arrow = Rc::clone(&arrow);
        let suppress = Rc::clone(suppress);
        let drop = drop.downgrade();
        popup.connect_selection_changed(move |popup, _, _| {
            if !arrow.get() || suppress.get() {
                return;
            }
            let Some(drop) = drop.upgrade() else {
                return;
            };
            // The popover's list is a filter over the drop-down's model with no search set, so a
            // position in one is the same position in the other.
            if let Some(position) = (0..popup.n_items()).find(|at| popup.is_selected(*at)) {
                drop.set_selected(position);
            }
        });
    }
    arrow
}

/// Table 233 bit 19 set: "an editable text box as well as a drop-down list", composed.
///
/// The two halves send **different** values, and that is the clause rather than a convenience.
/// Typing sends characters, because §12.7.5.4 lets an editable combo box hold "a value other than
/// the predefined choices" and there is no index for such a value to be. Picking a row sends the
/// row's *position* in Table 234's `/Opt`, because two entries may carry the same label and
/// a label could not say which was picked — the same reason the plain drop-down above sends one.
///
/// The entry is what the value is read back into ([`crate::host`]'s `write_back`), so §12.7.5.3's
/// truncation and a row picked from the list both arrive by the one road every other control's
/// value takes.
fn editable_combo(
    field: &FormField,
    options: &[String],
    held: &Rc<Held>,
    suppress: &Rc<Cell<bool>>,
    change: &Rc<dyn Fn(FieldChange)>,
) -> gtk4::Widget {
    let name = field.name.qualified.clone();
    let entry = gtk4::Entry::new();
    entry.set_hexpand(true);
    // Before the signal is connected, so that seeding the control is not a keystroke.
    entry.set_text(&c_text::shown(&held.text.borrow()));
    // Table 227 bit 1 (ADR 8273): the text stays readable and copied, and the list that would
    // choose another value is not offered (the button below).
    entry.set_editable(!field.read_only);
    // The row an arrow in the list last sent, so that the Enter which then closes the list does
    // not send the same selection a second time; typing makes the value the characters again.
    let arrowed: Rc<Cell<Option<usize>>> = Rc::new(Cell::new(None));
    {
        let name = name.clone();
        let suppress = Rc::clone(suppress);
        let change = Rc::clone(change);
        let arrowed = Rc::clone(&arrowed);
        let held = Rc::clone(held);
        entry.connect_changed(move |entry| {
            if suppress.get() {
                return;
            }
            arrowed.set(None);
            change(FieldChange::Set {
                field: name.clone(),
                value: held.typed(&entry.text()),
            });
        });
    }
    let list = gtk4::ListBox::new();
    list.set_selection_mode(gtk4::SelectionMode::Single);
    for option in options {
        let label = gtk4::Label::new(Some(&c_text::shown(option)));
        label.set_xalign(0.0);
        let row = gtk4::ListBoxRow::new();
        row.set_child(Some(&label));
        list.append(&row);
    }
    show_the_row(&list, options_held(field));
    let scroller = gtk4::ScrolledWindow::new();
    scroller.set_child(Some(&list));
    scroller.set_propagate_natural_width(true);
    scroller.set_propagate_natural_height(true);
    // A widget's `/Rect` says nothing about how many options are behind it, and a form with a
    // hundred of them would otherwise ask for a popover taller than the screen.
    scroller.set_max_content_height(320);
    let popover = gtk4::Popover::new();
    popover.set_child(Some(&scroller));
    popover.set_has_arrow(false);
    reports_shown(&popover, &name, change);
    let button = gtk4::MenuButton::new();
    button.set_icon_name("pan-down-symbolic");
    button.set_sensitive(!field.read_only);
    button.set_popover(Some(&popover));
    arrows_choose_rows(
        &list,
        (&name, commits_on_selection(field)),
        options.len(),
        &arrowed,
        suppress,
        change,
    );
    {
        let count = options.len();
        let commits = commits_on_selection(field);
        let change = Rc::clone(change);
        list.connect_row_activated(move |_, row| {
            let Ok(index) = usize::try_from(row.index()) else {
                return;
            };
            if index >= count {
                return;
            }
            popover.popdown();
            if arrowed.take() == Some(index) {
                return;
            }
            selects(&*change, &name, vec![index], commits);
        });
    }
    // The text box commits as a text field's does — Enter, and the keyboard leaving it — because
    // what is typed there is characters held until the commit, exactly as in an entry, and the
    // field's Table 199 `/K` in its commit form and `/V` wait for that moment (ADRs 1592, 1617).
    let name = field.name.qualified.clone();
    commits_on_enter(&entry, &name, change);
    commits_on_leaving(&entry, &name, suppress, change);
    abandons_on_escape(&entry, &name, change);
    let composed = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    // GTK's own style class for "these are one control", which is what makes the pair read as a
    // combo box rather than as an entry that happens to have a button beside it.
    composed.add_css_class("linked");
    composed.append(&entry);
    composed.append(&button);
    composed.upcast()
}

/// The row of an [`editable_combo`]'s list for the option the field holds, or no row where its text
/// is none of them.
fn show_the_row(list: &gtk4::ListBox, held: &[usize]) {
    let wanted = held.first().and_then(|index| i32::try_from(*index).ok());
    if list.selected_row().map(|row| row.index()) != wanted {
        list.select_row(wanted.and_then(|index| list.row_at_index(index)).as_ref());
    }
}

/// The list behind an [`editable_combo`]'s button. A `GtkListBox` does not scroll itself, so the
/// scrolled window puts a viewport between them.
fn rows_behind(composed: &gtk4::Box) -> Option<gtk4::ListBox> {
    let popover = composed
        .last_child()
        .and_downcast::<gtk4::MenuButton>()?
        .popover()?;
    let scroller = popover.child().and_downcast::<gtk4::ScrolledWindow>()?;
    let inner = scroller.child()?;
    match inner.downcast::<gtk4::Viewport>() {
        Ok(viewport) => viewport.child().and_downcast(),
        Err(inner) => inner.downcast().ok(),
    }
}

/// An arrow in an [`editable_combo`]'s list selects the row it moves to, as it does in [`list`]
/// and in the plain drop-down (ADR 1799): `GtkListBox` selects the row its cursor moves to inside
/// the key press, so `row-selected` reads the mark there, and the list stays open on the option.
/// `arrowed` keeps the row sent, for the Enter that closes the list to find it already sent.
fn arrows_choose_rows(
    list: &gtk4::ListBox,
    (name, commits): (&QualifiedName, bool),
    count: usize,
    arrowed: &Rc<Cell<Option<usize>>>,
    suppress: &Rc<Cell<bool>>,
    change: &Rc<dyn Fn(FieldChange)>,
) {
    let arrow = marks_arrows(list);
    let name = name.clone();
    let suppress = Rc::clone(suppress);
    let change = Rc::clone(change);
    let arrowed = Rc::clone(arrowed);
    list.connect_row_selected(move |_, row| {
        if !arrow.get() || suppress.get() {
            return;
        }
        let Some(index) = row
            .and_then(|row| usize::try_from(row.index()).ok())
            .filter(|index| *index < count)
        else {
            return;
        };
        arrowed.set(Some(index));
        change(FieldChange::Arrows { held: true });
        selects(&*change, &name, vec![index], commits);
        change(FieldChange::Arrows { held: false });
    });
}

/// Gives a placed control the keyboard: the control itself, or the text box of an
/// [`editable_combo`].
///
/// The composed `GtkBox` takes no focus, so a `grab_focus` on it does nothing, and §12.5.1's walk
/// out of the first of two combo boxes left the keyboard where GTK's own Tab move had put it — on
/// the first box's drop-down button, from which the next character reached the page as a zoom. A
/// move *into* the box would not do either: GTK's Tab may already have put the keyboard in the
/// entry, and a move forward from there leaves it, which is a commit. So the entry is named.
/// Driven under Xvfb (ADR 1629).
///
/// **A control in a scroller is the scroller's child**, for the same reason: the keyboard on a
/// `GtkScrolledWindow` is on neither the rows nor the text in it, and the arrows go on to the page.
/// In a list it goes to the row selected, so that the first arrow moves from there.
pub(crate) fn give_the_keyboard(control: &gtk4::Widget) {
    if let Some(scroller) = control.downcast_ref::<gtk4::ScrolledWindow>()
        && let Some(scrolled) = scroller.child()
    {
        let selected = scrolled
            .downcast_ref::<gtk4::ListView>()
            .and_then(selected_row);
        selected.unwrap_or(scrolled).grab_focus();
        return;
    }
    let typed_into = control
        .downcast_ref::<gtk4::Box>()
        .and_then(WidgetExt::first_child)
        .unwrap_or_else(|| control.clone());
    typed_into.grab_focus();
}

/// The widget of the row `list` has selected, brought into view so that it has one: a `GtkListView`
/// keeps widgets for the rows near what it shows and no others.
fn selected_row(list: &gtk4::ListView) -> Option<gtk4::Widget> {
    let rows = list.model()?;
    let selected = (0..rows.n_items()).find(|row| rows.is_selected(*row))?;
    list.activate_action("list.scroll-to-item", Some(&selected.to_variant()))
        .ok()?;
    let mut row = list.first_child();
    while let Some(widget) = row {
        if widget.state_flags().contains(gtk4::StateFlags::SELECTED) {
            return Some(widget);
        }
        row = widget.next_sibling();
    }
    None
}

/// §12.7.5.4's list box, which the page draws nothing for.
///
/// ADR 0235's second smaller item: the clause states which items are selected and states no
/// highlight, so `variable_text` refuses it. A host with the items and the selection can draw a
/// real list — which is the point. This is that list, and it is the one control here that adds
/// something the page does not already show.
///
/// **It obeys Table 233 bit 22 rather than reporting it.** The bit — "(PDF 1.4) If set, more than
/// one of the field's option items may be selected simultaneously; if clear, at most one item shall
/// be selected" — decides which of GTK's two selection models this is, and the model is the whole
/// difference: `viewer_core::Edit` carries a set of indices, so a `GtkMultiSelection`'s answer has
/// somewhere to go. ADR 0248.
///
/// **It obeys Table 234's `/TI`**, which needs `GtkListView::scroll_to` and therefore GTK 4.12
/// (ADR 0508). The entry is "the index in the Opt array of the first option visible in the list" —
/// where a scrollable list *starts*, which the clause makes a different question from which item is
/// selected, and which the page's own appearance obeys (ADR 0407).
fn list(
    field: &FormField,
    options: &[String],
    held: &Rc<Held>,
    multi: bool,
    top: usize,
    suppress: &Rc<Cell<bool>>,
    change: &Rc<dyn Fn(FieldChange)>,
) -> gtk4::Widget {
    let shown: Vec<Cow<'_, str>> = options.iter().map(|option| c_text::shown(option)).collect();
    let shown: Vec<&str> = shown.iter().map(AsRef::as_ref).collect();
    let strings = gtk4::StringList::new(&shown);
    let selection: gtk4::SelectionModel = if multi {
        gtk4::MultiSelection::new(Some(strings)).upcast()
    } else {
        let one = gtk4::SingleSelection::new(Some(strings));
        // "at most one item shall be selected", and a list box whose value is null has none —
        // which `GtkSingleSelection` only permits when told both of these.
        one.set_autoselect(false);
        one.set_can_unselect(true);
        one.upcast()
    };
    select_only(&selection, &held.options.borrow());
    let factory = gtk4::SignalListItemFactory::new();
    factory.connect_bind(|_, item| {
        let Some(item) = item.downcast_ref::<gtk4::ListItem>() else {
            return;
        };
        let text = item
            .item()
            .and_downcast::<gtk4::StringObject>()
            .map_or_default(|held| held.string().to_string());
        let label = gtk4::Label::new(Some(&text));
        label.set_xalign(0.0);
        item.set_child(Some(&label));
    });
    let view = gtk4::ListView::new(Some(selection.clone()), Some(factory));
    let arrow = marks_arrows(&view);
    let name = field.name.qualified.clone();
    commits_on_leaving(&view, &name, suppress, change);
    let commits = commits_on_selection(field);
    let read_only = field.read_only;
    let held = Rc::clone(held);
    let suppress = Rc::clone(suppress);
    let change = Rc::clone(change);
    selection.connect_selection_changed(move |selection, _, _| {
        if suppress.get() {
            return;
        }
        if read_only {
            // Table 227 bit 1 (ADR 8273): the selection is put back, as a refused toggle is.
            suppress.set(true);
            select_only(selection, &held.options.borrow());
            suppress.set(false);
            return;
        }
        // Read out of the model rather than accumulated from the signal's range: the signal says
        // *which positions changed*, and what the edit needs is what is selected now. Read before
        // the arrow is told, because every answer the window takes writes the controls back, and
        // the field holds the row before this one until the edit is made.
        let selected = chosen(selection);
        let arrows = arrow.get();
        if arrows {
            change(FieldChange::Arrows { held: true });
        }
        selects(&*change, &name, selected, commits);
        if arrows {
            change(FieldChange::Arrows { held: false });
        }
    });
    let scroller = gtk4::ScrolledWindow::new();
    scroller.set_child(Some(&view));
    scroll_to_top_index(&scroller, top, options.len());
    scroller.upcast()
}

/// Whether an arrow key is down on `widget`, for a selection the key is making to read
/// (ADR 1786).
///
/// GTK's lists — a `GtkListView`, a `GtkListBox`, and the one inside a `GtkDropDown`'s popover —
/// move their selection with the arrows inside the key press, so a press seen in the capture phase
/// is down while the model's `selection-changed` runs, and an idle lets it go once GTK has finished
/// with the key.
fn marks_arrows(widget: &impl IsA<gtk4::Widget>) -> Rc<Cell<bool>> {
    let arrow = Rc::new(Cell::new(false));
    let keys = gtk4::EventControllerKey::new();
    keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
    {
        let arrow = Rc::clone(&arrow);
        keys.connect_key_pressed(move |_, key, _, _| {
            if matches!(
                key,
                gtk4::gdk::Key::Up
                    | gtk4::gdk::Key::Down
                    | gtk4::gdk::Key::KP_Up
                    | gtk4::gdk::Key::KP_Down
            ) {
                arrow.set(true);
                let arrow = Rc::clone(&arrow);
                gtk4::glib::idle_add_local_once(move || arrow.set(false));
            }
            gtk4::glib::Propagation::Proceed
        });
    }
    widget.add_controller(keys);
    arrow
}

/// A drop-down's list becoming visible is said, as [`FieldChange::ListShown`] (ADR 2791).
///
/// **GTK 4 names no moment before a popover shows**: neither `GtkDropDown` nor `GtkMenuButton`
/// has a signal that precedes the display, and `GtkPopover::show` is the display. The nearest
/// moment to XFA 3.3 page 392's `preOpen` "when the user clicks on the symbol" is therefore the
/// popover's `visible` becoming true, which follows the click within the same press: the host
/// takes the list straight down there and asks for the opening, and displays it again at the
/// grant, so that the list a person reads is the one the `preOpen` scripts left. The visibility
/// is also how the toolkit's own Enter or space on a focused drop-down shows it, which this
/// window cannot tell from the arrow; page 392's Enter exclusion is therefore not kept here.
fn reports_shown(popover: &gtk4::Popover, field: &QualifiedName, change: &Rc<dyn Fn(FieldChange)>) {
    let field = field.clone();
    let change = Rc::clone(change);
    popover.connect_visible_notify(move |popover| {
        if popover.is_visible() {
            change(FieldChange::ListShown {
                field: field.clone(),
            });
        }
    });
}

/// The popover a drop-down control holds, found by walking its children: `GtkDropDown` keeps
/// its list in one, and a `GtkMenuButton` parents the popover it was given.
pub(crate) fn descendant_popover(widget: &gtk4::Widget) -> Option<gtk4::Popover> {
    let mut child = widget.first_child();
    while let Some(current) = child {
        if let Some(popover) = current.downcast_ref::<gtk4::Popover>() {
            return Some(popover.clone());
        }
        if let Some(popover) = descendant_popover(&current) {
            return Some(popover);
        }
        child = current.next_sibling();
    }
    None
}

/// The first `GtkListView` among `widget`'s descendants, depth first: in a `GtkDropDown`, the list
/// its popover shows. GTK names it in the widget's template and hands no accessor for it, and the
/// popover is a child of the drop-down like any other, so the tree is where it is found.
fn list_view_under(widget: &gtk4::Widget) -> Option<gtk4::ListView> {
    let mut child = widget.first_child();
    while let Some(current) = child {
        if let Some(view) = current.downcast_ref::<gtk4::ListView>() {
            return Some(view.clone());
        }
        if let Some(view) = list_view_under(&current) {
            return Some(view);
        }
        child = current.next_sibling();
    }
    None
}

/// Table 234's `/TI`, as a position for the list's own scrollbar (ISO 32000-2 §12.7.5.4).
///
/// > (Optional) For scrollable list boxes, the top index (the index in the Opt array of the first
/// > option visible in the list).
///
/// **The first *visible* option, which is not the selected one.** The clause makes them two
/// entries, and a control that read either for the other agrees with itself on every list where
/// they happen to be the same row — which is why the fixture states them differently. The page's
/// own appearance has obeyed the entry since ADR 0407, so a control placed over that picture
/// starting somewhere else is the same disagreement a stray mark would be.
///
/// **`GtkListView::scroll_to` is not this**, and that is the finding rather than the code (ADR
/// 0508). `doc/todo/30` recorded this host's debt as a *binding floor* — the method is GTK 4.12
/// and this workspace bound `v4_10` — but the method GTK gained does not say what Table 234 says:
/// its `GtkScrollInfo` argument is documented as "%NULL to scroll into view", `GtkScrollInfo`
/// carries only two booleans about which axes may move, and *into view* leaves an option that is
/// already visible exactly where it is. Qt's `QAbstractItemView::PositionAtTop` states the
/// position outright and GTK has no equivalent. Raised to `v4_12` and measured on the corpus's own
/// witness, the call moved nothing at `/TI 1` and nothing at `/TI 5`.
///
/// So the entry is applied where a scrollbar's position is stated in GTK, which is the
/// [`gtk4::Adjustment`] the [`gtk4::ScrolledWindow`] already owns:
///
/// - **the first `changed` with something to scroll is when the geometry exists.** `upper` and
///   `page-size` are nothing until the view is allocated, and the handler stands down for good
///   once it has acted, so a person who scrolls the list afterwards is not fought with. It also
///   stands down where `upper <= page-size`, which is the clause's own condition — the entry is
///   stated "\[f]or scrollable list boxes", and a list showing all of its options is not one;
/// - **the row height is `upper / options`**, and that is exact rather than an estimate *here*:
///   every row of this control is built by one factory into one [`gtk4::Label`], so the rows are
///   uniform by construction. A list whose rows differed would need the position of the row
///   itself, which GTK exposes to nobody outside the widget;
/// - **`/TI` is a number the document states and nothing clamps.** An index the array does not
///   have is declined outright, because the page's own appearance clamps such an entry to the last
///   option (ADR 0111's rule, and
///   `variable_text.rs::the_top_index_says_which_option_the_list_starts_at`) and a control that
///   scrolled to its own end would be saying the same thing twice. The `min` is the other end of
///   the same arithmetic and is not that case: an index near the end of a long list asks for a
///   position past the furthest a viewport can scroll to, which is a valid entry and a clamp GTK
///   would apply anyway;
/// - **and the value is set on an idle rather than in the handler**, which is the one line here
///   that a reader would otherwise delete. `GtkListView` is a `GtkListBase`, and a `GtkListBase`
///   holds an *anchor item* and recomputes the adjustment from it every time it is allocated — so
///   a value written while the geometry is still being computed is overwritten by the anchor,
///   which is item 0 until somebody scrolls. Setting it from an idle puts it after GTK's layout
///   phase, where the adjustment moving is what *updates* the anchor. Measured both ways on the
///   corpus's witness: written in the handler the list still starts at option 0 with the trace
///   showing the value set correctly, and written from the idle it starts where `/TI` says.
fn scroll_to_top_index(scroller: &gtk4::ScrolledWindow, top: usize, options: usize) {
    if top == 0 || top >= options {
        return;
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "an index into one field's /Opt array, far below 2^53"
    )]
    let fraction = top as f64 / options as f64;
    let applied = Cell::new(false);
    scroller.vadjustment().connect_changed(move |adjustment| {
        if applied.get() {
            return;
        }
        let (upper, page) = (adjustment.upper(), adjustment.page_size());
        if page <= 0.0 || upper <= page {
            return;
        }
        applied.set(true);
        let adjustment = adjustment.clone();
        gtk4::glib::idle_add_local_once(move || {
            adjustment.set_value((upper * fraction).min(upper - page));
        });
    });
}

/// Which of the controls placed are not the ones `fields` asks for: the test both windows make
/// before they build any ([`viewer_host::form::remake`], ADR 9750).
pub(crate) fn stale(placed: &[Placed], fields: &[FormField]) -> Remake {
    remake(placed.iter().map(|placed| &placed.built), fields)
}

/// The control at `place` among those [`build_all`] makes for `fields`, made alone.
pub(crate) fn build_at(
    fields: &[FormField],
    place: usize,
    suppress: &Rc<Cell<bool>>,
    change: &Rc<dyn Fn(FieldChange)>,
) -> Option<Placed> {
    let (field, widget) = fields
        .iter()
        .filter(|field| control_kind(&field.control).is_placed())
        .flat_map(|field| field.widgets.iter().map(move |widget| (field, widget)))
        .nth(place)?;
    build(field, widget, suppress, change)
}

/// Gives the control made in place of another what the person had in that one: the characters and
/// the caret of a text control, and the keyboard where `was` holds it (ADR 9750).
///
/// Called while both are in the window, so that the keyboard goes from one to the other and not
/// through the page. The person did not leave the field, so the leaving that GTK reports is held
/// back by `suppress`, and [`commits_on_leaving`] commits nothing.
///
/// The characters are carried although the next placement writes the field's value: a password
/// field answers no characters to write, and a worker's answer may be older than what was typed.
pub(crate) fn takes_over(
    was: &Placed,
    now: &Placed,
    focused: Option<&gtk4::Widget>,
    suppress: &Rc<Cell<bool>>,
) {
    let held = suppress.replace(true);
    // The characters are carried below, and with them the text they stand for.
    now.held.text.replace(was.held.text.borrow().clone());
    let (was, now) = (&was.widget, &now.widget);
    if let (Some(was), Some(now)) = (line_of(was), line_of(now)) {
        now.set_text(&was.text());
        now.set_position(was.position());
    }
    if let (Some(was), Some(now)) = (lines_of(was), lines_of(now)) {
        let (start, end) = was.bounds();
        now.set_text(&was.text(&start, &end, false));
        now.place_cursor(&now.iter_at_offset(was.cursor_position()));
    }
    if focused.is_some_and(|focused| focused == was || focused.is_ancestor(was)) {
        give_the_keyboard(now);
        // GTK selects an entry's whole text as it takes the keyboard.
        if let (Some(was), Some(now)) = (line_of(was), line_of(now)) {
            now.set_position(was.position());
        }
    }
    suppress.set(held);
}

/// The one line of text a control is, or the text box of an [`editable_combo`].
fn line_of(control: &gtk4::Widget) -> Option<gtk4::Editable> {
    control
        .downcast_ref::<gtk4::Box>()
        .and_then(WidgetExt::first_child)
        .unwrap_or_else(|| control.clone())
        .dynamic_cast()
        .ok()
}

/// The buffer of a text control of several lines.
fn lines_of(control: &gtk4::Widget) -> Option<gtk4::TextBuffer> {
    Some(
        control
            .downcast_ref::<gtk4::ScrolledWindow>()?
            .child()
            .and_downcast::<gtk4::TextView>()?
            .buffer(),
    )
}

/// Every control `fields` asks for, built with [`build`]: one per widget of each field that is a
/// control.
pub(crate) fn build_all(
    fields: &[FormField],
    suppress: &Rc<Cell<bool>>,
    change: &Rc<dyn Fn(FieldChange)>,
) -> Vec<Placed> {
    fields
        .iter()
        .flat_map(|field| {
            field
                .widgets
                .iter()
                .filter_map(move |widget| build(field, widget, suppress, change))
        })
        .collect()
}

/// Places each control over its widget for this frame and writes the field's value back into it,
/// for any window whose controls these are (ADR 5141).
///
/// The quadrilaterals are in device pixels of the viewport, the same form `Selected::quads` and
/// `Answer::Focus` take — one arithmetic in one place (ADR 0118); `put` is told each control's
/// top-left corner in logical pixels, which is where the two windows differ: the in-process window
/// moves the control in its `GtkFixed`, the confined window states it to its overlay. `focused` is
/// the widget holding the keyboard, which decides what a text control shows ([`write_back`]).
/// Signals are held while the values are written, so a value written back is not sent again.
///
/// `unanswered` names the fields whose last change the answer behind `fields` does not hold yet.
/// A window whose viewer is in another process has some, and so has one where a change waits behind
/// a page's read (ADR 10192): the control shows what the person just did there and `fields` what the
/// field held before it, so such a control is moved and not written, and the next answer writes it
/// (ADR 9749).
pub(crate) fn place(
    all: &[Placed],
    fields: &[FormField],
    (scale, focused): (f64, Option<&gtk4::Widget>),
    unanswered: &[QualifiedName],
    suppress: &Rc<Cell<bool>>,
    mut put: impl FnMut(&gtk4::Widget, (f64, f64)),
) -> viewer_host::ControlFit {
    suppress.set(true);
    let mut fit = viewer_host::ControlFit::default();
    for field in fields {
        for widget in &field.widgets {
            let key = (field.name.qualified.clone(), widget.annotation);
            let Some(placed) = all.iter().find(|placed| placed.key == key) else {
                continue;
            };
            let holds = focused.is_some_and(|focused| {
                focused.is_ancestor(&placed.widget) || *focused == placed.widget
            }) || has_the_keyboard_in_its_list(&placed.widget);
            // Words that lie turned are the page's to draw, and the control is there for the
            // keyboard (ADR 11251).
            placed.widget.set_opacity(if widget.words_turned && !holds {
                0.0
            } else {
                1.0
            });
            let mut bounds = viewer_host::bounds(widget.quad);
            if widget.words_turned
                && holds
                && let Some(page) = placed.widget.parent()
            {
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_precision_loss,
                    reason = "a window's width in device pixels, exact in f32 to 2^24"
                )]
                let room = page.width() as f32 * scale as f32;
                bounds = viewer_host::in_use(bounds, room);
                // Over the controls it now lies across, and under whatever stands over them all.
                if let Some(last) = all.last().filter(|last| last.key != key) {
                    placed.widget.insert_after(&page, Some(&last.widget));
                }
            }
            let (x, y, width, height) = bounds;
            put(&placed.widget, (f64::from(x) / scale, f64::from(y) / scale));
            let (asked_width, asked_height) = (
                crate::host::logical(f64::from(width), scale),
                crate::host::logical(f64::from(height), scale),
            );
            placed.widget.set_size_request(asked_width, asked_height);
            // `measure` with `-1` in both directions is GTK's "for no particular size", which
            // is the minimum itself; asking for a height at a width below the control's
            // minimum is the case GTK warns about on the console.
            let (minimum_width, ..) = placed.widget.measure(gtk4::Orientation::Horizontal, -1);
            let (minimum_height, ..) = placed.widget.measure(gtk4::Orientation::Vertical, -1);
            fit.record((asked_width, asked_height), (minimum_width, minimum_height));
            if !unanswered.contains(&field.name.qualified) {
                write_back(placed, field, widget, holds);
            }
        }
    }
    suppress.set(false);
    fit
}

/// The value a field now holds, written back into its control.
///
/// ADR 0201: a host keeps the *point* it clicked and never the text, because §12.7.5.3's
/// truncation means the field can take less than was typed. So the control shows what the field
/// took — except where the answer says the string is not the field's characters, which is Table
/// 231 bit 14's password field: writing that back would replace what a person typed with a row of
/// dots and send those as the next value.
///
/// **The refusal is on the answer rather than on the control**, since ADR 0247. It used to be the
/// `password: false` in the pattern below, which is this host inferring from the control's kind
/// what the answer now states; `ShownValue::obscured` is the statement, and a control kind that
/// stopped agreeing with it would have been a silent bug in exactly the place this one was found.
///
/// **§12.7.5.2's two toggling kinds** (ADR 0630): a `GtkCheckButton`'s state follows the field, not
/// only the moment the control was *built*. Otherwise a value the field acquired any other way — an
/// undo, an imported §12.7.8 data set, a click an assistive technology asked for, or the other
/// button of a radio set going on — would leave the picture saying one thing and `/V` another.
/// §12.7.5.2.4 is what makes the last of those a clause rather than an untidiness: with
/// `RadiosInUnison` clear, "at most one radio button in a field shall be set at a time", and two
/// buttons would show a tick together.
///
/// **A text field's control shows one of two strings, and the keyboard decides which** (ADR 1604):
/// the field's characters while it holds the keyboard, so that typing starts from the value the
/// format was made of, and [`FormField::displayed`] — Table 199's `/F` applied — while it does not,
/// which is what the page shows under it everywhere else. `holds` is whether it has the keyboard.
///
/// **A drop-down and a list follow the options the field holds** (ADR 9749), for the toggles'
/// reason, and before the value is asked for: ISO 32000-2 §12.7.5.4's list box has no text for
/// [`FormField::value`] to answer with. A field's widgets are several controls of one value, and
/// §12.7.4.2 says of them that they "would represent the same field value to users".
pub(crate) fn write_back(placed: &Placed, field: &FormField, widget: &FormWidget, holds: bool) {
    if let Some(button) = placed.widget.downcast_ref::<gtk4::CheckButton>() {
        // The same expression `controls::toggle` builds the button with, re-derived from what
        // `Query::Fields` says *now*: a widget is on when the field's value names its appearance
        // state, and a widget whose `/AP` names no on state at all falls back to the field's own.
        let on = widget.on
            || (matches!(
                control_kind(&field.control),
                ControlKind::Check { on: true } | ControlKind::Radio { on: true, .. }
            ) && widget.on_state.is_none());
        if button.is_active() != on {
            button.set_active(on);
        }
        return;
    }
    let held = options_held(field);
    if *placed.held.options.borrow() != held {
        *placed.held.options.borrow_mut() = held.to_vec();
    }
    let outside = outside_the_options(field);
    if *placed.held.outside.borrow() != outside {
        outside.clone_into(&mut placed.held.outside.borrow_mut());
    }
    if let Some(drop) = placed.widget.downcast_ref::<gtk4::DropDown>() {
        show_the_option(drop, listed(&placed.kind).len(), &placed.held);
        return;
    }
    if let Some(selection) = list_selection(placed) {
        if chosen(&selection) != held {
            select_only(&selection, held);
        }
        return;
    }
    let Some(shown) = field.value.as_ref() else {
        return;
    };
    if shown.obscured {
        // The echo says how many characters there are and not which, so it is never written back —
        // except that none is a value the control can show: a field reset or undone to nothing
        // empties the control too.
        if shown.text.is_empty()
            && let Some(secure) = placed.widget.downcast_ref::<gtk4::PasswordEntry>()
            && !secure.text().is_empty()
        {
            secure.set_text("");
        }
        return;
    }
    let value = shown.text.as_str();
    let written = if holds {
        value
    } else {
        field.displayed.as_deref().unwrap_or(value)
    };
    written.clone_into(&mut placed.held.text.borrow_mut());
    let written = &*c_text::shown(written);
    match &placed.kind {
        ControlKind::Entry {
            multiline: false, ..
        } => {
            if let Some(entry) = placed.widget.downcast_ref::<gtk4::Entry>() {
                write_line(entry, written, holds);
            }
        }
        ControlKind::Entry {
            multiline: true, ..
        } => {
            if let Some(scroller) = placed.widget.downcast_ref::<gtk4::ScrolledWindow>()
                && let Some(view) = scroller.child().and_downcast::<gtk4::TextView>()
            {
                let buffer = view.buffer();
                let (start, end) = buffer.bounds();
                if buffer.text(&start, &end, false) != written {
                    buffer.set_text(written);
                }
            }
        }
        // Table 233 bit 19 set: the text box half of `controls::editable_combo`, which is where a
        // row picked out of the drop-down arrives — the list sends a position and the field
        // resolves it to the string Table 234's `/Opt` entry displays, so the entry shows what the
        // *field* holds rather than what this host guessed it would.
        ControlKind::Combo { editable: true, .. } => {
            let Some(composed) = placed.widget.downcast_ref::<gtk4::Box>() else {
                return;
            };
            if let Some(entry) = composed.first_child().and_downcast::<gtk4::Entry>() {
                write_line(&entry, written, holds);
            }
            if let Some(rows) = rows_behind(composed) {
                show_the_row(&rows, held);
            }
        }
        // The toggles, the drop-down, the list and the password entry have been answered above.
        _ => {}
    }
}

/// A line of text written into an entry where it shows another.
fn write_line(entry: &gtk4::Entry, written: &str, holds: bool) {
    if entry.text() == written {
        return;
    }
    // GTK selects an entry's whole text as it takes the keyboard; the characters that replace the
    // displayed string keep that, and otherwise the caret is after them.
    let whole = entry.selection_bounds().is_some_and(|(start, end)| {
        start == 0 && usize::try_from(end).ok() == Some(entry.text().chars().count())
    });
    entry.set_text(written);
    if holds && whole {
        entry.select_region(0, -1);
    } else if holds {
        entry.set_position(-1);
    }
}

/// The selection of a list box's control, and nothing for any other control.
fn list_selection(placed: &Placed) -> Option<gtk4::SelectionModel> {
    if !matches!(placed.kind, ControlKind::List { .. }) {
        return None;
    }
    placed
        .widget
        .downcast_ref::<gtk4::ScrolledWindow>()?
        .child()
        .and_downcast::<gtk4::ListView>()?
        .model()
}

#[cfg(test)]
mod deep_names;
#[cfg(test)]
mod file_select_reads;
#[cfg(test)]
mod made_again;
#[cfg(test)]
mod max_len_audit;
#[cfg(test)]
mod past_the_limit;
#[cfg(test)]
mod selection_commits;
#[cfg(test)]
mod turned_words;
#[cfg(test)]
mod zero_characters;

#[cfg(test)]
mod choices_follow;
#[cfg(test)]
mod chooser_answers;
#[cfg(test)]
mod read_only;
#[cfg(test)]
mod refusal_said;
