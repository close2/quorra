//! §12.7.5.4's open list: drawing it, scrolling it with the arrows and committing a row.

use viewer_core::{Answer, Command, Edit, Entered, Query};
use viewer_host::form::{ControlKind, control_kind};

use super::{Aim, Choosing, Pressed};
use crate::app::App;

impl App {
    /// The choice field at a point, whose options §12.7.5.4 has a person choose among.
    ///
    /// **This is the control, not a decoration.** A tier-1 host places a `GtkDropDown` or a
    /// `QComboBox` and a person picks a row out of it; this host draws the page's own appearance,
    /// so until now the *only* value it could give a choice field was characters — which Table 233
    /// bit 19 admits for one combo box in two and no list box at all. Both of §12.7.5.4's forms
    /// list their options here, because the clause's two controls differ in how the options are
    /// shown and not in whether a person may choose one.
    ///
    /// `None` where the point is on no choice field a person may choose in; the caller presses the
    /// widget first ([`Self::open_choices`]).
    pub(crate) fn lists_choices(&self, at: (f32, f32)) -> Option<Pressed> {
        let pressed = self.control_at(at).filter(|pressed| {
            matches!(
                pressed.kind,
                ControlKind::Combo { .. } | ControlKind::List { .. }
            )
        })?;
        // Table 227 bit 1: "the field shall not be modified by the user". Checked here as well as
        // in the core for `App::toggle_button`'s reason — the core refuses the edit, and a program
        // that opened a list nothing could be picked out of looks broken rather than obedient.
        if pressed.read_only {
            viewer_host::tell!("note: the field {} is read-only (Table 227)", pressed.field);
            return None;
        }
        Some(pressed)
    }

    /// Opens the list of the choice field [`Self::lists_choices`] found.
    pub(crate) fn open_choices(&mut self, pressed: Pressed) {
        let choosing = Choosing {
            field: pressed.field,
            annotation: pressed.annotation,
            first: None,
            cursor: None,
        };
        // A drop-down's opening is asked for and displayed at its grant, because XFA 3.3 page
        // 392's `preOpen` runs before the display and may change what the list shows or decline
        // it; a list box (Table 233 bit 18 clear) is displayed whenever the field is, and drops
        // nothing down (ADR 2791).
        if matches!(pressed.kind, ControlKind::Combo { .. }) {
            let field = choosing.field.clone();
            self.list_asked = Some(choosing);
            self.dispatch(Command::OpeningList { field });
            return;
        }
        self.choosing = Some(choosing);
        self.redraw();
    }

    /// An up or down arrow in the editable combo box being typed into: the option it selects, and
    /// the caret at the end of the new value. Answers whether the field took the key.
    pub(crate) fn arrow_in_a_combo(&mut self, key: &winit::keyboard::Key<&str>) -> bool {
        use winit::keyboard::{Key, NamedKey};
        let arrow = match key {
            Key::Named(NamedKey::ArrowDown) => viewer_host::Key::Down,
            Key::Named(NamedKey::ArrowUp) => viewer_host::Key::Up,
            _ => return false,
        };
        // Only the typing in the focused widget: an arrow is asked of the focus.
        if !self.typing.is_some_and(|typing| {
            matches!(typing.target, super::Target::Field(_)) && typing.focused
        }) {
            return false;
        }
        let held = self.held_now();
        let page = viewer_host::Keyboard::Page;
        if viewer_host::pressed(&self.viewer, arrow, held).is_none() {
            return false;
        }
        let mode = viewer_host::Mode::of(&self.presenting);
        if let viewer_host::Decided::Fill(commands) = viewer_host::decide(
            viewer_ui::winit_input::SYSTEM,
            &self.viewer,
            arrow,
            held,
            mode,
            self.waiting(),
            page,
        ) {
            for command in commands {
                self.dispatch(command);
            }
            self.aim_at_focus();
        }
        true
    }

    /// Shows the options of the choice field §12.5.1's focus is on, which Space asked for.
    pub(crate) fn list_at_focus(&mut self) {
        let Answer::Focus { object, quad } = self.viewer.query(Query::Focus) else {
            return;
        };
        let Some(at) = self.place_on(object, quad) else {
            return;
        };
        // The focused widget and no other: a field lying over the middle of it would answer the
        // point, and its options are not the ones asked for.
        if let Some(pressed) = self
            .lists_choices(at)
            .filter(|pressed| pressed.annotation == object)
        {
            self.open_choices(pressed);
        }
    }

