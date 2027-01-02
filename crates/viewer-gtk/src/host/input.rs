//! What a person does to the window: keys, the pointer and the wheel, the selection and the clipboard, §12.9's measuring, and the window's acts.

use std::cell::RefCell;

use super::pictures::ShowsPictures;
use std::rc::{Rc, Weak};

use gtk4::glib;
use gtk4::prelude::*;
use pdf_model::viewer_preferences::PageLayout;
use viewer_core::{Answer, Command, PointerAction, Query, Zoom};

use viewer_host::arrangement::next_layout;
use viewer_host::native_window::NativeWindow;
use viewer_host::trace::Topic;

use crate::controls::{self, OnAControl};

use super::context_menu::{Resting, Tells, beneath_the_field_s_own, by_touch};
use super::panels::notebook_page;
use super::{Host, with};

/// The system whose own chords this toolkit's windows answer and show: GNOME's, whose toolkit GTK
/// is, and Windows' where the same window is built for it.
pub(crate) const SYSTEM: viewer_host::System = if cfg!(windows) {
    viewer_host::System::Windows
} else {
    viewer_host::System::Gnome
};

impl Host {
    /// What a key press means, which is [`viewer_host::keys`]'s answer and not this host's.
    ///
    /// **Only the translation is GTK's** (ADR 0526). This host used to carry a table of its own
    /// and it disagreed with the other two about the arrow keys, about `f` and about Escape; what
    /// is left here is [`key_pressed`] turning a `gdk::Key` into a [`viewer_host::Key`] and
    /// [`Host::window_act`] doing the half of the table that is a widget's rather than a message.
    ///
    /// Answers whether the press was taken, so that the window's own bindings do not act on it as
    /// well: GTK moves the keyboard focus on an arrow key no widget used, and the Left that turned
    /// the page also gave the keyboard to the outline, whose list then took Home, `+` and `-`
    /// (ADR 1453). §12.5.1's Tab is the exception and answers `false`: GTK's focus move for it is
    /// what [`Self::follow_focus`] corrects afterwards.
    ///
    /// The host's to call, not only this module's: the window's tests press a key as the
    /// controller does (ADR 3098).
    pub(super) fn key(&mut self, key: gtk4::gdk::Key, held: viewer_host::Modifiers) -> bool {
        self.key_at(key, None, held)
    }

    /// A key was pressed, as [`Self::key`], with GDK's hardware keycode beside it: what a letter
    /// of another script means is the Latin letter at that place ([`at_place`], ADR 4139).
    pub(super) fn key_at(
        &mut self,
        key: gtk4::gdk::Key,
        keycode: Option<u32>,
        held: viewer_host::Modifiers,
    ) -> bool {
        let Some(stated) =
            key_pressed(key).or_else(|| keycode.and_then(|keycode| at_place(key, keycode)))
        else {
            return false;
        };
        // When the key reached this window, against the `events` line its command prints once
        // handled: the length of the handler, which a page turn no longer spends reading (ADR
        // 2344).
        self.state
            .trace
            .say(Topic::Events, format_args!("key {stated:?} arrives"));
        // **A sound that sounds takes Escape**, before the table gives the key its other meanings:
        // the one key a person reaches for to silence a window (ADRs 3301, 3329).
        // A clip's pictures stop with it, and a silent clip's pictures take the key alone (ADR
        // 3545).
        // **A page drawing for the printer takes Escape**, which stops the job, and holds every
        // other key: the core is under the print operation's intent until the job ends, and a key
        // that turned a page or closed a tab in the middle of it would act on that (ADR 4127).
        if self.state.printing.is_some() {
            if !(matches!(stated, viewer_host::Key::Escape) && self.stop_the_printing())
                && let Some(held) = self.holding()
            {
                self.say(held);
            }
            return true;
        }
        if matches!(stated, viewer_host::Key::Escape) {
            let pictures = self.stop_the_pictures();
            if self.state.sounds.stop() || pictures {
                return true;
            }
            // The bar at the marked words goes first, then the box of a note, then the tool: one step a
            // press (ADRs 11354, 11355).
            if self.put_the_bar_away() {
                return true;
            }
            if self.state.showing.noting.is_open() {
                self.at_the_note_box(|noting, _, _| noting.leave());
                return true;
            }
            // The tool in the hand takes Escape next, and the task's bar after it, one step a press
            // (ADR 10752); the selection stays.
            if let Some(said) = viewer_host::tools::step_back(&mut self.state) {
                self.say(said);
                self.refresh_chrome();
                return true;
            }
        }
        if let Some(taken) = self.key_of_a_tool(stated, held) {
            return taken;
        }
        // In a note's box Tab goes from one button to the next, and Space and Enter press one: GTK's
        // own keys there, and none of the page's.
        if self.the_note_box_has_the_keyboard()
            && matches!(
                stated,
                viewer_host::Key::Tab | viewer_host::Key::Enter | viewer_host::Key::Space
            )
        {
            return false;
        }
        // Tab goes into the bar at the marked words while it is up; any other key takes it away.
        let in_the_bar = self.the_bar_has_the_keyboard();
        if in_the_bar
            && matches!(
                stated,
                viewer_host::Key::Tab
                    | viewer_host::Key::Left
                    | viewer_host::Key::Right
                    | viewer_host::Key::Enter
                    | viewer_host::Key::Space
            )
        {
            return false;
        }
        if self.bar.is_some() && (in_the_bar || !self.a_control_has_the_keyboard()) {
            if matches!(stated, viewer_host::Key::Tab)
                && held == viewer_host::Modifiers::default()
                && self.tab_into_the_bar()
            {
                return true;
            }
            self.put_the_bar_away();
        }
        // **A sound held at its start takes Space**, which plays it: Table 291's `/A` false
        // pauses it "when activated", and this is the control that resumes it (ADR 3351).
        if matches!(stated, viewer_host::Key::Space) {
            let pictures = self.resume_the_pictures();
            if self.state.sounds.resume() || pictures {
                return true;
            }
        }
        // **A synchronous sound or movie holds the reader** until it ends: every other key is
        // refused and said (Table 212's `/Synchronous`, ADR 3343; Table 307's, ADR 3853).
        if let Some(held) = self.holding() {
            self.say(held);
            return true;
        }
        // A push-button §12.5.1's focus is on takes Space and Enter before the page does, since no
        // toolkit button stands over one to take them (ADR 1357) — unless one of this host's own
        // controls has the keyboard, which has had the key first and whose Enter GTK may pass on.
        let keyboard = if self.a_control_has_the_keyboard() {
            viewer_host::Keyboard::Control
        } else {
            viewer_host::Keyboard::Page
        };
        if self.keep_the_key(stated, held, keyboard) {
            return true;
        }
        self.decide_the_key(stated, held, keyboard)
    }

    /// A key for the tool that is in the hand: Enter with *Text Box* puts a box in the middle of the page
    /// (ADR 11313) and with *Note* a note, and the frame of *Black Out…* moves by the arrows (ADR 11410).
    /// `None` where no tool takes it.
    pub(super) fn key_of_a_tool(
        &mut self,
        stated: viewer_host::Key,
        held: viewer_host::Modifiers,
    ) -> Option<bool> {
        if self.a_control_has_the_keyboard() {
            return None;
        }
        if let Some(pointed) = viewer_host::annotating::tool_key(self, stated, held) {
            return Some(self.after_the_gesture(pointed));
        }
        let is_enter =
            matches!(stated, viewer_host::Key::Enter) && held == viewer_host::Modifiers::default();
        (is_enter && viewer_host::noting::tool_by_key(self))
            .then(|| self.after_the_gesture(viewer_host::Pointed::Noted))
    }

    /// What `key` comes to as the viewer stands, done; whether it was taken.
    pub(super) fn decide_the_key(
        &mut self,
        stated: viewer_host::Key,
        held: viewer_host::Modifiers,
        keyboard: viewer_host::Keyboard,
    ) -> bool {
        let mode = viewer_host::Mode::of(&self.state.presenting);
        let waiting = self.waiting();
        let decided = viewer_host::decide(
            SYSTEM,
            &self.state.viewer,
            stated,
            held,
            mode,
            waiting,
            keyboard,
        );
        if matches!(decided, viewer_host::Decided::NotYet) {
            self.keep_the_undecided(stated, held);
            return true;
        }
        self.act_on(decided)
    }

