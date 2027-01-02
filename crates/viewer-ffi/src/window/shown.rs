//! What the window shows over and beside the page, read and committed through `quorra_window`:
//! the panels' rows, the controls placed over the page, §12.5.6.14's popups, and the shapes the
//! find bar, Annex O's highlight and the selection draw (RFC 0010 section 3.2a, ADR 2104).
//!
//! **What changed is a record and what it changed to is read**, which is `viewer-qt`'s update
//! flags beside its getters (ADR 0246) and this window's own shape (ADR 2088): a
//! `QUORRA_OWED_PANELS` says the rows are to be read again, a `QUORRA_OWED_CONTROLS` which of the
//! controls are to be rebuilt rather than moved (ADR 9750), a `QUORRA_OWED_POPUPS`
//! that a popup opened, closed or moved, and a `QUORRA_OWED_REPAINT` which of the page area's
//! frames, their places and the marks over them changed (`repainted`, ADR 2168). The rows
//! themselves cross as the handles the vocabulary layer already hands over, read through the same
//! [`Reads`].
//!
//! **A commit is addressed the way the toolkit windows address it**: a field by §12.7.4.2's
//! qualified name, a check box or radio button by its widget annotation, a layer by its group and
//! an attachment by its `/EmbeddedFiles` key. Each goes through the decision every window takes —
//! `viewer_host::TypedPaths` for §12.7.5.3's file-select field, `viewer_host::toggling` for
//! §12.7.5.2's two toggling kinds — so this window and the toolkits cannot answer one click two
//! ways.

use std::borrow::Cow;

use pdf_model::form::Control;
use pdf_model::view::Entered;
use pdf_syntax::ObjectId;
use viewer_core::{Answer, Command, FormField, Query};
use viewer_host::c_text;
use viewer_host::form::{Built, Remake, remake};
use viewer_host::native_window::NativeWindow;

use super::Window;
use super::owed::Owed;
use crate::{Matches, Reads, Status};

/// What the window last told its caller the page carries, so that a drain owes a rebuild only
/// where the set changed.
#[derive(Debug, Default)]
pub(super) struct Shown {
    /// The free text annotation whose editor the window owes or the caller has up, which
    /// `quorra_window_set_free_text` names back (ADR 8430), with the file it is an object of.
    pub(super) typing_into: Option<viewer_host::OpenedOver<(ObjectId, String)>>,
    /// The names `quorra_window_offer_detach` offered, which `quorra_window_detach` chooses from by
    /// position (ADR 8494), with the file whose they are: a name alone is another file's
    /// attachment as soon as that file is in front (ADR 9743).
    pub(super) offered_removal: Option<viewer_host::OpenedOver<Vec<String>>>,
    /// What each control placed over the page was made from (ADR 9750).
    pub(super) controls: Vec<Built>,
    /// What each of them was last told to show (ADR 11386).
    holds: Vec<Holds>,
    /// §12.5.6.14's open windows as the viewer last answered them.
    popups: Vec<viewer_core::PopupWindow>,
    /// The box of a note as the caller was last told of it.
    pub(super) note_box: Option<viewer_host::noting::Shown>,
    /// The strip of signatures and what lies over the page for it, the same way.
    pub(super) signatures: super::Signatures,
    /// What a screen reader is to say of the strip, until the caller reads it.
    pub(super) news_of_the_strip: std::cell::RefCell<Option<String>>,
    /// The pictures and the marks over them, as the last repaint told them (ADR 2168).
    pub(super) painted: super::repainted::Painted,
    /// The magnification at which every control on the page fits its `/Rect`, from what the
    /// caller last measured, where they do not fit now (ADR 2169).
    pub(super) fit: Option<f32>,
    /// The file the two above were told of: another file's are other controls, however alike its
    /// fields, and the caller is told so (ADR 9603).
    told_of: Option<viewer_host::native_window::Sitting>,
    /// Whether the caller shows the panel *What I Changed* stands in ([`Window::changes_in_sight`]).
    pub(super) changes: bool,
    /// Whether the caller shows the list of files ([`Window::files_in_sight`]).
    files: bool,
    /// The fields whose last change waited when the caller was last told of the controls: once one is
    /// made or given up the caller reads the values again (ADR 10263).
    waiting: Vec<pdf_model::view::QualifiedName>,
}

