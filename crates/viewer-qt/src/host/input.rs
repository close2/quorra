//! What a person does with the keyboard and the pointer: the shared key table's meanings, the
//! wheel, the toolbar, a selection and its copy, and §12.9's measuring (filed here by ADR 1908).

use pdf_model::viewer_preferences::PageLayout;
use viewer_core::{Answer, Command, PointerAction, Query, Zoom};
use viewer_host::arrangement::next_layout;
use viewer_host::native_window::NativeWindow;
use viewer_host::trace::Topic;

use crate::bridge::ffi::QtQuad;
use crate::keys;

use super::{Host, quad};

/// Said where the page's field is asked for and is not there.
pub(crate) fn no_page_field() -> String {
    viewer_host::tools::NO_PAGE_FIELD.to_owned()
}

/// What stands in the empty field of *Find a Command…*.
pub(crate) fn command_prompt() -> String {
    viewer_host::command_search::PROMPT.to_owned()
}

/// What *Find a Command…* says where nothing was found for `typed`.
pub(crate) fn command_not_found(typed: &str) -> String {
    viewer_host::command_search::nothing_found(typed)
}

impl Host {
    /// A key was pressed, as `Qt::Key`, with Qt's own modifier state beside it.
    ///
    /// **What it means is [`viewer_host::keys`]'s answer and not this host's** (ADR 0526). This
    /// method used to hold five special cases and a table, and the table disagreed with the other
    /// two hosts about the arrow keys, about `f` and about Escape; what is left is
    /// [`keys::stated`] turning a number into a [`viewer_host::Key`] and [`Host::window_act`]
    /// doing the half of the answer that is a widget's rather than a message.
    pub(crate) fn key(&mut self, code: u32, shift: bool, ctrl: bool, alt: bool) {
        self.key_at(code, shift, ctrl, alt, 0, 0);
    }

    /// A key was pressed, as [`Self::key`], with its place on the keyboard beside it: what a
    /// letter of another script means is the Latin letter at that place ([`keys::at_place`], ADR
    /// 4139).
    pub(crate) fn key_at(
        &mut self,
        code: u32,
        shift: bool,
        ctrl: bool,
        alt: bool,
        place: u8,
        position: u32,
    ) {
        let Some(stated) = keys::stated(code).or_else(|| keys::at_place(code, place, position))
        else {
            return;
        };
        // When the key reached this window, against the `events` line its command prints once
        // handled: the length of the handler, which a page turn no longer spends reading (ADR
        // 2344).
        self.state
            .trace
            .say(Topic::Events, format_args!("key {stated:?} arrives"));
        // **A sound that sounds takes Escape**, before the table gives the key its other meanings:
        // the one key a person reaches for to silence a window (ADRs 3301, 3329). It arrives
        // through the find bar's close action, which hands it here ([`keys::ESCAPE`]).
        // A clip's pictures stop with it, and a silent clip's pictures take the key alone (ADR
        // 3562).
        if matches!(stated, viewer_host::Key::Escape) {
            let pictures = self.stop_the_pictures();
            if self.state.sounds.stop() || pictures {
                return;
            }
            if self.key_at_the_bar(stated, true) {
                return;
            }
            // The bar at the marked words went first; the box of a note is next, then the tool: one
            // step a press (ADRs 11354, 11355).
            if self.state.showing.noting.is_open() {
                self.note_box_leave();
                return;
            }
            // The tool in the hand takes Escape next, and the task's bar after it, one step a press
            // (ADR 10752); the selection stays.
            if let Some(said) = viewer_host::tools::step_back(&mut self.state) {
                self.say(said);
                self.update.chrome = true;
                return;
            }
        }
        // Enter with the *Text Box* tool in the hand puts a box in the middle of the page (ADR 11313), and
        // the frame of *Black Out…* moves by the arrows (ADR 11410).
        let held = viewer_host::Modifiers { shift, ctrl, alt };
        if let Some(pointed) = viewer_host::annotating::tool_key(self, stated, held) {
            self.after_the_gesture(pointed);
            return;
        }
        if matches!(stated, viewer_host::Key::Enter)
            && !(shift || ctrl || alt)
            && self.note_by_enter()
        {
            return;
        }
        if self.key_at_the_bar(stated, !(shift || ctrl || alt)) {
            return;
        }
        // **A sound held at its start takes Space**, which plays it: Table 291's `/A` false
        // pauses it "when activated", and this is the control that resumes it (ADR 3351).
        if matches!(stated, viewer_host::Key::Space) {
            let pictures = self.resume_the_pictures();
            if self.state.sounds.resume() || pictures {
                return;
            }
        }
        // **A synchronous sound or movie holds the reader** until it ends: every other key is
        // refused and said (Table 212's `/Synchronous`, ADR 3343; Table 307's, ADR 3853).
        if let Some(held) = self.state.held() {
            self.say(held);
            return;
        }
        let held = viewer_host::Modifiers {
            shift: shift || keys::shifted_by_name(code),
            ctrl,
            alt,
        };
        // A push-button §12.5.1's focus is on takes Space and Enter before the page does, since
        // no toolkit button stands over one to take them (ADR 1357). A key a placed control had
        // the keyboard for never arrives: `MainWindow::keyPressEvent` keeps Enter from one.
        let page = viewer_host::Keyboard::Page;
        if !self.keep_the_key(stated, held, page) {
            self.decide_the_key(stated, held);
        }
    }

