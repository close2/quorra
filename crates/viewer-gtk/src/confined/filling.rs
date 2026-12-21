//! §12.7's controls and §12.5.6.14's windows over the confined window's pages, from what the
//! worker answered (ADRs 5141, 5142).
//!
//! **The controls are the in-process window's own**: [`crate::controls::build_all`] builds them
//! from `Query::Fields`' answer, [`crate::controls::place`] puts them over their widgets and
//! writes the field's value back, and a person's change comes back as the same
//! [`FieldChange`]s, sent to the worker's viewer as the same commands — `Edit::SetField` through
//! [`viewer_host::TypedPaths`], `Command::CommitField`, `Command::CancelField`, and
//! `Command::OpeningList` before a drop-down's list is displayed. The answer is the worker's:
//! the value the field *took* (§12.7.5.3's truncation, ADR 0197) and the appearance §12.7.4.3
//! made of it come back with the next exchange, the value in [`super::Heard`] and the
//! appearance in the frame, so this window shows what the document now holds and never what it
//! guessed.
//!
//! **The controls are the overlay's own children, placed by `get-child-position`**, where the
//! in-process window puts them in the `GtkFixed` its pages are in. The pointer's gestures are on
//! the page area here (ADR 5101), and a `GtkFixed` over that area would take every press for
//! itself, since GTK picks a widget by its whole box; a control placed by the overlay is picked
//! only where it is, so a press beside one still reaches the page.
//!
//! **A press on a control is the pointer's too** (ADR 5165): read off the raw events before the
//! control's own gesture claims it, and told to the worker's viewer as `Command::Pointer`, as the
//! in-process window's `pointer_through_a_control` tells its own (ADR 1752), so Table 194's `/D`
//! and `/U` and Table 197's `/Fo` and `/Bl` run in the worker.
//!
//! §12.5.6.14's windows go in a layer that takes no pointer, as the in-process window's do; a
//! press on the annotation that owns one reaches the worker's viewer as `Command::Pointer`, which
//! opens or closes it (§12.5.1), and the next exchange's `Query::Popups` shows it. A press on an
//! open window whose text is a note gives it the in-process window's editor
//! ([`crate::host::NoteEditor`], ADR 1726), every change sent as `Edit::SetNoteText`, and the
//! editor is drawn as the worker's answer then draws the window.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use gtk4::glib;
use gtk4::prelude::*;
use pdf_model::view::QualifiedName;
use viewer_core::{Command, Edit, PointerAction};

use super::ConfinedWindow;
use crate::controls::{self, FieldChange};

/// Where each control stands in the overlay, in logical pixels, which `get-child-position` reads.
pub(super) type Positions = Rc<RefCell<Vec<(gtk4::Widget, (f64, f64))>>>;

/// The overlay's placement of a control: its corner as [`Positions`] states it, at the size it asks
/// for, which [`controls::place`] made at least its widget's `/Rect`. `None` for every other child,
/// which the overlay places itself.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a control's corner is inside or beside a window, far inside i32's range, and GTK \
              allocates in whole logical pixels"
)]
pub(super) fn position_of(
    positions: &Positions,
    child: &gtk4::Widget,
) -> Option<gtk4::gdk::Rectangle> {
    let positions = positions.borrow();
    let (_, (x, y)) = positions.iter().find(|(widget, _)| widget == child)?;
    let (minimum, _) = child.preferred_size();
    Some(gtk4::gdk::Rectangle::new(
        x.round() as i32,
        y.round() as i32,
        minimum.width(),
        minimum.height(),
    ))
}

