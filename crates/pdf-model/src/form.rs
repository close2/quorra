//! ISO 32000-2 §12.7's interactive form, described so that somebody else's widgets can be it.
//!
//! Everything else clause 12 puts on a page is *drawn*: §12.5.5's appearance streams are page
//! content, and a highlight or a stamp has no counterpart in a native toolkit. A form field does.
//! A text field is a `QLineEdit`, an `NSTextField`, a `GtkEntry`; a choice field is a combo box or
//! a list; a check box is the platform's check box. `doc/ui-boundary.md` states the rule this
//! module exists to satisfy — "\[i]nteractive chrome crosses as geometry, not pixels" — and
//! §12.5.6.19 states the same division from the standard's side: widget annotations "represent the
//! appearance of fields and **to manage user interactions**", and managing an interaction is what a
//! host does in its own controls.
//!
//! What crosses is therefore a *description*: what kind of control the field is, which of Table
//! 227's, 229's, 231's and 233's flags change that control, what its value is and what a value may
//! be, and where on the page each of its widgets sits. What does not cross is a picture.
//!
//! # Why the field and not the widget
//!
//! §12.7.4.1 makes a value the *field's* — "a field's children in the hierarchy may also include
//! widget annotations ... that define its appearance on the page" — so one field owns any number of
//! rectangles and all of them show the same value. A host places one control per widget and sends
//! one edit per field, which is why [`FormField`] holds a list of [`Widget`] rather than the other
//! way round, and why [`crate::view::ViewState::set_field`] takes a name.
//!
//! # What a host may not work out for itself
//!
//! Two things, and each is why this module reads more than the field dictionary's own entries.
//!
//! **A button's on state.** §12.7.5.2.3 makes `/V` "a name object representing the check box's
//! appearance state, which shall be used to select the appropriate appearance from the appearance
//! dictionary", and the names are the file's own invention — `/Yes`, `/1`, `/On`, or Table 230's
//! positional `/0` and `/1`. A host that guessed would turn nothing on. [`Widget::on_state`] is the
//! name to send.
//!
//! **A choice field's items.** Table 234's `/Opt` is "an array of options that shall be presented
//! to the user", each either a label or an export/label pair, and §12.7.5.4 makes `/V` one of those
//! labels. Nothing else in this crate's interface hands them over.
//!
//! # Read on demand
//!
//! One walk of §12.7.4.1's field tree per call, which is what `CLAUDE.md`'s "nothing eager" asks
//! for: a document with no `/AcroForm` pays a catalog lookup, and one with a form pays for the page
//! being looked at rather than for every page. A host asks when a page appears, not at pointer
//! speed — [`crate::view::field_at`] is the question a pointer asks.

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::{Dictionary, Document, Object, ObjectId, Site};

use crate::Page;
use crate::appearance::{self, Field, FieldKind};
use crate::displayed_text::DisplayedText;
use crate::view::{FieldName, ViewState};

/// One of §12.7's fields, with the widgets of it that are on the page asked about.
#[derive(Debug, Clone, PartialEq)]
pub struct FormField {
    /// The two names §14.9.3 makes a processor distinguish: §12.7.4.2's fully qualified name,
    /// which [`crate::view::ViewState::set_field`] addresses, and Table 226's `/TU`, which is
    /// what a label shows.
    ///
    /// The qualified name is the field tree's own link to its parent's (ADR 4693): a page of the
    /// fields of one deep chain holds one link per field, and a host makes the text of a name
    /// where it shows it or hands it on.
    pub name: FieldName,
    /// What kind of control the field is, and the flags that change the control rather than the
    /// drawing.
    pub control: Control,
    /// What the field says **now**, where §12.7.4.3 lays a text value out for it.
    ///
    /// The same answer [`crate::view::ViewState::field_value`] gives and with the same two
    /// meanings: `None` is a field whose value is not text — a button selects an appearance, a
    /// signature holds a dictionary — and an empty [`crate::view::ShownValue::text`] is a text
    /// field with nothing in it. A password field answers with Table 231 bit 14's bullets rather
    /// than with its characters, and [`crate::view::ShownValue::obscured`] is what says so — see
    /// that field for what a host owes it (ADR 0247).
    ///
    /// **Already through §12.7.5.3's truncation.** A field carrying Table 231 bit 24's
    /// `DoNotScroll` takes only as much of a value as fits its rectangle, so this is what the
    /// document holds rather than what a host last sent — which is the whole reason ADR 0201 has a
    /// host read a value back instead of keeping its own.
    pub value: Option<crate::view::ShownValue>,
    /// Table 227 bit 1: "an interactive PDF processor shall not allow a user to change the value
    /// of the field".
    ///
    /// A host makes its control read-only; this crate refuses the edit anyway
    /// ([`crate::view::ViewState::set_field`]), so the two agree rather than one of them being the
    /// enforcement.
    pub read_only: bool,
    /// Table 227 bit 2: "the field shall have a value at the time it is exported by a submit-form
    /// action".
    ///
    /// About §12.7.6.2's export rather than about drawing, and carried because marking a required
    /// field is something a form's user interface does and nothing else in this crate could say.
    pub required: bool,
    /// Table 227 bit 3: "the field shall not be exported by a submit-form action".
    pub no_export: bool,
    /// The widgets of this field that lie on the page asked about, in `/Annots` order.
    ///
    /// `/Annots` order is the order this tree paints in, so a host stacking controls may follow
    /// it. §12.5.5 paints each annotation over "the page content along with any previously painted
    /// annotations" and states no order among them in words; the array is the only order a page
    /// gives its annotations, which is why it is the reading taken (ADR 0245), and ADR 1123 is why
    /// a converter does not treat it as the producer's z-order.
    pub widgets: Vec<Widget>,
}

impl FormField {
    /// Table 226's `/T`, the partial name — the last component of the qualified one.
    ///
    /// Answered rather than left to a host to split off, because the split is only obvious once
    /// §12.7.4.2 has been read: "\[b]ecause the PERIOD is used as a separator for fully qualified
    /// names, a partial name shall not contain a PERIOD character", which is what makes the last
    /// component the whole of `/T` and not part of it.
    #[must_use]
    pub fn partial(&self) -> &str {
        self.name.qualified.partial()
    }
}