    /// What `key`, which reached the page, comes to as the viewer stands, done.
    pub(super) fn decide_the_key(
        &mut self,
        stated: viewer_host::Key,
        held: viewer_host::Modifiers,
    ) {
        let page = viewer_host::Keyboard::Page;
        let mode = viewer_host::Mode::of(&self.state.presenting);
        let waiting = self.waiting();
        let decided = viewer_host::decide(
            keys::SYSTEM,
            &self.state.viewer,
            stated,
            held,
            mode,
            waiting,
            page,
        );
        if matches!(decided, viewer_host::Decided::NotYet) {
            self.keep_the_undecided(stated, held);
        } else {
            self.act_on(decided);
        }
    }

    /// What a key or a menu entry decided, done.
    fn act_on(&mut self, decided: viewer_host::Decided) {
        match decided {
            viewer_host::Decided::Activate { annotation, .. } => {
                self.dispatch(Command::Activate(annotation));
            }
            viewer_host::Decided::Comment(comment) => {
                self.at_the_note_box(|noting, viewer, _| noting.open_on(viewer, comment));
            }
            viewer_host::Decided::Say(said) => self.say(&said),
            viewer_host::Decided::NotYet => self.say(viewer_host::answering::NOT_ANSWERED_YET),
            viewer_host::Decided::Send(command) => {
                let Some(command) = viewer_host::page_grid::aimed(self, command) else {
                    return;
                };
                let marked = matches!(command, Command::Select(viewer_core::Selection::All));
                self.dispatch(command);
                if marked {
                    self.words_were_marked(viewer_host::marked_bar::By::TheKeyboard);
                }
            }
            viewer_host::Decided::Fill(commands) => {
                for command in commands {
                    self.dispatch(command);
                }
            }
            // The options are the placed `QComboBox`'s or `QListWidget`'s own, so it is given the
            // keyboard, which shows them on its next key (ADR 1566).
            viewer_host::Decided::List {
                name, annotation, ..
            } => self.aimed = Some((name, annotation)),
            viewer_host::Decided::Window(act) => self.window_act(act),
            viewer_host::Decided::Nothing => {}
        }
    }

