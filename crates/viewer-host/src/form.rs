//! §12.7's fields, decided into the platform control each one is.
//!
//! **Toolkit-free on purpose**, for the reason `panel.rs` gives: this is the decision, and each
//! host's own `controls` module is what builds the widget. The decision is the interesting half —
//! it is exactly the question ADR 0235's audit asked — could a host that wanted a real
//! `GtkEntry` build one without reaching into `viewer-ui` or re-deriving anything — and the
//! answer is this function. Two hosts have now built widgets from it and neither wanted it
//! changed.
//!
//! `pdf_model::form`'s own module comment states the target: "\[a] text field is a `QLineEdit`, an
//! `NSTextField`, a `GtkEntry`; a choice field is a combo box against a list". Two of those three
//! are now written down, against this one enum.
//!
//! # And what a *click* on one comes to
//!
//! [`Clicked`] is the second decision here (ADR 0630), for the reason the first one is: written
//! three times — from a point on the page, from a `GtkCheckButton`'s new state and from a
//! `QAbstractButton`'s — the copies disagree, because an insensitive control is a fact about a
//! *person's* click and not about the two other ways one arrives, so each must ask Table 227 bit 1
//! before sending an edit.
//!
//! There are two ways in, because there are two things that know a click happened, and both end at
//! one rule. [`toggling`] is the rule: one widget's flags, and the state the click asked for.
//! [`clicked`] is the walk that finds the widget under a point and applies it — which is what an
//! assistive technology's `Action.DoAction` needs, since §14.7.5.3's object reference names an
//! element rather than a control (ADR 0425).

use pdf_model::form::{ChoiceControl, Control, TextControl};
use pdf_model::view::{FieldAddress, FieldName, QualifiedName};
use viewer_core::{Answer, Query};

use crate::answering::{Answering, NotYet};

mod built;

pub use built::{Built, Remake, remake};

/// Which platform control a field is.
///
/// One variant per control a toolkit has for the job, rather than one per §12.7.5 type: the clause's
/// choice field is two controls (Table 233 bit 18 decides which) and its button field is three
/// (§12.7.5.2 splits them), and a host that carried the clause's taxonomy would have to split it
/// again at the point where it builds a widget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControlKind {
    /// §12.7.5.3's text field — a `GtkEntry` or a `QLineEdit`, or a `GtkTextView` or a
    /// `QPlainTextEdit` where Table 231 bit 13 makes it multiline.
    Entry {
        /// Bit 13: "the field may contain multiple lines of text".
        multiline: bool,
        /// Bit 14: "intended for entering a secure password that should not be echoed visibly to
        /// the screen". Both toolkits have an answer for this and they are different answers:
        /// GTK4 has a `GtkPasswordEntry`, a control of its own; Qt has `QLineEdit::Password`, an
        /// echo mode on the ordinary one.
        password: bool,
        /// Table 232's `/MaxLen`, which caps the control's own length.
        max_len: Option<u32>,
        /// Table 231 bit 21: "the field shall function as a file-select control".
        ///
        /// The flag makes the entry's text "the pathname of a file whose contents shall be
        /// submitted as the field's value", which is why it reaches a host at all: only a host
        /// has a filesystem, so only a host can turn that pathname into the contents. What one
        /// sends for such a control at its commit is [`viewer_core::Edit::ChooseFile`], and
        /// [`commit_of`] is that decision written once (ADR 1216, ADR 3041).
        file_select: bool,
    },
    /// §12.7.5.2.3's check box — a `GtkCheckButton` or a `QCheckBox`.
    Check {
        /// Whether it is on.
        on: bool,
    },
    /// §12.7.5.2.4's radio button — a `GtkCheckButton` in a group, or a `QRadioButton`.
    Radio {
        /// Whether any widget of the set is on.
        on: bool,
        /// Table 229 bit 15, which decides what a click on the *selected* button does:
        /// "selecting the currently selected button has no effect".
        no_toggle_to_off: bool,
    },
    /// §12.7.5.2.2's push button — a `GtkButton` or a `QPushButton`, with no value at all.
    Push,
    /// §12.7.5.4's combo box — a `GtkDropDown` or a `QComboBox`.
    Combo {
        /// Table 234's `/Opt` labels, in the array's own order, which Table 233 bit 20 requires.
        options: Vec<String>,
        /// Which one is selected, where the value names one.
        selected: Option<usize>,
        /// Bit 19: "the combo box shall include an editable text box as well as a drop-down
        /// list; if clear, it shall include only a drop-down list".
        ///
        /// **Both halves are `shall`**, which is why this is not a flag a host may report and
        /// leave: a clear bit forbids the text box as plainly as a set one requires it.
        /// [`ControlKind::takes_typed_characters`] is where that sentence is stated once for
        /// every host.
        ///
        /// A `GtkDropDown` is not editable where a `QComboBox` is, but that is a fact about the
        /// *widget* and not the toolkit: `viewer-gtk` composes an entry and a drop-down list
        /// (ADR 0596).
        editable: bool,
    },
    /// §12.7.5.4's list box — a `GtkListView` or a `QListWidget` over its items.
    List {
        /// Table 234's `/Opt` labels.
        options: Vec<String>,
        /// Which are selected.
        selected: Vec<usize>,
        /// Bit 22: "more than one of the field's option items may be selected simultaneously".
        multi: bool,
        /// Table 234's `/TI`: "the index in the Opt array of the first option visible in the
        /// list".
        ///
        /// **Read by `pdf-model` and carried here**, because `doc/habits.md`'s fifth sweep asks of
        /// what the model implements who calls it. The page's own appearance obeys the entry
        /// (ADR 0407), so a host that started its list at row 0 would show a different first option
        /// than the picture underneath it.
        top: usize,
    },
    /// §12.7.5.5's signature field, which has no control and no value to type.
    Signature,
    /// Table 226 makes `/FT` required and this field states none anywhere in its ancestry.
    ///
    /// A row rather than a guess: the widget is on the page and has a rectangle, so leaving it
    /// out would show a form with a hole in it, and choosing one of the four would be inventing
    /// what the file did not say.
    Unstated,
}