/// One widget annotation of a field, placed.
#[derive(Debug, Clone, PartialEq)]
pub struct Widget {
    /// The annotation itself, which is what [`crate::view::ViewState`] keys its per-widget state
    /// by and what §12.6.3's trigger events name.
    pub annotation: ObjectId,
    /// Table 166's `/Rect`, normalised to `[x0, y0, x1, y1]`, in **default user space**.
    ///
    /// The document's own coordinates. Turning them into pixels is one arithmetic in one place —
    /// see `viewer_core`, which does it for every shape it hands a host.
    pub rect: [f32; 4],
    /// The name that turns *this* widget on, for §12.7.5.2's two toggling kinds.
    ///
    /// Table 170's appearance dictionary is keyed by state, and §12.7.5.2.3 makes `/V` select
    /// among those keys — so this is the entry of `/AP /N` that is not §12.7.5.2.3's `Off`, and it
    /// is what a host sends to [`crate::view::ViewState::set_field`] to check the box. `None` for a
    /// field that is not a toggling button, and for one whose `/AP` states no such entry.
    ///
    /// **One per widget and not one per field**, because §12.7.5.2.4's radio buttons differ in
    /// exactly this: "\[t]he parent field's V entry holds a name object corresponding to the
    /// appearance state of whichever child field is currently in the on state".
    pub on_state: Option<String>,
    /// Table 230's `/Opt` entry for this widget, where the field states the array. §12.7.5.2.3:
    ///
    /// > An array containing one entry for each widget annotation in the Kids array of the radio
    /// > button or check box field. Each entry shall be a text string representing the on state of
    /// > the corresponding widget annotation.
    ///
    /// The clause's own reason for it is why it crosses beside [`Widget::on_state`] rather than
    /// instead of it: the two say different things where the entry is present, because "the names
    /// used to represent the on state in the AP dictionary of each annotation may use numerical
    /// position (starting with 0) of the annotation in the Kids array". So `/AP` may say `/0` while
    /// `/Opt` says `Rot`, and only the first selects an appearance while only the second is worth
    /// showing a person.
    pub export: Option<String>,
    /// Whether this widget is currently in its on state, for §12.7.5.2's two toggling kinds.
    ///
    /// `false` for every other field type. [`Control::CheckBox`] carries the same fact for the
    /// field as a whole; this is the per-widget answer a radio set needs.
    pub on: bool,
    /// Whether the widget shows words that do not stand upright: §7.7.3.3's `/Rotate`, with the
    /// reader's own turn of the view in it, less Table 192's `/R` is no whole turn.
    ///
    /// A toolkit's control writes upright whatever the page does, so the page draws such a widget
    /// itself ([`delegated_widgets`]) and a host shows its control only while the control is used
    /// (ADR 11251). `false` where there are no words to lie wrong: a check box, a radio button, a
    /// field that holds nothing.
    pub words_turned: bool,
}

/// Which of §12.7.5's four types the field is, with the flags that change what a host builds.
///
/// The flags carried are the ones that decide the *control* — a text view against a line, a secure
/// entry, a combo box against a list — rather than the ones that decide the drawing, which this
/// crate applies itself in `crate::variable_text`. Table 233 bit 20's `Sort` is deliberately absent
/// for the opposite reason: the table addresses it to a writer and forbids a reader to act on it —
/// "PDF readers shall display the options in the order in which they occur in the Opt array" — so
/// handing it over would be inviting a host to break a `shall`.
#[derive(Debug, Clone, PartialEq)]
pub enum Control {
    /// §12.7.5.2.2: "a purely interactive control that responds immediately to user input without
    /// retaining a permanent value".
    ///
    /// Table 229 bit 17. Nothing about a value is carried here because the clause's own
    /// definition says there is none to carry — a control that responds "without retaining a
    /// permanent value" has nothing for `/V` to hold.
    ///
    /// **The sentence that said so outright is gone**: Errata Collection 3 strikes "Because
    /// this type of retains no permanent value, it shall not use the V and DV entries in the
    /// field dictionary" with no replacement (Issue #386, `/State` `Review` `Completed`;
    /// ADR 0254). What survives is
    /// the definition above, which is the reason the struck sentence gave for itself.
    PushButton,
    /// §12.7.5.2.3: a control that "toggles between two states, on and off".
    CheckBox {
        /// Whether the field is on — Table 226's `/V` where nothing has replaced it, and what a
        /// person or an action put there where something has.
        on: bool,
    },
    /// §12.7.5.2.4: "a set of related buttons", of which typically one is on.
    RadioButton {
        /// Whether any widget of the set is on.
        on: bool,
        /// Table 229 bit 15: "If set, exactly one radio button shall be selected at all times;
        /// selecting the currently selected button has no effect."
        ///
        /// A rule about what a *click* does, which is why a host needs it: with the flag clear,
        /// "clicking the selected button deselects it, leaving no button selected".
        no_toggle_to_off: bool,
        /// Table 229 bit 26: buttons of the set sharing an on state "will turn on and off in
        /// unison".
        in_unison: bool,
    },
    /// §12.7.5.3: "a box or space for text fill-in data typically entered from a keyboard".
    Text(TextControl),
    /// §12.7.5.4: a field that "contains several text items, one or more of which shall be
    /// selected as the field value".
    Choice(ChoiceControl),
    /// §12.7.5.5: "a form field that contains a digital signature".
    ///
    /// No control to build and no value to type: the field's value "shall be a signature
    /// dictionary". What a host does with one is show whether it verifies, which
    /// `pdf_signature::signature` answers separately.
    Signature,
    /// Table 226 makes `/FT` "(Required for terminal fields; inheritable)" and this field states
    /// none anywhere in its ancestry.
    ///
    /// Carried rather than dropped: the widget is on the page and has a rectangle, so a host that
    /// left it out would show a form with a hole in it. What it may not do is guess which of the
    /// four controls the file meant.
    Unstated,
}

impl Control {
    /// Whether a host that places its own controls replaces this field's appearance with one.
    ///
    /// **A field whose value a person gives it**: §12.7.5.3's text, §12.7.5.4's choice and
    /// §12.7.5.2's two toggling kinds, whose states select an appearance by the value. A toolkit
    /// control shows that value, so the page's picture of it would be the field shown twice.
    ///
    /// **The other three keep their appearance, because nothing a toolkit draws replaces it.**
    /// ISO 32000-2 §6.3.2.2:
    ///
    /// > A PDF processor shall also render the appropriate appearance stream for all annotations
    /// > (12.5.5, "Appearance streams") which have appearance streams designated for this purpose as
    /// > indicated by the annotation flags (see 12.5.3, "Annotation flags"), unless otherwise
    /// > instructed.
    ///
    /// A push-button "responds immediately to user input without retaining a permanent value"
    /// (§12.7.5.2.2), so its `/AP` — or the caption and icon Table 192's `/MK` constructs one from
    /// — is the whole of what the producer said it looks like, and a toolkit button labelled with
    /// the field's name in its place shows marks the producer did not draw. A signature's value is
    /// a dictionary (§12.7.5.5) and a field stating no `/FT` names no control at all. ADR 1357.
    #[must_use]
    pub fn is_delegable(&self) -> bool {
        match self {
            Self::CheckBox { .. } | Self::RadioButton { .. } | Self::Text(_) | Self::Choice(_) => {
                true
            }
            Self::PushButton | Self::Signature | Self::Unstated => false,
        }
    }
}

/// §12.7.5.3's text field, and the five of Table 231's flags that change the control.
#[expect(
    clippy::struct_excessive_bools,
    reason = "one field per flag Table 231 defines, which is what the table is. Folding them into \
              enums would invent a taxonomy the standard does not have and would make a reader \
              look up which of this crate's names a bit went into"
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TextControl {
    /// Bit 13: "the field may contain multiple lines of text; if clear, the field's text shall be
    /// restricted to a single line".
    pub multiline: bool,
    /// Bit 14: "intended for entering a secure password that should not be echoed visibly to the
    /// screen".
    ///
    /// [`FormField::value`] is already bullets for such a field, so a host that draws what it is
    /// given cannot leak the characters; this is what tells it to build a *secure* entry, which is
    /// a different control on every platform.
    pub password: bool,
    /// Bit 21: "the text entered in the field represents the pathname of a file whose contents
    /// shall be submitted as the value of the field".
    pub file_select: bool,
    /// Bit 23: "text entered in the field shall not be spell-checked".
    pub do_not_spell_check: bool,
    /// Bit 24: "the field shall not scroll ... to accommodate more text than fits within its
    /// annotation rectangle".
    ///
    /// The flag behind ADR 0197 and the reason a host reads [`FormField::value`] back after every
    /// keystroke rather than keeping its own buffer: past the edge, "no further text shall be
    /// accepted", and what the field took is what this crate answers with.
    pub do_not_scroll: bool,
    /// Bit 25 and Table 232's `/MaxLen` together: how many equally spaced cells the field is
    /// divided into, where it is a comb field.
    ///
    /// `Some(n)` only where the flag is set *and* Table 231's own condition on it holds — "\[m]ay
    /// be set only if the `MaxLen` entry is present ... and if the Multiline, Password, and
    /// `FileSelect` flags are clear" — so a file claiming a comb it is not entitled to gets an
    /// ordinary entry rather than a cell count this crate invented.
    pub comb: Option<u32>,
    /// Table 232's `/MaxLen`: "\[t]he maximum length of the field's text, in characters."
    ///
    /// Beside `comb` rather than folded into it, because the entry binds a field that is not a
    /// comb as well: a host caps its control's length from this.
    pub max_len: Option<u32>,
    /// Bit 26: "the value of this field shall be a rich text string".
    ///
    /// Carried so that a host knows the field is formatted: its appearance is laid out in the
    /// formatting Table 228's `/RV` and `/DS` state (ADRs 1634, 1635), and what
    /// [`FormField::value`] answers with is Table 226's plain `/V`, the characters a host edits.
    pub rich_text: bool,
}

