//! §12.7's form as the controls Qt places over the page, what a person does in them, and
//! §12.5.1's focus among them (ADRs 0630, 1357; filed here by ADR 1908).

use viewer_core::{Answer, Command, Entered, FormField, PointerAction, Query};
use viewer_host::form::{Built, ControlKind, control_kind};
use viewer_host::native_window::NativeWindow as _;
use viewer_host::trace::Topic;
use viewer_host::{ControlFit, c_text};

use crate::bridge::ffi::{QtControl, QtMeasure, QtQuad};

use super::{Host, quad};

/// One control placed over the page, and which field's widget it is for.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "four independent flags of three tables (227, 229, 233), each read where one control \
              acts, and none a state of another"
)]
pub(super) struct Placement {
    /// The two names §14.9.3 makes a processor distinguish: one to address an edit to, one to say.
    ///
    /// §12.7.4.2's qualified name alone would name a field the way a *file* does rather than the
    /// way the clause says a user interface shall (ADR 0630).
    name: pdf_model::view::FieldName,
    /// The widget annotation, which with the name above identifies this control.
    annotation: pdf_syntax::ObjectId,
    /// What kind of control it is.
    kind: ControlKind,
    /// The appearance state §12.7.5.2.3 makes a check box's on value, where the file names one.
    on_state: Option<String>,
    /// Table 229 bit 15: whether clicking the selected radio button of a set turns it off.
    no_toggle_to_off: bool,
    /// Table 233 bit 27, `CommitOnSelChange`: whether a selection in this choice control is
    /// committed as soon as it is made rather than when the field is left.
    commit_on_selection: bool,
    /// Table 227 bit 1: "the field shall not be modified by the user".
    ///
    /// The control is disabled, so a person cannot reach it — and an assistive technology's click
    /// does not go through the control, which is why the flag has to be carried rather than left
    /// to the widget's own sensitivity (ADR 0630).
    read_only: bool,
    /// Table 227 bit 2, which the control's name is shown with.
    required: bool,
    /// What the control was made from, which decides whether the next frame keeps it (ADR 9750).
    pub(super) built: Built,
}

impl Host {
    /// A person finished with a line edit: Enter, or the keyboard taken elsewhere.
    ///
    /// Table 231 bit 13 clear restricts a field's text "to a single line", so Enter there is no
    /// character and commits, and a control losing the keyboard is Table 197's `/Bl` for a focus
    /// Qt moved rather than the page. A field the page's own focus move already committed commits
    /// nothing (ADR 1592).
    ///
    /// `enter` is whether Enter made the commit, which XFA 3.3 page 402 numbers (ADR 2755).
    pub(crate) fn commit_control(&mut self, index: usize, enter: bool) {
        if self.state.waits_for_its_document() {
            return;
        }
        let Some(placed) = self.placed.get(index) else {
            return;
        };
        let field = placed.name.qualified.clone();
        let by = if enter {
            viewer_core::Committing::Enter
        } else {
            viewer_core::Committing::Unstated
        };
        // §12.7.5.3's file-select control: the file its typed path names is read here, once,
        // rather than per keystroke (ADR 1216, ADR 3041).
        let kind = placed.kind.clone();
        let commit = self
            .state
            .showing
            .typed_paths
            .commit(Some(&kind), &field, by);
        if let Some(refusal) = &commit.refusal {
            self.say(&refusal.to_string());
        }
        for command in commit.commands {
            self.dispatch(command);
        }
    }

    /// Escape in a line edit: what was typed into its field is abandoned, XFA 3.3 page 402's
    /// example of a value "not committed", and the field shows what it showed before (ADR 2756).
    pub(crate) fn cancel_control(&mut self, index: usize) {
        if self.state.waits_for_its_document() {
            return;
        }
        let Some(placed) = self.placed.get(index) else {
            return;
        };
        let field = placed.name.qualified.clone();
        self.state.showing.typed_paths.cancel(&field);
        self.dispatch(Command::CancelField { field });
    }