/// A press on one of §12.7's controls read off the raw events before the control sees it, told to
/// the worker's viewer, and passed on untouched (`ConfinedWindow::pointer_through_a_control`), as
/// the in-process window reads it (ADR 5165).
pub(super) fn connect_the_controls_presses(this: &Rc<RefCell<ConfinedWindow>>) {
    let raw = gtk4::EventControllerLegacy::new();
    raw.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let me = Rc::downgrade(this);
    raw.connect_event(move |controller, event| {
        let action = match event.event_type() {
            gtk4::gdk::EventType::ButtonPress => PointerAction::Pressed,
            gtk4::gdk::EventType::ButtonRelease => PointerAction::Released,
            _ => return glib::Propagation::Proceed,
        };
        let primary = event
            .downcast_ref::<gtk4::gdk::ButtonEvent>()
            .is_some_and(|button| button.button() == gtk4::gdk::BUTTON_PRIMARY);
        if let (true, Some(widget)) = (primary, controller.widget())
            && let Some((x, y)) = crate::host::in_widget(&widget, event)
        {
            later(&me, move |window| {
                window.pointer_through_a_control(x, y, action);
            });
        }
        glib::Propagation::Proceed
    });
    this.borrow().overlay.add_controller(raw);
}

/// `what` done to the window now, or from an idle where the window is already borrowed — GTK emits
/// a widget's signal from inside a call this window made — in order either way.
pub(super) fn later(
    me: &Weak<RefCell<ConfinedWindow>>,
    what: impl FnOnce(&mut ConfinedWindow) + 'static,
) {
    let Some(this) = me.upgrade() else {
        return;
    };
    if let Ok(mut window) = this.try_borrow_mut() {
        what(&mut window);
        return;
    }
    let me = me.clone();
    glib::idle_add_local_once(move || {
        if let Some(this) = me.upgrade() {
            what(&mut this.borrow_mut());
        }
    });
}

impl ConfinedWindow {
    /// The controls over the page, from the fields the worker last named: rebuilt only where the
    /// fields or their widgets changed, for [`crate::Host`]'s reason — a rebuild takes the
    /// keyboard from a person typing — and moved every exchange.
    pub(super) fn place_fields(&mut self) {
        let fields = viewer_host::form::fields(&self.heard);
        if controls::stale(&self.placed, &fields) {
            for placed in self.placed.drain(..) {
                self.overlay.remove_overlay(&placed.widget);
            }
            self.positions.borrow_mut().clear();
            let change = self.field_sink();
            // No accessibility bridge is up in this window, so no control is described to one.
            self.placed = controls::build_all(&fields, false, &self.suppress, &change);
            for placed in &self.placed {
                self.overlay.add_overlay(&placed.widget);
                // Under §12.5.6.14's windows and the chrome layer, as in the in-process window.
                placed
                    .widget
                    .insert_before(&self.overlay, Some(&self.popups));
            }
            self.trace.say(
                viewer_host::trace::Topic::Panel,
                format_args!(
                    "{} field(s) on the page, {} control(s) placed from the worker's answer",
                    fields.len(),
                    self.placed.len()
                ),
            );
        }
        let mut positions = Vec::with_capacity(self.placed.len().saturating_add(1));
        if !self.placed.is_empty() {
            let scale = self.viewport.map_or(1.0, |viewport| f64::from(viewport.2));
            let focused = GtkWindowExt::focus(&self.window);
            let _fit = controls::place(
                &self.placed,
                &fields,
                (scale, focused.as_ref()),
                &self.suppress,
                |widget, at| positions.push((widget.clone(), at)),
            );
        }
        // A note's editor is placed by its window's answer (`place_popups`), and kept here.
        let editor = self
            .note_editor
            .as_ref()
            .map(|editor| editor.frame.clone().upcast());
        positions.extend(
            self.positions
                .borrow()
                .iter()
                .filter(|(widget, _)| Some(widget) == editor.as_ref())
                .cloned(),
        );
        if positions.is_empty() && self.positions.borrow().is_empty() {
            return;
        }
        *self.positions.borrow_mut() = positions;
        self.overlay.queue_allocate();
    }