/// §12.7.5.4's choice field: its items, which of them are selected, and the flags that decide
/// whether it is a list or a combo box.
#[expect(
    clippy::struct_excessive_bools,
    reason = "one field per flag Table 233 defines; see [`TextControl`]"
)]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChoiceControl {
    /// Table 233 bit 18: "If set, the field is a combo box; if clear, the field is a list box."
    pub combo: bool,
    /// Bit 19: "the combo box shall include an editable text box as well as a drop-down list".
    ///
    /// The table restricts it — "\[t]his flag shall be used only if the Combo flag is set" — and
    /// the restriction is carried rather than enforced: a file that sets it on a list box has said
    /// something Table 233 forbids, and silently clearing it would hide the file's mistake.
    pub editable: bool,
    /// Bit 22: "more than one of the field's option items may be selected simultaneously".
    pub multi_select: bool,
    /// Bit 23: "text entered in the field shall not be spell-checked".
    pub do_not_spell_check: bool,
    /// Bit 27: "the new value shall be committed as soon as a selection is made".
    ///
    /// A rule about *when* a host reports an edit — with it clear, "the new value is not committed
    /// until the user exits the field" — and one nothing in this crate could apply on a host's
    /// behalf, because leaving a field is an event only the host has.
    pub commit_on_selection: bool,
    /// Table 234's `/Opt`, in the array's own order.
    ///
    /// The order matters and Table 233 bit 20 says why: a reader shows them "in the order in which
    /// they occur in the Opt array". An empty list is the table's own answer for a field with no
    /// `/Opt` — "\[i]f this entry is not present, no choices should be presented to the user".
    pub options: Vec<Choice>,
    /// Which entries of `options` §12.7.5.4 says are selected, as indices into it.
    ///
    /// Derived from the value, because the clause makes the value decide: of Table 234's `/I`, *if
    /// the item(s) identified by this entry differ from those in the V entry of the field
    /// dictionary … the V entry shall be used* (Issue #468, published on pdf-issues.pdfa.org). `/I`
    /// is read only where it breaks a tie the value cannot — two options with the same label —
    /// which is the case the clause states it for.
    pub selected: Vec<usize>,
    /// Table 234's `/TI`: "the index in the Opt array of the first option visible in the list".
    ///
    /// "For scrollable list boxes", and the table's default is 0.
    pub top: usize,
}

/// One entry of Table 234's `/Opt`. ISO 32000-2 §12.7.5.4:
///
/// > Each element of the array is either a text string representing one of the available options
/// > or an array consisting of two text strings: the option's export value and the text that shall
/// > be displayed as the name of the option.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// The first of the pair, where the entry is one: what §12.7.6.2 exports for this item.
    pub export: Option<String>,
    /// What is shown, and what §12.7.5.4 makes `/V` name: of a two-element `/Opt` entry it is the
    /// second element. Prose rather than a quotation, because Issue #214 rewrites the term that
    /// sentence uses; [`crate::view::Entered`] has the erratum.
    pub label: String,
}

/// The fields of the document's interactive form that have a widget on this page.
///
/// In the page's `/Annots` order, taken from each field's *first* widget on the page — which is
/// painting order, by §12.5.5's "along with any previously painted annotations" over the only
/// order the standard states — so a host laying controls over the page in this order stacks them
/// the way the document stacks its appearances.
///
/// The state is `view`'s, so a field a person has typed into answers with what they typed, one an
/// FDF import replaced answers with the imported value, and one §12.7.6.3 reset answers with `/DV`
/// — the same four statements about a value the drawing path resolves, asked in the same order.
///
/// A widget its `/OC` hides under the view's optional content configuration is not in the list:
/// §8.11.3.3 makes it invisible, and a host's control over it would show it again (ADR 3966).
/// Nor is one Table 167's `Hidden` or `NoView` withholds from the person, as the file states the
/// flag or §12.6.4.11's hide action set it: "do not render the annotation or allow it to interact
/// with the user". One whose `NoView` the pointer toggles is there to be reached, and is in the
/// list whether or not the pointer is over it (ADR 10083).
///
/// An empty list for a document with no `/AcroForm`, for a page with no widget on it, and for a
/// form whose `/Fields` array is not an array. §12.7.3 makes that entry required, and a form
/// without it has described no field.
#[must_use]
pub fn fields(document: &Document, page: &Page, view: &ViewState) -> Vec<FormField> {
    let on_page = widgets_on(document, page);
    if on_page.is_empty() {
        return Vec::new();
    }
    // The table with this page's omitted roots recovered and no other page read (ADR 1653).
    let table = crate::view::widgets_on_page_by_field_name(document, &page.dict);
    // Each widget's field by its place in the table, which is sorted once: grouping by the place
    // rather than by the name compares no names, and two names down one deep chain cost the
    // steps between them to compare (ADR 4693).
    let mut by_widget: BTreeMap<ObjectId, (usize, usize)> = BTreeMap::new();
    for (place, (_, widgets)) in table.iter().enumerate() {
        for (index, widget) in widgets.iter().enumerate() {
            by_widget.insert(*widget, (place, index));
        }
    }

    let mut order: Vec<usize> = Vec::new();
    let mut grouped: BTreeMap<usize, Vec<(ObjectId, usize)>> = BTreeMap::new();
    for widget in on_page {
        // A widget its `/OC`, its flags or a hide action keeps from the person is on no page for
        // them, so no host lays a control over it (ADRs 3966, 10083).
        let object = document.value_of(widget);
        if object.as_dict().is_some_and(|dict| {
            crate::annotation::withheld(document, dict, view.annotation(widget))
        }) {
            continue;
        }
        let Some((place, index)) = by_widget.get(&widget) else {
            // A widget annotation the field tree does not reach: §12.7.4.2 makes a dictionary
            // with no `/T` "simply a Widget annotation", and one whose `/Parent` chain names no
            // field — or whose root's `/Kids` do not answer its `/Parent` — is not part of any.
            // It is drawn — `crate::annotation` needs no field for that — and there is nothing
            // here for a host to control.
            continue;
        };
        let entry = grouped.entry(*place).or_default();
        if entry.is_empty() {
            order.push(*place);
        }
        entry.push((widget, *index));
    }

    let names: Vec<&crate::view::QualifiedName> = table.keys().collect();
    order
        .into_iter()
        .filter_map(|place| {
            let widgets = grouped.get(&place)?;
            let name = (*names.get(place)?).clone();
            read(document, page.rotate, view, name, widgets)
        })
        .collect()
}