impl ControlKind {
    /// Whether a keyboard may put characters into this control at all.
    ///
    /// **Here because it is a clause and not a toolkit's manners.** A host that places somebody
    /// else's widgets answers this by *choosing the widget* — a `GtkEntry` takes characters and a
    /// `GtkDropDown` has nowhere to put one — so `viewer-gtk` and `viewer-qt` obey by
    /// construction. A tier-2 host draws the page's own appearance and has no widget to be
    /// constrained by, so it has to ask; and asking a shared function is what stops the third host
    /// answering differently from the other two.
    ///
    /// ISO 32000-2 §12.7.5.4's Table 233 bit 19 decides it for a combo box, and it is a `shall` in
    /// both directions: if the bit is set the box "shall include an editable text box as well as a
    /// drop-down list", and if it is clear it shall include only a drop-down list.
    ///
    /// §12.7.5.4 says the same thing as a permission and names what the text box is *for*: "\[t]he
    /// combo box may be accompanied by an editable text box in which the user can type a value
    /// other than the predefined choices, as directed by the value of the Edit bit in the Ff
    /// entry". So a value outside Table 234's `/Opt` is exactly what a set bit admits and a clear
    /// bit excludes.
    ///
    /// §12.7.5.4's list box takes none either, and for a reason the clause states rather than by
    /// analogy: its value "identifies the item or items currently selected", "as given in the
    /// field dictionary's Opt array".
    ///
    /// §12.7.5.2's buttons select an appearance state and §12.7.5.5's signature holds a
    /// dictionary; neither is text a person types.
    #[must_use]
    pub fn takes_typed_characters(&self) -> bool {
        match self {
            Self::Entry { .. } => true,
            Self::Combo { editable, .. } => *editable,
            Self::Check { .. }
            | Self::Radio { .. }
            | Self::Push
            | Self::List { .. }
            | Self::Signature
            | Self::Unstated => false,
        }
    }

    /// Whether a host that places controls over the page puts one over this field's widgets.
    ///
    /// **The same set [`pdf_model::form::Control::is_delegable`] takes off the page**, asked of
    /// the control rather than of the field so that a host building a widget from this enum cannot
    /// place one where the page still draws the field's appearance, nor leave a field's appearance
    /// off the page with nothing in its place. `the_controls_a_host_places_are_the_appearances_it_was_given`
    /// holds the two answers together for every variant.
    ///
    /// **A push-button is not placed**: ISO 32000-2 §6.3.2.2 obliges a processor to "render the
    /// appropriate appearance stream for all annotations", and a push-button's `/AP` — or the
    /// caption and icon Table 192's `/MK` constructs one from — is the whole of what the producer
    /// said it looks like. A toolkit button labelled with the field's name would show marks the
    /// producer did not draw. A click on it is the pointer's, as on every page-drawn widget
    /// ([`Clicked::Pointed`]), and a key on it is [`pressed`]'s (ADR 1357).
    #[must_use]
    pub fn is_placed(&self) -> bool {
        match self {
            Self::Entry { .. }
            | Self::Check { .. }
            | Self::Radio { .. }
            | Self::Combo { .. }
            | Self::List { .. } => true,
            Self::Push | Self::Signature | Self::Unstated => false,
        }
    }
}

/// The control a field is, from what `viewer_core::Query::Fields` said about it.
#[must_use]
pub fn control_kind(control: &Control) -> ControlKind {
    match control {
        Control::PushButton => ControlKind::Push,
        Control::CheckBox { on } => ControlKind::Check { on: *on },
        Control::RadioButton {
            on,
            no_toggle_to_off,
            ..
        } => ControlKind::Radio {
            on: *on,
            no_toggle_to_off: *no_toggle_to_off,
        },
        Control::Text(text) => entry_of(*text),
        Control::Choice(choice) => choice_of(choice),
        Control::Signature => ControlKind::Signature,
        Control::Unstated => ControlKind::Unstated,
    }
}

/// §12.7.5.3's text field.
///
/// Table 232's comb count is deliberately not a separate control: §12.7.4.3 lays a comb's value
/// out in equally spaced cells and that is a fact about how the *page* draws it, not about what
/// a person types into — so a native entry over a comb field is still an entry, and the cells
/// stay in the appearance underneath it.
fn entry_of(text: TextControl) -> ControlKind {
    ControlKind::Entry {
        multiline: text.multiline,
        password: text.password,
        max_len: text.max_len,
        file_select: text.file_select,
    }
}

/// What finishing with a control adds before its commit: §12.7.5.3's file, read once.
///
/// > If the FileSelect flag ( PDF 1.4 ) is set, the field shall function as a file-select control.
/// > In this case, the field's text represents the pathname of a file whose contents shall be
/// > submitted as the field's value
///
/// The contents behind the path are what §12.7.6.2 submits, and a host is the only party with a
/// filesystem to read them. The clause does not say when; ADR 1216 does — "once, when the person
/// finishes with the field. Not per keystroke" — so while a person types, the path is ordinary
/// text sent as [`viewer_core::Edit::SetField`], and this is where it becomes a file (ADR 3041).
/// [`TypedPaths`] holds what was typed between the two, for a window whose commit does not carry
/// the text.
///
/// `Some` only for a file-select control whose `pathname` is not empty — a
/// [`viewer_core::Edit::ChooseFile`] carrying the file [`crate::policy::read_chosen`] read. `None`
/// for every other control, whose value its typing already sent, and for an emptied file-select
/// control: §12.7.6.3's own words for a value that is gone are "its V entry shall be removed", and
/// there is no path to read behind nothing.
///
/// A chooser's answer is a commit in itself: a window that filled the control from one commits it
/// at once (ADR 3041).
///
/// # Errors
///
/// [`crate::policy::read_chosen`]'s [`crate::ReadRefusal`]. A path that could not be read is
/// a file-select control with nothing behind it, and committing the path as ordinary text would put
/// the wrong value under the right name (trap 5), so a window that is refused abandons the typing
/// instead of committing it.
pub fn commit_of(
    control: Option<&ControlKind>,
    field: impl FieldAddress,
    pathname: &str,
) -> Result<Option<viewer_core::Edit>, crate::ReadRefusal> {
    // Table 231 bit 21 is asked through `may_choose_file` rather than matched here, so that the
    // window offering the chooser and this, which reads what came back, cannot disagree about
    // which fields take a file (ADR 1240).
    if crate::policy::may_choose_file(control).is_err() {
        return Ok(None);
    }
    chosen_file(field.addressed(), pathname)
}