    /// A person asked for the drop-down list of the combo box placed at `index` (ADR 2791).
    pub(crate) fn opening_list(&mut self, index: usize) {
        if !self.a_control_may_act() {
            return;
        }
        let Some(placed) = self.placed.get(index) else {
            return;
        };
        let field = placed.name.qualified.clone();
        self.dispatch(Command::OpeningList { field });
    }

    /// The list granted for the combo box placed at `index` is displayed (ADR 2791).
    pub(crate) fn opened_list(&mut self, index: usize) {
        if self.state.waits_for_its_document() {
            return;
        }
        let Some(placed) = self.placed.get(index) else {
            return;
        };
        let field = placed.name.qualified.clone();
        self.dispatch(Command::OpenedList { field });
    }

    /// The grant: the combo box placed for `field` is named to the window, which displays its
    /// list; a control gone since the press is a display that failed, which page 392 fires
    /// `postOpen` for too (ADR 2791).
    pub(crate) fn list_opens(&mut self, field: &pdf_model::view::QualifiedName) {
        let at = self
            .placed
            .iter()
            .position(|placed| placed.name.qualified == *field)
            .and_then(|at| i32::try_from(at).ok());
        match at {
            Some(at) => self.update.list_opens = at,
            None => self.dispatch(Command::OpenedList {
                field: field.clone(),
            }),
        }
    }

    /// A control's value was typed into.
    pub(crate) fn set_control(&mut self, index: usize, value: &str) {
        if !self.a_control_may_act() {
            return;
        }
        let Some(placed) = self.placed.get(index) else {
            return;
        };
        // The file may state a value past its own `/MaxLen`, and the control then takes no more
        // characters. A keystroke it refused is no edit: sent, the value would be held to the
        // limit and lose the rest (ADR 9929).
        if let ControlKind::Entry {
            max_len: Some(limit),
            ..
        } = &placed.kind
            && usize::try_from(*limit).is_ok_and(|limit| value.chars().nth(limit).is_some())
            && self
                .widgets()
                .nth(index)
                .and_then(|(field, _)| field.value.as_ref())
                .is_some_and(|held| as_the_editor_spells(&held.text) == as_the_editor_spells(value))
        {
            return;
        }
        let field = placed.name.qualified.clone();
        let value = match self
            .widgets()
            .nth(index)
            .and_then(|(field, _)| field.value.as_ref())
        {
            Some(held) if !held.obscured => c_text::with_its_breaks(&held.text, value),
            _ => value.to_owned(),
        };
        // §12.7.5.3's file-select control takes a *file* where every other text field takes text,
        // and it takes it at `commit_control` rather than here: a read per keystroke is the one
        // ADR 1216 rules out (ADR 3041).
        let kind = placed.kind.clone();
        let edit = self
            .state
            .showing
            .typed_paths
            .typed(Some(&kind), &field, Entered::Text(value));
        self.dispatch(Command::Edit(edit));
    }

    /// §12.7.5.4: which of Table 234's `/Opt` entries are selected now, committed at once where
    /// Table 233 bit 27 is set.
    ///
    /// An empty set is a field with nothing chosen, which the clause makes a real state — "\[t]he
    /// default value of V is null , indicating that no item is currently selected" — and not a
    /// reason to send nothing.
    pub(crate) fn choose_control(&mut self, index: usize, chosen: &[u32]) {
        if !self.a_control_may_act() {
            return;
        }
        let Some(placed) = self.placed.get(index) else {
            return;
        };
        let field = placed.name.qualified.clone();
        let commits = placed.commit_on_selection;
        let kind = placed.kind.clone();
        let chosen: Vec<usize> = chosen
            .iter()
            .filter_map(|index| usize::try_from(*index).ok())
            .collect();
        self.state.trace.say(
            Topic::Panel,
            format_args!("{field}: option(s) {chosen:?} of Table 234's /Opt selected"),
        );
        let edit =
            self.state
                .showing
                .typed_paths
                .typed(Some(&kind), &field, Entered::Chosen(chosen));
        self.dispatch(Command::Edit(edit));
        // ISO 32000-2 §12.7.5.4, Table 233 bit 27:
        //
        // > If this flag is on, then processing does not wait for leaving the field action to
        // > occur, but immediately proceeds to the third step.
        //
        // The third step is the commit that "triggers any actions associated with the entry or
        // changing of this data", which is the one `Command::CommitField` runs; with the bit clear
        // the selection waits for the field to be left, as typed text does (ADR 2816).
        if commits {
            let commit = self.state.showing.typed_paths.commit(
                Some(&kind),
                &field,
                viewer_core::Committing::Unstated,
            );
            for command in commit.commands {
                self.dispatch(command);
            }
        }
    }