/// The widget annotations on this page whose appearance a host has undertaken to draw itself.
///
/// **The widgets [`fields`] answered for, of the fields whose control
/// [`Control::is_delegable`] says a host replaces**, and built from that same call so that what
/// [`crate::view::WidgetAppearances::Delegated`] leaves out of the page is exactly what a host was
/// handed a control for. No appearance can disappear without a control taking its place, and a
/// second traversal that agreed today could stop agreeing.
///
/// Nor is one whose words lie turned ([`Widget::words_turned`]) here: a control cannot show them
/// so, and its host shows the control only while it is used (ADR 11251).
///
/// Four more kinds of widget are therefore **not** here and keep their appearance. One the field tree
/// does not reach, which §12.7.4.2 makes "simply a Widget annotation"; one belonging to a field
/// whose `/Parent` chain runs past this crate's bound, which [`fields`] refuses for the same
/// reason `crate::appearance::field_text_value` does; one with no `/Rect`, which is a widget
/// nothing could place a control over; and one whose field has no value a control could show,
/// which is §12.7.5.2.2's push-button, §12.7.5.5's signature and a field stating no `/FT` (ADR
/// 1357).
///
/// A [`std::collections::BTreeSet`] rather than a list because the interpreter asks about one
/// annotation at a time, in `/Annots` order, and this is asked once per page.
#[must_use]
pub fn delegated_widgets(document: &Document, page: &Page, view: &ViewState) -> BTreeSet<ObjectId> {
    fields(document, page, view)
        .iter()
        .filter(|field| field.control.is_delegable())
        .flat_map(|field| field.widgets.iter())
        .filter(|widget| !widget.words_turned)
        .map(|widget| widget.annotation)
        .collect()
}

/// Every widget annotation the page lists, in `/Annots` order.
///
/// Unfiltered: which of them a person can reach is [`fields`]'s question.
fn widgets_on(document: &Document, page: &Page) -> Vec<ObjectId> {
    let annotations = crate::annotation::page_annots(document, &page.dict);
    let Some(annotations) = annotations.as_array() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in annotations {
        let Some(id) = entry.as_reference() else {
            continue;
        };
        let resolved = document.resolve(entry);
        let Some(dict) = resolved.as_dict() else {
            continue;
        };
        if document
            .get_key(dict, "Subtype")
            .as_name()
            .map(pdf_syntax::Name::as_bytes)
            == Some(b"Widget")
        {
            out.push(id);
        }
    }
    out
}

/// Reads one field, given the widgets of it that are on the page and each one's index in
/// §12.7.4.1's `/Kids`.
fn read(
    document: &Document,
    rotate: u16,
    view: &ViewState,
    qualified: crate::view::QualifiedName,
    widgets: &[(ObjectId, usize)],
) -> Option<FormField> {
    let (first, _) = *widgets.first()?;
    let object = document.value_of(first);
    let stored = object.as_dict()?;
    // Table 234's `/Opt` as a script left it, so a host's control lists what the page draws (ADR
    // 1737).
    let annotation = view.annotation(first);
    let dict = &*appearance::with_rewritten_options(document, stored, annotation.scripted);
    let field = Field::read(document, dict, annotation.value);
    // A `/Parent` chain that is a cycle is a field nobody can name the type or the flags of, and
    // answering from what the walk passed would be a description of a field this crate could not
    // draw either. `crate::appearance::field_text_value` refuses the same case.
    if field.cyclic {
        return None;
    }
    let control = control(document, &field, dict);
    // Table 227's bits 1 and 2 as the document's own script last set them, over the file's (ADR
    // 2980): a host told the stored flag would offer an edit `set_field` then refuses.
    let read_only = view
        .script_read_only_of(&qualified)
        // not a repair: a script's override of the flag when the document's script has set one,
        //   else the file's own flag stands (ADR 2980); nothing is replaced.
        .unwrap_or(field.flags & appearance::FLAG_READ_ONLY != 0);
    let required = view
        .script_required_of(&qualified)
        .unwrap_or(field.flags & appearance::FLAG_REQUIRED != 0);
    let value = appearance::field_text_value(document, dict, view.annotation(first).value);
    // A list box has no text for `value` to be, and shows its options whatever is chosen.
    let has_words = match &control {
        Control::Choice(choice) if !choice.combo => !choice.options.is_empty(),
        Control::Text(_) | Control::Choice(_) => {
            value.as_ref().is_some_and(|shown| !shown.text.is_empty())
        }
        _ => false,
    };
    Some(FormField {
        name: FieldName {
            qualified,
            alternative: crate::view::alternative_name(document, first),
        },
        value,
        read_only,
        required,
        no_export: field.flags & appearance::FLAG_NO_EXPORT != 0,
        widgets: widgets
            .iter()
            .filter_map(|(widget, kid)| {
                let mut read = self::widget(document, view, &field, &control, *widget, *kid)?;
                read.words_turned = has_words && turned(document, rotate, *widget);
                Some(read)
            })
            .collect(),
        control,
    })
}

/// Reads one widget of a field.
fn widget(
    document: &Document,
    view: &ViewState,
    field: &Field,
    control: &Control,
    annotation: ObjectId,
    kid: usize,
) -> Option<Widget> {
    let object = document.value_of(annotation);
    let dict = object.as_dict()?;
    let rect = crate::annotation::rectangle(document, dict, "Rect")?;
    let toggling = matches!(
        control,
        Control::CheckBox { .. } | Control::RadioButton { .. }
    );
    Some(Widget {
        annotation,
        rect: [
            rect[0].min(rect[2]),
            rect[1].min(rect[3]),
            rect[0].max(rect[2]),
            rect[1].max(rect[3]),
        ],
        on_state: toggling.then(|| on_state(document, dict)).flatten(),
        export: toggling.then(|| export(document, field, kid)).flatten(),
        // Per widget, because §12.7.5.2.4's set shares one value and differs in which state name
        // it names — and read through `crate::appearance`'s own answer rather than a second one,
        // so that a description and a picture cannot disagree about which button is checked.
        on: toggling
            && Field::read(document, dict, view.annotation(annotation).value).is_on(document, dict),
        words_turned: false,
    })
}

/// Whether what this widget shows does not stand upright on a page turned `rotate` degrees
/// clockwise (§7.7.3.3). ISO 32000-2 §12.5.6.19, Table 192's `/R`:
///
/// > The number of degrees by which the widget annotation shall be rotated counterclockwise
/// > relative to the page.
///
/// So a form laid out on its side, with `/Rotate` 90 and `/R` 90, stands upright.
fn turned(document: &Document, rotate: u16, widget: ObjectId) -> bool {
    let object = document.value_of(widget);
    let against = object
        .as_dict()
        .and_then(|dict| {
            let characteristics = document.get_key(dict, "MK");
            document.integer_key(characteristics.as_dict()?, "R")
        })
        // not a repair: the table's own default.
        .unwrap_or(0);
    i64::from(rotate).rem_euclid(360) != against.rem_euclid(360)
}

/// The entry of `/AP /N` that is not `Off`. ISO 32000-2 §12.7.5.2.3:
///
/// > The appearance for the off state is optional but, if present, shall be stored in the
/// > appearance dictionary under the name Off .
///
/// Each state "can have a separate appearance, which shall be defined by an appearance stream in
/// the appearance dictionary of the field's widget annotation", so the states are exactly the keys
/// of that dictionary — one of which is the off state and the rest of which turn the
/// widget on. A well-formed widget states one of each; where a file states several on states this
/// takes the first in the dictionary's own order, which `pdf_syntax::Dictionary` makes the name
/// order — a choice, because the standard gives no second on state a meaning and a host has to be
/// handed one name.
pub(crate) fn on_state(document: &Document, annotation: &Dictionary) -> Option<String> {
    let appearances = document.get_key(annotation, "AP");
    let normal = document.get_key(appearances.as_dict()?, "N");
    let states = normal.as_dict()?;
    states
        .iter()
        .map(|(name, _)| name.as_bytes())
        .find(|name| *name != appearance::OFF)
        .map(|name| String::from_utf8_lossy(name).into_owned())
}