    /// §12.5.6.14's open windows, from the worker's last answer: rebuilt where they changed, since
    /// a window holds no keyboard and no half-typed value (`Host::place_popups`' reason). The note
    /// being typed into keeps its editor where its window is, drawn as the window now would draw
    /// it, so that a keystroke that changes the window's text does not take the keyboard away
    /// (ADR 1782); a window that closed or scrolled away takes its editor with it.
    pub(super) fn place_popups(&mut self) {
        let popups = viewer_host::popup::open(&self.heard);
        if popups == self.popups_shown {
            return;
        }
        for placed in self.popups_put.drain(..) {
            self.popups.remove(&placed.widget);
        }
        let scale = self.viewport.map_or(1.0, |viewport| f64::from(viewport.2));
        let windows = viewer_host::popup::windows(&popups);
        let editing = self.note_editor.as_ref().map(|editor| editor.note);
        for window in &windows {
            if let Some(editor) = self
                .note_editor
                .as_mut()
                .filter(|editor| window.note == Some(editor.note))
            {
                let at = editor.follow(window, scale);
                let frame = editor.frame.clone().upcast();
                self.put_the_editor(frame, at);
                continue;
            }
            let (x, y, ..) = window.place;
            let placed = crate::host::PlacedPopup::new(window, scale);
            self.popups
                .put(&placed.widget, f64::from(x) / scale, f64::from(y) / scale);
            self.popups_put.push(placed);
        }
        if !popups.is_empty() || !self.popups_shown.is_empty() {
            self.trace.say(
                viewer_host::trace::Topic::Panel,
                format_args!(
                    "{} of {} §12.5.6.14 popup window(s) placed from the worker's answer",
                    windows.len(),
                    popups.len()
                ),
            );
        }
        let editor_kept = editing.is_none() || windows.iter().any(|window| window.note == editing);
        self.popups_shown = popups;
        if !editor_kept {
            self.end_note();
        }
    }

    /// The note's editor at `at`, in logical pixels of the overlay, among the controls' positions.
    fn put_the_editor(&mut self, frame: gtk4::Widget, at: (f64, f64)) {
        let mut positions = self.positions.borrow_mut();
        positions.retain(|(widget, _)| *widget != frame);
        positions.push((frame, at));
        drop(positions);
        self.overlay.queue_allocate();
    }

    /// §12.5.6.14's popup "shall be used for editing the parent's text": a press on an open window
    /// whose text is a note a person may retype gives it an editor, and the press, its drag and its
    /// release go no further — the window is over the page, and the page saw no press. The
    /// in-process window's rule (ADR 1726), here over the worker's answer (ADR 5165). `at` is in
    /// device pixels, `logical` the same point in the page area's logical pixels.
    pub(super) fn a_note_takes(
        &mut self,
        at: (f32, f32),
        logical: (f64, f64),
        action: PointerAction,
    ) -> bool {
        match action {
            PointerAction::Pressed => {
                self.pressed_a_note = self
                    .popups_shown
                    .iter()
                    .rev()
                    .find(|window| viewer_host::covers(window.quad, at))
                    .and_then(|window| window.note);
                let Some(note) = self.pressed_a_note else {
                    return false;
                };
                let place = crate::host::note_place(
                    &self.popups,
                    &self.popups_shown,
                    &self.popups_put,
                    note,
                    logical,
                );
                self.edit_note(note, place);
                true
            }
            PointerAction::Dragged | PointerAction::Released if self.pressed_a_note.is_some() => {
                if action == PointerAction::Released {
                    self.pressed_a_note = None;
                }
                true
            }
            _ => false,
        }
    }