    /// §12.7.5.2.3's check box or §12.7.5.2.4's radio button was clicked.
    ///
    /// The *name* the value takes is this side's, because it is a clause and not a widget:
    /// §12.7.5.2.3 makes `/V` select among Table 170's appearance states by name and the names
    /// are the file's own, so a host that sent "on" would be inventing one.
    ///
    /// **The rule is [`viewer_host::toggling`]**, shared with the other two windows and with this
    /// host's own accessibility click, so a `QCheckBox`'s `toggled` and an assistive technology's
    /// `DoAction` cannot come to different answers about one clause (ADR 0630). What this method
    /// still owns is the *index*, which is the one thing only a placed control knows.
    pub(crate) fn toggle_control(&mut self, index: usize, on: bool) {
        if !self.a_control_may_act() {
            return;
        }
        let Some(placed) = self.placed.get(index) else {
            return;
        };
        let annotation = placed.annotation;
        let at = self.clicked_at.take();
        let clicked = viewer_host::toggling(
            &placed.name,
            annotation,
            placed.read_only,
            on,
            placed.no_toggle_to_off,
            placed.on_state.as_deref(),
        );
        // `false`: the click did reach the control — it *is* the control's signal — so there is
        // nothing about a page coordinate to report.
        if let Some(said) = clicked.note() {
            self.say(&said);
        }
        match clicked {
            viewer_host::Clicked::Toggles { name, entered, .. } => {
                self.turn_the_box(viewer_host::form::turned(
                    annotation,
                    name.qualified,
                    entered,
                    at,
                ));
            }
            // A refusal leaves the field alone, and the `QAbstractButton` goes back to whatever
            // `Query::Fields` says on the next `applyUpdates` — which it does, unconditionally,
            // for exactly this reason. It was clicked all the same, so what its press and its
            // release do is done as a click on the page's own does it.
            viewer_host::Clicked::Stays { .. } | viewer_host::Clicked::Unnamed { .. } => {
                if let Some(at) = at {
                    for action in [PointerAction::Pressed, PointerAction::Released] {
                        self.dispatch(Command::Pointer { at, action });
                    }
                }
            }
            viewer_host::Clicked::ReadOnly { .. }
            | viewer_host::Clicked::Pointed { .. }
            | viewer_host::Clicked::Aimed { .. }
            | viewer_host::Clicked::Page => {}
        }
    }

    /// The pointer over the control placed at `index`, as [`Host::pointer`] takes it.
    ///
    /// **A check box's press and release are not told to the core**: the control says what it turned
    /// to, and that one edit does what the two do (ADR 10147). Where the button came up `within` the
    /// control is kept until then.
    pub(crate) fn pointer_on_control(
        &mut self,
        index: usize,
        x: f32,
        y: f32,
        action: u8,
        within: bool,
    ) {
        self.on_a_box = self.placed.get(index).is_some_and(|placed| {
            matches!(
                placed.kind,
                ControlKind::Check { .. } | ControlKind::Radio { .. }
            )
        });
        self.pointer(x, y, action);
        self.on_a_box = false;
        if !within {
            self.clicked_at = None;
        }
    }