/// The value a toggling widget stands for when it is the widget turned on: Table 230's `/Opt` entry
/// at the widget's place among `widgets`, the field's widgets in `/Kids` order, where the field
/// states one, and otherwise the name of the widget's on appearance state (§12.7.5.2.3,
/// §12.7.5.2.4). For a hybrid form it is the on value of the XFA exclusion group's field the widget
/// stands for (ADR 2698). It is not the field's `/V`, which names an appearance state whatever
/// `/Opt` says and is written so by [`crate::view::ViewState::save`].
/// `None` for a widget not among `widgets`, or one that states no on state.
#[must_use]
pub fn button_on_value(
    document: &Document,
    widgets: &[ObjectId],
    widget: ObjectId,
) -> Option<String> {
    let kid = widgets.iter().position(|&each| each == widget)?;
    let object = document.value_of(widget);
    let dict = object.as_dict()?;
    let field = Field::read(document, dict, crate::view::FieldValue::Stored);
    export(document, &field, kid).or_else(|| on_state(document, dict))
}

/// Table 230's `/Opt` entry for the widget at this index of `/Kids`.
///
/// The entry is inheritable, so it is looked for up the ancestry [`Field::read`] already walked
/// rather than in the widget's own dictionary alone.
fn export(document: &Document, field: &Field, kid: usize) -> Option<String> {
    let stated = field
        .chain()
        .into_iter()
        .map(|source| document.get_key(source, "Opt"))
        .find(|value| value.as_array().is_some())?;
    let items = stated.as_array()?;
    let item = document.resolve(items.get(kid)?);
    item.as_string().map(pdf_syntax::text_string)
}

/// Which of §12.7.5's four types the field is, with each type's own flag table applied.
fn control(document: &Document, field: &Field, annotation: &Dictionary) -> Control {
    let flags = field.flags;
    let set = |bit: i64| flags & bit != 0;
    match field.kind {
        None => Control::Unstated,
        Some(FieldKind::Signature) => Control::Signature,
        Some(FieldKind::Button { toggling: false }) => Control::PushButton,
        Some(FieldKind::Button { toggling: true }) => {
            let on = field.value_is_on();
            if set(appearance::FLAG_RADIO) {
                Control::RadioButton {
                    on,
                    no_toggle_to_off: set(appearance::FLAG_NO_TOGGLE_TO_OFF),
                    in_unison: set(appearance::FLAG_RADIOS_IN_UNISON),
                }
            } else {
                Control::CheckBox { on }
            }
        }
        Some(FieldKind::Text) => {
            let max_len = inherited_number(document, field, annotation, "MaxLen");
            Control::Text(TextControl {
                multiline: field.is_multiline(),
                password: field.is_password(),
                file_select: set(appearance::FLAG_FILE_SELECT),
                do_not_spell_check: set(appearance::FLAG_DO_NOT_SPELL_CHECK),
                do_not_scroll: field.does_not_scroll(),
                comb: field.comb_cells(document, annotation),
                max_len,
                rich_text: set(appearance::FLAG_RICH_TEXT),
            })
        }
        Some(FieldKind::Choice { combo }) => {
            let options = options(document, field);
            Control::Choice(ChoiceControl {
                combo,
                editable: set(appearance::FLAG_EDIT),
                multi_select: set(appearance::FLAG_MULTI_SELECT),
                do_not_spell_check: set(appearance::FLAG_DO_NOT_SPELL_CHECK),
                commit_on_selection: set(appearance::FLAG_COMMIT_ON_SELECTION),
                selected: selected(document, field, &options),
                // not a repair: Table 234 defaults an absent `/TI` to 0, and one that names no
                // index is logged by `inherited_number`.
                top: inherited_number(document, field, annotation, "TI")
                    .and_then(|top| usize::try_from(top).ok())
                    .unwrap_or_default(),
                options,
            })
        }
    }
}

/// Table 234's `/Opt`, in both the forms the table gives an element.
pub(crate) fn options(document: &Document, field: &Field) -> Vec<Choice> {
    let Some(stated) = field
        .chain()
        .into_iter()
        .map(|source| document.get_key(source, "Opt"))
        .find(|value| value.as_array().is_some())
    else {
        return Vec::new();
    };
    let Some(items) = stated.as_array() else {
        return Vec::new();
    };
    // One allowance for the read: an element may name one shared string, which `Document::get`
    // shares and the decoding does not (review 2496, B05; ADR 4455). Past it the list stops.
    let mut text = DisplayedText::new();
    let site = Site::WholeFile;
    let mut out = Vec::new();
    for item in items {
        let resolved = document.resolve(item);
        let choice = match &resolved {
            Object::Array(pair) => {
                let mut text_at = |index: usize| {
                    pair.get(index)
                        .map(|entry| document.resolve(entry))
                        .and_then(|entry| {
                            entry.as_string().and_then(|bytes| text.decode(bytes, site))
                        })
                };
                let (export, label) = (text_at(0), text_at(1));
                if text.is_cut() {
                    break;
                }
                // Table 234: an element of `/Opt` is "either a text string representing one
                // of the available options or an array consisting of two text strings". A
                // pair that is not two is read as the strings it holds, the export standing
                // for a missing name (`FIELD_ENTRY_UNUSABLE`).
                if pair.len() != 2 || export.is_none() || label.is_none() {
                    field_entry_unusable(document);
                }
                Choice {
                    label: label.or_else(|| export.clone()).unwrap_or_default(),
                    export,
                }
            }
            other => {
                // An element of neither shape is read as an option with no name
                // (`FIELD_ENTRY_UNUSABLE`).
                let label = other.as_string().and_then(|bytes| text.decode(bytes, site));
                if text.is_cut() {
                    break;
                }
                if label.is_none() {
                    field_entry_unusable(document);
                }
                Choice {
                    export: None,
                    label: label.unwrap_or_default(),
                }
            }
        };
        out.push(choice);
    }
    let _ = text.end(document);
    out
}