    /// What a key or a menu entry decided, done; whether it was taken, as [`Self::key`] answers.
    fn act_on(&mut self, decided: viewer_host::Decided) -> bool {
        match decided {
            viewer_host::Decided::Activate { name, annotation } => {
                self.state.trace.say(
                    Topic::Pointer,
                    format_args!("pressing the push-button {}", name.shown()),
                );
                self.dispatch(Command::Activate(annotation));
                true
            }
            viewer_host::Decided::Comment(comment) => {
                self.at_the_note_box(|noting, viewer, _| noting.open_on(viewer, comment));
                true
            }
            viewer_host::Decided::Say(said) => {
                self.say(&said);
                true
            }
            viewer_host::Decided::NotYet => {
                self.say(viewer_host::answering::NOT_ANSWERED_YET);
                true
            }
            viewer_host::Decided::Fill(commands) => {
                for command in commands {
                    self.dispatch(command);
                }
                true
            }
            // The options are the placed control's own, so it is given the keyboard, which shows
            // them on its next key; a field with none placed is said (ADR 1566).
            viewer_host::Decided::List {
                name, annotation, ..
            } => {
                self.aim(&name, annotation);
                true
            }
            viewer_host::Decided::Send(command) => {
                let Some(command) = viewer_host::page_grid::aimed(self, command) else {
                    return true;
                };
                let walked = matches!(command, Command::Focused(_));
                let marked = matches!(command, Command::Select(viewer_core::Selection::All));
                self.dispatch(command);
                if marked {
                    self.words_were_marked(viewer_host::marked_bar::By::TheKeyboard);
                }
                if walked {
                    self.follow_focus();
                }
                !walked
            }
            viewer_host::Decided::Window(act) => {
                self.window_act(act);
                true
            }
            viewer_host::Decided::Nothing => false,
        }
    }

    /// A person chose the command menu's entry at `index` in [`viewer_host::menu::ENTRIES`]: what
    /// its chord means, as a press of it would (ADR 4140), or the toggle it is (ADR 4141).
    ///
    /// A page drawing for the printer and a synchronous sound or movie hold the reader against a
    /// menu as against a key (ADRs 4127, 3343).
    pub(super) fn choose_command(&mut self, index: usize) {
        let Some(entry) = viewer_host::menu::ENTRIES.get(index) else {
            return;
        };
        if let Some(held) = self.holding() {
            self.say(held);
            return;
        }
        if self.keep_the_choice(index) {
            return;
        }
        self.state
            .trace
            .say(Topic::Events, format_args!("menu {:?} chosen", entry.label));
        let chosen = viewer_host::menu::chosen(SYSTEM, &mut self.state, entry);
        self.act_on(chosen.decided);
        if let Some(said) = chosen.said {
            self.say(&said);
        }
        if let Some(files) = chosen.files {
            self.ask_for_files(files);
        }
        if chosen.notices {
            self.show_what_was_said(None);
        }
    }

    /// Table 29's arrangement of the pages changed to `layout`, and said.
    fn lay_out(&mut self, layout: PageLayout) {
        self.state.showing.layout = layout;
        self.dispatch(Command::Layout(layout));
        self.say(&viewer_host::layout_note(layout));
        // A new arrangement is a new set of pages on the screen, and therefore a new set of things
        // they could not draw.
        self.restate();
        self.keep(viewer_host::kept_settings::Value::PageLayout(layout));
    }

    /// Gives GTK's keyboard to whatever §12.5.1's tab walk just landed on.
    ///
    /// GTK moves its own focus on the same Tab — to a toolbar button or a row of the panel — and a
    /// focused GTK widget takes Space and Enter before this window's key table is asked. So where
    /// the walk lands on a control this host placed, that control gets the keyboard; anywhere else,
    /// including a push-button the page draws itself (ADR 1357), the window's focus is cleared so
    /// that the next Space or Enter reaches [`viewer_host::pressed`]. Done from an idle because
    /// GTK's own focus move for the same key runs after this controller has returned.
    ///
    /// Where a worker has still to say what the focus is on, the keyboard is on nothing until it has, and
    /// this is done again ([`Self::pump`]).
    pub(super) fn follow_focus(&mut self) {
        let waits = self.state.keyboard_waits();
        let control = match self.state.viewer.query(Query::Focus) {
            Answer::Focus { object, .. } if !waits => self
                .placed
                .iter()
                .find(|placed| placed.key.1 == object)
                .map(|placed| placed.widget.clone()),
            _ => None,
        };
        let window = self.ui.window.clone();
        glib::idle_add_local_once(move || match control {
            Some(control) => controls::give_the_keyboard(&control),
            None => GtkWindowExt::set_focus(&window, None::<&gtk4::Widget>),
        });
    }

    /// §12.7.5.3's text field or §12.7.5.4's choice, clicked by an assistive technology: the
    /// keyboard goes to the control this host placed over the widget (ADR 1566).
    ///
    /// What a click on one asks for is a caret, or the options, and a person's click gets both
    /// from the `GtkEntry` or the list it lands on. A client's click is a point on the page, under
    /// the control, so the control is given the keyboard instead — the same `grab_focus` §12.5.1's
    /// tab walk ends in, from an idle for that walk's reason: GTK moves its own focus after the
    /// call that asked has returned. What the keys then do in the control is the toolkit's.
    pub(crate) fn aim(
        &mut self,
        name: &pdf_model::view::FieldName,
        annotation: pdf_syntax::ObjectId,
    ) {
        let Some(control) = self
            .placed
            .iter()
            .find(|placed| placed.key.1 == annotation)
            .map(|placed| placed.widget.clone())
        else {
            // A widget the frame placed no control over — off the arrangement, or a kind this
            // host draws — has nothing to aim at, and says so (trap 5).
            let said = format!("the field {} has no control placed over it", name.shown());
            self.state
                .trace
                .say(Topic::Access, format_args!("refused: {said}"));
            self.say(&said);
            return;
        };
        self.state.trace.say(
            Topic::Access,
            format_args!("the keyboard goes to the field {}", name.shown()),
        );
        glib::idle_add_local_once(move || controls::give_the_keyboard(&control));
    }

    /// Whether this window has the keyboard, which the accessibility bridge is told (ADR 1565).
    pub(crate) fn window_active(&self) -> bool {
        self.ui.window.is_active()
    }

    /// Gives the keyboard to the page a person has just pressed on, unless the press went into the
    /// find bar, a note's editor or a text box's — a press into one of this host's controls never reaches here
    /// (ADR 1752).
    ///
    /// The page area is not a GTK control, and a press on something GTK cannot focus hands its
    /// keyboard to the outline's `GtkListView` — whose bindings take the arrow keys, Home and End
    /// before this window's key table hears them. Driven under `Xvfb`: one click on the page, and
    /// every page-turning key after it moved the outline's cursor instead (ADR 1453).
    ///
    /// **A press on the page takes the keyboard out of a field's control**, as a press beside a
    /// field does in `quorra`: the core has raised Table 197's `/Bl` for the press, and a control
    /// keeping the keyboard would go on taking keys for a field the document has been told lost it.
    ///
    /// A note's editor that the same press opened keeps the keyboard it was given (ADR 1726).
    fn page_takes_the_keyboard(&mut self) {
        let focused = GtkWindowExt::focus(&self.ui.window);
        let in_the_note = self
            .note_box
            .as_ref()
            .is_some_and(|there| there.has_the_keyboard(focused.as_ref()));
        let in_the_box = self
            .text_box_editor
            .as_ref()
            .is_some_and(|editor| editor.has_the_keyboard(focused.as_ref()));
        if in_the_note || in_the_box || self.ui.find_entry.has_focus() {
            return;
        }
        self.ui.page_area.grab_focus();
    }