/// [`commit_of`] for a control already known to be a file-select control.
fn chosen_file(
    field: QualifiedName,
    pathname: &str,
) -> Result<Option<viewer_core::Edit>, crate::ReadRefusal> {
    if pathname.is_empty() {
        return Ok(None);
    }
    let bytes = crate::policy::read_chosen(pathname)?;
    Ok(Some(viewer_core::Edit::ChooseFile {
        field,
        pathname: pathname.to_owned(),
        bytes: bytes.into(),
        // Table 44's `/Subtype` is what an embedded file states and a path on a filesystem
        // states nothing: HTML 4.01 section 17.13.4.2's own fallback is applied by
        // `pdf_model::submission` rather than guessed at from an extension here.
        mime: None,
    }))
}

/// The paths typed into file-select controls since each one's last commit, for a window whose
/// commit names the field and not its text.
///
/// GTK's `FieldChange::Commit`, Qt's `editingFinished` and the platform layer's commit each say
/// *which* field was finished with; the text was handed over keystroke by keystroke before it.
/// This keeps the last of those per field so that [`Self::commit`] can read the file once, at the
/// moment ADR 1216 names, and the three windows cannot come to keep it three ways (ADR 3041).
///
/// A field of characters or of a choice is kept too, with no path, so that a window about to show
/// another document can finish with every field of this one ([`Self::commit_all`], ADR 9752).
#[derive(Debug, Default)]
pub struct TypedPaths {
    /// The fields a person changed and has not finished with; a file-select control's path beside
    /// its name.
    typed: std::collections::BTreeMap<QualifiedName, Option<String>>,
}

/// What a window sends when a person finishes with a control: [`TypedPaths::commit`]'s answer.
#[derive(Debug)]
pub struct Commit {
    /// The commands, in order: the chosen file where there is one, then the commit — or, where
    /// the file could not be read, the abandonment of the typing.
    pub commands: Vec<viewer_core::Command>,
    /// [`crate::policy::read_chosen`]'s refusal, whose sentence the window says.
    pub refusal: Option<crate::ReadRefusal>,
}

/// One field finished with: the file chosen for it and its commit, or its typing abandoned where the
/// file could not be read.
fn finished(
    field: QualifiedName,
    chosen: Result<Option<viewer_core::Edit>, crate::ReadRefusal>,
    by: viewer_core::Committing,
) -> Commit {
    match chosen {
        Ok(chosen) => Commit {
            commands: chosen
                .map(viewer_core::Command::Edit)
                .into_iter()
                .chain([viewer_core::Command::CommitField { field, by }])
                .collect(),
            refusal: None,
        },
        Err(refusal) => Commit {
            commands: vec![viewer_core::Command::CancelField { field }],
            refusal: Some(refusal),
        },
    }
}

impl TypedPaths {
    /// A person's change to a control: the value as it stands, which is what every field takes
    /// while it is typed into, with a file-select control's path kept for its commit.
    ///
    /// `control` is `None` for a caller that has no control to hand — an assistive interface
    /// reaching a field by name — and then nothing is kept, because nothing will be committed as a
    /// control.
    #[must_use = "the edit is what the window sends"]
    pub fn typed(
        &mut self,
        control: Option<&ControlKind>,
        field: impl FieldAddress,
        value: viewer_core::Entered,
    ) -> viewer_core::Edit {
        let field = field.addressed();
        // A button's click is whole in itself: no field is left for it to be finished with.
        if let Some(
            ControlKind::Entry { .. } | ControlKind::Combo { .. } | ControlKind::List { .. },
        ) = control
        {
            let path = match &value {
                viewer_core::Entered::Text(path)
                    if crate::policy::may_choose_file(control).is_ok() =>
                {
                    Some(path.clone())
                }
                _ => None,
            };
            self.typed.insert(field.clone(), path);
        }
        viewer_core::Edit::SetField { field, value }
    }

    /// A person finished with the control: the file its typed path names, read once, then the
    /// commit `by` says.
    ///
    /// A control nothing was typed into since its last commit reads nothing, so a focus that
    /// leaves twice reads at most once.
    pub fn commit(
        &mut self,
        control: Option<&ControlKind>,
        field: impl FieldAddress,
        by: viewer_core::Committing,
    ) -> Commit {
        let field = field.addressed();
        let chosen = match self.typed.remove(&field).flatten() {
            Some(path) if crate::policy::may_choose_file(control).is_ok() => {
                chosen_file(field.clone(), &path)
            }
            _ => Ok(None),
        };
        finished(field, chosen, by)
    }

    /// A person left the document: every field changed and not finished with is, as
    /// [`Self::commit`] finishes with one.
    ///
    /// For a window that puts another document's controls where this one's stood. Those controls
    /// go with whatever they had to say, and a field's name is its own document's, so a commit
    /// sent after the change would name the other document's field (ADR 9752).
    #[must_use = "the commits are what the window sends, while this document is still in front"]
    pub fn commit_all(&mut self) -> Vec<Commit> {
        self.commit_gone(&[])
    }