    /// `Event::ListOpens`: the drop-down list asked for is displayed now, and the core is told it
    /// is, which runs XFA 3.3 page 392's `postOpen`. A grant for a field this window did not ask
    /// about — a press since moved elsewhere — is told as a display that failed, which page 392
    /// fires `postOpen` for too (ADR 2791).
    pub(crate) fn list_opens(
        &mut self,
        field: pdf_model::view::QualifiedName,
        queue: &mut std::collections::VecDeque<Command>,
    ) {
        if let Some(opening) = self.list_asked.take_if(|opening| opening.field == field) {
            self.choosing = Some(opening);
            self.redraw();
        }
        queue.push_back(Command::OpenedList { field });
    }

    /// §12.7.5.4's open list: where its rows are, and which control they belong to.
    ///
    /// Re-derived per frame and per press rather than kept, which is [`Choosing`]'s own reason:
    /// the page moves under an open list, and one derivation used for both the drawing and the
    /// hit test is what keeps the row shown and the row picked the same row.
    pub(crate) fn choices(&self) -> Option<(viewer_ui::chrome::ChoiceList, ControlKind)> {
        let choosing = self.choosing.as_ref()?;
        let chrome = self.chrome.as_ref()?;
        let window = self.window()?;
        let Answer::Fields(fields) = self.viewer.query(Query::Fields) else {
            return None;
        };
        let field = fields
            .iter()
            .find(|field| field.name.qualified == choosing.field)?;
        let widget = field
            .widgets
            .iter()
            .find(|widget| widget.annotation == choosing.annotation)?;
        let kind = control_kind(&field.control);
        // Where the list starts. Table 234's `/TI` is the clause's own answer for a scrollable
        // list box — "the index in the Opt array of the first option visible in the list" — and it
        // says nothing about a drop-down, so a combo box starts where its value is: a list that
        // opened at row 0 with the selection forty rows below would be showing the document's data
        // and hiding its answer.
        let (options, selected, first) = match &kind {
            ControlKind::Combo {
                options, selected, ..
            } => (
                options.clone(),
                selected.map_or_default(|index| vec![index]),
                selected.unwrap_or_default(),
            ),
            ControlKind::List {
                options,
                selected,
                top,
                ..
            } => (options.clone(), selected.clone(), *top),
            _ => return None,
        };
        let first = choosing.first.unwrap_or(first);
        // Device pixels of the *page's* viewport, which begins where the panel ends — the same one
        // addition every other overlay makes.
        #[expect(
            clippy::cast_precision_loss,
            reason = "a panel width in pixels, which is hundreds"
        )]
        let edge = self.inset() as f32;
        let mut quad = widget.quad;
        for x in quad.iter_mut().step_by(2) {
            *x += edge;
        }
        let list =
            viewer_ui::chrome::ChoiceList::of(chrome, quad, &options, &selected, first, window)?
                .with_cursor(choosing.cursor);
        Some((list, kind))
    }

    /// Takes §12.7.5.4's options off the screen.
    pub(crate) fn close_choices(&mut self) -> bool {
        if self.choosing.take().is_none() {
            return false;
        }
        self.redraw();
        true
    }

    /// A press while §12.7.5.4's options are on the screen. Answers whether the list took it.
    ///
    /// A press on a row is the selection; a press anywhere else dismisses the list and goes no
    /// further, because a list that closed *and* acted on what was behind it would act on
    /// something the person pressing could not see.
    pub(crate) fn press_on_choices(&mut self, at: (f32, f32)) -> bool {
        let Some((list, kind)) = self.choices() else {
            return false;
        };
        #[expect(
            clippy::cast_precision_loss,
            reason = "a panel width in pixels, which is hundreds"
        )]
        let point = (at.0 + self.inset() as f32, at.1);
        let Some(option) = list.option_at(point) else {
            self.close_choices();
            return true;
        };
        let Some(choosing) = self.choosing.clone() else {
            return true;
        };
        let (value, stays) = match &kind {
            // Table 233 bit 22 set: "more than one of the field's option items may be selected
            // simultaneously". A press adds or removes one and the list stays up, because a person
            // choosing several has not finished after the first.
            ControlKind::List {
                selected,
                multi: true,
                ..
            } => {
                let mut chosen: Vec<usize> = selected.clone();
                if let Some(place) = chosen.iter().position(|held| *held == option) {
                    chosen.remove(place);
                } else {
                    chosen.push(option);
                    // Table 234's `/I` wants them "sorted in ascending order", and this is the
                    // list that becomes it.
                    chosen.sort_unstable();
                }
                (Entered::Chosen(chosen), true)
            }
            // "at most one item shall be selected", and a drop-down shows one value.
            _ => (Entered::Chosen(vec![option]), false),
        };
        if let Some(open) = self.choosing.as_mut() {
            open.cursor = Some(option);
        }
        self.chose(choosing.field, value, None);
        if !stays {
            self.close_choices();
        }
        self.redraw();
        true
    }

    /// An up or down arrow while §12.7.5.4's options are on the screen. Answers whether the list
    /// took it.
    ///
    /// On a list that selects one option, the arrow selects the next one
    /// ([`viewer_host::stepped`]) and the list stays up, scrolled where the option
    /// has left its rows. The window says the arrows are down for the edit alone —
    /// `Command::Keys` before it and after it — so the field's Table 199 `/K`, which runs when a
    /// person "modifies the selection in a scrollable list box", reads Adobe's `event.keyDown`
    /// true for this selection and false for a press (ADRs 1762, 1786). An arrow at the end of the
    /// list selects what is already selected, which modifies nothing and sends nothing.
    ///
    /// **On a list with Table 233 bit 22 set, an arrow moves the list's cursor and not its
    /// selection**: "more than one of the field's option items may be selected simultaneously",
    /// and an arrow that replaced several with one would lose what the person chose by pressing.
    /// Shift and an arrow adds the option the cursor reaches to the selection, and Space toggles
    /// the option the cursor is on ([`Self::space_on_choices`]). The keys are no clause's; they
    /// are a native multiple-selection list's (ADR 7938).
    pub(crate) fn arrow_on_choices(&mut self, down: bool) -> bool {
        let Some(choosing) = self.choosing.clone() else {
            return false;
        };
        let Some(kind) = self.choosing_kind() else {
            return false;
        };
        let (selected, count, first, multi) = match &kind {
            ControlKind::Combo {
                options, selected, ..
            } => (
                selected.map_or_default(|index| vec![index]),
                options.len(),
                selected.unwrap_or_default(),
                false,
            ),
            ControlKind::List {
                options,
                selected,
                top,
                multi,
            } => (selected.clone(), options.len(), *top, *multi),
            _ => return false,
        };
        let from = match (multi, choosing.cursor) {
            (true, Some(cursor)) => vec![cursor],
            _ => selected.clone(),
        };
        let Some(option) = viewer_host::stepped(&from, count, down) else {
            return true;
        };
        let first = choosing.first.unwrap_or(first);
        if let Some(open) = self.choosing.as_mut() {
            open.first = Some(viewer_ui::chrome::ChoiceList::showing(first, option, count));
            open.cursor = Some(option);
        }
        let chosen = if !multi {
            Some(vec![option])
        } else if self.shift && !selected.contains(&option) {
            let mut chosen = selected.clone();
            chosen.push(option);
            // Table 234's `/I`: "sorted in ascending order".
            chosen.sort_unstable();
            Some(chosen)
        } else {
            None
        };
        if let Some(chosen) = chosen.filter(|chosen| *chosen != selected) {
            viewer_host::tell!(
                "note: {}: option {option} of Table 234's /Opt selected with an arrow",
                choosing.field
            );
            self.chose(choosing.field, Entered::Chosen(chosen), Some(true));
        }
        self.redraw();
        true
    }

    /// Space while a multiple-selection list is on the screen: the option its cursor is on joins
    /// the selection or leaves it, as a press on that row does (ADR 7938). Answers whether the list
    /// took the key — a list selecting one option, or one no arrow has moved over, does not.
    pub(crate) fn space_on_choices(&mut self) -> bool {
        let Some(choosing) = self.choosing.clone() else {
            return false;
        };
        let Some(cursor) = choosing.cursor else {
            return false;
        };
        let Some(ControlKind::List {
            selected,
            multi: true,
            ..
        }) = self.choosing_kind()
        else {
            return false;
        };
        let mut chosen = selected;
        if let Some(place) = chosen.iter().position(|held| *held == cursor) {
            chosen.remove(place);
        } else {
            chosen.push(cursor);
            chosen.sort_unstable();
        }
        self.chose(choosing.field, Entered::Chosen(chosen), Some(false));
        self.redraw();
        true
    }

    /// Sends a selection a person made in an open list, and commits it at once where the field
    /// asks for that.
    ///
    /// Table 233 bit 27, `CommitOnSelChange`: "If set, the new value shall be committed as soon
    /// as a selection is made (commonly with the pointing device). In this case, supporting
    /// applications should not wait for the user to exit the field." With it clear the value
    /// waits for the focus to leave the field, which commits it there (ADR 1592). The commit is
    /// `Command::CommitField`, the focus staying on the field (ADR 7937).
    ///
    /// `keyed` says whether a key made the selection, and whether an arrow — `Command::Keys`
    /// around the edit, for Adobe's `event.keyDown` (ADR 1786) — or another key; `None` for a
    /// press.
    fn chose(
        &mut self,
        field: pdf_model::view::QualifiedName,
        value: Entered,
        keyed: Option<bool>,
    ) {
        let commits = self.commits_on_selection(&field);
        let held = |arrows| {
            Command::Keys(pdf_model::view::Keys {
                shift: self.shift,
                modifier: self.control,
                arrows,
            })
        };
        let arrow = keyed == Some(true);
        let (down, up) = (held(true), held(false));
        if arrow {
            self.dispatch(down);
        }
        self.dispatch(Command::Edit(Edit::SetField {
            field: field.clone(),
            value,
        }));
        if arrow {
            self.dispatch(up);
        }
        if commits {
            self.dispatch(Command::CommitField {
                field,
                by: viewer_core::Committing::Unstated,
            });
        }
    }

    /// The control of the field whose list is open, without the list's place on the screen: what
    /// a key does to a list is a question about its options, not its rows.
    fn choosing_kind(&self) -> Option<ControlKind> {
        let choosing = self.choosing.as_ref()?;
        let Answer::Fields(fields) = self.viewer.query(Query::Fields) else {
            return None;
        };
        fields
            .iter()
            .find(|field| field.name.qualified == choosing.field)
            .map(|field| control_kind(&field.control))
    }

    /// Table 233 bit 27 of the field named `field`, read off the control the model reads it into.
    fn commits_on_selection(&self, field: &pdf_model::view::QualifiedName) -> bool {
        let Answer::Fields(fields) = self.viewer.query(Query::Fields) else {
            return false;
        };
        fields
            .iter()
            .find(|one| one.name.qualified == *field)
            .is_some_and(|one| {
                matches!(
                    &one.control,
                    pdf_model::form::Control::Choice(choice) if choice.commit_on_selection
                )
            })
    }

    /// Reads §12.7.5.3's file-select control's file, where the field being left is one.
    ///
    /// Does nothing at all for every other field: its value is already in the log, put there by
    /// the keystrokes that typed it. `viewer_host::form::commit_of` is the decision, shared with
    /// the native hosts so that every window agrees about what a person's typing into such a field
    /// means and when its file is read (ADR 1216, ADR 3041).
    ///
    /// `false` where the file could not be read: the refusal is said, and the caller abandons the
    /// typing rather than committing a path with nothing behind it (trap 5).
    pub(super) fn commit_chosen_file(&mut self, aim: &Aim, value: &str) -> bool {
        let Aim::Field(field) = aim else { return true };
        let Answer::Fields(fields) = self.viewer.query(Query::Fields) else {
            return true;
        };
        let Some(kind) = fields
            .iter()
            .find(|one| one.name.qualified == *field)
            .map(|one| control_kind(&one.control))
        else {
            return true;
        };
        match viewer_host::commit_of(Some(&kind), field, value) {
            Ok(Some(edit)) => {
                self.dispatch(Command::Edit(edit));
                true
            }
            // An ordinary field, whose value every keystroke has already sent.
            Ok(None) => true,
            Err(refusal) => {
                viewer_host::tell!("note: {refusal}");
                false
            }
        }
    }
}