/// What a control over the page shows of its field: what an undo, a script or a calculation changes
/// under it without anybody touching it.
#[derive(Debug, PartialEq)]
struct Holds {
    value: Option<pdf_model::view::ShownValue>,
    displayed: Option<String>,
    /// Which of Table 234's `/Opt` are chosen.
    chosen: Vec<usize>,
    on: bool,
}

impl Holds {
    /// What each control over `fields` shows, in the order [`Built`] counts them in.
    fn of(fields: &[FormField]) -> Vec<Self> {
        let placed = fields.iter().filter(|field| field.control.is_delegable());
        placed
            .flat_map(|field| field.widgets.iter().map(move |widget| (field, widget)))
            .map(|(field, widget)| Self {
                value: field.value.clone(),
                displayed: field.displayed.clone(),
                chosen: match &field.control {
                    Control::Choice(choice) => choice.selected.clone(),
                    _ => Vec::new(),
                },
                on: widget.on,
            })
            .collect()
    }
}

impl Window {
    /// What the window's viewer answers, read as a `quorra_viewer *`'s would be (ADR 2104).
    #[must_use]
    pub const fn reads(&self) -> Reads<'_> {
        Reads::of(&self.state.viewer)
    }

    /// Why the list of the panel at `tab`, a place in [`crate::TABS`], is empty.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the panels, and [`Status::NoAnswer`] where the list is not empty or
    /// the document's outline is still being read.
    pub fn why_empty(&self, tab: usize) -> Result<Cow<'static, str>, Status> {
        use viewer_host::Tab;
        let tab = *crate::TABS.get(tab).ok_or(Status::OutOfRange)?;
        let nothing = |empty: bool| tab.nothing().filter(|_| empty);
        let why = match tab {
            Tab::Pages => nothing(self.reads().page_count() == Ok(0)),
            Tab::Files => nothing(self.reads().attachments().map_or(0, |files| files.len()) == 0),
            Tab::Comments => self.why_no_comments(),
            Tab::Finds => return self.why_no_finds().map(Cow::Owned).ok_or(Status::NoAnswer),
            Tab::Contents if self.state.preparing.is_some() => None,
            // The four a person says of a document stand there whether it says them or not.
            Tab::Document => nothing(self.reads().properties().is_err()),
            Tab::Contents | Tab::Layers | Tab::Articles => {
                viewer_host::panel::rows(tab, &self.state.viewer)
                    .and_then(|rows| viewer_host::panel::why_empty(tab, &rows))
            }
        };
        why.map(Cow::Borrowed).ok_or(Status::NoAnswer)
    }

    /// §12.7's fields with a widget on the page shown, those whose last change still waits behind a
    /// page's read marked: their values are from before it (ADR 10263).
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no document is focused.
    pub fn form(&self) -> Result<crate::form::Form, Status> {
        let waiting = self.state.fields_waiting();
        Ok(self.reads().fields()?.marking(&waiting))
    }

    /// Every occurrence of what the find bar holds on the page shown, and none while it holds
    /// nothing — `viewer-qt`'s `matches`, asked on every repaint because it reads a readback that
    /// is already there.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no document is focused.
    pub fn matches(&self) -> Result<Matches, Status> {
        if self.state.needle.is_empty() {
            return Ok(Matches::new(Vec::new()));
        }
        self.reads().find(&self.state.needle)
    }

    /// Shows the page a thumbnail row names, by its zero-based index (§12.3.4).
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no document is focused; [`Status::OutOfRange`] where its
    /// page list contains no such index. A refused index leaves the current page unchanged.
    pub fn go_to_page(&mut self, page: usize) -> Result<(), Status> {
        if page >= self.reads().page_count()? {
            return Err(Status::OutOfRange);
        }
        self.dispatch(Command::GoTo(viewer_core::PageTarget::Index(page)));
        self.settle();
        Ok(())
    }

    /// Activates an object: an outline item's or a thread's row, or a push-button's widget, whose
    /// look the producer drew and whose click is the page's (ADR 1357). A widget a click would not
    /// reach, read-only or hidden, does nothing, and that is said by its field's name (ADR 10108).
    pub fn activate(&mut self, number: u32, generation: u16) {
        if self.a_row_may_act() {
            self.dispatch(Command::Activate(ObjectId::new(number, generation)));
        }
        self.settle();
    }

    /// A text control's or an editable combo box's text, as typed. §12.7.5.3's file-select field
    /// takes the file the text names at its commit rather than here, which
    /// `viewer_host::TypedPaths` keeps the path for (ADR 1216, ADR 3041).
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no field of that name has a widget on the page shown.
    pub fn set_field_text(&mut self, field: &str, text: String) -> Result<(), Status> {
        let found = self.field(field)?;
        if !self.a_control_may_act() {
            return Ok(());
        }
        let kind = viewer_host::control_kind(&found.control);
        // The caller was given the value as a C string holds it (ADR 10547).
        let text = match &found.value {
            Some(value) if !value.obscured => c_text::typed_over(&value.text, &text),
            _ => text,
        };
        let edit = self.state.showing.typed_paths.typed(
            Some(&kind),
            &found.name.qualified,
            Entered::Text(text),
        );
        self.dispatch(Command::Edit(edit));
        self.settle();
        Ok(())
    }

    /// §12.7.5.4: which of Table 234's `/Opt` entries are selected now; none is a field with
    /// nothing chosen, which the clause makes `/V`'s null default rather than a reason to send
    /// nothing.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no field of that name has a widget on the page shown.
    pub fn set_field_options(&mut self, field: &str, chosen: Vec<usize>) -> Result<(), Status> {
        self.edit_field(field, Entered::Chosen(chosen))
    }

    /// Empties a field: §12.7.6.3's "its V entry shall be removed".
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no field of that name has a widget on the page shown.
    pub fn clear_field(&mut self, field: &str) -> Result<(), Status> {
        self.edit_field(field, Entered::Cleared)
    }

    /// A control finished with: Enter in a single-line field, or the keyboard taken elsewhere,
    /// which is Table 197's `/Bl` for a focus the caller moved rather than the page (ADR 1592).
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no field of that name has a widget on the page shown.
    pub fn commit_field(&mut self, field: &str) -> Result<(), Status> {
        self.commit_field_by(field, viewer_core::Committing::Unstated)
    }

    /// [`Self::commit_field`] where the caller knows Enter made the commit, which XFA 3.3 page
    /// 402 numbers (ADR 2755).
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no field of that name has a widget on the page shown.
    pub fn commit_field_on_enter(&mut self, field: &str) -> Result<(), Status> {
        self.commit_field_by(field, viewer_core::Committing::Enter)
    }

    fn commit_field_by(&mut self, field: &str, by: viewer_core::Committing) -> Result<(), Status> {
        let found = self.field(field)?;
        if self.state.waits_for_its_document() {
            return Ok(());
        }
        let kind = viewer_host::control_kind(&found.control);
        // §12.7.5.3's file-select field: the file its typed path names is read here, once (ADR
        // 3041), and a refusal abandons the typing rather than committing a path with nothing
        // behind it.
        let commit = self
            .state
            .showing
            .typed_paths
            .commit(Some(&kind), &found.name.qualified, by);
        if let Some(refusal) = &commit.refusal {
            self.say(&refusal.to_string());
        }
        for command in commit.commands {
            self.dispatch(command);
        }
        self.settle();
        Ok(())
    }

    /// Escape in a placed control: what was typed into the field is abandoned, XFA 3.3 page 402's
    /// example of a value "not committed", and the field shows what it showed before (ADR 2756).
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no field of that name has a widget on the page shown.
    pub fn cancel_field(&mut self, field: &str) -> Result<(), Status> {
        // The field found is named by the field tree's link, which the command carries (ADR 4933).
        let field = self.field(field)?.name.qualified;
        if self.state.waits_for_its_document() {
            return Ok(());
        }
        self.state.showing.typed_paths.cancel(&field);
        self.dispatch(Command::CancelField { field });
        self.settle();
        Ok(())
    }

    /// A person asked for a choice field's drop-down list, by its symbol or its key sequence: the
    /// list is displayed when `QUORRA_OWED_LIST_OPENS` is owed and not before, once a hybrid
    /// form's `preOpen` has run (XFA 3.3 page 392; ADR 2791).
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no field of that name has a widget on the page shown.
    pub fn opening_list(&mut self, field: &str) -> Result<(), Status> {
        // The field found is named by the field tree's link, which the command carries (ADR 4933).
        let field = self.field(field)?.name.qualified;
        if !self.a_control_may_act() {
            return Ok(());
        }
        self.dispatch(Command::OpeningList { field });
        self.settle();
        Ok(())
    }

    /// The list `QUORRA_OWED_LIST_OPENS` granted is shown, or could not be: a hybrid form's
    /// `postOpen` (XFA 3.3 page 392; ADR 2791).
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no field of that name has a widget on the page shown.
    pub fn opened_list(&mut self, field: &str) -> Result<(), Status> {
        // The field found is named by the field tree's link, which the command carries (ADR 4933).
        let field = self.field(field)?.name.qualified;
        self.dispatch(Command::OpenedList { field });
        self.settle();
        Ok(())
    }

    /// §12.7.5.2.3's check box or §12.7.5.2.4's radio button, by its widget, was clicked to `on`.
    ///
    /// The appearance-state name the value takes is the file's own, chosen by
    /// `viewer_host::toggling` for every window; a refusal it states — read-only, or a selected
    /// radio button that `NoToggleToOff` keeps — is said, and the field is left alone. The value
    /// and the widget's own actions are one edit: undone together, and asked about once
    /// (ADR 10147).
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no widget on the page shown is that annotation, and
    /// [`Status::WrongKind`] where it is not a check box's or a radio button's.
    pub fn toggle_field(&mut self, number: u32, generation: u16, on: bool) -> Result<(), Status> {
        let annotation = ObjectId::new(number, generation);
        let fields = self.fields_on_the_page();
        let (field, widget) = fields
            .iter()
            .find_map(|field| {
                field
                    .widgets
                    .iter()
                    .find(|widget| widget.annotation == annotation)
                    .map(|widget| (field, widget))
            })
            .ok_or(Status::NoAnswer)?;
        let no_toggle_to_off = match viewer_host::control_kind(&field.control) {
            viewer_host::ControlKind::Check { .. } => false,
            viewer_host::ControlKind::Radio {
                no_toggle_to_off, ..
            } => no_toggle_to_off,
            _ => return Err(Status::WrongKind),
        };
        if !self.a_control_may_act() {
            return Ok(());
        }
        let clicked = viewer_host::toggling(
            &field.name,
            annotation,
            field.read_only,
            on,
            no_toggle_to_off,
            widget.on_state.as_deref(),
        );
        if let Some(said) = clicked.note() {
            self.say(&said);
        }
        if let viewer_host::Clicked::Toggles { name, entered, .. } = clicked {
            self.turn_the_box(viewer_host::form::turned(
                annotation,
                name.qualified,
                entered,
                None,
            ));
        }
        self.settle();
        Ok(())
    }

    /// §8.11's switch on a layer's row was moved.
    ///
    /// Table 99's `/Locked` puts a group's state out of reach of an interactive processor's user
    /// interface. The model refuses the click as well; this is the second half of the clause, said
    /// where the command would be sent, as `viewer-qt` says it.
    pub fn set_group(&mut self, number: u32, generation: u16, on: bool) {
        let group = ObjectId::new(number, generation);
        let layers = match self.state.viewer.query(Query::Layers) {
            Answer::Layers(layers) => layers,
            _ => Vec::new(),
        };
        if locked(&layers, group) {
            self.say("that group is locked (Table 99) and its state cannot be changed");
        } else {
            self.switch_the_layer(group, on);
        }
        self.settle();
    }

    /// §7.11.4: an attachment's row was activated, and the file it names is taken out — written,
    /// or opened beside under the level the window holds (ADR 1331).
    pub fn extract(&mut self, name: String) {
        if self.a_row_may_act() {
            self.dispatch(Command::Extract { name });
        }
        self.settle();
    }

    /// The list of files is on the caller's screen, or is no longer: once it is, every file the
    /// document carries is looked for, and the panel is owed again when they are found (ADR 11687).
    pub fn files_in_sight(&mut self, in_sight: bool) {
        self.shown.files = in_sight;
        self.owe_the_panels();
        self.settle();
    }

    /// The panels the window owes, as the one record that names those to be built again: once
    /// the core has the window's document in front, since the caller asks as soon as it is told.
    pub(super) fn owe_the_panels(&mut self) {
        self.owe_the_list_of_changes();
        self.look_for_every_file(self.shown.files);
        let owed = self.state.take_the_panels_owed();
        if owed.is_empty() {
            return;
        }
        self.told_of_the_changes(&owed);
        if owed.len() == viewer_host::Tab::ALL.len() {
            self.state.panels_built();
        }
        for tab in &owed {
            self.state.panel_is_built(*tab);
        }
        self.owing.owe(Owed::Panels(std::array::from_fn(|at| {
            owed.contains(&crate::TABS[at])
        })));
    }

    /// What changed of the controls and the popups since the caller was last told, owed as the
    /// record that says so — compared rather than inferred from `Event::Damage`, which is "a bound
    /// on what changed" and not a list (ADR 0244 finding 5).
    pub(super) fn owe_what_moved(&mut self) {
        if self.state.waits_for_its_document() {
            return;
        }
        let fields = self.fields_on_the_page();
        let sitting = Some(self.state.showing.sitting());
        let another = self.shown.told_of != sitting;
        self.shown.told_of = sitting;
        let remade = if another {
            Remake::Everything
        } else {
            remake(&self.shown.controls, &fields)
        };
        let waiting = self.state.fields_waiting();
        let done = self
            .shown
            .waiting
            .iter()
            .any(|field| !waiting.contains(field));
        self.shown.waiting = waiting;
        let holds = Holds::of(&fields);
        let others = holds != self.shown.holds;
        self.shown.holds = holds;
        // Nobody else tells the caller of a value that changed without a hand on its control: the page
        // draws no field a control stands over, so its picture is the same one.
        if remade == Remake::Nothing && (done || others) && !self.shown.controls.is_empty() {
            let count = self.shown.controls.len();
            self.owing.owe(Owed::Controls(vec![false; count]));
        }
        if remade != Remake::Nothing {
            let had_none = self.shown.controls.is_empty();
            self.shown.controls = fields
                .iter()
                .flat_map(|field| {
                    field
                        .widgets
                        .iter()
                        .filter_map(move |widget| Built::of(field, widget))
                })
                .collect();
            let count = self.shown.controls.len();
            // Another file's page with no control, after one with none, changes nothing.
            if !had_none || count > 0 {
                self.owing.owe(Owed::Controls(match remade {
                    Remake::These(places) => {
                        (0..count).map(|place| places.contains(&place)).collect()
                    }
                    Remake::Everything | Remake::Nothing => vec![true; count],
                }));
            }
        }
        let popups = match self.state.viewer.query(Query::Popups) {
            Answer::Popups(windows) => windows,
            _ => Vec::new(),
        };
        let popups = viewer_host::noting::beside_the_popups(&mut self.state, popups);
        self.owe_the_box();
        self.owe_the_signatures();
        if popups != self.shown.popups || another && !popups.is_empty() {
            self.shown.popups = popups;
            self.owing.owe(Owed::Popups);
        }
    }

    /// What the caller measured of each control it placed: the rectangle it asked the control to
    /// occupy and the least the toolkit says the control can be, `[asked width, asked height,
    /// minimum width, minimum height]` in logical pixels — `viewer-qt`'s `measured`, through
    /// `viewer_host::ControlFit` so that no two windows can disagree about the number (ADRs 0245,
    /// 2169). Answers the magnification at which every control fits, where they do not fit now,
    /// which is what `w` sends.
    pub fn controls_measured(&mut self, measured: &[[i32; 4]]) -> Option<f32> {
        let mut fit = viewer_host::ControlFit::default();
        for [asked_width, asked_height, least_width, least_height] in measured {
            fit.record((*asked_width, *asked_height), (*least_width, *least_height));
        }
        self.shown.fit = self
            .showing_at()
            .and_then(|showing| fit.magnification(showing));
        self.shown.fit
    }

    /// `w`: the page magnified until every control fits, from the caller's last measure, or a
    /// sentence saying they already do — `viewer-qt`'s answer, said in its words.
    pub(super) fn fit_the_controls(&mut self) {
        match self.shown.fit {
            Some(wanted) => {
                self.say(&format!(
                    "enlarged so that the fields have room: {wanted:.3} times"
                ));
                self.dispatch(Command::Zoom {
                    zoom: viewer_core::Zoom::Scale(wanted),
                    at: None,
                });
            }
            None => self.say("every field on this page has room as it is"),
        }
    }

    /// The magnification the page in front is drawn at, in `viewer_core::Zoom::Scale`'s units —
    /// logical pixels per unit of user space — as `viewer-qt`'s `showing_at` reads it.
    fn showing_at(&self) -> Option<f32> {
        let Answer::Page { index, .. } = self.state.viewer.query(Query::CurrentPage) else {
            return None;
        };
        let Answer::Geometry(geometry) = self.state.viewer.query(Query::PageGeometry(index)) else {
            return None;
        };
        let display = if self.scale.is_finite() && self.scale >= 1.0 {
            self.scale
        } else {
            1.0
        };
        let logical = geometry.scale / display;
        (logical.is_finite() && logical > 0.0).then_some(logical)
    }

    /// One edit to a field the page shows, by name.
    fn edit_field(&mut self, field: &str, value: Entered) -> Result<(), Status> {
        // The field found is named by the field tree's link, which the command carries (ADR 4933).
        let found = self.field(field)?;
        if !self.a_control_may_act() {
            return Ok(());
        }
        let kind = viewer_host::control_kind(&found.control);
        let edit = self
            .state
            .showing
            .typed_paths
            .typed(Some(&kind), &found.name.qualified, value);
        self.dispatch(Command::Edit(edit));
        self.settle();
        Ok(())
    }

    /// The field of that qualified name with a widget on the page shown.
    fn field(&self, qualified: &str) -> Result<FormField, Status> {
        self.fields_on_the_page()
            .into_iter()
            .find(|field| field.name.qualified == qualified)
            .ok_or(Status::NoAnswer)
    }

    /// §12.7's fields with a widget on the page shown.
    fn fields_on_the_page(&self) -> Vec<FormField> {
        match self.state.viewer.query(Query::Fields) {
            Answer::Fields(fields) => fields,
            _ => Vec::new(),
        }
    }
}

/// Whether `/Order` holds `group` as a locked group, at any depth.
fn locked(layers: &[viewer_core::Layer], group: ObjectId) -> bool {
    layers.iter().any(|layer| match layer {
        viewer_core::Layer::Group {
            group: held,
            locked,
            ..
        } => *held == group && *locked,
        viewer_core::Layer::Collection { children, .. } => locked(children, group),
    })
}