    /// The command menus' headings ([`viewer_host::menu::Heading::shown`]), each with Qt's `&`
    /// before the letter that opens it with Alt.
    #[expect(
        clippy::unused_self,
        reason = "a method because the bridge declares every call into the window's `Host` on \
                  it, beside `command_menu`, which does read the host"
    )]
    pub(crate) fn command_headings(&self) -> Vec<String> {
        viewer_host::menu::Heading::shown()
            .map(|heading| {
                heading
                    .title()
                    .replacen(heading.letter(), &format!("&{}", heading.letter()), 1)
            })
            .collect()
    }

    /// The entries under the heading at `heading`, in the table's order.
    pub(crate) fn command_menu(&self, heading: usize) -> Vec<crate::bridge::ffi::QtCommandEntry> {
        let Some(wanted) = viewer_host::menu::Heading::shown().nth(heading) else {
            return Vec::new();
        };
        wanted
            .entries()
            .map(|(index, entry)| self.entry_in_a_menu(index, entry))
            .collect()
    }

    /// A person chose a command menu's entry: what its chord means, as a press of it would
    /// (ADR 4140), or the toggle it is (ADR 4141).
    ///
    /// A synchronous sound or movie holds the reader against a menu as against a key (ADR 3343).
    pub(crate) fn choose_command(&mut self, index: usize) {
        let Some(entry) = viewer_host::menu::ENTRIES.get(index) else {
            return;
        };
        if let Some(held) = self.state.held() {
            self.say(held);
            return;
        }
        self.state
            .trace
            .say(Topic::Events, format_args!("menu {:?} chosen", entry.label));
        let chosen = viewer_host::menu::chosen(keys::SYSTEM, &mut self.state, entry);
        self.act_on(chosen.decided);
        if let Some(said) = chosen.said {
            self.say(&said);
        }
        if let Some(files) = chosen.files {
            self.ask_for_files(files);
        }
        if chosen.notices {
            self.update.said = true;
        }
    }

    /// What *Find a Command…* lists for what was typed, the likeliest first (ADR 11166).
    pub(crate) fn command_lines(&self, typed: &str) -> Vec<crate::bridge::ffi::QtCommandLine> {
        let recent = &self.state.recent_commands;
        let mut lines = viewer_host::command_search::found(keys::SYSTEM, typed, recent, &|entry| {
            entry.dimmed(&self.state)
        });
        viewer_host::past::Steps::now(&self.state).beneath(&mut lines);
        lines
            .into_iter()
            .map(|line| crate::bridge::ffi::QtCommandLine {
                index: line.entry,
                beneath: line.beneath(),
                name: line.name.to_owned(),
                key: line.key.unwrap_or_default(),
                enabled: line.dimmed.is_none(),
            })
            .collect()
    }

    /// The command at `index` was chosen from that list: it is done, and remembered at its head.
    pub(crate) fn choose_found_command(&mut self, index: usize) {
        self.state.recent_commands.used(index);
        self.choose_command(index);
    }

    /// The page magnified until every control on it has room for its words.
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

    /// The next place of the words looked for, or the one before. With nothing typed there is nothing to
    /// look for again, so the bar asks what.
    fn find_again(&mut self, backward: bool) {
        if self.state.needle.is_empty() {
            self.update.find_bar = true;
        } else {
            NativeWindow::find(self, backward);
        }
    }

    /// The tools put in sight, and the keyboard in their field for a page.
    fn ask_for_a_page(&mut self) {
        self.state.tools.hidden = false;
        self.update.chrome = true;
        self.update.type_a_page = true;
    }

    /// What *Black Out…* and its like do, and the dialogue one of them asks for.
    fn black_out(&mut self, act: viewer_host::blackout::Act) {
        self.put_the_bar_away();
        if let Some(of) = viewer_host::blackout::in_a_window::act(self, act) {
            self.ask_a_list(of);
        }
        self.update.chrome = true;
    }

    /// §12.5.6.6's annotation, where `text`, is authored by dragging a rectangle and then typing into it:
    /// the drag is `viewer_host::Annotating`'s and the typing is Qt's own editor (ADR 4148). Otherwise an
    /// annotation already on the page is held, moved, resized and deleted by the same gesture; the edits and
    /// their restriction are the core's (ADR 8389).
    fn turn_a_tool_on_or_off(&mut self, text: bool) {
        let annotating = &mut self.state.showing.annotating;
        let said = if text {
            annotating.toggle_free_text()
        } else {
            annotating.toggle_arranging()
        };
        self.say(said);
        self.update.chrome = true;
    }

    /// The half of the key table that is a widget's rather than a message.
    ///
    /// Matched exhaustively and with no catch-all arm, which is `doc/ui-boundary.md`'s rule applied
    /// one layer out: a binding added to [`viewer_host::keys`] fails to compile in all three hosts.
    ///
    /// **Four of these arms are a flag rather than a call**, and the reason is this crate's shape
    /// rather than Qt's: [`crate::bridge`] states that C++ owns the `Host` for the life of
    /// `QApplication::exec` and that Rust never calls a Qt object, which is what keeps the crate to
    /// one hand-written `unsafe` token. So showing a find bar, a panel or a card of notices is a
    /// [`QtUpdate`](crate::bridge::ffi::QtUpdate) field the window reads back — the shape `window`
    /// has had since ADR 0470 and `clipboard` since ADR 0519.
    pub(super) fn window_act(&mut self, act: viewer_host::WindowAct) {
        match act {
            // Qt places widgets in logical pixels and `Command::Scroll` speaks device ones, which
            // is why the table states a distance rather than building the message itself.
            viewer_host::WindowAct::ScrollBy(by) => {
                self.dispatch(viewer_host::scroll_by(by, self.scale));
            }
            // The only binding whose answer leaves the program: §14.8.2.5's text on the session's
            // clipboard. Not a command, because what a copy *is* belongs to the platform (ADR
            // 0519).
            viewer_host::WindowAct::Copy => self.copy_selection(),
            // The strip of open documents, whose *order* is this window's and whose focus is a
            // message. One document is its own next, so the key is harmless before anything has
            // opened a second (ADR 1264).
            viewer_host::WindowAct::NextDocument => {
                if !self.holds_for_the_print() {
                    let next = self.state.documents.next_id();
                    self.show_document(next);
                }
            }
            viewer_host::WindowAct::CloseDocument => self.close_document(),
            // A `QFileDialog` is a Qt object and Rust never calls one, so the key goes out as a
            // flag and the path comes back through `Host::open_chosen` (ADR 1275).
            viewer_host::WindowAct::OpenDocument => self.update.choose_document = true,
            // A file command on its chord: the same dialogue its menu entry asks for, through the
            // same flag (ADR 8887).
            viewer_host::WindowAct::Files(files) => self.ask_for_files(files),
            viewer_host::WindowAct::SaveCopy
            | viewer_host::WindowAct::CleanCopy
            | viewer_host::WindowAct::LockedCopy
            | viewer_host::WindowAct::UnlockedCopy
            | viewer_host::WindowAct::CopyForPeople
            | viewer_host::WindowAct::EarlierStates
            | viewer_host::WindowAct::MakeSmaller
            | viewer_host::WindowAct::ChoosePages(_)
            | viewer_host::WindowAct::AllPages
            | viewer_host::WindowAct::Remembered(_) => self.ask_first(act),
            viewer_host::WindowAct::Find => self.update.find_bar = true,
            viewer_host::WindowAct::FindAgain { backward } => self.find_again(backward),
            // Table 29's "any other window visible" is a *permission* and this is the reader's
            // wish beside it; `Host::chrome` composes the two, so leaving full screen puts back
            // what the reader had rather than what the document last permitted.
            viewer_host::WindowAct::Panel => {
                self.panel_shown = self.grid_goes() || !self.panel_shown;
                self.build_the_panels_owed();
                self.update.window = true;
            }
            // The tab is turned to as a document's own `/PageMode` turns to one.
            viewer_host::WindowAct::ShowPanel(tab) => self.show_panel(tab),
            viewer_host::WindowAct::ShowChanges => self.show_the_changes(),
            viewer_host::WindowAct::BlackOut(act) => self.black_out(act),
            // §12.9's measuring. No pixel of the page is different: what the mode changes is
            // that a press is a point rather than the start of the text selection.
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
            viewer_host::WindowAct::SignatureLayer
            | viewer_host::WindowAct::IsThisSigned
            | viewer_host::WindowAct::AsSigned(_)
            | viewer_host::WindowAct::ChangedPlace { .. } => {
                self.about_the_signatures(act);
            }
            viewer_host::WindowAct::Notices => self.update.notices = true,
            viewer_host::WindowAct::FindCommand => self.update.find_command = true,
            viewer_host::WindowAct::GoToPage => self.ask_for_a_page(),
            viewer_host::WindowAct::Restrictions => self.update.menu = true,
            viewer_host::WindowAct::Present | viewer_host::WindowAct::LeaveFullScreen => {
                self.present_or_stop();
            }
            // Table 29's six arrangements are cycled, so what to send depends on which one is in
            // force — a fact about this host's state rather than about the key.
            viewer_host::WindowAct::NextLayout => {
                self.lay_out(next_layout(self.state.showing.layout));
            }
            viewer_host::WindowAct::Layout(layout) => self.lay_out(layout),
            // What `w` sends depends on what this page's controls measured, so the command cannot
            // be built from the key alone. `viewer-gtk` answers the same way.
            viewer_host::WindowAct::FitControls => self.fit_the_controls(),
            viewer_host::WindowAct::FreeText | viewer_host::WindowAct::Arrange => {
                self.turn_a_tool_on_or_off(act == viewer_host::WindowAct::FreeText);
            }
            viewer_host::WindowAct::Note
            | viewer_host::WindowAct::InTheBox(_)
            | viewer_host::WindowAct::Decide(_) => self.note_act(act),
            viewer_host::WindowAct::DeleteHeld => {
                viewer_host::annotating::delete_the_held(self);
                self.update.chrome = true;
            }
            // §7.6.4.2's bit 3, and then RFC 0004 §6's preview — which is what this host has
            // (ADRs 1180, 2157).
            viewer_host::WindowAct::Print => {
                match viewer_host::print_key(viewer_host::Printer::Preview {
                    standing: self.state.printing.is_some(),
                }) {
                    viewer_host::PrintKey::Ask(command) => self.dispatch(command),
                    viewer_host::PrintKey::End(said) => {
                        self.print_finish();
                        self.say(said);
                    }
                }
            }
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

    /// The wheel turned away from the person, in logical pixels where `pixels` says so and in
    /// notches otherwise.
    ///
    /// A notch moves `viewer_host::SCROLL_NOTCH`, counted by `viewer_host::DiscreteWheel` as
    /// `viewer-gtk`'s `DISCRETE` controller counts it, so a notch moves the two windows alike
    /// (ADR 2274); a touchpad's pixels move the page as far as the finger went, by the distance
    /// `viewer_host::WheelTravel::distance` gives both windows (ADR 2291). Device pixels out, because that is what `Command::Scroll` speaks, and
    /// turned towards the person, which is the boundary's positive.
    pub(crate) fn scrolled(&mut self, dx: f32, dy: f32, pixels: bool) {
        // A synchronous sound or movie holds the reader; the title already says so (ADRs 3343,
        // 3853).
        if self.state.held().is_some() {
            return;
        }
        self.put_the_bar_away();
        let travel = if pixels {
            viewer_host::WheelTravel::Pixels { x: dx, y: dy }
        } else {
            let (x, y) = self.discrete_wheel.notches(dx, dy);
            #[expect(
                clippy::cast_precision_loss,
                reason = "a notch count, which `DiscreteWheel` clamps to sixty-four"
            )]
            let counted = viewer_host::WheelTravel::Notches {
                x: x as f32,
                y: y as f32,
            };
            counted
        };
        // The one distance both windows spend (ADR 2291), turned towards the person.
        let (x, y) = travel.distance();
        let (dx, dy) = (-x * self.scale, -y * self.scale);
        if zoom_probe_enabled() {
            viewer_host::say!(
                "zoom-record {{\"v\":1,\"host\":\"qt\",\"pid\":{},\"kind\":\"scroll-dispatch\",\"unit\":\"{}\",\"dx_device\":{dx},\"dy_device\":{dy}}}",
                std::process::id(),
                if pixels { "pixels" } else { "notches" },
            );
        }
        // Over an `/F 3` picture that overflows its rectangle the wheel is the picture's
        // scrolling interface (ADR 3901).
        if let Some(at) = self.pointer_at
            && self.scroll_the_picture(at, (dx, dy))
        {
            return;
        }
        if dx != 0.0 || dy != 0.0 {
            self.dispatch(Command::Scroll { dx, dy });
        }
    }

    /// Control and the wheel: a step a click and a proportion of one between, about the point
    /// under the pointer.
    ///
    /// `amount` is Qt's travel turned away from the person, in notches, or in pixels where
    /// `pixels` says the device reported those; `viewer_host::ZoomTravel` turns it into the
    /// commands `viewer-gtk` sends for the same event — one step for a whole notch, a proportion of
    /// one for a high-resolution wheel's part of a notch or a touchpad's pixels (ADR 2274). `(x,
    /// y)` is the pointer in device pixels of the viewport, the point `quorra` and `quorra-gtk`
    /// keep still too.
    pub(crate) fn wheel_zoom(&mut self, amount: f32, pixels: bool, x: f32, y: f32) {
        if self.state.held().is_some() {
            return;
        }
        let travel = if pixels {
            viewer_host::WheelTravel::Pixels { x: 0.0, y: amount }
        } else {
            viewer_host::WheelTravel::Notches { x: 0.0, y: amount }
        };
        let zoom = viewer_host::ZoomTravel::of(travel);
        let (steps, factor) = match zoom {
            viewer_host::ZoomTravel::Steps(steps) => (steps, 1.0),
            viewer_host::ZoomTravel::Factor(factor) => (0, factor),
        };
        if zoom_probe_enabled() {
            viewer_host::say!(
                "zoom-record {{\"v\":1,\"host\":\"qt\",\"pid\":{},\"kind\":\"zoom-accumulator\",\"amount\":{amount},\"unit\":\"{}\",\"steps\":{steps},\"factor\":{factor},\"core_x\":{x},\"core_y\":{y}}}",
                std::process::id(),
                if pixels { "pixels" } else { "notches" },
            );
        }
        let commands = zoom.commands(&self.state.viewer, self.scale, Some((x, y)));
        let zoomed = !commands.is_empty();
        self.put_the_bar_away();
        for command in commands {
            self.dispatch(command);
        }
        if zoomed
            && zoom_probe_enabled()
            && let Some(placed) = viewer_host::placement_receipt(&self.state.viewer)
        {
            viewer_host::say!(
                "zoom-probe qt zoom-geometry {{\"anchor_x\":{x},\"anchor_y\":{y},{placed}}}"
            );
        }
    }

    /// The keyboard's Shift and Control, and whether an arrow key is making a choice control's
    /// selection, told to the core where they changed since it was last told: the field's Table
    /// 199 `/K` reads the arrows as Adobe's `event.keyDown` (ADRs 1762, 1771, 1786).
    pub(crate) fn keys(&mut self, shift: bool, control: bool, arrows: bool) {
        let keys = pdf_model::view::Keys {
            shift,
            modifier: control,
            arrows,
        };
        if keys != self.keys_told {
            self.keys_told = keys;
            self.dispatch(Command::Keys(keys));
        }
    }

    /// The pointer moved or a button changed.
    pub(crate) fn pointer(&mut self, x: f32, y: f32, action: u8) {
        self.pointer_at = Some((x, y));
        self.clicked_at = None;
        let action = match action {
            0 => PointerAction::Moved,
            1 => PointerAction::Pressed,
            2 => PointerAction::Dragged,
            3 => PointerAction::Released,
            // Trap 5: a number this host did not send is a mistake in the C++ half, and a silent
            // `Moved` would hide it behind a working-looking window.
            other => {
                self.say(&format!(
                    "the window sent pointer action {other}, which is none"
                ));
                return;
            }
        };
        // A synchronous sound or movie holds the reader: a press is refused and said, and the rest
        // of a gesture it began goes nowhere (ADRs 3343, 3853).
        if let Some(held) = self.state.held() {
            if matches!(action, PointerAction::Pressed) {
                self.say(held);
            }
            return;
        }
        // A press on a clip's controller bar is the bar's (ADR 3610); the page never sees it, so
        // the release that follows activates nothing.
        if matches!(action, PointerAction::Pressed) && self.press_the_bar((x, y)) {
            return;
        }
        // §12.5.6.6's rectangle and §12.5.6.15's file take the press while one is armed, and a
        // press on a free text annotation this session added goes back into it (ADR 4148).
        if self.annotating_pointer((x, y), action) {
            return;
        }
        // §12.9's mode takes the press before the text selection does, which is the one thing
        // it takes away: the two gestures are the same gesture and a window cannot tell them
        // apart from the pointer alone (ADR 1191).
        if self.state.showing.measuring.is_on() {
            if matches!(action, PointerAction::Pressed) {
                self.measure((x, y));
            }
            return;
        }
        let mut told_at = (x, y);
        match action {
            PointerAction::Moved => self.the_pointer_leaves_the_bar((x, y)),
            PointerAction::Released => {
                told_at = viewer_host::noting::clicked(&mut self.state, (x, y));
            }
            _ => {}
        }
        match action {
            PointerAction::Pressed if self.on_a_box => {}
            PointerAction::Released if self.on_a_box => self.clicked_at = Some((x, y)),
            _ => self.dispatch(Command::Pointer {
                at: told_at,
                action,
            }),
        }
        if action == PointerAction::Released && self.state.showing.noting.told().is_some() {
            self.mind_the_popups();
        }
        match action {
            PointerAction::Pressed => self.marks_words = true,
            PointerAction::Released if std::mem::take(&mut self.marks_words) => {
                self.words_were_marked(viewer_host::marked_bar::By::ThePointer((x, y)));
            }
            _ => {}
        }
        // §12.5.6.5's activation region or the page's text, asked at pointer speed — which is
        // what makes `Query::LinkAt` and `Query::TextAt` queries rather than commands. The
        // standard states no cursor at all, so what a reader sees over either is a convention;
        // which one the pointer is over is `viewer_host::Under`'s, the decision all three hosts
        // keep, and the flag is how it reaches a Qt object without Rust calling one (ADR 2856).
        let under = viewer_host::Under::at(&self.state.viewer, (x, y));
        if under != self.under {
            self.under = under;
            self.update.cursor = true;
            self.state.trace.say(
                Topic::Pointer,
                format_args!("the pointer is over {under:?}"),
            );
        }
    }

    /// The magnification the page is drawn at now, in the units [`Zoom::Scale`] takes.
    ///
    /// `PageGeometry::scale` is device pixels per user space unit — "the zoom and the display's
    /// scale together" — and `Zoom::Scale` is *logical* pixels per user space unit, so the
    /// display's own factor comes back out. The same arithmetic `viewer-gtk` does, and it has to
    /// be the same: a doubled display would otherwise put one host's answer out by two.
    pub(super) fn showing_at(&self) -> Option<f32> {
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

    /// The text a copy is putting on the clipboard, which this also clears.
    ///
    /// Taken rather than borrowed, for the reason every other `take_` on this bridge is: a
    /// `cxx::String` is a copy whichever way it crosses, and leaving the characters here
    /// afterwards would be this host holding a second clipboard nobody reads.
    pub(crate) fn take_clipboard(&mut self) -> String {
        std::mem::take(&mut self.clipboard)
    }

    /// What is selected on the page.
    pub(crate) fn selection(&self) -> Vec<QtQuad> {
        match self.state.viewer.query(Query::Selection) {
            Answer::Selected(selected) => selected.quads.iter().copied().map(quad).collect(),
            _ => Vec::new(),
        }
    }

    /// §12.9's traced path, in device pixels of the viewport, as flat `x, y` pairs.
    ///
    /// **The rubber band, which is chrome and not a message.** §12.9 states no state for a viewer
    /// to be in, so the points are this host's (`viewer_host::Measuring`) and what they look like
    /// is this platform's; `viewer_core::Query::Measure` answers what they *mean* and never sees a
    /// pixel of this (ADR 1264).
    pub(crate) fn measuring(&self) -> Vec<f32> {
        self.state
            .showing
            .measuring
            .points()
            .iter()
            .flat_map(|point| [point[0], point[1]])
            .collect()
    }

    /// Whether the pointer is over §12.5.6.5's activation region.
    pub(crate) fn over_link(&self) -> bool {
        self.under == viewer_host::Under::Link
    }

    /// Whether the pointer is over the page's text and no link (ADR 2856).
    pub(crate) fn over_text(&self) -> bool {
        self.under == viewer_host::Under::Text
    }
}

/// Whether a Qt wheel event is counted in pixels rather than in notches, by
/// `viewer_host::WheelTravel::of`'s one rule; the angle is Qt's eighths of a degree, a hundred and
/// twenty to a notch (ADR 2274).
pub(crate) fn wheel_in_pixels(
    angle_x: i32,
    angle_y: i32,
    pixel_x: i32,
    pixel_y: i32,
    gesture: bool,
) -> bool {
    #[expect(
        clippy::cast_precision_loss,
        reason = "eighths of a degree and pixels of one event, far inside f32's exact integers"
    )]
    let travel = viewer_host::WheelTravel::of(
        (angle_x as f32 / 120.0, angle_y as f32 / 120.0),
        (pixel_x as f32, pixel_y as f32),
        gesture,
    );
    matches!(travel, viewer_host::WheelTravel::Pixels { .. })
}

/// Whether the opt-in zoom receipts are written, read from the environment once per process —
/// as `viewer-gtk`'s probe and `cpp/window.cpp`'s `zoomProbe()` read it — rather than on every
/// wheel step the receipt describes (ADR 2251).
fn zoom_probe_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("PDFVIEWER_ZOOM_PROBE").is_some())
}