    /// The widget annotations a control of Qt's stands over, which say their own focus on the
    /// accessibility bus (ADR 10055).
    pub(crate) fn controlled(&self) -> impl Iterator<Item = pdf_syntax::ObjectId> + '_ {
        self.placed.iter().map(|placed| placed.annotation)
    }

    /// Which placed control §12.5.1's focus is on, as its index in `placed`, or -1 for none.
    pub(crate) fn focused_control(&self) -> i32 {
        let Answer::Focus { object, .. } = self.state.viewer.query(Query::Focus) else {
            return -1;
        };
        self.placed
            .iter()
            .position(|placed| placed.annotation == object)
            .and_then(|index| i32::try_from(index).ok())
            .unwrap_or(-1)
    }

    /// Which placed control an assistive technology's click aimed the keyboard at, as its index in
    /// `placed`, or -1 for none; asked once after each drain, and answered once (ADR 1566).
    ///
    /// Resolved against the controls as they stand when C++ asks, after the drain's own updates
    /// have been applied, so the index is one into the controls C++ now holds. A widget no control
    /// stands over is said by name rather than dropped (trap 5).
    pub(crate) fn aimed_control(&mut self) -> i32 {
        let Some((name, annotation)) = self.aimed.take() else {
            return -1;
        };
        let found = self
            .placed
            .iter()
            .position(|placed| placed.annotation == annotation)
            .and_then(|index| i32::try_from(index).ok());
        if found.is_none() {
            let said = format!("the field {} has no control placed over it", name.shown());
            self.state
                .trace
                .say(Topic::Access, format_args!("refused: {said}"));
            // The name is the document's, and a terminal reads control sequences (ADR 4040).
            viewer_host::say!("note: {said}");
        }
        found.unwrap_or(-1)
    }

    /// Every control the window has just placed, measured against the rectangle it was given.
    ///
    /// The counting used to be in `cpp/window.cpp`, which meant the two native hosts computed the
    /// same finding twice from the same numbers and only one of them could offer a magnification.
    /// It is `viewer_host::ControlFit`'s now — `panel.rs`'s reason, and ADR 0346's: a mapping from
    /// rectangles to a number is not a statement about a document, and two hosts measuring the
    /// same thing must not be able to disagree about it.
    pub(crate) fn measured(&mut self, controls: &[QtMeasure]) {
        let mut fit = ControlFit::default();
        for control in controls {
            fit.record(
                (control.asked_width, control.asked_height),
                (control.minimum_width, control.minimum_height),
            );
        }
        let (placed, wider, taller, widest, tallest) = fit.counts();
        if placed == 0 {
            self.fit_magnification = None;
            return;
        }
        self.fit_magnification = self
            .showing_at()
            .and_then(|showing| fit.magnification(showing));
        self.state.trace.say(
            Topic::Panel,
            format_args!(
                "{wider} of {placed} control(s) wider than their /Rect (worst +{} on {} px), \
                 {taller} taller (worst +{} on {} px){}",
                widest.0,
                widest.1,
                tallest.0,
                tallest.1,
                match self.fit_magnification {
                    Some(wanted) => format!("; every control fits at {wanted:.3}, which `w` sends"),
                    None => String::from("; every control fits at this magnification"),
                }
            ),
        );
    }

    /// Every control the page's form wants.
    pub(crate) fn controls(&self) -> Vec<QtControl> {
        let mut controls = Vec::with_capacity(self.placed.len());
        let unanswered = self.state.fields_waiting();
        for (placed, (field, widget)) in self.placed.iter().zip(self.widgets()) {
            let (x, y, width, height) = viewer_host::bounds(widget.quad);
            let (kind, max_len, multi, editable) = describe_kind(&placed.kind);
            controls.push(QtControl {
                x,
                y,
                width,
                height,
                kind,
                annotation: widget.annotation.number,
                value: field
                    .value
                    .as_ref()
                    .map_or_else(String::new, |shown| shown.text.clone()),
                displayed: field.displayed.clone().unwrap_or_else(|| {
                    field
                        .value
                        .as_ref()
                        .map_or_else(String::new, |shown| shown.text.clone())
                }),
                obscured: field.value.as_ref().is_some_and(|shown| shown.obscured),
                unanswered: unanswered.contains(&field.name.qualified),
                read_only: field.read_only,
                on: widget.on || (on_by_value(&placed.kind) && widget.on_state.is_none()),
                words_turned: widget.words_turned,
                max_len,
                multi,
                editable,
                top: top_option(&placed.kind),
                named: shows_a_name(&placed.name),
                choose_file: viewer_host::may_choose_file(Some(&placed.kind)).is_ok(),
            });
        }
        controls
    }

    /// The controls to make again where they stand, answered once (ADR 9750).
    pub(crate) fn controls_made_again(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.remade)
    }

    /// §14.9.3's name of control `index` and Table 227 bit 2 beside it, as the window shows it on
    /// a control: its tooltip, and the name an assistive technology reads.
    ///
    /// **Made when it is shown** (ADR 4762): the window asks as the pointer rests on the control,
    /// and for each control while an assistive technology is listening. A field's name joins every
    /// ancestor's partial name, so text made for every control on every update held `d²/2`
    /// partial names for a chain `d` deep — about 512 GiB on review 2496's B01 chain.
    pub(crate) fn control_name(&self, index: usize) -> String {
        let Some(placed) = self.placed.get(index) else {
            return String::new();
        };
        let shown = placed.name.shown();
        if placed.required {
            return format!("{shown} (required)");
        }
        shown.into_owned()
    }

    /// The accessible name of control `index`: §14.9.3's name bounded, and Table 227 bit 2 beside
    /// it (`viewer_accessibility::control_name`, ADR 4926).
    ///
    /// The window sets it on every control while an assistive technology is listening, which is
    /// every control at once and not the one a person points at; so it is bounded where
    /// [`Self::control_name`], the tooltip of the one control shown, is the whole name.
    pub(crate) fn control_spoken(&self, index: usize) -> String {
        self.placed.get(index).map_or_else(String::new, |placed| {
            viewer_accessibility::control_name(&placed.name, placed.required)
        })
    }

    /// The field control `index` is placed for, by §12.7.4.2's qualified name.
    #[cfg(test)]
    pub(crate) fn control_field(&self, index: usize) -> Option<&pdf_model::view::QualifiedName> {
        self.placed.get(index).map(|placed| &placed.name.qualified)
    }

    /// The control placed for the field whose qualified name is `name`, where one is.
    #[cfg(test)]
    pub(crate) fn control_named(&self, name: &str) -> Option<usize> {
        self.placed
            .iter()
            .position(|placed| placed.name.qualified.eq_text(name))
    }

    /// Table 234's `/Opt` labels for one control.
    pub(crate) fn control_options(&self, index: usize) -> Vec<String> {
        match self.placed.get(index).map(|placed| &placed.kind) {
            Some(ControlKind::Combo { options, .. } | ControlKind::List { options, .. }) => {
                options.clone()
            }
            _ => Vec::new(),
        }
    }

    /// Which of them are selected.
    pub(crate) fn control_selection(&self, index: usize) -> Vec<u32> {
        let chosen: Vec<usize> = match self.placed.get(index).map(|placed| &placed.kind) {
            Some(ControlKind::Combo { selected, .. }) => selected.iter().copied().collect(),
            Some(ControlKind::List { selected, .. }) => selected.clone(),
            _ => Vec::new(),
        };
        chosen
            .into_iter()
            .filter_map(|index| u32::try_from(index).ok())
            .collect()
    }

    /// §12.5.1's focus ring: one quadrilateral, or none.
    ///
    /// A comment gone to in the list is ringed for a moment as what the keyboard is on is.
    pub(crate) fn focus(&self) -> Vec<QtQuad> {
        if let Some(ring) = self.comment_ring() {
            return vec![ring];
        }
        match self.state.viewer.query(Query::Focus) {
            Answer::Focus { quad: ring, .. } => vec![quad(ring)],
            _ => Vec::new(),
        }
    }

    /// Every widget a control was placed over, in the order the controls are in.
    fn widgets(&self) -> impl Iterator<Item = (&FormField, &viewer_core::FormWidget)> {
        self.fields.iter().flat_map(|field| {
            let kind = control_kind(&field.control);
            field
                .widgets
                .iter()
                .filter(move |widget| placement(field, widget, &kind).is_some())
                .map(move |widget| (field, widget))
        })
    }
}