/// Which options §12.7.5.4 says the value names.
///
/// > If the field does not allow multiple selection ... or if multiple selection is supported but
/// > only one item is currently selected, V is a text string representing the selected item, as
/// > given in the field dictionary's Opt array. If multiple items are selected, V is an array of
/// > such strings.
///
/// Table 234's `/I` is consulted for the one case the clause states it for — "when two or more
/// elements in the Opt array have different names but the same export value" — because a label
/// that occurs twice cannot say which occurrence the value means. Issue #468 (published on
/// pdf-issues.pdfa.org) lets `/I` state any choice field's selection, not only a multiple-select
/// field's or one whose value is an array, and this reads it for every choice field. Where they
/// disagree the clause is explicit and the value wins: *if the item(s) identified by this entry
/// differ from those in the V entry of the field dictionary … the V entry shall be used.*
pub(crate) fn selected(document: &Document, field: &Field, options: &[Choice]) -> Vec<usize> {
    // The value's strings under the allowance its options take (review 2496, B05; ADR 4455).
    let mut text = DisplayedText::new();
    let site = Site::WholeFile;
    let mut wanted: Vec<String> = Vec::new();
    match field.value.as_ref() {
        Some(Object::String(bytes)) => wanted.extend(text.decode(bytes, site)),
        Some(Object::Array(values)) => {
            for value in values.iter() {
                if let Some(bytes) = document.resolve(value).as_string() {
                    match text.decode(bytes, site) {
                        Some(label) => wanted.push(label),
                        None => break,
                    }
                }
            }
        }
        // "The default value of V is null , indicating that no item is currently selected."
        _ => return Vec::new(),
    }
    let _ = text.end(document);

    let indices: BTreeSet<usize> = field
        .chain()
        .into_iter()
        .map(|source| document.get_key(source, "I"))
        .find_map(|value| {
            let items = value.as_array()?;
            Some(
                items
                    .iter()
                    .filter_map(|entry| document.integer(&document.resolve(entry), Site::WholeFile))
                    .filter_map(|index| {
                        // An index that is negative or past the options names none of them: it
                        // is dropped, and logged as `FIELD_ENTRY_UNUSABLE`.
                        let index = usize::try_from(index).ok().filter(|i| *i < options.len());
                        if index.is_none() {
                            field_entry_unusable(document);
                        }
                        index
                    })
                    .collect(),
            )
        })
        .unwrap_or_default();

    // The options indexed by label once, each label's occurrences in order with a cursor into
    // them and into the ones `/I` names, so that a value costs a lookup rather than a scan of
    // every option — the scan made W values over M options with W = M = |/I| cubic, in sizes a
    // 150-kilobyte file states (review 2496, B06; review 2498, R08). An occurrence is chosen only
    // through its own label, so a cursor that has passed a chosen one never needs it again.
    let mut by_label: BTreeMap<&str, Occurrences> = BTreeMap::new();
    for (index, option) in options.iter().enumerate() {
        let entry = by_label.entry(option.label.as_str()).or_default();
        entry.every.push(index);
        if indices.contains(&index) {
            entry.identified.push(index);
        }
    }
    let mut out: BTreeSet<usize> = BTreeSet::new();
    for label in &wanted {
        let Some(occurrences) = by_label.get_mut(label.as_str()) else {
            continue;
        };
        // The tie the clause names `/I` for, and the only case it is allowed to decide. Each
        // value takes an occurrence no earlier value took, so a `/V` naming one label twice
        // selects both of the items `/I` identifies rather than one of them twice (ADR 2979).
        let chosen = if occurrences.every.len() > 1 {
            first_unchosen(
                &occurrences.identified,
                &mut occurrences.identified_from,
                &out,
            )
            .or_else(|| first_unchosen(&occurrences.every, &mut occurrences.every_from, &out))
        } else {
            occurrences.every.first().copied()
        };
        if let Some(index) = chosen {
            out.insert(index);
        }
    }
    out.into_iter().collect()
}

/// One label's occurrences among a choice field's options, for [`selected`]: every one, and the
/// ones Table 234's `/I` identifies, each in option order with a cursor past the ones taken.
#[derive(Default)]
struct Occurrences {
    every: Vec<usize>,
    every_from: usize,
    identified: Vec<usize>,
    identified_from: usize,
}

/// The first of `indices` from `*from` on that `chosen` does not hold, moving `*from` past the
/// ones it does: each is passed once over the whole selection.
fn first_unchosen(indices: &[usize], from: &mut usize, chosen: &BTreeSet<usize>) -> Option<usize> {
    while let Some(index) = indices.get(*from) {
        if !chosen.contains(index) {
            return Some(*index);
        }
        *from = from.saturating_add(1);
    }
    None
}

/// An inheritable integer entry, taken from the nearest ancestor that states it.
///
/// The ancestry is the one [`Field::read`] walked, so §12.7.4.1's inheritance is applied once for
/// the field rather than once per entry. The widget's own dictionary is checked last for the case
/// §12.5.6.19 describes, where the field and the annotation "may be merged into a single
/// dictionary" that the walk has already visited — which costs one lookup and covers a file whose
/// merge the walk could not confirm.
pub(crate) fn inherited_number(
    document: &Document,
    field: &Field,
    annotation: &Dictionary,
    key: &str,
) -> Option<u32> {
    let stated = field
        .chain()
        .into_iter()
        .find_map(|source| document.integer_key(source, key))
        .or_else(|| document.integer_key(annotation, key))?;
    // A count or an index the table states as an integer is no count when it is negative: it is
    // read as absent, and logged as `FIELD_ENTRY_UNUSABLE`.
    let number = u32::try_from(stated).ok();
    if number.is_none() {
        field_entry_unusable(document);
    }
    number
}

/// Logs a field entry this reader read past, placed at the file: the reader holds the field's
/// dictionaries and not their objects.
#[cold]
pub(crate) fn field_entry_unusable(document: &Document) {
    document.record_repair(&crate::repair::FIELD_ENTRY_UNUSABLE, Site::WholeFile);
}

#[cfg(test)]
mod tests {
    use pdf_syntax::Document;

    use super::{Control, TextControl, fields};
    use crate::view::ViewState;

    /// A one-page document with the `/AcroForm` and annotations the caller spells.
    fn document(form: &str, annotations: &str, objects: &str) -> Document {
        let body = format!(
            "%PDF-1.7\n\
             1 0 obj << /Type /Catalog /Pages 2 0 R /AcroForm << {form} >> >> endobj\n\
             2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n\
             3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [{annotations}] \
             >> endobj\n\
             {objects}\
             trailer << /Root 1 0 R /Size 64 >>\n"
        );
        Document::open(body.into_bytes()).expect("the fixture parses")
    }

    fn page(document: &Document) -> crate::Page {
        crate::Pages::new(document).get(0).expect("one page")
    }

    /// ADR 1653: a root `/Fields` omits, reached through a page's widget, is a field — for the
    /// page's controls, for a value a person types, and for the whole document's table alike — and
    /// a widget whose chain names nothing stays "simply a Widget annotation" (§12.7.4.2).
    #[test]
    fn a_root_the_fields_array_omits_is_recovered_from_the_page_and_a_nameless_chain_is_not() {
        let document = document(
            "/Fields [4 0 R]",
            "4 0 R 6 0 R 7 0 R",
            "4 0 obj << /Type /Annot /Subtype /Widget /Rect [10 10 200 40] /FT /Tx /T (Listed) \
             /V (one) >> endobj\n\
             5 0 obj << /FT /Tx /T (Omitted) /V (two) /Kids [6 0 R] >> endobj\n\
             6 0 obj << /Type /Annot /Subtype /Widget /Parent 5 0 R /Rect [10 50 200 80] >> \
             endobj\n\
             7 0 obj << /Type /Annot /Subtype /Widget /Parent 8 0 R /Rect [10 90 200 120] >> \
             endobj\n\
             8 0 obj << /FT /Tx /V (three) /Kids [7 0 R] >> endobj\n",
        );
        let table = crate::view::widgets_by_field_name(&document);
        let names: Vec<String> = table.keys().map(ToString::to_string).collect();
        assert_eq!(names, ["Listed", "Omitted"], "{table:?}");
        let listed = crate::view::field_table(&document, crate::view::Omitted::Listed);
        assert_eq!(
            listed.keys().map(ToString::to_string).collect::<Vec<_>>(),
            ["Listed"],
            "the table a repaint asks first reads no page"
        );
        let page = page(&document);
        assert_eq!(
            crate::view::widgets_on_page_by_field_name(&document, &page.dict),
            table,
            "one page's table names the omitted root as the document's does"
        );
        let mut view = ViewState::of(&document);
        let read = fields(&document, &page, &view);
        let controls: Vec<String> = read
            .iter()
            .map(|field| field.name.qualified.to_string())
            .collect();
        assert_eq!(controls, ["Listed", "Omitted"]);
        assert_eq!(
            read[1].value.as_ref().map(|shown| shown.text.as_str()),
            Some("two")
        );
        assert_eq!(
            view.set_field(
                &document,
                "Omitted",
                &crate::view::Entered::Text("typed".into())
            ),
            1,
            "a person's value reaches the recovered field's one widget"
        );
    }