    /// The one of the §12.7 controls this host placed over the page that the point, in the page
    /// area's own coordinates, is over — the control or a widget it is built of. Not "inside the
    /// `GtkFixed`": the page's own picture is a child of it too.
    fn control_at(&self, x: f64, y: f64) -> Option<&controls::Placed> {
        let picked = self.ui.page_area.pick(x, y, gtk4::PickFlags::DEFAULT)?;
        self.placed
            .iter()
            .find(|placed| picked == placed.widget || picked.is_ancestor(&placed.widget))
    }

    /// A press or a release of the primary button that one of §12.7's placed controls takes, told
    /// to the core as the pointer's own: the press that went down on a control, and its release
    /// wherever it lands (ADR 1752).
    ///
    /// GTK's own gesture inside an entry or a list claims the sequence before the page's drag can
    /// see it, so without this a field a person clicks into would raise none of Table 197's `/D`,
    /// `/U`, `/Fo` and later `/Bl` — the events whose scripts a form runs there.
    ///
    /// **A check box's and a radio button's are not told**: the control says what it turned to, and
    /// that one edit does what the press and the release do (ADR 10147).
    pub(super) fn pointer_through_a_control(&mut self, x: f64, y: f64, action: PointerAction) {
        let on = OnAControl::pressed(self.control_at(x, y));
        match action {
            PointerAction::Pressed => {
                self.on_a_control = on;
                if on.is_down() {
                    self.pointer(x, y, action);
                }
            }
            PointerAction::Released if self.on_a_control.is_down() => {
                self.pointer(x, y, action);
                // A box let go of beside itself does not turn, and `pointer` keeps the place where
                // it does.
                if on != OnAControl::PressedABox || self.on_a_control.is_down() {
                    self.on_a_control = OnAControl::Nothing;
                }
            }
            PointerAction::Released | PointerAction::Moved | PointerAction::Dragged => {}
        }
    }

    /// Whether the keyboard is in one of the §12.7 controls this host placed over the page.
    fn a_control_has_the_keyboard(&self) -> bool {
        let Some(focused) = GtkWindowExt::focus(&self.ui.window) else {
            return false;
        };
        focused.is_ancestor(&self.ui.fixed)
    }

    /// What *Black Out…* and its like do, and the dialogue one of them asks for.
    fn black_out(&mut self, act: viewer_host::blackout::Act) {
        self.put_the_bar_away();
        if let Some(of) = viewer_host::blackout::in_a_window::act(self, act) {
            self.ask_a_list(of);
        }
        self.refresh_chrome();
    }