    /// Gives a person the note's text to type into, in its window's place: the in-process
    /// window's editor ([`crate::host::NoteEditor`]), every change sent to the worker's viewer as
    /// `Edit::SetNoteText`, whose answer — the window's text and runs — comes back with the next
    /// exchange and is what the editor is drawn as (ADR 5165).
    fn edit_note(&mut self, note: pdf_syntax::ObjectId, place: Option<usize>) {
        if self
            .note_editor
            .as_ref()
            .is_some_and(|editor| editor.note == note)
        {
            return;
        }
        self.end_note();
        let Some(window) = self
            .popups_shown
            .iter()
            .find(|window| window.note == Some(note))
        else {
            return;
        };
        let scale = self.viewport.map_or(1.0, |viewport| f64::from(viewport.2));
        let me = self.me.clone();
        let typed = move |text: String| {
            let edit = Command::Edit(Edit::SetNoteText {
                annotation: note,
                text,
            });
            later(&me, move |window| window.dispatch(edit));
        };
        let me = self.me.clone();
        let escaped = move || {
            let me = me.clone();
            glib::idle_add_local_once(move || later(&me, ConfinedWindow::end_note));
        };
        let (editor, at, said) =
            crate::host::NoteEditor::open(window, note, place, scale, typed, escaped);
        let frame: gtk4::Widget = editor.frame.clone().upcast();
        self.overlay.add_overlay(&frame);
        // Under the chrome layer, over the windows' layer, which takes no pointer: the editor is a
        // control a person clicks into, as a field's is.
        frame.insert_before(&self.overlay, Some(&self.chrome_layer));
        self.say(&said);
        editor.take_the_keyboard();
        self.note_editor = Some(editor);
        self.put_the_editor(frame, at);
        // The window under the editor is taken away by the next placement.
        self.popups_shown.clear();
        self.place_popups();
    }

    /// Takes the note's editor away and gives the keyboard back to the page.
    pub(super) fn end_note(&mut self) {
        let Some(editor) = self.note_editor.take() else {
            return;
        };
        let frame: gtk4::Widget = editor.frame.upcast();
        self.positions
            .borrow_mut()
            .retain(|(widget, _)| *widget != frame);
        self.overlay.remove_overlay(&frame);
        self.say("the keyboard is back on the page");
        self.popups_shown.clear();
        self.place_popups();
        self.area.grab_focus();
    }

    /// Whether the point, in the overlay's logical pixels, is over one of §12.7's controls this
    /// window placed — the control or a widget it is built of (`Host::in_a_control`).
    fn in_a_control(&self, x: f64, y: f64) -> bool {
        self.overlay
            .pick(x, y, gtk4::PickFlags::DEFAULT)
            .is_some_and(|picked| {
                self.placed
                    .iter()
                    .any(|placed| picked == placed.widget || picked.is_ancestor(&placed.widget))
            })
    }

    /// A press or a release of the primary button that one of §12.7's placed controls takes, told
    /// to the worker's viewer as the pointer's own: the press that went down on a control, and its
    /// release wherever it lands — the in-process window's `pointer_through_a_control` (ADRs 1752,
    /// 5165). GTK's own gesture inside an entry or a list claims the sequence before the page area
    /// sees it, so without this a field a person clicks into would raise none of Table 197's `/D`,
    /// `/U`, `/Fo` and `/Bl` in the worker — the events whose actions and scripts a form runs there.
    /// The keyboard stays with the control.
    pub(super) fn pointer_through_a_control(&mut self, x: f64, y: f64, action: PointerAction) {
        match action {
            PointerAction::Pressed if self.in_a_control(x, y) => self.pressed_a_control = true,
            PointerAction::Released if std::mem::take(&mut self.pressed_a_control) => {}
            _ => return,
        }
        let at = self.in_device_pixels(x, y);
        self.pointer = Some(at);
        self.dispatch(Command::Pointer { at, action });
    }

    /// What a control does when a person changes it: the in-process window's commands, sent to
    /// the worker (`Host::field_sink`'s arms, ADR 5141).
    ///
    /// A change can arrive while this window is already borrowed — GTK emits a control's signal
    /// from inside a call this window made — and is then carried out from an idle, in order.
    fn field_sink(&self) -> Rc<dyn Fn(FieldChange)> {
        let me = self.me.clone();
        Rc::new(move |change| {
            let Some(this) = me.upgrade() else {
                return;
            };
            if let Ok(mut window) = this.try_borrow_mut() {
                window.field_changed(change);
                return;
            }
            let me = me.clone();
            glib::idle_add_local_once(move || {
                if let Some(this) = me.upgrade() {
                    this.borrow_mut().field_changed(change);
                }
            });
        })
    }