/// The control one widget of one field becomes, or nothing where the page draws the field itself.
///
/// [`ControlKind::is_placed`] is the set, and it is the one `pdf_model::form::Control::is_delegable`
/// leaves on the page: a push-button's `/AP` is the producer's whole statement of what it looks
/// like, so a toolkit button in its place would be marks the producer did not draw — its click is
/// the pointer's and its key is `viewer_host::pressed`'s (ADR 1357). §12.7.5.5's signature has no
/// control to build and Table 226's absent `/FT` names none.
pub(super) fn placement(
    field: &FormField,
    widget: &viewer_core::FormWidget,
    kind: &ControlKind,
) -> Option<Placement> {
    match kind {
        kind if !kind.is_placed() => None,
        _ => Some(Placement {
            built: Built::of(field, widget)?,
            name: field.name.clone(),
            annotation: widget.annotation,
            kind: kind.clone(),
            on_state: widget.on_state.clone(),
            no_toggle_to_off: matches!(
                kind,
                ControlKind::Radio {
                    no_toggle_to_off: true,
                    ..
                }
            ),
            commit_on_selection: matches!(
                &field.control,
                pdf_model::form::Control::Choice(choice) if choice.commit_on_selection
            ),
            read_only: field.read_only,
            required: field.required,
        }),
    }
}