    /// The page moves by a distance the key table states.
    ///
    /// GTK draws in logical pixels and `Command::Scroll` speaks device ones, which is why the table
    /// states a distance and not the message: the same conversion `scrolled` does for a wheel notch.
    fn scroll_the_page_by(&mut self, by: f32) {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a compositor's scale is a small ratio stated in 120ths, which f32 holds to far \
                      below a pixel"
        )]
        let scale = self.scale as f32;
        self.dispatch(viewer_host::scroll_by(by, scale));
    }

    /// The panel put up and turned to `tab`. The comments take the keyboard into their search.
    fn show_the_panel(&mut self, tab: viewer_host::Tab) {
        self.state.showing.grid = viewer_host::page_grid::Stands::InThePanel;
        self.panel_wanted = true;
        self.ui.tabs.set_current_page(Some(notebook_page(tab)));
        self.apply_chrome();
        if tab == viewer_host::Tab::Comments {
            if self.state.showing.comments.is_stepping() {
                self.look_at_the_comments_soon();
            } else {
                self.give_the_comments_the_keyboard();
            }
        }
        if tab == viewer_host::Tab::Finds {
            self.give_the_finds_the_keyboard();
        }
    }

    /// Magnifies until every platform control fits the `/Rect` the document states for it: ADR 0245's
    /// third decision, made with the messages that already exist.
    fn fit_the_controls(&mut self) {
        let Some(wanted) = self.fit_magnification else {
            self.say("every field on this page has room as it is");
            return;
        };
        self.say(&viewer_host::form::enlarged(wanted));
        self.dispatch(Command::Zoom {
            zoom: Zoom::Scale(wanted),
            at: None,
        });
    }

    /// The half of the key table that is a widget's rather than a message.
    ///
    /// Matched exhaustively and with no catch-all arm, which is `doc/ui-boundary.md`'s rule
    /// applied one layer out: a binding added to [`viewer_host::keys`] fails to compile in all
    /// three hosts, so "the hosts stay level" is checked rather than agreed to.
    pub(super) fn window_act(&mut self, act: viewer_host::WindowAct) {
        if self.keep_until_answered(act) {
            return;
        }
        match act {
            viewer_host::WindowAct::ScrollBy(by) => self.scroll_the_page_by(by),
            // §14.8.2.5 leaving the program, which needed no message at all (ADR 0519). A `c`
            // reaching here has already passed the find bar, and a `c` typed into a §12.7 control
            // never reaches a window-level controller because the widget has the focus.
            viewer_host::WindowAct::Copy => self.copy_selection(),
            // The strip of open documents, whose *order* is this window's and whose focus is a
            // message. One document is its own next, so the key is harmless before anything has
            // opened a second (ADR 1264).
            viewer_host::WindowAct::NextDocument => {
                self.go_to_document(self.state.documents.next_id());
            }
            viewer_host::WindowAct::CloseDocument => self.close_document(),
            viewer_host::WindowAct::OpenDocument => self.choose_a_document(),
            // A file command on its chord: the same dialogue its menu entry asks for (ADR 8887).
            viewer_host::WindowAct::Files(files) => self.ask_for_files(files),
            viewer_host::WindowAct::SaveCopy => self.choose_a_copy(),
            viewer_host::WindowAct::CleanCopy => self.ask_a_list(self.clean_copy_of_the_front()),
            viewer_host::WindowAct::MakeSmaller => self.make_smaller(),
            viewer_host::WindowAct::LockedCopy => self.ask_for_a_lock(false),
            viewer_host::WindowAct::CopyForPeople => self.ask_for_the_people(),
            viewer_host::WindowAct::UnlockedCopy => self.ask_for_a_lock(true),
            viewer_host::WindowAct::EarlierStates => self.ask_for_an_earlier_state(),
            viewer_host::WindowAct::Remembered(wants) => {
                if let Some(of) = self.remembered(wants) {
                    self.ask_a_list(of);
                }
            }
            viewer_host::WindowAct::AllPages => viewer_host::page_grid::all_pages(self),
            viewer_host::WindowAct::ChoosePages(which) => {
                if !self.state.showing.grid.is_open() {
                    self.show_the_panel(viewer_host::Tab::Pages);
                }
                if let Some(of) = viewer_host::page_choice::in_a_window::choose(self, which) {
                    self.ask_a_list(of);
                }
            }
            // The find bar is revealed by a key this host binds rather than by
            // `gtk_search_bar_set_key_capture_widget`, which forwards *every* letter to the entry
            // and would take `a`, `s`, `z` and `y` away from the rest of the table.
            viewer_host::WindowAct::Find => self.show_the_find_bar(),
            viewer_host::WindowAct::FindAgain { backward } => self.find_again(backward),
            // Table 29's "any other window visible" is a *permission*, and this is the reader's
            // wish beside it: the panel is on the screen when the clause allows one and the
            // person asked for one. `apply_chrome` composes the two.
            viewer_host::WindowAct::Panel => {
                // The grid goes back into its panel.
                self.panel_wanted =
                    std::mem::take(&mut self.state.showing.grid).is_open() || !self.panel_wanted;
                self.apply_chrome();
            }
            viewer_host::WindowAct::ShowPanel(tab) => self.show_the_panel(tab),
            viewer_host::WindowAct::ShowChanges => self.show_the_changes(),
            viewer_host::WindowAct::BlackOut(act) => self.black_out(act),
            // §12.9's measuring. Nothing is drawn differently: what the mode changes is that a
            // press on the page is a point rather than the start of the text selection.
            viewer_host::WindowAct::Measure => {
                let on = self.state.showing.measuring.toggle();
                self.say(&viewer_host::measuring::switched(on));
            }
            // §10.8.3: the state is this window's, because it is a preference a person toggles
            // and `viewer-core` holds none; what crosses is the answer (ADR 1228).
            viewer_host::WindowAct::Separations => {
                self.state.separations = !self.state.separations;
                self.dispatch(Command::Separations(self.state.separations));
                self.say(&viewer_host::separations_note(self.state.separations));
            }
            // §14.11.2.2, for `Separations`' reason (ADR 2440).
            viewer_host::WindowAct::Guidelines => {
                self.state.guidelines = !self.state.guidelines;
                self.dispatch(Command::Guidelines(self.state.guidelines));
                self.say(&viewer_host::guidelines_note(self.state.guidelines));
            }
            viewer_host::WindowAct::Notices => self.show_notices(),
            viewer_host::WindowAct::FindCommand => self.find_a_command(),
            viewer_host::WindowAct::GoToPage => self.type_a_page(),
            viewer_host::WindowAct::Restrictions => {
                self.put_up_the_settings(viewer_host::settings_dialogue::Which::ThisDocument, 0);
            }
            viewer_host::WindowAct::Present | viewer_host::WindowAct::LeaveFullScreen => {
                self.present_or_stop();
            }
            // Table 29's six arrangements, in the order that table states them.
            viewer_host::WindowAct::NextLayout => {
                self.lay_out(next_layout(self.state.showing.layout));
            }
            viewer_host::WindowAct::Layout(layout) => self.lay_out(layout),
            viewer_host::WindowAct::FitControls => self.fit_the_controls(),
            viewer_host::WindowAct::FreeText
            | viewer_host::WindowAct::Arrange
            | viewer_host::WindowAct::Note
            | viewer_host::WindowAct::InTheBox(_)
            | viewer_host::WindowAct::Decide(_)
            | viewer_host::WindowAct::DeleteHeld => self.about_a_comment(act),
            viewer_host::WindowAct::SignatureLayer
            | viewer_host::WindowAct::IsThisSigned
            | viewer_host::WindowAct::AsSigned(_)
            | viewer_host::WindowAct::ChangedPlace { .. } => {
                self.about_the_signatures(act);
            }
            viewer_host::WindowAct::Print => self.ask_to_print(),
            viewer_host::WindowAct::Archive => self.ask_to_archive(),
            viewer_host::WindowAct::ChooseArchive => self.choose_the_archive_again(),
            viewer_host::WindowAct::Preferences => self.offer_preferences(),
            viewer_host::WindowAct::AbortDrawing => self.stop_the_long_draw(),
            viewer_host::WindowAct::StopArchive => self.stop_archiving(),
            // The level, the question and the refresh's thread are the shared trait's (ADR 2886).
            viewer_host::WindowAct::TrustedLists => self.fetch_trusted_lists(),
            // The level, the question and the fetch's threads are the shared trait's, and the save is
            // the core's (ADR 4216).
            viewer_host::WindowAct::FetchRevocation => self.fetch_revocation(),
            viewer_host::WindowAct::SaveRevocation => self.save_revocation(),
            viewer_host::WindowAct::SignedRevision => self.show_signed_revision(),
        }
    }

    /// The part of [`Self::window_act`] that is about a comment on the page, whose tools, marks and
    /// boxes all show in the window's rows afterwards.
    fn about_a_comment(&mut self, act: viewer_host::WindowAct) {
        match act {
            // §12.5.6.6's annotation is authored by dragging a rectangle and then typing into it:
            // the drag is `viewer_host::Annotating`'s and the typing is a `GtkTextView` (ADR 4148).
            viewer_host::WindowAct::FreeText => {
                let said = self.state.showing.annotating.toggle_free_text();
                self.say(said);
            }
            // An annotation already on the page is held, moved, resized and deleted by
            // `viewer_host::Annotating`'s gesture; the edits and their restriction are the core's
            // (ADR 8389).
            viewer_host::WindowAct::Arrange => {
                let said = self.state.showing.annotating.toggle_arranging();
                self.say(said);
            }
            viewer_host::WindowAct::Note => {
                if let Some(said) = viewer_host::noting::note_by_key(self) {
                    self.say(said);
                }
                self.mind_the_popups();
            }
            viewer_host::WindowAct::DeleteHeld => {
                viewer_host::annotating::delete_the_held(self);
            }
            _ => {
                viewer_host::noting::named(self, act);
                self.mind_the_popups();
            }
        }
        self.refresh_chrome();
    }

    /// The wheel's whole notches, or a finger's surface pixels, in GTK's signs — towards the
    /// person, which is the boundary's positive.
    ///
    /// The distance is `viewer_host::WheelTravel::distance`'s, the one `quorra-qt` spends: a notch
    /// the `DISCRETE` controller counted moves `viewer_host::SCROLL_NOTCH`, and a finger's pixel a
    /// pixel (ADRs 2274, 2291). Device pixels out, because that is what `Command::Scroll` speaks.
    pub(super) fn scrolled(&mut self, travel: viewer_host::WheelTravel) {
        // A print job, a synchronous sound or a movie holds the reader; the status line or the
        // title already says so (ADRs 4351, 3343, 3853).
        if self.holding().is_some() {
            return;
        }
        let (dx, dy) = travel.distance();
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the window's scale, which is a small number"
        )]
        let scale = self.scale as f32;
        let (dx, dy) = (dx * scale, dy * scale);
        // Over an `/F 3` picture that overflows its rectangle the wheel is the picture's
        // scrolling interface (ADR 3901); GTK's scroll event has no place, so it is the motion
        // controller's last.
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a pointer position inside a window is far inside f32's exact integer range"
        )]
        let at = self
            .pointer_at
            .map(|(x, y)| ((x * self.scale) as f32, (y * self.scale) as f32));
        if let Some(at) = at
            && self.scroll_the_picture(at, (dx, dy))
        {
            return;
        }
        self.put_the_bar_away();
        self.dispatch(Command::Scroll { dx, dy });
    }

    /// Control and the wheel: a step a click and a proportion of one between, about the point
    /// under the pointer.
    ///
    /// `travel` is turned away from the person, in notches or a touchpad's pixels as the smooth
    /// controller reported them; `viewer_host::ZoomTravel` turns it into the commands `quorra-qt`
    /// sends for the same event (ADR 2274). The point kept still is the pointer's, in device pixels
    /// of the page area, which is the one rule `quorra` keeps; before the pointer has entered there
    /// is no such point and the core holds the centre.
    fn wheel_zoom(&mut self, travel: viewer_host::WheelTravel) {
        if self.holding().is_some() {
            return;
        }
        let zoom = viewer_host::ZoomTravel::of(travel);
        let scale = self.scale;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a pointer position inside a window is far inside f32's exact integer range"
        )]
        let at = self
            .pointer_at
            .map(|(x, y)| ((x * scale) as f32, (y * scale) as f32));
        let steps = match zoom {
            viewer_host::ZoomTravel::Steps(steps) => steps,
            viewer_host::ZoomTravel::Factor(_) => 0,
        };
        super::window::zoom_probe(format_args!(
            "wheel steps={steps} zoom={zoom:?} at={at:?} scale={scale}"
        ));
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a window's scale factor, a small number exact in f32 to the digits it has"
        )]
        let commands = zoom.commands(&self.state.viewer, scale as f32, at);
        let zoomed = !commands.is_empty();
        self.put_the_bar_away();
        for command in commands {
            self.dispatch(command);
        }
        if zoomed
            && let Some((x, y)) = at
            && let Some(placed) = viewer_host::placement_receipt(&self.state.viewer)
        {
            super::window::zoom_probe(format_args!(
                "zoom-geometry {{\"anchor_x\":{x},\"anchor_y\":{y},{placed}}}"
            ));
        }
    }

    /// The pointer, in logical pixels of the overlay.
    pub(super) fn pointer(&mut self, x: f64, y: f64, action: PointerAction) {
        self.pointer_at = Some((x, y));
        // A print job, a synchronous sound or a movie holds the reader: a press is refused and
        // said, and the rest of a gesture it began goes nowhere (ADRs 4351, 3343, 3853).
        if let Some(held) = self.holding() {
            if matches!(action, PointerAction::Pressed) {
                self.say(held);
            }
            return;
        }
        let scale = self.scale;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a pointer position inside a window is far inside f32's exact integer range"
        )]
        let at = ((x * scale) as f32, (y * scale) as f32);
        // A press on a clip's controller bar is the bar's (ADR 3610); the page never sees it, so
        // the release that follows activates nothing.
        if matches!(action, PointerAction::Pressed) && self.press_the_bar(at) {
            return;
        }
        // §12.5.6.6's rectangle and §12.5.6.15's file take the press while one is armed, and a
        // press on a free text annotation this session added goes back into it (ADR 4148).
        if self.annotating_pointer(at, action) {
            return;
        }
        // §12.9's mode takes the press before the text selection does, which is the one thing it
        // takes away: the two gestures are the same gesture and a window cannot tell them apart
        // from the pointer alone (ADR 1191).
        if self.state.showing.measuring.is_on() {
            if matches!(action, PointerAction::Pressed) {
                self.measure(at);
            }
            return;
        }
        let mut told_at = at;
        // §12.5.6.14's popup "shall be used for editing the parent's text": a press on a comment's
        // window puts its box up in the window's place, and the press and its release go no further —
        // the window is over the page, and the page saw no press. The windows' layer takes no pointer
        // (`page_area`), so the press is placed here (ADRs 1726, 11354).
        match action {
            PointerAction::Pressed => {
                let pressed = self
                    .popups_shown
                    .iter()
                    .rev()
                    .find(|window| viewer_host::covers(window.quad, at))
                    .map(|window| window.parent.unwrap_or(window.annotation));
                self.pressed_a_note = pressed.is_some();
                if let Some(comment) = pressed {
                    self.at_the_note_box(|noting, viewer, _| noting.open_on(viewer, comment));
                    return;
                }
            }
            PointerAction::Dragged | PointerAction::Released if self.pressed_a_note => {
                if matches!(action, PointerAction::Released) {
                    self.pressed_a_note = false;
                }
                return;
            }
            PointerAction::Released => {
                told_at = viewer_host::noting::clicked(&mut self.state, at);
            }
            PointerAction::Moved => self.the_pointer_leaves_the_bar(at),
            PointerAction::Dragged => {}
        }
        self.tell_keys();
        match action {
            PointerAction::Pressed | PointerAction::Released
                if self.on_a_control == OnAControl::PressedABox =>
            {
                if action == PointerAction::Released {
                    self.on_a_control = OnAControl::ClickedABox(at);
                }
            }
            _ => self.dispatch(Command::Pointer {
                at: told_at,
                action,
            }),
        }
        if action == PointerAction::Released && self.state.showing.noting.told().is_some() {
            self.mind_the_popups();
            self.refresh_chrome();
        }
        match action {
            PointerAction::Pressed => self.marks_words = true,
            PointerAction::Released if std::mem::take(&mut self.marks_words) => {
                self.words_were_marked(viewer_host::marked_bar::By::ThePointer(at));
            }
            _ => {}
        }
        self.show_what_is_under(at);
    }

    /// §12.5.6.5's activation region or the page's text under the pointer, as this platform's
    /// cursor.
    ///
    /// The clause makes a link annotation "either a hypertext link to a destination elsewhere in
    /// the document or an action to be performed", and states nothing at all about a pointer — so
    /// what a reader sees over one, and over text a press would select, is a **convention**, and
    /// these are GTK's names for it. Which of the two the pointer is over is
    /// `viewer_host::Under`'s, so that the three windows cannot decide it differently; it is the
    /// difference between a page whose links and text can be found and one where they can only be
    /// discovered by pressing (ADRs 0166, 2856).
    ///
    /// Asked at pointer speed, which is what makes `Query::LinkAt` and `Query::TextAt` queries
    /// rather than commands — and set only when the answer *changes*, because
    /// `gdk_surface_set_cursor` reaches the display server and a pointer sweeping a page would
    /// reach it on every motion event.
    fn show_what_is_under(&mut self, at: (f32, f32)) {
        let under = viewer_host::Under::at(&self.state.viewer, at);
        if under == self.under {
            return;
        }
        self.under = under;
        self.state.trace.say(
            Topic::Pointer,
            format_args!("the pointer is over {under:?}"),
        );
        // The layer the pages are in rather than the toplevel: GTK takes the cursor from the
        // widget the pointer is *picked* on, so setting it on the window would override the text
        // cursor a `GtkEntry` over a §12.7 widget sets for itself, and setting it on the chrome
        // layer would set it on a widget `set_can_target(false)` means is never picked.
        self.shape_the_pointer();
    }
}