    /// One change to a control, as commands to the worker's viewer.
    pub(super) fn field_changed(&mut self, change: FieldChange) {
        match change {
            FieldChange::Set { field, value } => {
                // §12.7.5.3's file-select control takes a file at its commit, read on this side,
                // which is the reader's own file and not the document (ADR 3041).
                let control = self.control_of(&field);
                let edit = self.typed_paths.typed(control.as_ref(), &field, value);
                self.dispatch(Command::Edit(edit));
            }
            FieldChange::Commit { field, enter } => {
                let by = if enter {
                    viewer_core::Committing::Enter
                } else {
                    viewer_core::Committing::Unstated
                };
                let control = self.control_of(&field);
                let commit = self.typed_paths.commit(control.as_ref(), &field, by);
                if let Some(refusal) = &commit.refusal {
                    self.say(&refusal.to_string());
                }
                for command in commit.commands {
                    self.dispatch(command);
                }
                if enter {
                    self.page_takes_the_keyboard();
                }
            }
            FieldChange::Cancel { field } => {
                self.typed_paths.cancel(&field);
                self.dispatch(Command::CancelField { field });
                self.page_takes_the_keyboard();
            }
            FieldChange::ListShown { field } => self.list_shown(field),
            FieldChange::Arrows { held } => self.tell_keys(held),
            FieldChange::Holds { .. } => self.place_fields(),
            FieldChange::Said(said) => self.say(&said),
        }
    }

    /// The keyboard back to the page, from an idle: GTK finishes its own handling of the key that
    /// asked for it after this returns (`Host::field_sink`'s Enter).
    fn page_takes_the_keyboard(&self) {
        let area = self.area.clone();
        glib::idle_add_local_once(move || {
            area.grab_focus();
        });
    }

    /// Shift, Control and the arrow, told to the worker's viewer where they changed, for the
    /// script that reads them at the field's next event (ADRs 1762, 1786).
    fn tell_keys(&mut self, arrows: bool) {
        let Some(keys) = crate::host::keys_held(arrows) else {
            return;
        };
        if keys != self.keys_told {
            self.keys_told = keys;
            self.dispatch(Command::Keys(keys));
        }
    }

    /// The control placed for `field`, where one is.
    fn control_of(&self, field: &QualifiedName) -> Option<viewer_host::ControlKind> {
        self.placed
            .iter()
            .find(|placed| placed.key.0 == *field)
            .map(|placed| placed.kind.clone())
    }

    /// A drop-down's list became visible (ADR 2791): the display the worker granted, which runs
    /// XFA 3.3 page 392's `postOpen`, or a person asking, which is taken down and asked for.
    fn list_shown(&mut self, field: QualifiedName) {
        if self
            .list_granted
            .take_if(|granted| *granted == field)
            .is_some()
        {
            self.dispatch(Command::OpenedList { field });
            return;
        }
        if let Some(popover) = self.list_popover(&field) {
            popover.popdown();
        }
        self.dispatch(Command::OpeningList { field });
    }

    /// `Event::ListOpens`: the grant, the list shown from an idle because showing it reports the
    /// showing, which reaches this window again (`Host::open_list`'s reason).
    pub(super) fn open_list(&mut self, field: QualifiedName) {
        let Some(popover) = self.list_popover(&field) else {
            // The control went with an exchange since the press: the display failed, which page
            // 392 fires `postOpen` for too.
            self.dispatch(Command::OpenedList { field });
            return;
        };
        self.list_granted = Some(field);
        glib::idle_add_local_once(move || popover.popup());
    }

    /// The popover of the drop-down control placed for `field`, where one is.
    fn list_popover(&self, field: &QualifiedName) -> Option<gtk4::Popover> {
        self.placed
            .iter()
            .find(|placed| placed.key.0 == *field)
            .and_then(|placed| controls::descendant_popover(&placed.widget))
    }
}