    /// The field under a point is the one the page's table names the topmost named widget there by:
    /// one `/Fields` lists, one whose root only the page leads to, and, over a widget no field names
    /// (§12.7.4.2's "simply a Widget annotation"), the named one beneath it or none.
    #[test]
    fn the_field_under_a_point_is_the_one_the_pages_table_names() {
        let document = document(
            "/Fields [4 0 R 9 0 R]",
            "4 0 R 6 0 R 7 0 R 9 0 R 10 0 R",
            "4 0 obj << /Type /Annot /Subtype /Widget /Rect [10 10 200 40] /FT /Tx /T (Listed) \
             >> endobj\n\
             5 0 obj << /FT /Tx /T (Omitted) /Kids [6 0 R] >> endobj\n\
             6 0 obj << /Type /Annot /Subtype /Widget /Parent 5 0 R /Rect [10 30 200 80] >> \
             endobj\n\
             7 0 obj << /Type /Annot /Subtype /Widget /Parent 8 0 R /Rect [10 70 200 120] >> \
             endobj\n\
             8 0 obj << /FT /Tx /Kids [7 0 R] >> endobj\n\
             9 0 obj << /Type /Annot /Subtype /Widget /FT /Tx /Rect [10 130 200 160] >> endobj\n\
             10 0 obj << /Type /Annot /Subtype /Widget /Rect [10 5 200 20] /FT /Tx /T (Alone) >> \
             endobj\n",
        );
        let page = page(&document);
        let table = crate::view::widgets_on_page_by_field_name(&document, &page.dict);
        let under = |y: f32| {
            crate::view::field_at(&document, &page, 100.0, y).map(|name| name.qualified.to_string())
        };
        for (y, name) in [
            (25.0, Some("Listed")),
            // The omitted field's widget is drawn over the listed one's.
            (35.0, Some("Omitted")),
            (60.0, Some("Omitted")),
            // A nameless widget lies over it here, and alone above.
            (75.0, Some("Omitted")),
            (100.0, None),
            // An entry of `/Fields` that states no `/T`.
            (145.0, None),
            (15.0, Some("Alone")),
            (300.0, None),
        ] {
            assert_eq!(under(y).as_deref(), name, "at {y}");
            assert!(name.is_none_or(|name| table.contains_key(name)), "{name:?}");
        }
    }

    /// The control for the test above: the same document with the root listed changes nothing a
    /// reader sees, so the recovery is the array's omission and nothing else (trap 13).
    #[test]
    fn a_listed_root_and_an_omitted_one_read_alike() {
        let objects = "4 0 obj << /Type /Annot /Subtype /Widget /Rect [10 10 200 40] /FT /Tx \
                       /T (Listed) /V (one) >> endobj\n\
                       5 0 obj << /FT /Tx /T (Omitted) /V (two) /Kids [6 0 R] >> endobj\n\
                       6 0 obj << /Type /Annot /Subtype /Widget /Parent 5 0 R \
                       /Rect [10 50 200 80] >> endobj\n";
        let listed = document("/Fields [4 0 R 5 0 R]", "4 0 R 6 0 R", objects);
        let omitted = document("/Fields [4 0 R]", "4 0 R 6 0 R", objects);
        assert_eq!(
            crate::view::widgets_by_field_name(&listed),
            crate::view::widgets_by_field_name(&omitted)
        );
    }

    /// §12.7.5.3's flags and Table 232's `/MaxLen`, as a host would build the control from them.
    #[test]
    fn a_text_fields_flags_cross_as_the_control_they_describe() {
        // Table 231 bits 13, 14, 21, 23, 24 and 26 are 0x1000, 0x2000, 0x100000, 0x400000,
        // 0x800000 and 0x2000000; this sets 13, 23 and 24 with Table 227 bit 2 beside them.
        let flags = (1 << 12) | (1 << 22) | (1 << 23) | (1 << 1);
        let document = document(
            "/Fields [4 0 R]",
            "4 0 R",
            &format!(
                "4 0 obj << /Type /Annot /Subtype /Widget /Rect [10 20 210 60] /FT /Tx \
                 /T (address) /TU (Where to send it) /Ff {flags} /MaxLen 40 /V (Elm Street) >> \
                 endobj\n"
            ),
        );
        let view = ViewState::of(&document);
        let read = fields(&document, &page(&document), &view);
        assert_eq!(read.len(), 1, "{read:?}");
        let field = &read[0];
        assert_eq!(field.name.qualified, "address");
        assert_eq!(field.partial(), "address");
        assert_eq!(field.name.shown(), "Where to send it");
        assert!(field.required, "Table 227 bit 2");
        assert!(!field.read_only);
        assert_eq!(
            field.value.as_ref().map(|shown| shown.text.as_str()),
            Some("Elm Street")
        );
        let Control::Text(text) = &field.control else {
            panic!("{:?}", field.control)
        };
        assert!(text.multiline, "bit 13");
        assert!(text.do_not_spell_check, "bit 23");
        assert!(text.do_not_scroll, "bit 24");
        assert!(!text.password);
        assert_eq!(text.max_len, Some(40));
        assert_eq!(text.comb, None, "bit 25 is clear");
        assert_eq!(field.widgets.len(), 1);
        assert!(
            field.widgets[0]
                .rect
                .iter()
                .eq([10.0_f32, 20.0, 210.0, 60.0].iter()),
            "{:?}",
            field.widgets[0].rect
        );
    }

    /// Table 231 bit 25: a comb field's cell count is `/MaxLen`, and only where the bit is allowed.
    ///
    /// The table's own condition on the bit, §12.7.5.3: it may be set only if `/MaxLen` is present
    /// and the `Multiline`, `Password` and `FileSelect` flags are clear.
    #[test]
    fn a_comb_field_states_its_cell_count_and_a_multiline_one_does_not() {
        let comb = (1 << 24) | (1 << 23);
        let both = comb | (1 << 12);
        for (flags, expected) in [(comb, Some(6_u32)), (both, None)] {
            let document = document(
                "/Fields [4 0 R]",
                "4 0 R",
                &format!(
                    "4 0 obj << /Type /Annot /Subtype /Widget /Rect [10 20 210 60] /FT /Tx \
                     /T (code) /Ff {flags} /MaxLen 6 >> endobj\n"
                ),
            );
            let view = ViewState::of(&document);
            let read = fields(&document, &page(&document), &view);
            let Control::Text(text) = &read[0].control else {
                panic!("{:?}", read[0].control)
            };
            assert_eq!(text.comb, expected, "flags {flags:#x}");
            assert_eq!(text.max_len, Some(6), "the entry is stated either way");
        }
    }