/// Everything a person does to the window, in the vocabulary the viewer takes.
///
/// Separated from building the widgets because the two are different kinds of decision: which
/// widgets exist is a layout, and what a key or a drag *means* is this project's reading of
/// §12.5.5's pointer and §12.5.1's focus.
pub(super) fn listen(
    window: &gtk4::ApplicationWindow,
    overlay: &gtk4::Overlay,
    chrome: &gtk4::DrawingArea,
    documents: &gtk4::Notebook,
    me: &Weak<RefCell<Host>>,
    probe: &Rc<super::window::ZoomProbe>,
) {
    let listener = me.clone();
    let resize_probe = Rc::clone(probe);
    chrome.connect_resize(move |_, width, height| {
        with(&listener, |host| {
            host.resized(width, height);
            if width > 0 && height > 0 {
                resize_probe.record(
                    "core-viewport",
                    format_args!(
                        "\"width_device\":{},\"height_device\":{},\"scale\":{}",
                        super::window::device(width, host.scale)
                            .map_or_else(|| "null".to_owned(), |d| d.to_string()),
                        super::window::device(height, host.scale)
                            .map_or_else(|| "null".to_owned(), |d| d.to_string()),
                        host.scale,
                    ),
                );
            }
        });
    });

    // A compositor states a surface's fractional scale after its first configure, and again when
    // the window moves to another output; neither needs to change the logical size the resize above
    // reads, so the viewport is measured again on the scale itself (ADR 2250).
    let listener = me.clone();
    chrome.connect_realize(move |area| {
        let Some(surface) = area.native().and_then(|native| native.surface()) else {
            return;
        };
        let property = if surface.find_property("scale").is_some() {
            "scale"
        } else {
            "scale-factor"
        };
        let listener = listener.clone();
        let area = area.downgrade();
        surface.connect_notify_local(Some(property), move |_, _| {
            let Some(area) = area.upgrade() else {
                return;
            };
            with(&listener, |host| {
                if (super::window::surface_scale(&area) - host.scale).abs() > f64::EPSILON {
                    host.resized(area.width(), area.height());
                }
            });
        });
    });

    let keys = gtk4::EventControllerKey::new();
    let listener = me.clone();
    // Both modifiers the table reads: Shift for §12.5.1's tab key, and Control for the four
    // conventional bindings — a Control this program does not bind means nothing rather than the
    // unmodified row, which is why it has to cross rather than being dropped here (ADR 1192).
    keys.connect_key_pressed(move |_, key, keycode, held| {
        let mut taken = false;
        with(&listener, |host| {
            taken = host.key_at(key, Some(keycode), modifiers(held));
        });
        if taken {
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    window.add_controller(keys);

    // **Ctrl + Tab and the menu key are taken before the focused widget sees them.** GTK binds the
    // first to moving the keyboard focus out of whatever holds it, so on its way up to the controller
    // above it is spent on a button and the strip of documents never moves; a window spends the menu
    // key, and Shift with F10, on its menu bar. The capture phase is kept to these: every other key
    // still reaches the focused widget first, which is what a §12.7 field being typed into needs
    // (ADRs 1275, 11212).
    let tabs = gtk4::EventControllerKey::new();
    tabs.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let listener = me.clone();
    tabs.connect_key_pressed(move |_, key, _, held| {
        let mut spent = false;
        with(&listener, |host| spent = host.menu_key(key, held));
        if spent {
            return glib::Propagation::Stop;
        }
        let tab = matches!(key, gtk4::gdk::Key::Tab | gtk4::gdk::Key::ISO_Left_Tab);
        if !tab || !held.contains(gtk4::gdk::ModifierType::CONTROL_MASK) {
            return glib::Propagation::Proceed;
        }
        with(&listener, |host| {
            host.key(key, modifiers(held));
        });
        glib::Propagation::Stop
    });
    window.add_controller(tabs);

    listen_wheel(overlay, me, probe);

    listen_motion(overlay, me, probe);

    let resting = Rc::default();
    presses(overlay, me, &resting);
    super::context_menu::listen(overlay, documents, me, &resting);

    super::annotating::take_drops(window, me);
}

/// The wheel: a scroll on one controller and Control's zoom on another (ADR 2274).
fn listen_wheel(
    overlay: &gtk4::Overlay,
    me: &Weak<RefCell<Host>>,
    probe: &Rc<super::window::ZoomProbe>,
) {
    // **The wheel, which this host had no binding for until Table 29's `/PageLayout` was
    // obeyed.** Under `SinglePage` at `Zoom::FitPage` there is nothing to scroll, so the gap was
    // invisible; a continuous arrangement is a thing a person moves through and a viewer that
    // could not would be offering an arrangement it cannot use. GTK reports a discrete wheel in
    // notches, so a notch is a distance — `viewer_host::SCROLL_NOTCH`, the same in every window,
    // and `viewer_host::DiscreteWheel` is this controller's count, kept for a window whose
    // toolkit hands over the fractions (ADR 2274).
    let scrolling = gtk4::EventControllerScroll::new(
        gtk4::EventControllerScrollFlags::BOTH_AXES | gtk4::EventControllerScrollFlags::DISCRETE,
    );
    let listener = me.clone();
    let wheel_probe = Rc::clone(probe);
    scrolling.connect_scroll(move |controller, dx, dy| {
        // Control is a magnification rather than a movement, as it is in the other two windows,
        // and the controller below makes it; this one only scrolls.
        if controlled(controller) {
            return glib::Propagation::Stop;
        }
        // A finger's surface pixels are the smooth controller's below: counted here, ten of them
        // would be a notch of forty-eight (ADR 2291).
        if in_surface_pixels(controller) {
            return glib::Propagation::Proceed;
        }
        wheel_probe.record(
            "wheel-branch",
            format_args!("\"branch\":\"scroll\",\"notches_dx\":{dx},\"notches_dy\":{dy}"),
        );
        #[expect(
            clippy::cast_possible_truncation,
            reason = "whole notches the controller counted, a handful"
        )]
        let travel = viewer_host::WheelTravel::Notches {
            x: dx as f32,
            y: dy as f32,
        };
        with(&listener, |host| host.scrolled(travel));
        glib::Propagation::Stop
    });
    overlay.add_controller(scrolling);
    // **Control and the wheel read the travel as the device reported it**, on a controller of its
    // own without `DISCRETE`: a high-resolution wheel's eighth of a notch is an eighth of a zoom
    // step at once rather than a share of the click `DISCRETE` would wait for, a whole notch is
    // one step, and a touchpad's surface pixels are a proportion (ADR 2274). GTK runs every
    // controller of a widget on each event, so the two each take their half.
    let zooming = gtk4::EventControllerScroll::new(gtk4::EventControllerScrollFlags::BOTH_AXES);
    let listener = me.clone();
    let zoom_probe = Rc::clone(probe);
    let wheel_probe_pixels = Rc::clone(probe);
    zooming.connect_scroll(move |controller, dx, dy| {
        let pixels = controller.unit() == gtk4::gdk::ScrollUnit::Surface;
        // **A finger scrolls by what it travelled**, through the distance `quorra-qt` spends: the
        // `DISCRETE` controller above passes surface pixels over, and they are taken here as they
        // come (ADR 2291).
        if !controlled(controller) {
            if !pixels {
                return glib::Propagation::Proceed;
            }
            wheel_probe_pixels.record(
                "wheel-branch",
                format_args!("\"branch\":\"scroll\",\"pixels_dx\":{dx},\"pixels_dy\":{dy}"),
            );
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a finger's surface pixels of one event"
            )]
            let travel = viewer_host::WheelTravel::Pixels {
                x: dx as f32,
                y: dy as f32,
            };
            with(&listener, |host| host.scrolled(travel));
            return glib::Propagation::Stop;
        }
        zoom_probe.record(
            "wheel-branch",
            format_args!(
                "\"branch\":\"zoom\",\"amount_dx\":{dx},\"amount_dy\":{dy},\"pixels\":{pixels}"
            ),
        );
        // GTK's positive is towards the person, and a zoom in is the wheel turned away.
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a wheel's notches or a touchpad's pixels of one event"
        )]
        let away = -dy as f32;
        let travel = if pixels {
            viewer_host::WheelTravel::Pixels { x: 0.0, y: away }
        } else {
            viewer_host::WheelTravel::Notches { x: 0.0, y: away }
        };
        with(&listener, |host| host.wheel_zoom(travel));
        glib::Propagation::Stop
    });
    overlay.add_controller(zooming);
    if super::window::zoom_probe_enabled() {
        overlay.add_controller(wheel_receipts(probe));
    }
}

