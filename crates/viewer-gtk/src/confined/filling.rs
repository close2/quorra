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
use viewer_core::{Command, Edit, Entered, FormField, PointerAction};
use viewer_host::form::Remake;
use viewer_host::loading::field_changed_by;

use super::ConfinedWindow;
use crate::controls::{self, FieldChange, OnAControl, Placed};

/// Where each control stands in the overlay, in logical pixels, which `get-child-position` reads.
pub(super) type Positions = Rc<RefCell<Vec<(gtk4::Widget, (f64, f64))>>>;

/// Where the controls placed over `overlay`'s page stand: it asks these, and the window moves them.
pub(super) fn placed_in(overlay: &gtk4::Overlay) -> Positions {
    let positions = Positions::default();
    let placing = Rc::clone(&positions);
    overlay.connect_get_child_position(move |_, child| position_of(&placing, child));
    positions
}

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
    /// The controls over the page, from the fields the worker last named: all rebuilt only where
    /// the fields or their widgets changed, for [`crate::Host`]'s reason — a rebuild takes the
    /// keyboard from a person typing — made again one by one where a script changed what a control
    /// is made from (ADR 9750), and moved every exchange.
    pub(super) fn place_fields(&mut self) {
        self.place_fields_by(false);
    }

    /// [`Self::place_fields`] for a file that took the place of the one this tab showed: every
    /// control is made anew and no path typed for the other file is kept.
    ///
    /// Two copies of one form have the same fields over the same objects, so the answer alone does
    /// not tell them apart, and a control holds what was typed into it — a password's characters
    /// nowhere else (ADRs 9603, 9752). What a person did in a field while the batch that brought
    /// the file was out names the other file's field, so it is given up and said.
    pub(super) fn place_controls_afresh(&mut self) {
        self.typed_paths = viewer_host::TypedPaths::default();
        let before = self.held.len();
        self.held.retain(|command| {
            field_changed_by(command).is_none()
                && !matches!(
                    command,
                    Command::CommitField { .. }
                        | Command::CancelField { .. }
                        | Command::OpeningList { .. }
                        | Command::OpenedList { .. }
                )
        });
        if self.held.len() != before {
            self.say(
                "another file took this one's place while you were filling a field, and what you \
                 entered last is not in it",
            );
        }
        self.place_fields_by(true);
    }

    fn place_fields_by(&mut self, afresh: bool) {
        let fields = viewer_host::form::fields(&self.heard);
        // A field typed into whose control goes with the page is finished with, as in the
        // in-process windows (`NativeWindow::leave_the_fields_gone`, ADR 9986).
        for commit in self.typed_paths.commit_gone(&fields) {
            if let Some(refusal) = &commit.refusal {
                self.say(&refusal.to_string());
            }
            for command in commit.commands {
                self.dispatch(command);
            }
        }
        let remade = if afresh {
            Remake::Everything
        } else {
            controls::stale(&self.placed, &fields)
        };
        if let Remake::These(places) = &remade {
            self.make_again(&fields, places);
        }
        if remade == Remake::Everything {
            for placed in self.placed.drain(..) {
                self.overlay.remove_overlay(&placed.widget);
            }
            self.positions.borrow_mut().clear();
            let change = self.field_sink();
            self.placed = controls::build_all(&fields, &self.suppress, &change);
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
        if self.listened_to() {
            controls::named_aloud(&self.placed, &fields);
        }
        let mut positions = Vec::with_capacity(self.placed.len().saturating_add(1));
        if !self.placed.is_empty() {
            let scale = self.viewport.map_or(1.0, |viewport| f64::from(viewport.2));
            let focused = GtkWindowExt::focus(&self.window);
            let unanswered = self.unanswered();
            let _fit = controls::place(
                &self.placed,
                &fields,
                (scale, focused.as_ref()),
                &unanswered,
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

    /// Makes the controls at these places again, each where it stood (`Host::make_again`).
    ///
    /// A choice held behind the batch that is out names an option by its position in the list the
    /// old control showed, and the field has another list now, so it is given up and said: sent, it
    /// would choose whatever stands at that position.
    pub(super) fn make_again(&mut self, fields: &[FormField], places: &[usize]) {
        let change = self.field_sink();
        let focused = GtkWindowExt::focus(&self.window);
        for place in places {
            let made = controls::build_at(fields, *place, &self.suppress, &change);
            let (Some(standing), Some(made)) = (self.placed.get_mut(*place), made) else {
                continue;
            };
            let relisted = standing.lists_other_options_than(&made);
            let field = made.key.0.clone();
            let replaced = std::mem::replace(standing, made);
            let (was, now) = (&replaced.widget, &standing.widget);
            self.overlay.add_overlay(now);
            // In the old one's turn of the drawing order, under the windows and the chrome.
            now.insert_after(&self.overlay, Some(was));
            controls::takes_over(&replaced, standing, focused.as_ref(), &self.suppress);
            self.overlay.remove_overlay(was);
            if relisted && self.give_up_held_choices(&field) {
                self.say(&format!(
                    "the options of {field} changed before the choice reached it, so nothing was \
                     chosen"
                ));
            }
        }
        self.trace.say(
            viewer_host::trace::Topic::Panel,
            format_args!("{} control(s) made again where they stood", places.len()),
        );
    }

    /// Takes the choices held for `field` out of the queue, and says whether there were any.
    fn give_up_held_choices(&mut self, field: &QualifiedName) -> bool {
        let before = self.held.len();
        self.held.retain(|command| {
            !matches!(
                command,
                Command::Edit(Edit::SetField { field: held, value: Entered::Chosen(_) })
                    if held == field
            )
        });
        self.held.len() != before
    }

    /// The fields a person changed since what [`super::Heard`] holds was answered: those whose
    /// change is in the batch that is out, those whose change waits behind it (ADR 9749), and those a new
    /// worker has yet to be given (ADR 10619).
    fn unanswered(&self) -> Vec<QualifiedName> {
        self.changed_in_the_batch
            .iter()
            .chain(self.held.iter().filter_map(field_changed_by))
            .cloned()
            .chain(self.kept.fields_owed())
            .collect()
    }

    /// §12.5.6.14's open windows, from the worker's last answer: rebuilt where they changed, since
    /// a window holds no keyboard and no half-typed value (`Host::place_popups`' reason). The note
    /// being typed into keeps its editor where its window is, drawn as the window now would draw
    /// it, so that a keystroke that changes the window's text does not take the keyboard away
    /// (ADR 1782); a window that closed or scrolled away takes its editor with it.
    pub(super) fn place_popups(&mut self) {
        let popups = viewer_host::popup::open(&self.heard);
        let waits = self.note_editor.as_ref().is_some_and(|editor| {
            self.note_in_the_batch == Some(editor.note)
                || self.kept.owes_words_to(editor.note)
                || self.held.iter().any(|command| {
                    viewer_host::loading::note_changed_by(command) == Some(editor.note)
                })
        });
        let stands = |editor: &crate::host::NoteEditor| waits || editor.shows_what(&popups);
        if popups == self.popups_shown && self.note_editor.as_ref().is_none_or(stands) {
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
                let at = editor.follow(window, scale, waits);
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
        let editor_kept = editing.is_none_or(|note| {
            self.is_reopening(note) || windows.iter().any(|window| window.note == Some(note))
        });
        self.popups_shown = popups;
        if !editor_kept {
            self.end_note();
        }
    }

    /// Asks for the window of the note being typed into where a new worker has it closed: the click that
    /// opened it went to the dead one, and is not among what the new one is given. The editor stands
    /// until that is answered.
    pub(super) fn open_the_note_again(&mut self) {
        let Some(note) = self.note_editor.as_ref().map(|editor| editor.note) else {
            return;
        };
        let open = viewer_host::popup::open(&self.heard);
        if !open.iter().any(|window| window.note == Some(note))
            && let Some(worker) = self.worker.as_mut()
        {
            worker.reopening = Some(note);
            self.dispatch(Command::Activate(note));
        }
    }

    /// Whether [`Self::open_the_note_again`] asked for `note`'s window and has not been answered.
    fn is_reopening(&self, note: pdf_syntax::ObjectId) -> bool {
        self.worker
            .as_ref()
            .is_some_and(|worker| worker.reopening == Some(note))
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
    pub(super) fn edit_note(&mut self, note: pdf_syntax::ObjectId, place: Option<usize>) {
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
        let standing = self.kept.standing();
        let typed = move |text: String| {
            let edit = Command::Edit(Edit::SetNoteText {
                annotation: note,
                text,
            });
            // Another document may have come in this one's place by the time the letter is sent.
            later(&me, move |window| {
                if window.kept.standing() == standing {
                    window.dispatch(edit);
                } else {
                    window.say(viewer_host::annotating::TYPED_FOR_ANOTHER);
                }
            });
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

    /// The one of §12.7's controls this window placed that the point, in the overlay's logical
    /// pixels, is over — the control or a widget it is built of (`Host::control_at`).
    fn control_at(&self, x: f64, y: f64) -> Option<&Placed> {
        let picked = self.overlay.pick(x, y, gtk4::PickFlags::DEFAULT)?;
        self.placed
            .iter()
            .find(|placed| picked == placed.widget || picked.is_ancestor(&placed.widget))
    }

    /// A press or a release of the primary button that one of §12.7's placed controls takes, told
    /// to the worker's viewer as the pointer's own: the press that went down on a control, and its
    /// release wherever it lands — the in-process window's `pointer_through_a_control` (ADRs 1752,
    /// 5165). GTK's own gesture inside an entry or a list claims the sequence before the page area
    /// sees it, so without this a field a person clicks into would raise none of Table 197's `/D`,
    /// `/U`, `/Fo` and `/Bl` in the worker — the events whose actions and scripts a form runs there.
    /// The keyboard stays with the control.
    ///
    /// **A check box's and a radio button's are not told**: the control says what it turned to, and
    /// that one edit does what the press and the release do (ADR 10147).
    pub(super) fn pointer_through_a_control(&mut self, x: f64, y: f64, action: PointerAction) {
        let down = self.on_a_control;
        let on = OnAControl::pressed(self.control_at(x, y));
        match action {
            PointerAction::Pressed => self.on_a_control = on,
            PointerAction::Released => self.on_a_control = OnAControl::Nothing,
            PointerAction::Moved | PointerAction::Dragged => return,
        }
        let told = if action == PointerAction::Pressed {
            on
        } else {
            down
        };
        if !told.is_down() {
            return;
        }
        let at = self.in_device_pixels(x, y);
        self.pointer = Some(at);
        if told == OnAControl::PressedABox {
            if action == PointerAction::Released && on == OnAControl::PressedABox {
                self.on_a_control = OnAControl::ClickedABox(at);
            }
            return;
        }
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
            FieldChange::Turned {
                annotation,
                field,
                value,
            } => {
                let at = self.on_a_control.clicked();
                self.dispatch(viewer_host::form::turned(annotation, field, value, at));
            }
            // As the in-process window's: a button that keeps its value was clicked all the same.
            FieldChange::Stayed => {
                if let Some(at) = self.on_a_control.clicked() {
                    for action in [PointerAction::Pressed, PointerAction::Released] {
                        self.dispatch(Command::Pointer { at, action });
                    }
                }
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
    /// showing, which reaches this window again, and looked for there and not before, because the
    /// exchange that granted it may make the control again (`Host::open_list`'s reasons).
    pub(super) fn open_list(&mut self, field: QualifiedName) {
        self.list_granted = Some(field.clone());
        let me = self.me.clone();
        glib::idle_add_local_once(move || {
            let Some(this) = me.upgrade() else {
                return;
            };
            let popover = this.borrow().list_popover(&field);
            if let Some(popover) = popover {
                popover.popup();
                return;
            }
            // The control went with an exchange since the press: the display failed, which page
            // 392 fires `postOpen` for too.
            let mut window = this.borrow_mut();
            window.list_granted = None;
            window.dispatch(Command::OpenedList { field });
        });
    }

    /// The popover of the drop-down control placed for `field`, where one is.
    fn list_popover(&self, field: &QualifiedName) -> Option<gtk4::Popover> {
        self.placed
            .iter()
            .find(|placed| placed.key.0 == *field)
            .and_then(|placed| controls::descendant_popover(&placed.widget))
    }
}