    /// The controls over the page are now those of `fields`: every field changed and not finished with
    /// that has none among them is finished with, as [`Self::commit`] finishes with one.
    ///
    /// For a window whose page turned under a person typing, by the wheel or a page timer. The
    /// control goes with the page, and what it says as it loses the keyboard is said by a control
    /// the window no longer knows, or not at all (ADR 9986).
    #[must_use = "the commits are what the window sends"]
    pub fn commit_gone(&mut self, fields: &[viewer_core::FormField]) -> Vec<Commit> {
        let placed = |name: &QualifiedName| {
            fields
                .iter()
                .any(|field| field.name.qualified == *name && !field.widgets.is_empty())
        };
        std::mem::take(&mut self.typed)
            .into_iter()
            .filter_map(|(field, path)| {
                if placed(&field) {
                    self.typed.insert(field, path);
                    return None;
                }
                // Kept for a file-select control only, so there is no control left to ask.
                let chosen = path.map_or(Ok(None), |path| chosen_file(field.clone(), &path));
                Some(finished(field, chosen, viewer_core::Committing::Unstated))
            })
            .collect()
    }

    /// Whether every field a person changed has been finished with.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.typed.is_empty()
    }

    /// Escape: what was typed is abandoned, and with it the path it spelled (ADR 2756).
    pub fn cancel(&mut self, field: impl FieldAddress) {
        self.typed.remove(&field.addressed());
    }
}

/// §12.7.5.4's choice field, which Table 233 bit 18 splits into two controls.
fn choice_of(choice: &ChoiceControl) -> ControlKind {
    let options: Vec<String> = choice
        .options
        .iter()
        .map(|option| option.label.clone())
        .collect();
    if choice.combo {
        ControlKind::Combo {
            options,
            // A combo box holds one value; §12.7.5.4's `/I` may name several and the clause lets
            // it, because bit 22 is a *list* box's flag. The first is what a drop-down can show.
            selected: choice.selected.first().copied(),
            editable: choice.editable,
        }
    } else {
        ControlKind::List {
            options,
            selected: choice.selected.clone(),
            multi: choice.multi_select,
            top: choice.top,
        }
    }
}

/// What a click on a point of the page comes to, for §12.7's widgets.
///
/// **One definition of §12.7.5.2's rule for three windows, and it exists because there were
/// three.** `viewer-ui` decided it from a point, `viewer-gtk` from a `GtkCheckButton`'s new state
/// and `viewer-qt` from a `QAbstractButton`'s, and the three copies had already drifted: only one
/// of them consulted Table 227 bit 1 before sending an edit. This crate's founding sentence is
/// that the third copy of a decision is where two hosts stop agreeing about a document.
///
/// **Matched exhaustively in every host**, which is `doc/todo/30`'s "all three hosts stay level"
/// made a compile error: a case added here fails to build in three windows until each says what it
/// does about it.
///
/// Every variant but [`Clicked::Page`] names the field, because every one of them is something to
/// say to a person — §14.9.3 makes [`pdf_model::view::FieldName::shown`] the name to say it with,
/// and [`pdf_model::view::FieldName::qualified`] is what [`viewer_core::Edit::SetField`]
/// addresses. [`Clicked::note`] is the sentence, worded once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Clicked {
    /// §12.7.5.2's two toggling kinds: give the field this appearance-state name.
    ///
    /// The value is a name Table 170's appearance dictionary is keyed by, which §12.7.5.2.3 makes
    /// `/V` — "a name object representing the check box's appearance state, which shall be used to
    /// select the appropriate appearance from the appearance dictionary" — or `Off`, which
    /// §12.7.5.2.3 names and §12.7.5.2.4 gives as the default value.
    ///
    /// **What a host sends is `entered`, not the name.** Turning a button on
    /// names the *widget* selected ([`viewer_core::Entered::Selected`]), because two buttons of one
    /// field may share an on-state name and §12.7.5.2.4's "selecting any of the buttons
    /// automatically deselects all the others" is about the button a person selected, which a name
    /// cannot say (ADRs 3311, 3362). Turning one off names `Off`, which belongs to no widget.
    Toggles {
        /// The field to address the edit to, and to name in a report.
        name: FieldName,
        /// The appearance state the field goes to, to say to a person.
        value: String,
        /// The edit's value: the widget selected, or `Off` by name.
        entered: viewer_core::Entered,
        /// The widget the click reached.
        annotation: pdf_syntax::ObjectId,
    },
    /// Table 227 bit 1: "the field shall not be modified by the user".
    ReadOnly {
        /// The field the document locked.
        name: FieldName,
    },
    /// Table 229 bit 15 on a button that is already on. ISO 32000-2 §12.7.5.2.1's Table 229:
    ///
    /// > If set, exactly one radio button shall be selected at all times; selecting the currently
    /// > selected button has no effect.
    Stays {
        /// The button that stays on.
        name: FieldName,
    },
    /// §12.7.5.2.3's on state, which this widget's appearance dictionary does not name.
    ///
    /// The clause makes each state's appearance "an appearance stream in the appearance dictionary
    /// of the field's widget annotation", and the names are the file's own invention — so a widget
    /// whose `/AP /N` holds nothing but `Off` states no on state and there is no name to send.
    Unnamed {
        /// The widget that states no on state.
        name: FieldName,
    },
    /// A control a click reaches through the pointer and gives no value to.
    ///
    /// §12.7.5.2.2's push-button, which "responds immediately to user input without retaining a
    /// permanent value"; §12.7.5.5's signature field, whose value is a dictionary; and the field
    /// Table 226 requires a `/FT` of and whose ancestry states none. What a click does to one of
    /// these is §12.6.3's triggers and §12.5.5's appearance, which `Command::Pointer` already
    /// carries in all three hosts.
    Pointed {
        /// The field the pointer went to.
        name: FieldName,
    },
    /// A control a click aims a **keyboard** or a **list** at rather than giving a value to.
    ///
    /// §12.7.5.3's text field and both of §12.7.5.4's — what a click on one asks for is a caret at
    /// the point it landed, or Table 234's options on the screen. A host drawing the page's own
    /// appearance does that itself. A host that placed a real `GtkEntry` or `QComboBox` over the
    /// widget gives the keyboard to the control placed over its `annotation`, because a
    /// synthetic press at a page coordinate goes *past* that control to the page underneath —
    /// which is how an assistive technology's click arrives (ADR 1566).
    Aimed {
        /// The control the click was aimed at.
        name: FieldName,
        /// The widget annotation under the point, which names the control a host placed over it.
        annotation: pdf_syntax::ObjectId,
    },
    /// No §12.7 widget under the point: the click belongs to the page.
    Page,
}