/// Which number the bridge carries for a control, and the three flags that go with it.
pub(super) fn describe_kind(kind: &ControlKind) -> (u8, i32, bool, bool) {
    match kind {
        ControlKind::Entry {
            multiline,
            password,
            max_len,
            // Table 231 bit 21 changes what the text *means* rather than what the control is.
            file_select: _,
        } => {
            // Table 231 bit 14 outranks bit 13: a field that is both is a password field, and a
            // password field is never multiline.
            let which = match (*password, *multiline) {
                (true, _) => 2,
                (false, true) => 1,
                (false, false) => 0,
            };
            let cap = max_len
                .and_then(|len| i32::try_from(len).ok())
                .unwrap_or(-1);
            (which, cap, false, false)
        }
        ControlKind::Check { .. } => (3, -1, false, false),
        ControlKind::Radio { .. } => (4, -1, false, false),
        ControlKind::Combo { editable, .. } => (6, -1, false, *editable),
        ControlKind::List { multi, .. } => (7, -1, *multi, false),
        // Unreachable: `placement` returns `None` for all three, so no control of any of them is
        // ever in `placed`. Answered rather than asserted away, because a refusal that cannot
        // happen still has to say something if it does.
        ControlKind::Push | ControlKind::Signature | ControlKind::Unstated => {
            (255, -1, false, false)
        }
    }
}

/// Table 234's `/TI` for a list box, and 0 for every other control.
///
/// The clause states it of the list rather than of the value — "the index in the Opt array of the
/// first option visible in the list" — so it decides where a scrollable list *starts*, which is a
/// question about the control and not about what is selected in it. `pdf-model` reads the entry and
/// the page's own appearance obeys it (ADR 0407); a host that started every list at row 0 would
/// show a different first option than the picture underneath it.
fn top_option(kind: &ControlKind) -> u32 {
    match kind {
        ControlKind::List { top, .. } => u32::try_from(*top).unwrap_or(0),
        _ => 0,
    }
}

/// Whether a control's on-ness comes from the field's value rather than the widget's state.
fn on_by_value(kind: &ControlKind) -> bool {
    match kind {
        ControlKind::Check { on } | ControlKind::Radio { on, .. } => *on,
        _ => false,
    }
}

/// Whether a control has a name to show: §14.9.3's `/TU`, or the field's own name where it states
/// none, either one not empty. Answered from the field tree's link, without making the text.
fn shows_a_name(name: &pdf_model::view::FieldName) -> bool {
    name.alternative.as_deref().map_or_else(
        || !name.qualified.is_empty(),
        |alternative| !alternative.is_empty(),
    )
}

/// `text` as a Qt text editor answers it, `asPlainText`'s rule in `cpp/window.cpp`: every line
/// break is a line feed and a no-break space a space. A value and what the control says of it are
/// compared so, because the value keeps the breaks its file states.
fn as_the_editor_spells(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace(['\r', '\u{2028}', '\u{2029}'], "\n")
        .replace('\u{a0}', " ")
}