    /// §12.7.5.2.4's set: one field, three widgets, and a state name apiece.
    #[test]
    fn a_radio_set_states_one_on_state_per_widget() {
        // Table 229 bit 16 (Radio) and bit 15 (NoToggleToOff).
        let flags = (1 << 15) | (1 << 14);
        let document = document(
            "/Fields [4 0 R]",
            "5 0 R 6 0 R",
            &format!(
                "4 0 obj << /FT /Btn /T (card) /Ff {flags} /V /visa /Kids [5 0 R 6 0 R] \
                 /Opt [(Visa) (Amex)] >> endobj\n\
                 5 0 obj << /Type /Annot /Subtype /Widget /Rect [10 10 30 30] /Parent 4 0 R \
                 /AS /visa /AP << /N << /visa 9 0 R /Off 9 0 R >> >> >> endobj\n\
                 6 0 obj << /Type /Annot /Subtype /Widget /Rect [40 10 60 30] /Parent 4 0 R \
                 /AS /Off /AP << /N << /amex 9 0 R /Off 9 0 R >> >> >> endobj\n\
                 9 0 obj << /Type /XObject /Subtype /Form /BBox [0 0 20 20] /Length 0 >> \
                 stream\n\nendstream endobj\n"
            ),
        );
        let view = ViewState::of(&document);
        let read = fields(&document, &page(&document), &view);
        assert_eq!(read.len(), 1, "one field, two widgets: {read:?}");
        let field = &read[0];
        assert_eq!(
            field.control,
            Control::RadioButton {
                on: true,
                no_toggle_to_off: true,
                in_unison: false,
            }
        );
        assert_eq!(field.widgets.len(), 2);
        assert_eq!(field.widgets[0].on_state.as_deref(), Some("visa"));
        assert_eq!(field.widgets[1].on_state.as_deref(), Some("amex"));
        assert!(field.widgets[0].on, "/AS names its own state");
        assert!(!field.widgets[1].on, "/AS is Off");
        // Table 230's `/Opt`: "one entry for each widget annotation in the Kids array".
        assert_eq!(field.widgets[0].export.as_deref(), Some("Visa"));
        assert_eq!(field.widgets[1].export.as_deref(), Some("Amex"));
    }

    /// Table 234's `/Opt` in both forms, and §12.7.5.4's rule about which item `/V` names.
    #[test]
    fn a_choice_fields_items_and_selection_cross() {
        // Table 233 bit 18 (Combo) and bit 22 (MultiSelect).
        let flags = (1 << 17) | (1 << 21);
        let document = document(
            "/Fields [4 0 R]",
            "4 0 R",
            &format!(
                "4 0 obj << /Type /Annot /Subtype /Widget /Rect [10 20 210 60] /FT /Ch \
                 /T (colour) /Ff {flags} /TI 1 /V [(Blue) (Red)] \
                 /Opt [(Red) [(b) (Blue)] (Green)] >> endobj\n"
            ),
        );
        let view = ViewState::of(&document);
        let read = fields(&document, &page(&document), &view);
        let Control::Choice(choice) = &read[0].control else {
            panic!("{:?}", read[0].control)
        };
        assert!(choice.combo && choice.multi_select);
        assert_eq!(choice.top, 1, "Table 234's /TI");
        assert_eq!(choice.options.len(), 3);
        assert_eq!(choice.options[0].label, "Red");
        assert_eq!(
            choice.options[0].export, None,
            "a bare string has no export"
        );
        assert_eq!(choice.options[1].label, "Blue");
        assert_eq!(
            choice.options[1].export.as_deref(),
            Some("b"),
            "the pair's first element"
        );
        assert_eq!(choice.selected, vec![0, 1], "both, in the array's order");
    }

    /// §12.7.4.2's qualified name, and the partial one it ends with.
    #[test]
    fn a_nested_field_carries_both_of_its_names() {
        let document = document(
            "/Fields [4 0 R]",
            "5 0 R",
            "4 0 obj << /T (PersonalData) /Kids [5 0 R] >> endobj\n\
             5 0 obj << /Type /Annot /Subtype /Widget /Rect [10 10 90 30] /Parent 4 0 R \
             /FT /Tx /T (ZipCode) >> endobj\n",
        );
        let view = ViewState::of(&document);
        let read = fields(&document, &page(&document), &view);
        assert_eq!(read.len(), 1, "{read:?}");
        assert_eq!(read[0].name.qualified, "PersonalData.ZipCode");
        assert_eq!(read[0].partial(), "ZipCode");
    }

    /// §12.7.4.1's inheritance, which decides a field's type, its flags and its value.
    ///
    /// > Many field attributes are inheritable , meaning that if they are not explicitly
    /// > specified for a given field, their values are taken from those of its parent in the
    /// > field hierarchy.
    ///
    /// `variable_text.rs::quadding_moves_the_line_within_its_box` does not assert it: that
    /// §12.7.4.3 test's widget is one merged dictionary, so the `/Parent` chain it walks is empty
    /// and the rule above is exercised zero times.
    ///
    /// The fixture states `/FT`, `/Ff` and `/V` **only** on the ancestor, two links up so that a
    /// walk which stopped at the immediate parent would fail as well, and reads all three back
    /// through the public answer a host gets. Table 227's bits 1, 2 and 3 are asked for together
    /// because `/Ff` is one inherited integer and taking it from the wrong dictionary would move
    /// all three at once.
    #[test]
    fn a_fields_type_flags_and_value_come_from_the_ancestor_that_states_them() {
        let document = document(
            "/Fields [4 0 R]",
            "6 0 R",
            "4 0 obj << /T (top) /FT /Tx /Ff 7 /V (inherited) /Kids [5 0 R] >> endobj\n\
             5 0 obj << /T (middle) /Parent 4 0 R /Kids [6 0 R] >> endobj\n\
             6 0 obj << /Type /Annot /Subtype /Widget /Rect [10 10 90 30] /Parent 5 0 R \
             /T (leaf) >> endobj\n",
        );
        let view = ViewState::of(&document);
        let read = fields(&document, &page(&document), &view);
        assert_eq!(read.len(), 1, "{read:?}");
        assert_eq!(read[0].name.qualified, "top.middle.leaf");
        assert_eq!(
            read[0].control,
            Control::Text(TextControl {
                multiline: false,
                password: false,
                file_select: false,
                do_not_spell_check: false,
                do_not_scroll: false,
                comb: None,
                max_len: None,
                rich_text: false,
            }),
            "Table 226's /FT, stated two links up"
        );
        assert!(
            read[0].read_only && read[0].required && read[0].no_export,
            "Table 227's bits 1, 2 and 3 out of one inherited /Ff of 7"
        );
        assert_eq!(
            read[0].value.as_ref().map(|shown| shown.text.as_str()),
            Some("inherited"),
            "Table 226's /V, stated two links up"
        );
    }

    /// Table 226 makes `/FT` required of a terminal field, and a file that omits it is described
    /// rather than dropped.
    #[test]
    fn a_field_with_no_type_is_still_on_the_page() {
        let document = document(
            "/Fields [4 0 R]",
            "4 0 R",
            "4 0 obj << /Type /Annot /Subtype /Widget /Rect [10 10 90 30] /T (mystery) >> endobj\n",
        );
        let view = ViewState::of(&document);
        let read = fields(&document, &page(&document), &view);
        assert_eq!(read.len(), 1);
        assert_eq!(read[0].control, Control::Unstated);
    }

    /// A document with no interactive form has no fields, and asking costs one catalog lookup.
    #[test]
    fn a_page_with_no_widget_answers_with_nothing() {
        let document = document(
            "/Fields []",
            "4 0 R",
            "4 0 obj << /Type /Annot /Subtype /Text /Rect [10 10 30 30] >> endobj\n",
        );
        let view = ViewState::of(&document);
        assert_eq!(
            fields(&document, &page(&document), &view),
            [] as [crate::form::FormField; 0]
        );
    }
}