impl Clicked {
    /// What to say about a click this did not carry out, or `None` where it did.
    ///
    /// **The refusals are worded here rather than in a host** for the reason every other sentence
    /// in this crate is: three windows saying three things about one clause is how a person
    /// discovers that two of them read it differently. Trap 5's rule — an input this program will
    /// not act on is named rather than dropped — with the clause number beside each.
    ///
    /// [`Clicked::Aimed`] is not a refusal in any host: one drawing the page's own appearance puts
    /// a caret in the value or opens Table 234's list itself, and one that placed a real control
    /// gives that control the keyboard (ADR 1566).
    #[must_use]
    pub fn note(&self) -> Option<String> {
        match self {
            Self::Toggles { .. } | Self::Pointed { .. } | Self::Aimed { .. } | Self::Page => None,
            Self::ReadOnly { name } => Some(format!(
                "the field {} is read-only (Table 227), so a click gives it no value",
                name.shown()
            )),
            Self::Stays { name } => Some(format!(
                "the field {} keeps NoToggleToOff set, and \"selecting the currently selected \
                 button has no effect\" (Table 229 bit 15, §12.7.5.2.4)",
                name.shown()
            )),
            Self::Unnamed { name } => Some(format!(
                "the field {} states no appearance for an on state (§12.7.5.2.3), so there is no \
                 name to give it",
                name.shown()
            )),
        }
    }
}

/// §12.7.5.2's rule, given what one widget of a button field is and what the click asked of it.
///
/// **The rule alone, so that the two ways into it cannot answer differently.** A host drawing the
/// page decides from a point ([`clicked`]); a host placing real controls is told by the toolkit
/// that a `GtkCheckButton` or a `QAbstractButton` has just gone to `wanted`. Those are different
/// questions about the same clause, and both arrive here.
///
/// `no_toggle_to_off` is Table 229 bit 15 and is a **radio button's only**, which the table says in
/// its own first three words: a check box passes `false` however its flags read.
///
/// Table 229 bit 15 states both halves of the last decision, and it is printed under ISO 32000-2
/// §12.7.5.2.1:
///
/// > If set, exactly one radio button shall be selected at all times; selecting the currently
/// > selected button has no effect. If clear, clicking the selected button deselects it, leaving
/// > no button selected.
///
/// `annotation` is the widget the click reached, which turning a button on names (ADR 3362).
#[must_use]
pub fn toggling(
    name: &FieldName,
    annotation: pdf_syntax::ObjectId,
    read_only: bool,
    wanted: bool,
    no_toggle_to_off: bool,
    on_state: Option<&str>,
) -> Clicked {
    // Table 227 bit 1 first, and checked here as well as in the core: the core refuses the edit,
    // and a host that sent one anyway would be a program that looks broken rather than one that
    // obeys the document.
    if read_only {
        return Clicked::ReadOnly { name: name.clone() };
    }
    if !wanted {
        if no_toggle_to_off {
            return Clicked::Stays { name: name.clone() };
        }
        return Clicked::Toggles {
            name: name.clone(),
            value: OFF.to_owned(),
            entered: viewer_core::Entered::Text(OFF.to_owned()),
            annotation,
        };
    }
    let Some(state) = on_state else {
        return Clicked::Unnamed { name: name.clone() };
    };
    Clicked::Toggles {
        name: name.clone(),
        value: state.to_owned(),
        entered: viewer_core::Entered::Selected(annotation),
        annotation,
    }
}

/// §12.7.5.2.3's name for the state a button is *not* in.
///
/// ISO 32000-2 §12.7.5.2.3: "\[t]he appearance for the off state is optional but, if present, shall
/// be stored in the appearance dictionary under the name Off." §12.7.5.2.4 gives the same name as
/// a radio button field's default value, which is this string read forwards.
const OFF: &str = "Off";

/// The form field whose widget is under `at`, in device pixels of the viewport, where there is
/// one: [`viewer_core::Query::FieldAt`], the model's own hit test, asked of the viewer wherever it
/// lives.
///
/// The first of [`clicked`]'s two questions, alone, because it is the one a confined window can
/// ask of its worker at a press's point and read back with the next exchange (ADR 5101); which
/// of §12.7.5's types the field is waits for the field's own row of `doc/todo/15`.
#[must_use]
pub fn field_at(viewer: &dyn Answering, at: (f32, f32)) -> Option<FieldName> {
    match viewer.query(Query::FieldAt(at)) {
        Answer::Field { name, .. } => Some(name),
        _ => None,
    }
}

/// The form fields with a widget on the page being shown, asked of the viewer wherever it lives:
/// [`viewer_core::Query::Fields`], or none where the viewer has no document.
///
/// What both GTK windows place their controls over (ADR 5141): the in-process window asks its
/// viewer on every refresh, and the confined window asks the answers its courier brought back with
/// the frame, so a field's value, flags and widgets are read in one place either side of the pipe.
#[must_use]
pub fn fields(viewer: &dyn Answering) -> Vec<viewer_core::FormField> {
    match viewer.query(Query::Fields) {
        Answer::Fields(fields) => fields,
        _ => Vec::new(),
    }
}