/// Whether the event a scroll controller is handling states its travel in surface pixels — a
/// finger's, or a continuous device's — which a `DISCRETE` controller's own `unit` never says,
/// since it answers `Wheel` for everything it counts (ADR 2291).
fn in_surface_pixels(controller: &gtk4::EventControllerScroll) -> bool {
    controller
        .current_event()
        .and_then(|event| event.downcast::<gtk4::gdk::ScrollEvent>().ok())
        .is_some_and(|scroll| scroll.unit() == gtk4::gdk::ScrollUnit::Surface)
}

/// Whether Control is held for the event a scroll controller is handling.
fn controlled(controller: &gtk4::EventControllerScroll) -> bool {
    controller
        .current_event_state()
        .contains(gtk4::gdk::ModifierType::CONTROL_MASK)
}

/// Every scroll event as the compositor delivered it, under the probe alone.
///
/// The `DISCRETE` controller above calls back only when the travel completes a notch, so what a
/// high-resolution wheel or a touchpad sent between two callbacks is invisible to it; this observer
/// sees each event before the controller spends it and lets it through. The receipt is the GTK
/// half of the comparison `cpp/window.cpp`'s `wheel-entry` makes for Qt (ADR 2274).
fn wheel_receipts(probe: &Rc<super::window::ZoomProbe>) -> gtk4::EventControllerLegacy {
    let observer = gtk4::EventControllerLegacy::new();
    observer.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let probe = Rc::clone(probe);
    observer.connect_event(move |_, event| {
        if let Some(scroll) = event.downcast_ref::<gtk4::gdk::ScrollEvent>() {
            let (dx, dy) = scroll.deltas();
            let source = event
                .device()
                .map_or_else(|| "none".to_owned(), |device| format!("{:?}", device.source()));
            probe.record(
                "wheel-entry",
                format_args!(
                    "\"sequence\":{},\"direction\":\"{:?}\",\"unit\":\"{:?}\",\"delta_x\":{dx},\"delta_y\":{dy},\"stop\":{},\"source\":\"{source}\",\"ctrl\":{}",
                    probe.next(),
                    scroll.direction(),
                    scroll.unit(),
                    scroll.is_stop(),
                    event
                        .modifier_state()
                        .contains(gtk4::gdk::ModifierType::CONTROL_MASK),
                ),
            );
        }
        glib::Propagation::Proceed
    });
    observer
}

/// Observe motion before borrowing the host, without changing its reentrancy policy.
fn listen_motion(
    overlay: &gtk4::Overlay,
    me: &Weak<RefCell<Host>>,
    probe: &Rc<super::window::ZoomProbe>,
) {
    // §12.5.5's three appearances follow the pointer, and §12.5.6.19's `/H` with them — which is
    // why a move with no button down is a command and not only a cursor question.
    let motion = gtk4::EventControllerMotion::new();
    let listener = me.clone();
    let motion_probe = Rc::clone(probe);
    motion.connect_motion(move |_, x, y| {
        let sequence = motion_probe.next();
        if sequence == 0 {
            with(&listener, |host| host.pointer(x, y, PointerAction::Moved));
            return;
        }
        motion_probe.record("motion-entry", format_args!(
            "\"sequence\":{sequence},\"logical_x\":{x},\"logical_y\":{y},\"action\":\"moved\"",
        ));
        let Some(host) = listener.upgrade() else {
            motion_probe.record("motion-outcome", format_args!("\"sequence\":{sequence},\"outcome\":\"host-gone\""));
            return;
        };
        let Ok(mut host) = host.try_borrow_mut() else {
            viewer_host::say!("note: the host was busy and an action was dropped");
            motion_probe.record("motion-outcome", format_args!("\"sequence\":{sequence},\"outcome\":\"host-busy\""));
            return;
        };
        let measuring = host.state.showing.measuring.is_on();
        let scale = host.scale;
        host.pointer(x, y, PointerAction::Moved);
        motion_probe.record("motion-outcome", format_args!(
            "\"sequence\":{sequence},\"outcome\":\"{}\",\"scale\":{scale},\"core_x\":{},\"core_y\":{}",
            if measuring { "measuring" } else { "accepted" },
            x * scale, y * scale,
        ));
    });
    // A pointer that arrives without moving — a jump, or a window opened under it — is told by
    // `enter` alone, and a Control+wheel step before the first motion would be anchored at the
    // centre rather than at the pointer (ADR 2275).
    let listener = me.clone();
    motion.connect_enter(move |_, x, y| {
        with(&listener, |host| host.pointer(x, y, PointerAction::Moved));
    });
    overlay.add_controller(motion);
}

/// The primary button on the page: the page's own drag, and the press a placed control takes,
/// each told to the core once (ADR 1752).
fn presses(overlay: &gtk4::Overlay, me: &Weak<RefCell<Host>>, resting: &Rc<Resting>) {
    // A press on one of §12.7's controls is read off the raw events before the control sees it,
    // told to the core, and passed on untouched (`Host::pointer_through_a_control`).
    let raw = gtk4::EventControllerLegacy::new();
    raw.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let listener = me.clone();
    raw.connect_event(move |controller, event| {
        let action = match event.event_type() {
            gtk4::gdk::EventType::ButtonPress => PointerAction::Pressed,
            gtk4::gdk::EventType::ButtonRelease => PointerAction::Released,
            _ => return glib::Propagation::Proceed,
        };
        let button = event
            .downcast_ref::<gtk4::gdk::ButtonEvent>()
            .map(gtk4::gdk::ButtonEvent::button);
        let primary = button == Some(gtk4::gdk::BUTTON_PRIMARY);
        // A field's own menu opens on this press, and has this program's lines beneath it by then.
        if (button, action) == (Some(gtk4::gdk::BUTTON_SECONDARY), PointerAction::Pressed)
            && let Some(widget) = controller.widget()
            && let Some((x, y)) = in_widget(&widget, event)
        {
            with(&listener, |host| {
                if let Some(control) = host.control_at(x, y) {
                    let at = widget.pick(x, y, gtk4::PickFlags::DEFAULT);
                    let at = at.unwrap_or_else(|| control.widget.clone());
                    beneath_the_field_s_own(host, &at);
                }
            });
        }
        if let (true, Some(widget)) = (primary, controller.widget())
            && let Some((x, y)) = in_widget(&widget, event)
        {
            with(&listener, |host| {
                host.pointer_through_a_control(x, y, action);
            });
        }
        glib::Propagation::Proceed
    });
    overlay.add_controller(raw);

    drags(overlay, me, resting);
}

/// The page's own drag. A finger's or a pen's press is told once it is known not to be a long one, which
/// asks for a menu ([`Resting`]).
fn drags(overlay: &gtk4::Overlay, me: &Weak<RefCell<Host>>, resting: &Rc<Resting>) {
    let press = |me: &Weak<RefCell<Host>>, x: f64, y: f64| {
        // A control that does not claim its press lets this gesture see it too; the press is the
        // control's, told once above. A press in a note's box or in the bar is theirs too.
        let mut on_the_page = false;
        with(me, |host| {
            host.dragging_a_control = host.on_a_control.is_down() || host.on_a_note(x, y);
            on_the_page = !host.dragging_a_control;
            if on_the_page {
                host.pointer(x, y, PointerAction::Pressed);
            }
        });
        if on_the_page {
            // After GTK's own handling of the same press, which is what moves its focus.
            let listener = me.clone();
            glib::idle_add_local_once(move || with(&listener, Host::page_takes_the_keyboard));
        }
    };
    let drag = gtk4::GestureDrag::new();
    let (listener, waiting) = (me.clone(), Rc::clone(resting));
    drag.connect_drag_begin(move |gesture, x, y| {
        if waiting.begins(by_touch(gesture), (x, y)) {
            press(&listener, x, y);
        }
    });
    let goes_on = |lifted: bool| {
        let (listener, waiting) = (me.clone(), Rc::clone(resting));
        move |gesture: &gtk4::GestureDrag, dx: f64, dy: f64| {
            let Some((x, y)) = gesture.start_point() else {
                return;
            };
            match waiting.goes_on(dx, dy, lifted) {
                Tells::Nothing => return,
                Tells::PressedFirst(x, y) => press(&listener, x, y),
                Tells::This => {}
            }
            with(&listener, |host| {
                let (on_a_control, action) = if lifted {
                    (
                        std::mem::take(&mut host.dragging_a_control),
                        PointerAction::Released,
                    )
                } else {
                    (host.dragging_a_control, PointerAction::Dragged)
                };
                if !on_a_control {
                    host.pointer(x + dx, y + dy, action);
                }
            });
        }
    };
    drag.connect_drag_update(goes_on(false));
    drag.connect_drag_end(goes_on(true));
    overlay.add_controller(drag);
}

/// Where a raw event happened, in `widget`'s own coordinates: GDK states an event's position on its
/// surface, and the native widget that owns the surface may sit inside it by a transform.
pub(crate) fn in_widget(widget: &gtk4::Widget, event: &gtk4::gdk::Event) -> Option<(f64, f64)> {
    let native = widget.native()?;
    let (x, y) = event.position()?;
    let (left, top) = native.surface_transform();
    native.translate_coordinates(widget, x - left, y - top)
}