/// What a click at a point of the page's viewport comes to, asked of the viewer.
///
/// **Two questions and not one**, for the reason `viewer-ui` has asked them in this order since
/// ADR 0235: [`viewer_core::Query::FieldAt`] is the *model's own* hit test — a second one here
/// could disagree with it — and [`viewer_core::Query::Fields`] is what says which of §12.7.5's
/// types the field is and what Tables 227 and 229 make of it, which nothing in the first answer
/// carries.
///
/// Which widget: the **last** one covering the point, because §12.5.2 draws them in `/Annots`
/// order and the one on top is the one under the pointer — the same rule
/// `pdf_model::view::field_at` applies one level down. That is the question §12.7.5.2.4's set makes
/// real: "at most one button in a set may be on at any given time", and the one that goes on is the
/// one under the pointer rather than the field's first.
///
/// Answers [`Clicked::Page`] for a point on no widget, which is not a refusal: a click on the page
/// is what almost every click is.
#[must_use]
pub fn clicked(viewer: &dyn Answering, at: (f32, f32)) -> Clicked {
    let Some(name) = field_at(viewer, at) else {
        return Clicked::Page;
    };
    let Answer::Fields(fields) = viewer.query(Query::Fields) else {
        return Clicked::Page;
    };
    let Some(field) = fields
        .iter()
        .find(|field| field.name.qualified == name.qualified)
    else {
        return Clicked::Page;
    };
    let no_toggle_to_off = match &field.control {
        // Table 229 bit 15 is "(Radio buttons only)", so a check box's flags cannot reach it.
        Control::CheckBox { .. } => Some(false),
        Control::RadioButton {
            no_toggle_to_off, ..
        } => Some(*no_toggle_to_off),
        Control::PushButton | Control::Signature | Control::Unstated => {
            return Clicked::Pointed {
                name: field.name.clone(),
            };
        }
        Control::Text(_) | Control::Choice(_) => None,
    };
    let Some(widget) = field
        .widgets
        .iter()
        .rev()
        .find(|widget| crate::geometry::covers(widget.quad, at))
    else {
        // The model's hit test found the field and none of its widgets on *this* page covers the
        // point, which a column of pages can produce: the field is one and its widgets are many.
        return Clicked::Page;
    };
    let Some(no_toggle_to_off) = no_toggle_to_off else {
        return Clicked::Aimed {
            name: field.name.clone(),
            annotation: widget.annotation,
        };
    };
    toggling(
        &field.name,
        widget.annotation,
        field.read_only,
        !widget.on,
        no_toggle_to_off,
        widget.on_state.as_deref(),
    )
}

/// What a key comes to where §12.5.1's focus is on a field's widget the page itself draws.
///
/// **The keyboard's half of a click on a field** (ADRs 1357, 10053). ISO 32000-2 §12.5.1 names one
/// key and gives it one job:
///
/// > Interactive PDF processors may permit the user to navigate through the annotations on a page
/// > by using the keyboard (in particular, the tab key).
///
/// — so reaching a widget is the standard's and *operating* one is not. The keys are this
/// program's choice, and they are the ones both toolkits give the same controls, which is what a
/// person who reached one by Tab expects: Space and Enter press a push-button, Space turns a check
/// box or a radio button, an arrow selects the next button of a radio set or the next option of a
/// choice field, and Space shows a choice field's options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pressed {
    /// The widget to send [`viewer_core::Command::Activate`] for.
    Activates {
        /// The field, for a report.
        name: FieldName,
        /// The widget annotation §12.5.1's focus is on.
        annotation: pdf_syntax::ObjectId,
    },
    /// A check box or a radio button the key turned, or could not.
    Turns {
        /// The widget turned, which for an arrow is the button it reached.
        annotation: pdf_syntax::ObjectId,
        /// [`toggling`]'s answer, which is a click's.
        clicked: Clicked,
    },
    /// An arrow selected one of §12.7.5.4's options.
    Selects {
        /// The field.
        name: FieldName,
        /// The option's index in Table 234's `/Opt`.
        option: usize,
        /// Table 233 bit 27: "the new value shall be committed as soon as a selection is made".
        commits: bool,
        /// What else was held, which Table 199's `/K` reads with the arrow.
        held: crate::Modifiers,
    },
    /// §12.7.5.4's options are asked for on the screen.
    Lists {
        /// The field.
        name: FieldName,
        /// The widget annotation §12.5.1's focus is on.
        annotation: pdf_syntax::ObjectId,
        /// Whether the field is a combo box, whose list drops down when it is asked for; a list
        /// box's "scrollable list" stands on the page already.
        drops: bool,
    },
    /// The key is this control's and moves nothing: an arrow at the end of a list, or in a set
    /// whose one button is on.
    Stays,
    /// Table 227 bit 1, whose second sentence is about exactly this: "any associated widget
    /// annotations should not interact with the user".
    ReadOnly {
        /// The field the document locked.
        name: FieldName,
    },
}

impl Pressed {
    /// What to say about a press this did not carry out, worded as [`Clicked::note`] words it.
    #[must_use]
    pub fn note(&self) -> Option<String> {
        match self {
            Self::Activates { .. } | Self::Selects { .. } | Self::Lists { .. } | Self::Stays => {
                None
            }
            Self::Turns { clicked, .. } => clicked.note(),
            Self::ReadOnly { name } => Clicked::ReadOnly { name: name.clone() }.note(),
        }
    }
}

/// Whether this key operates the field §12.5.1's focus is on, and what that comes to.
///
/// `None` for every other key, for a key with Control held, and wherever the focus is on no field
/// the key operates — a host then asks [`crate::meaning`] as it would have, so Space still turns
/// the page when no control has the focus, and an arrow scrolls it from a read-only one. **A host
/// asks this before the key table and only for a press that reached the page**: a toolkit control
/// with the keyboard has had the key first, which is the ordering `crate::keys` states for every
/// other piece of chrome.
///
/// The widget is found by [`viewer_core::Query::Focus`]'s annotation among
/// [`viewer_core::Query::Fields`]' widgets, because the first names an annotation and only the
/// second says which of §12.7.5's types its field is.
///
/// `None` too where the viewer has not said yet, which [`crate::decide`] tells apart.
#[must_use]
pub fn pressed(viewer: &dyn Answering, key: crate::Key, held: crate::Modifiers) -> Option<Pressed> {
    operated_by(viewer, key, held).unwrap_or(None)
}

/// [`pressed`], or [`NotYet`] for a key that may operate a field where the viewer has not said yet
/// which has the focus or what it is.
pub(crate) fn operated_by(
    viewer: &dyn Answering,
    key: crate::Key,
    held: crate::Modifiers,
) -> Result<Option<Pressed>, NotYet> {
    let Some(way) = way_of(key).filter(|_| !held.ctrl && !held.alt) else {
        return Ok(None);
    };
    let Answer::Focus { object, .. } = viewer.ask(Query::Focus)? else {
        return Ok(None);
    };
    let Answer::Fields(fields) = viewer.ask(Query::Fields)? else {
        return Ok(None);
    };
    Ok(operated_in(&fields, object, key, way, held))
}