/// GDK's key as the one [`viewer_host::keys`] states a meaning for, or nothing.
///
/// **This is the whole of what this host contributes to its key bindings** (ADR 0526).
/// `gdk::Key` against `Qt::Key` against `winit::keyboard::Key` is what a toolkit is, and what a
/// press *means* is this project's reading of §12.5.1 and §12.4.4.2 plus a page of choices — which
/// is why the table is in `viewer-host` and this function is here.
///
/// A letter arrives in both cases because GDK reports the shifted one and none of the letters the
/// table binds means a second thing when shifted.
///
/// **A keypad key is its main keyboard's twin** (ADR 8272): GDK reports the keypad's own keysyms —
/// `KP_Add`, and with Num Lock off `KP_Home` or `KP_Left` — where Qt reports the main key with
/// `KeypadModifier` and winit reports the character, so without these rows zoom, fit and every
/// page-turning key were dead on the keypad in this window alone. A keypad key whose twin the
/// table binds nothing for (`KP_Insert`, `KP_Begin`) stays unbound with it.
pub(crate) fn key_pressed(key: gtk4::gdk::Key) -> Option<viewer_host::Key> {
    use gtk4::gdk::Key as Gdk;
    use viewer_host::Key as Stated;
    Some(match key {
        Gdk::a | Gdk::A => Stated::A,
        Gdk::b | Gdk::B => Stated::B,
        Gdk::c | Gdk::C => Stated::C,
        Gdk::d | Gdk::D => Stated::D,
        Gdk::e | Gdk::E => Stated::E,
        Gdk::f | Gdk::F => Stated::F,
        Gdk::g | Gdk::G => Stated::G,
        Gdk::u | Gdk::U => Stated::U,
        Gdk::v | Gdk::V => Stated::V,
        Gdk::x | Gdk::X => Stated::X,
        Gdk::_1 | Gdk::KP_1 => Stated::One,
        Gdk::_2 | Gdk::KP_2 => Stated::Two,
        Gdk::_9 | Gdk::KP_9 => Stated::Nine,
        Gdk::comma => Stated::Comma,
        Gdk::F3 => Stated::F3,
        Gdk::F4 => Stated::F4,
        Gdk::F5 => Stated::F5,
        Gdk::F7 => Stated::F7,
        Gdk::F9 => Stated::F9,
        Gdk::h | Gdk::H => Stated::H,
        Gdk::j | Gdk::J => Stated::J,
        Gdk::k | Gdk::K => Stated::K,
        Gdk::l | Gdk::L => Stated::L,
        Gdk::m | Gdk::M => Stated::M,
        Gdk::n | Gdk::N => Stated::N,
        Gdk::o | Gdk::O => Stated::O,
        Gdk::p | Gdk::P => Stated::P,
        Gdk::r | Gdk::R => Stated::R,
        Gdk::s | Gdk::S => Stated::S,
        Gdk::t | Gdk::T => Stated::T,
        Gdk::w | Gdk::W => Stated::W,
        Gdk::y | Gdk::Y => Stated::Y,
        Gdk::z | Gdk::Z => Stated::Z,
        Gdk::q | Gdk::Q => Stated::Q,
        Gdk::_0 | Gdk::KP_0 => Stated::Zero,
        Gdk::plus | Gdk::KP_Add => Stated::Plus,
        Gdk::minus | Gdk::KP_Subtract => Stated::Minus,
        Gdk::equal | Gdk::KP_Equal => Stated::Equals,
        Gdk::slash | Gdk::KP_Divide => Stated::Slash,
        Gdk::question => Stated::Question,
        Gdk::Escape => Stated::Escape,
        Gdk::Delete | Gdk::KP_Delete => Stated::Delete,
        Gdk::Tab | Gdk::ISO_Left_Tab | Gdk::KP_Tab => Stated::Tab,
        Gdk::space | Gdk::KP_Space => Stated::Space,
        Gdk::Return | Gdk::KP_Enter => Stated::Enter,
        Gdk::Home | Gdk::KP_Home => Stated::Home,
        Gdk::End | Gdk::KP_End => Stated::End,
        Gdk::Left | Gdk::KP_Left => Stated::Left,
        Gdk::Right | Gdk::KP_Right => Stated::Right,
        Gdk::Up | Gdk::KP_Up => Stated::Up,
        Gdk::Down | Gdk::KP_Down => Stated::Down,
        Gdk::Page_Up | Gdk::KP_Page_Up => Stated::PageUp,
        Gdk::Page_Down | Gdk::KP_Page_Down => Stated::PageDown,
        _ => return None,
    })
}

/// The key a press means when [`key_pressed`] states nothing: the Latin letter at its place, for a
/// letter of another script, and nothing otherwise.
///
/// GDK reports an unmodified letter on a Russian, Greek, Hebrew or Arabic layout as that layout's
/// keyval, `Cyrillic_shcha` where a United States board writes `o`, so the table's letter rows
/// were lost on those keyboards as they were in the Qt window (review 2392-Q10). GDK's hardware
/// keycode is an XKB keycode under X11 and Wayland and a virtual-key code under Windows, which is
/// the one thing this host decides here (ADR 4139).
pub(super) fn at_place(key: gtk4::gdk::Key, keycode: u32) -> Option<viewer_host::Key> {
    use viewer_host::keys::{beyond_latin, latin_letter};
    if !key.to_unicode().is_some_and(beyond_latin) {
        return None;
    }
    latin_letter(place_of(keycode))
}

/// GDK's hardware keycode as the place of the key on the board.
const fn place_of(keycode: u32) -> viewer_host::keys::Position {
    use viewer_host::keys::Position;
    if cfg!(windows) {
        Position::WindowsVirtualKey(keycode)
    } else {
        Position::Xkb(keycode)
    }
}

/// The letter or the digit `key` stands for among the letters of the ribbon: itself, and for a
/// keyboard of another script the one at its place ([`at_place`]'s reason, ADR 4139).
pub(super) fn letter(key: gtk4::gdk::Key, keycode: u32) -> Option<char> {
    let written = key
        .to_unicode()
        .filter(|written| written.is_alphanumeric())?;
    if written.is_ascii() {
        return Some(written);
    }
    viewer_host::ribbon::letter_at(place_of(keycode))
}

/// The keyval a window shows for a key the table states: [`key_pressed`] read backwards, for a
/// menu entry's accelerator.
pub(super) const fn keyval(key: viewer_host::Key) -> gtk4::gdk::Key {
    use gtk4::gdk::Key as Gdk;
    use viewer_host::Key as Stated;
    match key {
        Stated::A => Gdk::a,
        Stated::B => Gdk::b,
        Stated::C => Gdk::c,
        Stated::D => Gdk::d,
        Stated::E => Gdk::e,
        Stated::F => Gdk::f,
        Stated::G => Gdk::g,
        Stated::U => Gdk::u,
        Stated::V => Gdk::v,
        Stated::X => Gdk::x,
        Stated::One => Gdk::_1,
        Stated::Two => Gdk::_2,
        Stated::Nine => Gdk::_9,
        Stated::Comma => Gdk::comma,
        Stated::F3 => Gdk::F3,
        Stated::F4 => Gdk::F4,
        Stated::F5 => Gdk::F5,
        Stated::F7 => Gdk::F7,
        Stated::F9 => Gdk::F9,
        Stated::H => Gdk::h,
        Stated::J => Gdk::j,
        Stated::K => Gdk::k,
        Stated::L => Gdk::l,
        Stated::M => Gdk::m,
        Stated::N => Gdk::n,
        Stated::O => Gdk::o,
        Stated::P => Gdk::p,
        Stated::R => Gdk::r,
        Stated::S => Gdk::s,
        Stated::T => Gdk::t,
        Stated::W => Gdk::w,
        Stated::Y => Gdk::y,
        Stated::Z => Gdk::z,
        Stated::Q => Gdk::q,
        Stated::Zero => Gdk::_0,
        Stated::Plus => Gdk::plus,
        Stated::Minus => Gdk::minus,
        Stated::Equals => Gdk::equal,
        Stated::Slash => Gdk::slash,
        Stated::Question => Gdk::question,
        Stated::Escape => Gdk::Escape,
        Stated::Delete => Gdk::Delete,
        Stated::Tab => Gdk::Tab,
        Stated::Space => Gdk::space,
        Stated::Enter => Gdk::Return,
        Stated::Home => Gdk::Home,
        Stated::End => Gdk::End,
        Stated::Left => Gdk::Left,
        Stated::Right => Gdk::Right,
        Stated::Up => Gdk::Up,
        Stated::Down => Gdk::Down,
        Stated::PageUp => Gdk::Page_Up,
        Stated::PageDown => Gdk::Page_Down,
    }
}

/// GDK's modifier state as the three modifiers [`viewer_host::keys`] reads.
///
/// **A function rather than two lines in the controller's closure**, so that the one thing this
/// host decides about a modifier can be tested without a display: a `gdk::ModifierType` is a set
/// of bits and nothing here calls into GTK. The other two hosts have the same seam.
///
/// Meta and the platform key are deliberately folded into none of them: they belong to a window
/// manager, and a host that passed one of them as Control would bind a key it was not given (ADR
/// 1192).
pub(crate) fn modifiers(held: gtk4::gdk::ModifierType) -> viewer_host::Modifiers {
    viewer_host::Modifiers {
        shift: held.contains(gtk4::gdk::ModifierType::SHIFT_MASK),
        ctrl: held.contains(gtk4::gdk::ModifierType::CONTROL_MASK),
        alt: held.contains(gtk4::gdk::ModifierType::ALT_MASK),
    }
}