/// Which way `key` goes in a control, as whether it goes on and whether it goes along: Right and Down
/// go on and Left and Up go back, the toolkits' keys in a set of buttons; a list of options is one
/// column, so only Up and Down move in it. `None` is a key that operates no control.
const fn way_of(key: crate::Key) -> Option<(bool, bool)> {
    use crate::Key;
    match key {
        Key::Down => Some((true, false)),
        // Space and Enter go no way at all, and `arrow` in `operated_in` keeps them apart from Up.
        Key::Up | Key::Space | Key::Enter => Some((false, false)),
        Key::Right => Some((true, true)),
        Key::Left => Some((false, true)),
        _ => None,
    }
}

/// What `key`, which goes the way [`way_of`] says, comes to on the one of `fields` whose widget is
/// `object`.
fn operated_in(
    fields: &[viewer_core::FormField],
    object: pdf_syntax::ObjectId,
    key: crate::Key,
    (down, along): (bool, bool),
    held: crate::Modifiers,
) -> Option<Pressed> {
    use crate::Key;
    let arrow = !matches!(key, Key::Space | Key::Enter);
    let field = fields.iter().find(|field| {
        field
            .widgets
            .iter()
            .any(|widget| widget.annotation == object)
    })?;
    let operates = match &field.control {
        Control::PushButton => !arrow,
        Control::CheckBox { .. } => matches!(key, Key::Space),
        Control::RadioButton { .. } => arrow || matches!(key, Key::Space),
        Control::Choice(choice) => {
            !choice.options.is_empty() && !along && !matches!(key, Key::Enter)
        }
        Control::Text(_) | Control::Signature | Control::Unstated => false,
    };
    if !operates {
        return None;
    }
    if field.read_only {
        // An arrow is the page's own key first, and a person reading past a locked field scrolls.
        return (!arrow).then(|| Pressed::ReadOnly {
            name: field.name.clone(),
        });
    }
    match &field.control {
        Control::PushButton => Some(Pressed::Activates {
            name: field.name.clone(),
            annotation: object,
        }),
        Control::RadioButton { .. } if arrow => Some(next_button(field, object, down)),
        Control::CheckBox { .. } | Control::RadioButton { .. } => {
            let widget = field.widgets.iter().find(|one| one.annotation == object)?;
            // Table 229 bit 15 is "(Radio buttons only)", so a check box passes `false`.
            let no_toggle_to_off = matches!(
                field.control,
                Control::RadioButton {
                    no_toggle_to_off: true,
                    ..
                }
            );
            Some(Pressed::Turns {
                annotation: object,
                clicked: toggling(
                    &field.name,
                    object,
                    field.read_only,
                    !widget.on,
                    no_toggle_to_off,
                    widget.on_state.as_deref(),
                ),
            })
        }
        // Table 233 bit 22: an arrow that replaced several selected options with one would lose
        // what the person chose, so a list of several is walked where its options are shown.
        Control::Choice(choice) if !arrow || (choice.multi_select && !choice.combo) => {
            Some(Pressed::Lists {
                name: field.name.clone(),
                annotation: object,
                drops: choice.combo,
            })
        }
        Control::Choice(choice) => {
            let option = stepped(&choice.selected, choice.options.len(), down)?;
            if choice.selected == [option] {
                return Some(Pressed::Stays);
            }
            Some(Pressed::Selects {
                name: field.name.clone(),
                option,
                commits: choice.commit_on_selection,
                held,
            })
        }
        Control::Text(_) | Control::Signature | Control::Unstated => None,
    }
}

/// The button of a radio set an arrow selects: the next after the selected one, or before it, that
/// is off, round the set's ends — and from the focused one where none is selected.
///
/// §12.7.5.2.4 makes the set one field and selecting "any of the buttons" deselects the others, so
/// the arrow is a click on the button it reaches ([`toggling`]). The set walked is the buttons on
/// the screen's pages that name an on state, which are the ones a person could click on.
///
/// **A button that is on already is passed over**: Table 229 bit 26 has the buttons of one value
/// "turn on and off in unison", so the button after the selected one may be its twin, and a step on
/// to it would select nothing new (ADR 10109).
fn next_button(
    field: &viewer_core::FormField,
    focused: pdf_syntax::ObjectId,
    down: bool,
) -> Pressed {
    let set: Vec<_> = field
        .widgets
        .iter()
        .filter(|widget| widget.on_state.is_some())
        .collect();
    // Of several that are on together, the one the focus is on is where the person stands.
    let stands = set.iter().position(|widget| widget.annotation == focused);
    let from = stands
        .filter(|at| set.get(*at).is_some_and(|widget| widget.on))
        .or_else(|| set.iter().position(|widget| widget.on))
        .or(stands);
    let (before, after) = set.split_at(from.map_or(0, |at| at.saturating_add(1)));
    // The whole set once, from the button after the start round to the start itself; going back is
    // the same walk from its other end, the start left for last.
    let mut round: Vec<_> = after.iter().chain(before).collect();
    if !down {
        let start = from.and(round.pop());
        round.reverse();
        round.extend(start);
    }
    round
        .into_iter()
        .find(|widget| !widget.on)
        .map_or(Pressed::Stays, |widget| Pressed::Turns {
            annotation: widget.annotation,
            clicked: toggling(
                &field.name,
                widget.annotation,
                field.read_only,
                true,
                false,
                widget.on_state.as_deref(),
            ),
        })
}

/// What a check box or a radio button turned comes to where the page itself was not pressed — a key,
/// a control of the window's own placed over the widget, an assistive technology: the value and the
/// widget activated, as one edit, so that the reader's level for filling in a form holds for both
/// (ADR 10147). `at` is where the mouse button came up on such a control, in device pixels of the
/// viewport, and nothing for the others.
///
/// A click is both. ISO 32000-2 §12.5.6.19 has a widget state "\[a]n action that shall be performed
/// when the annotation is activated", and a form shows the fields that depend on a box, or
/// calculates from it, in that action: a box turned without it leaves the page in a state its
/// producer never provided for. The activation gives the widget §12.5.1's focus too, as the press
/// would (ADR 10109).
#[must_use]
pub fn turned(
    annotation: pdf_syntax::ObjectId,
    field: QualifiedName,
    entered: viewer_core::Entered,
    at: Option<(f32, f32)>,
) -> viewer_core::Command {
    viewer_core::Command::Edit(viewer_core::Edit::Turn {
        widget: annotation,
        field,
        value: entered,
        at,
    })
}

/// The option an up or down arrow selects, from `selected` among `count` options, or `None` where
/// there are none.
///
/// Table 199's `/K` runs when a person "modifies the selection in a scrollable list box", and
/// Adobe's `event.keyDown` says whether an arrow key made it (ADR 1762); the clause states no key,
/// so the step is this program's and the toolkits' convention (ADR 1786): one option after the
/// last selected, or one before the first, held at either end, the first option where nothing is
/// selected. An arrow selects that one option alone, a list of several included, as a native
/// list's arrow does.
#[must_use]
pub fn stepped(selected: &[usize], count: usize, down: bool) -> Option<usize> {
    let last = count.checked_sub(1)?;
    let step = if down {
        selected.iter().max().map(|at| at.saturating_add(1))
    } else {
        selected.iter().min().map(|at| at.saturating_sub(1))
    };
    Some(step.unwrap_or(0).min(last))
}

/// What a window says of having magnified the page by `wanted` so that its fields have room.
#[must_use]
pub fn enlarged(wanted: f32) -> String {
    format!("enlarged so that the fields have room: {wanted:.3} times")
}

#[cfg(test)]
mod tests {
    use super::{Clicked, toggling};
    use pdf_model::view::FieldName;
    use viewer_core::Entered;

    /// The widget the click reached.
    fn widget() -> pdf_syntax::ObjectId {
        pdf_syntax::ObjectId::new(9, 0)
    }

    /// A field with both of §14.9.3's names, so that a note is checked against the one it shows.
    fn named() -> FieldName {
        FieldName {
            qualified: "form1[0].page1[0].box[0]".into(),
            alternative: Some("Check box, unchecked".to_owned()),
        }
    }

    /// §12.7.5.2.3: the on state is a name the file invented, and it is what `/V` becomes; the edit
    /// names the widget, which the model makes that name (ADR 3362).
    #[test]
    fn turning_a_box_on_selects_the_widget_whose_appearance_dictionary_names_it() {
        assert_eq!(
            toggling(&named(), widget(), false, true, false, Some("Yes")),
            Clicked::Toggles {
                name: named(),
                value: "Yes".to_owned(),
                entered: Entered::Selected(widget()),
                annotation: widget(),
            }
        );
    }

    /// §12.7.5.2.3 names the off state and §12.7.5.2.4 gives it as the default value.
    #[test]
    fn turning_a_box_off_sends_the_name_the_clause_states() {
        assert_eq!(
            toggling(&named(), widget(), false, false, false, Some("Yes")),
            Clicked::Toggles {
                name: named(),
                value: "Off".to_owned(),
                entered: Entered::Text("Off".to_owned()),
                annotation: widget(),
            }
        );
    }

    /// Table 229 bit 15: "selecting the currently selected button has no effect".
    ///
    /// The flag reaches this function only for a radio button, which is the table's own first
    /// three words — so the same call with the flag clear is the arm above and not this one.
    #[test]
    fn a_radio_button_with_no_toggle_to_off_stays_on() {
        assert_eq!(
            toggling(&named(), widget(), false, false, true, Some("1")),
            Clicked::Stays { name: named() }
        );
        // And it does not stand in the way of turning one *on*, which is the half of the flag a
        // refusal keyed on the flag alone would have broken.
        assert_eq!(
            toggling(&named(), widget(), false, true, true, Some("1")),
            Clicked::Toggles {
                name: named(),
                value: "1".to_owned(),
                entered: Entered::Selected(widget()),
                annotation: widget(),
            }
        );
    }

    /// Table 227 bit 1 comes before every other answer, including the one that changes nothing.
    #[test]
    fn a_read_only_field_is_refused_before_the_clause_is_asked() {
        assert_eq!(
            toggling(&named(), widget(), true, true, false, Some("Yes")),
            Clicked::ReadOnly { name: named() }
        );
        assert_eq!(
            toggling(&named(), widget(), true, false, true, None),
            Clicked::ReadOnly { name: named() }
        );
    }

    /// A widget whose `/AP` names no on state has no name to send, and says so.
    #[test]
    fn a_widget_that_names_no_on_state_is_reported_rather_than_invented() {
        assert_eq!(
            toggling(&named(), widget(), false, true, false, None),
            Clicked::Unnamed { name: named() }
        );
    }

    /// The refusals say §14.9.3's name and the clause; a click that went through says nothing.
    #[test]
    fn every_refusal_is_named_and_nothing_else_is() {
        assert!(
            Clicked::ReadOnly { name: named() }
                .note()
                .is_some_and(
                    |said| said.contains("Check box, unchecked") && said.contains("Table 227")
                )
        );
        assert!(Clicked::Stays { name: named() }.note().is_some());
        assert!(Clicked::Unnamed { name: named() }.note().is_some());
        assert!(
            Clicked::Toggles {
                name: named(),
                value: "Yes".to_owned(),
                entered: Entered::Selected(widget()),
                annotation: widget(),
            }
            .note()
            .is_none()
        );
        assert!(Clicked::Pointed { name: named() }.note().is_none());
        assert!(Clicked::Page.note().is_none());
        // A text field or a choice is carried out in every host — a caret or a list where the
        // host draws the page, the keyboard given to the control where it placed one (ADR 1566).
        assert!(
            Clicked::Aimed {
                name: named(),
                annotation: pdf_syntax::ObjectId::new(7, 0),
            }
            .note()
            .is_none()
        );
    }
}
