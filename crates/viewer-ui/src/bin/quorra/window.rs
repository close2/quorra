//! winit's side of the program: the window, the event loop's three callbacks, and the keyboard.
//!
//! Everything the toolkit calls is here and nothing else is, which is what makes the rest of this
//! program readable without knowing winit: an event arrives, is named, and is handed to the
//! module that owns the answer.
//!
//! **The key *table* is no longer here, and that is the point of ADR 0526.** What this module
//! holds is the half a toolkit genuinely owns besides the translation — [`App::pressed_at`], which
//! decides in what order this window's chrome claims a press before the page ever sees it. The
//! translation of a `winit::keyboard::Key` into the key [`viewer_host::keys`] states a meaning for
//! is [`viewer_ui::winit_input::stated`], shared with `quorra-confined` (ADR 9326). What a press
//! *means* is the same value in every host.

use std::sync::Arc;

use viewer_core::{Answer, Command, Find, PointerAction, Query};
use viewer_host::{say, tell};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

use crate::app::App;
use crate::surface::State;
use crate::trace::{Topic, describe_window_event};
use crate::typing::Drawing;
use viewer_host::Clock;
use viewer_host::card_keys::{Card, Goes};

impl App {
    /// The window's inside in points, where that is a size of its own.
    fn window_size(&self) -> Option<(u32, u32)> {
        viewer_ui::window_size::of(&self.state.as_ref()?.window)
    }

    /// One pointer event of `e`'s mode at `at`, through `viewer_host::Annotating`: the edit it
    /// ends with sent, and the outline redrawn (ADR 8389).
    pub(crate) fn arrange(&mut self, at: (f32, f32), action: PointerAction) {
        if !self.keeps_the_arranging(at, action) {
            self.arrange_now(at, action);
        }
    }

    /// [`Self::arrange`], for an event whose turn has come.
    pub(crate) fn arrange_now(&mut self, at: (f32, f32), action: PointerAction) {
        self.arranging.hold_ctrl(self.control);
        match self.arranging.pointer(&self.viewer, at, action) {
            viewer_host::Placed::Arranged(Some(command)) => self.dispatch(command),
            viewer_host::Placed::BlackedOut(commands) => {
                for command in commands {
                    self.dispatch(command);
                }
            }
            viewer_host::Placed::NoteAt(at) => {
                self.dragging = false;
                self.note_at(at);
                self.mind_the_tools();
            }
            // The file's pin is on the page, and the tool that put it there is down.
            viewer_host::Placed::Attached(command) => {
                self.dragging = false;
                self.dispatch(command);
                self.mind_the_tools();
            }
            _ => {}
        }
        self.redraw();
    }

    /// The pointer moved: while `e`'s mode holds a drag, the outline follows it.
    ///
    /// Answers whether the drag is one of *Black Out…*'s, of which the page hears nothing: the words it
    /// marks are asked for by themselves.
    pub(crate) fn arranging_dragged(&mut self) -> bool {
        let blacks_out = self.arranging.blacks_out();
        if self.dragging && (blacks_out || self.arranging.is_arranging()) {
            self.arrange(self.on_page(self.cursor), PointerAction::Dragged);
        }
        self.dragging && blacks_out
    }

    /// `e`, and Delete: the mode toggled, or the held annotation deleted.
    fn arranging_act(&mut self, act: viewer_host::WindowAct) {
        if matches!(act, viewer_host::WindowAct::DeleteHeld) {
            self.delete_the_held();
        } else {
            tell!("note: {}", self.arranging.toggle_arranging());
        }
        self.redraw();
    }

    /// Delete: `viewer_host::annotating::delete_the_held` in a window that is no such window. What is
    /// held in a tab that still waits for a page's read is not outlined, and is not deleted.
    pub(crate) fn delete_the_held(&mut self) {
        if self.arranging.held().is_none() {
            tell!("note: {}", viewer_host::annotating::NOTHING_HELD);
            return;
        }
        if !self.waits_for_its_document() && self.keeps_the_delete() {
            return;
        }
        if self.waits_for_its_document() {
            tell!("note: {}", viewer_host::in_order::NOT_THERE_ANY_MORE);
            return;
        }
        match self.arranging.delete_held(&self.viewer) {
            Some(command) => self.dispatch(command),
            None => tell!("note: {}", viewer_host::annotating::NOTHING_HELD),
        }
    }

    /// One end of a click on the page, at a point of the page's own viewport.
    ///
    /// **What a click *is* on this host, in one place rather than in the mouse handler.** It is
    /// three things and the order matters: §12.5.1's activation aims the keyboard where a field
    /// takes one, §12.7.5.2's toggling gives a check box or a radio button its value, and
    /// `Command::Pointer` is what the core sees — §12.6.3's triggers, §12.5.5's appearance state,
    /// §12.5.6.5's link, and the anchor a selection is dragged from.
    ///
    /// It is a method of its own because a mouse is no longer the only thing that clicks: an
    /// assistive technology asking `org.a11y.atspi.Action` for a click on a node reaches
    /// [`App::act`], and [`Self::click_for_a_client`] makes a press and a release of it here. Two
    /// callers of one definition, so a screen reader's click cannot become a *different* click from
    /// a person's by drifting from it (ADR 0425).
    pub(crate) fn click_page(&mut self, at: (f32, f32), element: ElementState) {
        self.click(at, element, false);
    }

    /// An assistive technology's click at a point of the page's own viewport: a press and a release,
    /// except that a button is turned by one edit ([`App::toggle_button`]).
    pub(crate) fn click_for_a_client(&mut self, at: (f32, f32)) {
        self.click(at, ElementState::Pressed, true);
        self.click(at, ElementState::Released, true);
    }

    /// One end of a click while a card is up that takes the pointer from the page. Answers whether
    /// there is one.
    ///
    /// **The release of a press the page had still is the page's**: the press may be what put the
    /// question, and what is left of the click waits with it (ADR 10147). Kept from the core, the
    /// button would also stay down there, and the next move select text.
    pub(crate) fn under_a_card(&mut self, element: ElementState) -> bool {
        if !self.question.shown && self.print_panel.is_none() {
            return false;
        }
        if element == ElementState::Released && self.dragging {
            self.click_page(self.on_page(self.cursor), element);
        }
        true
    }

    /// [`Self::click_page`], `whole` where both ends are one act and no button is held between.
    fn click(&mut self, at: (f32, f32), element: ElementState, whole: bool) {
        // Everything a click comes to is made out of what stands under the point; each mode of the
        // pointer keeps its own presses.
        let moded = self.places_on_the_page() || self.measuring.is_on();
        if moded || !self.keeps_the_click(at, element, whole) {
            self.click_now(at, element, whole);
        }
    }

    /// Whether a press on the page is the one that holds what is there or puts a file's pin down.
    fn places_on_the_page(&self) -> bool {
        self.arranging.is_arranging()
            || self.arranging.is_carrying()
            || self.arranging.places_a_note()
            || self.arranging.blacks_out()
    }

    /// [`Self::click`], for one whose turn has come.
    pub(crate) fn click_now(&mut self, at: (f32, f32), element: ElementState, whole: bool) {
        if element == ElementState::Pressed {
            self.pressed_beside_the_note(at);
        }
        // `e`'s mode takes the press as §12.9's does: a person holding annotations has not said
        // "follow the link underneath" (ADR 8389). So does a file whose pin is still to be put down.
        if self.places_on_the_page() {
            let pressed = element == ElementState::Pressed;
            self.dragging = pressed;
            let action = if pressed {
                PointerAction::Pressed
            } else {
                PointerAction::Released
            };
            self.arrange(at, action);
            return;
        }
        // §12.9's mode takes the press before the text selection does, which is the one thing it
        // takes away: the two gestures are the same gesture and a window cannot tell them apart
        // from the pointer alone (ADR 1191).
        if self.measuring.is_on() {
            if element == ElementState::Pressed {
                self.measure(at);
            }
            return;
        }
        if element == ElementState::Pressed {
            // **§12.7.5.4's open list claims the press first**, which is the same ordering the
            // key handler applies to a modal card: a control drawn over the page is between the
            // pointer and the page, so a press on it is not a press on what is underneath.
            if self.press_on_choices(at) {
                return;
            }
            // §12.5.6.14's window is over the page too, and a press on one puts its comment's box up
            // (ADR 11354).
            if self.press_on_note(at) {
                return;
            }
            self.aim_at_field(at);
            // And the other half of §12.7.5.4 (ADR 0596): a press on a choice field lists its
            // options, because picking one is what the clause's two controls are *for* and typing a
            // value is what Table 233 bit 19 permits for one of them.
            if let Some(pressed) = self.lists_choices(at) {
                // The widget is pressed as any other is, before its list is over it: Table 197's
                // `/D` and `/Fo`, and with the focus the `/Bl` that commits what is chosen (ADR
                // 1592). The release is paired here, the pointer being over the list from now on.
                for action in [PointerAction::Pressed, PointerAction::Released] {
                    self.dispatch(Command::Pointer { at, action });
                }
                self.open_choices(pressed);
                return;
            }
            // And §12.7.5.2's other kind of press, which takes no keyboard: a click on a check
            // box or a radio button is what *gives* it a value. Nothing happens where the press
            // was not on one.
            if self.toggle_button(at, whole) {
                return;
            }
        } else if !self.dragging {
            // The press this release pairs with went to §12.7.5.4's list, which is *over* the
            // page, so the core never saw one. Sending the release alone would be a §12.6.3
            // mouse-up with no mouse-down under it, ending a selection drag nobody started.
            return;
        }
        self.dragging = element == ElementState::Pressed;
        let told_at = if element == ElementState::Released {
            self.clicked_for_a_note(at)
        } else {
            at
        };
        self.dispatch(Command::Pointer {
            at: told_at,
            action: match element {
                ElementState::Pressed => PointerAction::Pressed,
                ElementState::Released => PointerAction::Released,
            },
        });
        if element == ElementState::Released {
            self.mind_the_note();
            self.words_were_marked(viewer_host::marked_bar::By::ThePointer(at));
        }
    }

    /// One more point of §12.9's measurement, and what the path comes to now.
    ///
    /// The points are this window's — a rubber band is chrome — and the arithmetic is the
    /// document's, which is the split [`viewer_core::Query::Measure`] exists for: Table 267's
    /// conversions and §12.9.2's formatting are a reading of the file, and no host holds either.
    pub(crate) fn measure(&mut self, at: (f32, f32)) {
        if !self.keeps_the_point(at) {
            self.measure_now(at);
        }
    }

    /// [`Self::measure`], for a point whose turn has come.
    pub(crate) fn measure_now(&mut self, at: (f32, f32)) {
        if !self.measuring.point(at) {
            return;
        }
        let points = self.measuring.points().to_vec();
        let (traced, located) = match self.viewer.query(Query::Measure(&points)) {
            Answer::Measured { traced, located } => (Some(traced), located),
            _ => (None, None),
        };
        self.measured =
            viewer_host::measuring::said(points.len(), traced.as_ref(), located.as_ref());
        tell!("note: {}", self.measured);
        self.retitle();
    }
}

impl ApplicationHandler for App {
    /// An assistive technology asked for something, on a thread this loop is not in.
    ///
    /// The only user event this program has, and it carries nothing: `viewer_accessibility`'s
    /// queue holds the requests and this is only what makes the loop come round to read them. A
    /// window resting in [`ControlFlow::Wait`] would otherwise carry a screen reader's request out
    /// at the next unrelated event, which for a person using only a screen reader is never.
    fn user_event(&mut self, _event_loop: &ActiveEventLoop, (): ()) {
        self.act();
        // And the sound player's thread, with what it has to say about a sound (ADR 3301).
        self.take_the_sounds();
        // §12.7.6.2's `submit-form` thread wakes the loop the same way (ADR 1291).
        self.take_the_answers();
        // And so does the one that hears another window change a setting (ADR 11347).
        self.hear_the_settings();
        // And so does the thread reading what page one did not need (ADR 1543).
        self.take_the_preparation();
        // And the print panel's threads, with a queue list or a queue's answer (ADR 8998).
        self.look_at_the_printing();
        // A wake from another thread means somebody has news for the next tick — the
        // accessibility bridge's request, or the render thread's sharp picture (ADR 0699)
        // — and a loop at rest would otherwise sit on it until the next input.
        self.redraw();
    }

    /// The percentiles, printed on the way out.
    ///
    /// **The shape of the question "why did it feel slow" is a distribution**, and the trace
    /// that raised ADR 0227 had 63 frame lines and no way to say that their median was
    /// 60 ms and their worst 514 without a spreadsheet. Here because it costs nothing per frame
    /// and everything it needs is already recorded.
    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.frames.summary(
            self.trace,
            self.stale.count(),
            self.stale.refusals(),
            &self.cadence,
        );
    }
    /// Keeps the clocks — [`App::come_to_rest`]'s — and a clip's pictures: the picture that is due
    /// is put up before the loop rests, and the rest ends no later than the next picture's time,
    /// so a window showing a clip wakes at its pictures' rate and no faster (ADR 3545).
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let next_picture = self.show_the_pictures();
        self.keep_the_media_window(event_loop);
        // The print panel and its job, looked at without waiting; a job's threads wake nobody,
        // so while one runs the loop comes round at the job's poll (ADR 8998).
        let printing = self.look_at_the_printing();
        self.answer_what_waited_for_the_print();
        self.come_to_rest(event_loop);
        self.hand_out_what_was_put_off();
        // A press that waits is given up in its time, whatever else the loop rests on (ADR 10734).
        if let Some(due) = self.give_up_the_presses() {
            let flow = match event_loop.control_flow() {
                ControlFlow::Poll => ControlFlow::Poll,
                ControlFlow::Wait => ControlFlow::WaitUntil(due),
                ControlFlow::WaitUntil(wake) => ControlFlow::WaitUntil(wake.min(due)),
            };
            event_loop.set_control_flow(flow);
        }
        if let Some(due) = printing
            .then(|| std::time::Instant::now().checked_add(viewer_host::printing::POLL))
            .flatten()
        {
            let flow = match event_loop.control_flow() {
                ControlFlow::Poll => ControlFlow::Poll,
                ControlFlow::Wait => ControlFlow::WaitUntil(due),
                ControlFlow::WaitUntil(wake) => ControlFlow::WaitUntil(wake.min(due)),
            };
            event_loop.set_control_flow(flow);
        }
        // What a person changed is written down a few seconds later (ADR 11291).
        if let Some(due) = self.look_at_the_unsaved_changes() {
            let flow = match event_loop.control_flow() {
                ControlFlow::Poll => ControlFlow::Poll,
                ControlFlow::Wait => ControlFlow::WaitUntil(due),
                ControlFlow::WaitUntil(wake) => ControlFlow::WaitUntil(wake.min(due)),
            };
            event_loop.set_control_flow(flow);
        }
        // A line for something done goes in its time (ADR 11213).
        if let Some(due) = self.look_at_the_line() {
            let flow = match event_loop.control_flow() {
                ControlFlow::Poll => ControlFlow::Poll,
                ControlFlow::Wait => ControlFlow::WaitUntil(due),
                ControlFlow::WaitUntil(wake) => ControlFlow::WaitUntil(wake.min(due)),
            };
            event_loop.set_control_flow(flow);
        }
        // A search for every place of a word is looked at.
        if let Some(due) = self.look_for_places() {
            let flow = match event_loop.control_flow() {
                ControlFlow::Poll => ControlFlow::Poll,
                ControlFlow::Wait => ControlFlow::WaitUntil(due),
                ControlFlow::WaitUntil(wake) => ControlFlow::WaitUntil(wake.min(due)),
            };
            event_loop.set_control_flow(flow);
        }
        // The list of comments takes in what was read since.
        if let Some(due) = self.look_at_the_comments() {
            let flow = match event_loop.control_flow() {
                ControlFlow::Poll => ControlFlow::Poll,
                ControlFlow::Wait => ControlFlow::WaitUntil(due),
                ControlFlow::WaitUntil(wake) => ControlFlow::WaitUntil(wake.min(due)),
            };
            event_loop.set_control_flow(flow);
        }
        // And the pictures beside what was changed come as they are drawn.
        if let Some(due) = self.look_at_the_steps() {
            let flow = match event_loop.control_flow() {
                ControlFlow::Poll => ControlFlow::Poll,
                ControlFlow::Wait => ControlFlow::WaitUntil(due),
                ControlFlow::WaitUntil(wake) => ControlFlow::WaitUntil(wake.min(due)),
            };
            event_loop.set_control_flow(flow);
        }
        // And so do the finds, whose number stands in the bar.
        if let Some(due) = self.look_at_the_finds() {
            let flow = match event_loop.control_flow() {
                ControlFlow::Poll => ControlFlow::Poll,
                ControlFlow::Wait => ControlFlow::WaitUntil(due),
                ControlFlow::WaitUntil(wake) => ControlFlow::WaitUntil(wake.min(due)),
            };
            event_loop.set_control_flow(flow);
        }
        // And so does a size typed for *Make Smaller…*, which is taken once nobody types.
        if let Some(due) = self.look_at_the_smaller() {
            let flow = match event_loop.control_flow() {
                ControlFlow::Poll => ControlFlow::Poll,
                ControlFlow::Wait => ControlFlow::WaitUntil(due),
                ControlFlow::WaitUntil(wake) => ControlFlow::WaitUntil(wake.min(due)),
            };
            event_loop.set_control_flow(flow);
        }
        // And the words about a button come in theirs.
        if let Some(due) = self.look_at_the_tip() {
            let flow = match event_loop.control_flow() {
                ControlFlow::Poll => ControlFlow::Poll,
                ControlFlow::Wait => ControlFlow::WaitUntil(due),
                ControlFlow::WaitUntil(wake) => ControlFlow::WaitUntil(wake.min(due)),
            };
            event_loop.set_control_flow(flow);
        }
        if let Some(due) = next_picture {
            let flow = match event_loop.control_flow() {
                ControlFlow::Poll => ControlFlow::Poll,
                ControlFlow::Wait => ControlFlow::WaitUntil(due),
                ControlFlow::WaitUntil(wake) => ControlFlow::WaitUntil(wake.min(due)),
            };
            event_loop.set_control_flow(flow);
        }
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }
        // What a clip's window of its own can be on this display, for the core (ADR 3587).
        self.media_screens = crate::media_window::screens(event_loop);

        // The counted first frame is taken at the size delivered (ADR 3105).
        let attributes = Window::default_attributes()
            .with_title(self.title.clone())
            .with_inner_size(viewer_ui::window_size::first(self.look, event_loop));
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .expect("window creation"),
        );

        self.launch.mark("window");

        // The cadence is the surface's, read here because this is the first moment there is a
        // surface to ask (`doc/todo/36`'s third unsettled question). Nothing on the launch path
        // waits for it and nothing fails without it: a display that states no refresh rate takes
        // the floor, and the trace says which of the two this run got.
        self.cadence = crate::cadence::Cadence::of(&window);
        // The display's own refresh as the clock, where the platform says when one is (ADR
        // 2857). The link wakes the loop the way every other thread's news does.
        if let Some(waker) = self.waker.clone() {
            match viewer_display_link::DisplayLink::on(&*window, move || {
                // A loop that has already exited has no frame left to start.
                let _ = waker.send_event(());
            }) {
                Ok(link) => self.cadence.pace_by(link),
                Err(why) => self.trace.say(
                    Topic::Launch,
                    format_args!("frames start on this program's own clock: {why}"),
                ),
            }
        }
        self.trace.say(
            Topic::Launch,
            format_args!("presenting on a cadence of {}", self.cadence.described()),
        );

        let size = window.inner_size();
        let Some(surface) = self.bring_up(&window) else {
            // Nothing can put pixels on this window: said above, in a sentence, and not survived.
            // An event loop that runs with nothing to present to shows a blank window for ever,
            // which is the failure this program spends its rounds removing.
            std::process::exit(1);
        };

        self.cards.has_a_screen();
        self.state = Some(State {
            window,
            surface,
            size: (size.width.max(1), size.height.max(1)),
        });

        // **The document's thread is joined here and not a line earlier.** Everything above this
        // — the event loop, the window, the instance, the device — is what it was running beside,
        // and joining after the presenter exists is what makes the two costs the *longer* of the
        // pair rather than the sum. If the mark below reads a few hundred microseconds after
        // `graphics device`, the document was ready and waiting; if it reads milliseconds later,
        // this thread waited, which is a document large enough for the overlap to have been worth
        // more than it took.
        //
        // **And it waits no longer than `WARN`** (ADR 1811): a document still opening then is
        // left to its thread, the title carries the bar, and `about_to_wait` takes the document in
        // on the tick that finds it ready.
        //
        // **Or no longer than `GLIMPSE_AFTER` where page one is drawn while it is read** (ADR
        // 1855): that is when the first part of a page still being read is drawn, and a window
        // inside this wait answers nothing, so a wait to `WARN` would hold the first look back by
        // half a second. A document ready in between is taken in on the tick that finds it.
        self.give_the_line_its_row();
        self.tell_the_opening();
        let waited = self.opening.as_ref().map(|opening| match self.ahead {
            Some(_) => opening.wait_within(viewer_host::drawing::GLIMPSE_AFTER),
            None => opening.wait(),
        });
        if waited == Some(false) {
            self.launch.mark("document still opening");
            self.mind_the_opening();
            return;
        }
        self.take_the_opening();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if self.state.is_none()
            || viewer_ui::winit_input::pressed_elsewhere(&event)
            || self.media_window_took(id, &event)
        {
            return;
        }
        // Every window event but the pointer's, which arrives faster than a person can read and
        // which `pump` prints under `pointer` a moment later as the command it becomes — one
        // line for the movement rather than two. What this answers is the question a stuck
        // window raises first: *is the program being told anything at all?*
        if self.trace.on(Topic::Window) && !matches!(event, WindowEvent::CursorMoved { .. }) {
            self.trace.say(
                Topic::Window,
                format_args!("window event {}", describe_window_event(&event)),
            );
        }

        match event {
            WindowEvent::CloseRequested => self.close_asked(),

            WindowEvent::KeyboardInput { event, .. } => self.key_event(&event),

            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = (position.x, position.y);
                // A drag the page began is the page's to its end, over the line too.
                if !self.pointed_at_the_context_menu()
                    && (self.dragging
                        || !(self.pointed_at_the_note(crate::app::at(self.cursor))
                            || self.pointed_at_the_signatures(crate::app::at(self.cursor))
                            || self.pointed_at_the_tools()
                            || self.pointed_at_the_line()))
                {
                    self.pointer_moved();
                }
            }

            WindowEvent::MouseInput {
                state: element,
                button: MouseButton::Left,
                ..
            } => self.left_button(element),

            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Right,
                ..
            } => self.other_button(),

            WindowEvent::Resized(size) => {
                let scale = self.scale();
                if let Some(state) = self.state.as_mut() {
                    let extent = (size.width.max(1), size.height.max(1));
                    state.size = extent;
                    // **The presenter is told every time the window system speaks**, which is
                    // what raster's `Presenter::resize` asks of a host: it configures nothing and
                    // the swapchain follows at the next present, so calling it with a size it
                    // already had costs a field write. A presenter that was never told refuses by
                    // name, and a minimised window is a state rather than an error.
                    if let crate::surface::Surface::Device(window) = &mut state.surface {
                        window.resize(extent.0, extent.1);
                    }
                }
                // Another size moves the page anyway.
                self.give_the_line_its_row();
                // Until a frame is up, and while Table 147's `/FitWindow` is answered, no person
                // had a part in the size (ADR 11240).
                if (self.presented.is_none() || self.presenting.owes_placing())
                    && let Some(size) = self.window_size()
                {
                    self.keeper.sized(size);
                }
                self.tell_the_opening();
                self.dispatch(Command::Resize {
                    width: self.page_width(size.width),
                    height: size.height.saturating_sub(self.room.row()).max(1),
                    scale,
                });
                // A resize moves the *inner* rectangle inside the outer one, so AT-SPI's screen
                // coordinates change with it. This and `Moved` are the two events that can move
                // them; a page turn is not one, which is what took it off that path (ADR 0228).
                self.place_window();
            }

            // See `Resized`: the window's place on the screen is asked for where it can change.
            WindowEvent::Moved(_) => self.place_window(),

            WindowEvent::MouseWheel { delta, .. } => self.wheel(delta),
            // A touchpad's pinch and double tap, sent only while the system's trackpad settings
            // have them on, so answering them obeys those settings (ADR 2856).
            WindowEvent::PinchGesture { delta, .. } => self.pinch(delta),
            WindowEvent::DoubleTapGesture { .. } => self.smart_zoom(),

            // Remembered rather than read at the wheel, because winit puts no modifier state in
            // the wheel's own event.
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers_changed(modifiers.state()),

            WindowEvent::RedrawRequested => self.redraw_requested(),

            // Whether a screen reader is told this is the window a person is in (ADR 1565).
            WindowEvent::Focused(active) => {
                if !active {
                    self.look(viewer_host::Hold::LetGo);
                }
                self.window_focused(active);
            }

            // Hidden from view entirely, or back: §12.4.4.1's clock parks (ADR 2300).
            WindowEvent::Occluded(occluded) => self.occlusion(occluded),

            // A file dropped on the window, and the events this window does not answer.
            other => self.dropped(other),
        }
        // Closing the last document is closing the window, and this is where that happens: the
        // key table hands out a `WindowAct` and has no event loop to reach (ADR 1264).
        if self.leaving {
            if let Some(said) = self
                .window_size()
                .and_then(|size| self.keeper.closes_at(size))
            {
                viewer_host::tell!("note: {said}");
            }
            event_loop.exit();
        }
    }
}

impl App {
    /// Keeps the presenter's clock and §12.4.4's, and only while there is one to keep.
    ///
    /// **Four speeds, and the idle one is still the default.** A window reading a document waits
    /// for an event, which is what `main` sets and what a viewer is doing almost all of the time.
    /// A window that owes a frame — a reprojection to replace, a redraw the clock deferred, a
    /// §12.4.4 transition in flight — wakes on the *surface's* cadence ([`crate::cadence`]). A
    /// presentation between transitions wakes ten times a second, which is enough to notice a
    /// `/Dur` stated in seconds. A search polls, because a page read is not a frame and the
    /// cadence has no business slowing one down.
    ///
    /// **`doc/todo/36`'s fourth rule is this method's `Wait`**, and it is worth saying which line
    /// enforces it: every branch below that does not owe a frame leaves the loop waiting for an
    /// event, so a still window spends no tick, wakes for nothing and presents nothing. The rate
    /// is a ceiling on latency and never a duty to draw.
    fn come_to_rest(&mut self, event_loop: &ActiveEventLoop) {
        // The document's read or a turn's, while one is out: nothing below runs (ADRs 1811, 2360).
        if self.waiting_for_a_read(event_loop) {
            return;
        }
        // A card held while the window presented, once it has left full screen (ADR 2329).
        self.put_up_what_was_held();
        // A script's question whose wait has run out: a tick of no time is the command after which
        // the viewer asks, and the withdrawal it then sends takes the card down (ADR 1643).
        if self
            .script_wait
            .is_some_and(|wake| std::time::Instant::now() >= wake)
        {
            // Looked for again while the question stands: the runner may be late (ADR 11124).
            self.script_wait = matches!(self.asked, Some(crate::app::Pending::Script { .. }))
                .then(|| {
                    std::time::Instant::now().checked_add(viewer_host::script_asks::LOOK_AGAIN)
                })
                .flatten();
            self.dispatch(Command::Tick { millis: 0 });
        }
        // A document's script timers, while no presentation's clock is telling the core the time:
        // one clock per window, or the core would be told the same time twice (ADR 1702).
        let script_timer = self.script_timers();
        // The next document named beside this one, outside every pump: a document that settles
        // does so inside one, and starting the next from there would nest a second (ADR 1275).
        if std::mem::take(&mut self.arrival_due) {
            self.open_the_next();
        }
        // **A reprojection may not be what this loop comes to rest on** (`doc/todo/37` rule 1,
        // ADR 0378), and since `doc/todo/36` the frame that replaces one arrives *on the
        // cadence* rather than at once. The difference is the whole feature: an immediate
        // redraw handed the event thread to a render that takes fifty refreshes, so a view
        // that kept moving could not be answered a second time, while a tick lets the next
        // reprojection stand in for it and the real frame follow when nothing new is asked.
        //
        // It cannot spin — every frame that is not a reprojection clears the flag, including a
        // frame that drew nothing at all, and `Cadence::presented` moves the tick on.
        let owes_frame = self.stale.showing_approximation() || self.cadence.owes();
        // A scroll is one frame owed after another, so the page it moves toward is read beside them
        // rather than when the loop rests (`doc/questions/A2806`, ADR 10246).
        if owes_frame && self.viewer.is_scrolling() && !self.search.runs() {
            self.read_ahead();
        }
        if owes_frame {
            let now = std::time::Instant::now();
            if self.cadence.due(now) {
                self.redraw();
            }
        }
        // One page of the search, once per turn round the loop. This is where the choice in
        // `viewer_core::search` is paid for on this host: the core reads one page per command and
        // has no thread to read a thousand on, so the loop that would otherwise be idle drives it
        // and the window keeps drawing while it does.
        //
        // **After the redraw above and before the wait below**, deliberately: a page read is not
        // a frame, so pacing it to the display would take a thousand-page search from the loop's
        // own speed down to sixty pages a second — while returning before the redraw was asked
        // for would leave a reprojection on the screen for the length of the search, which is
        // rule 1's failure.
        if self.search.runs() {
            self.dispatch(Command::Find(Find::Continue));
            event_loop.set_control_flow(ControlFlow::Poll);
            return;
        }
        if owes_frame {
            event_loop.set_control_flow(ControlFlow::WaitUntil(self.cadence.next()));
            return;
        }
        if self.presentation.is_none() {
            // §12.6.4.15's transition outside a presentation: one effect on the surface's own
            // cadence, and then the window goes back to waiting for an event. `Clock::spent` is
            // the turn after it ran out, which is what makes this a *transition* rather than a
            // second presentation mode (ADR 1216).
            let Some(effect) = self.effect.as_mut() else {
                // Nothing owed and nothing moving: the window is idle, which is when the next
                // page is read (ADR 4227).
                self.read_ahead();
                let wake = match (self.script_wait, script_timer) {
                    (Some(question), Some(timer)) => Some(question.min(timer)),
                    (question, timer) => question.or(timer),
                };
                event_loop.set_control_flow(wake.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
                return;
            };
            // Armed and not yet begun is not spent: the effect is drawn when the page it moves
            // *to* arrives, which is one render request away.
            if effect.clock.spent() && self.arming.is_none() {
                self.effect = None;
                self.redraw();
                event_loop.set_control_flow(ControlFlow::Wait);
                return;
            }
            if !effect.clock.animating() {
                event_loop.set_control_flow(ControlFlow::WaitUntil(self.cadence.next()));
                return;
            }
            let now = std::time::Instant::now();
            if self.cadence.due(now) {
                self.redraw();
            }
            event_loop.set_control_flow(ControlFlow::WaitUntil(self.cadence.next()));
            return;
        }
        let Some(presentation) = self.presentation.as_mut() else {
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        };
        if presentation.clock.animating() {
            // §12.4.4's transition is an animation, and since `doc/todo/36` it is an animation on
            // the *surface's* clock rather than on `ControlFlow::Poll`. It drew as fast as the
            // loop could go, which on a fast device is frames nobody sees and a core at 100% for
            // the length of the transition; the cadence gives it one frame per refresh, which is
            // every frame a person can see and no more.
            let now = std::time::Instant::now();
            if self.cadence.due(now) {
                self.redraw();
            }
            event_loop.set_control_flow(ControlFlow::WaitUntil(self.cadence.next()));
            return;
        }
        let now = std::time::Instant::now();
        let due = now >= presentation.wake;
        if due {
            presentation.wake = now.checked_add(Clock::RESTING).unwrap_or(now);
        }
        let wake = presentation.wake;
        if due {
            // Whether anybody can see the window, asked at the presentation's own wake because
            // winit says nothing when X11 iconifies it (`App::window_hidden`, ADR 2300).
            self.window_shown(!self.window_hidden());
            if !self.hidden {
                self.redraw();
            }
        }
        // A hidden window's clock is parked and its script timers carry the time, so it wakes for
        // whichever comes first: the next look at whether it is shown, or a timer.
        let wake = script_timer
            .filter(|_| self.hidden)
            .map_or(wake, |timer| timer.min(wake));
        event_loop.set_control_flow(ControlFlow::WaitUntil(wake));
    }
}

impl App {
    /// What is held down now, for the shared table.
    pub(crate) const fn held_now(&self) -> viewer_host::Modifiers {
        viewer_host::Modifiers {
            shift: self.shift,
            ctrl: self.control,
            alt: self.alt,
        }
    }

    /// Shift, Control and Alt as the window holds them, remembered for this host's own keys and told to
    /// the core as they change: a script reads them at its event, Control being the reference's
    /// modifier here (ADRs 1762, 1771).
    fn modifiers_changed(&mut self, state: winit::keyboard::ModifiersState) {
        let held = viewer_ui::winit_input::held(state);
        if held == self.held_now() {
            return;
        }
        let told = (self.shift, self.control);
        self.control = held.ctrl;
        self.shift = held.shift;
        self.alt = held.alt;
        // A script's event has no Alt, so the core is told of the other two alone.
        if told == (held.shift, held.ctrl) {
            return;
        }
        self.dispatch(Command::Keys(pdf_model::view::Keys {
            shift: held.shift,
            modifier: held.ctrl,
            arrows: false,
        }));
    }

    /// One end of a press of the first button: the chrome under the pointer has it, or the page.
    fn left_button(&mut self, element: ElementState) {
        // Both modal cards take the pointer as well as the keyboard: a click that
        // followed a link under §7.6.4.1's prompt would be acting on a document nobody has
        // authenticated.
        if self.about.shown || self.password.shown {
            return;
        }
        // A synchronous sound holds the reader: a press is refused and said (ADR 3343).
        if self.refused_while_held(element == ElementState::Pressed) {
            return;
        }
        // The strip of open documents, over everything the page area holds and answered
        // on the press for the panel's reason: a strip acting on both ends of one click
        // would change tabs twice (ADR 1264).
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a pointer position in this window, which is thousands of pixels"
        )]
        let at = (self.cursor.0 as f32, self.cursor.1 as f32);
        // The question and the menu are modal to the pointer as they are to the keys: a
        // press that reached the page behind a question about a form could press the
        // button that asked it. The menu answers a press on one of its levels; the
        // question is answered by its two keys.
        if self.under_a_card(element) {
            return;
        }
        if self.context_menu.is_some() {
            if element == ElementState::Pressed {
                self.pressed_the_context_menu(at);
            }
            return;
        }
        if self.commands.search.shown {
            if element == ElementState::Pressed {
                self.pressed_the_commands(at);
            }
            return;
        }
        if element == ElementState::Pressed && self.pressed_the_note(at) {
            return;
        }
        // The release of a press the page had is the page's, wherever it comes: kept from it, the button
        // would stay down there.
        if !self.menu.shown
            && !self.dragging
            && (self.pressed_the_tools(at, element) || self.pressed_the_line(at, element))
        {
            return;
        }
        if element == ElementState::Pressed
            && !self.menu.shown
            && self.card_up().is_none()
            && (self.pressed_the_find_bar(at) || self.pressed_the_signatures(at))
        {
            return;
        }
        if self.menu.shown {
            if element == ElementState::Pressed {
                self.pressed_the_menu(at);
            }
            return;
        }
        if self.list_card.shown() {
            if self.cards.on_the_screen(self.card_up()) {
                self.pressed_the_list(at, element);
            }
            return;
        }
        if self.smaller_card.shown() {
            if self.cards.on_the_screen(self.card_up()) {
                self.pressed_the_smaller(at, element);
            }
            return;
        }
        if self.archive_card.shown() {
            // Pressed at the page, before the list was on the screen.
            if !self.cards.on_the_screen(self.card_up()) {
                return;
            }
            return self.pressed_the_archive_card(at, element);
        }
        // A press on a clip's controller bar is the bar's, and so is its release (ADR 3610).
        if element == ElementState::Pressed
            && (self.pressed_the_strip(at) || self.press_the_bar(at))
        {
            return;
        }
        if element == ElementState::Pressed {
            self.leave_the_line(false);
        }
        if self.over_panel() {
            // Answered once, on the press: a panel that acted on both ends of a click
            // would follow a destination twice.
            if element == ElementState::Pressed {
                self.click_panel();
            }
            return;
        }
        if element == ElementState::Pressed && self.panel.has_the_keyboard() {
            self.panel.leave_the_keyboard();
            self.redraw();
        }
        // §12.5.1's activation, for the one subtype that takes a keyboard: a press
        // inside a text field's rectangle is how a person says "type here". The core
        // already raises §12.6.3's focus events from the same press; what this adds is
        // the host's own state, because *where the keys go* is chrome and `viewer-core`
        // has no opinion about chrome by construction (rule 5).
        // §12.5.6.6's geometry is a *drag*, which is the whole of what this mode adds:
        // the press puts one corner down and the release sends both. It runs before the
        // two below because while it is armed the press means nothing else — a person who
        // has said "draw a box here" has not said "type in the field underneath it".
        if let Some(drawing) = self.drawing {
            self.draw_free_text(drawing, element);
            self.dragging = element == ElementState::Pressed;
            return;
        }
        self.click_page(self.on_page(self.cursor), element);
    }

    /// The window's own close button: leaves, unless an unsaved document is asked about first.
    fn close_asked(&mut self) {
        if self.may_close(viewer_host::unsaved::Closing::Window) {
            self.leaving = true;
        }
    }

    /// The window system's word of a key: a press goes to what was on the screen as it was made, and a
    /// release ends what a key does while it is held.
    fn key_event(&mut self, event: &KeyEvent) {
        if event.state == ElementState::Pressed {
            let at = self.cards.pressed(self.card_up(), event.repeat);
            self.pressed_at(&event.logical_key.as_ref(), at);
        } else {
            // Any key: it is asked whether one was held, and no other is held over a page.
            self.look(viewer_host::Hold::LetGo);
        }
    }

    /// A key press that reached the window, in the order the chrome over the page claims it.
    ///
    /// **The ordering is this host's and the meaning is not** (ADR 0526). Which widget has the
    /// keyboard is a fact about a window that no shared value can know, so the three claims below
    /// are decided here; what a press means once it has got past them is
    /// [`viewer_host::keys::meaning`], which the other two hosts ask the same question of.
    ///
    /// **A card takes only what was pressed at it** (`at`, ADR 10370): a key pressed before a frame of the
    /// card was on the screen goes on to the field or the page it was pressed for, and one pressed at a
    /// card that has gone does nothing.
    fn pressed_at(&mut self, key: &Key<&str>, at: Option<viewer_host::card_keys::Standing>) {
        self.trace_the_arrival_of(key);
        let card = match self.cards.goes(at, self.card_up()) {
            Goes::ToTheCard => self.card_up(),
            Goes::WhereItWasMeant => None,
            Goes::Nowhere => {
                self.trace.say(
                    Topic::Events,
                    format_args!("it was pressed at a card that has gone, and does nothing"),
                );
                return;
            }
        };
        // **`CLAUDE.md`'s question takes every key while it is up, a field being typed into
        // included.** The core is *holding* something until it is answered, so a key that turned a
        // page while the question stood would leave a person reading somewhere else with an
        // unanswered question behind them (ADR 1145); and one can arrive while a field holds the
        // keyboard, because RFC 0008 section 6.3's *ask* is put at the first script, which a commit
        // runs as the focus moves on to the next field. The typing resumes once the card is
        // answered (ADR 1616).
        // And so does the print panel, for the archive card's reason (ADR 8998).
        match card {
            Some(Card::Question) => {
                self.question_key(key);
                return;
            }
            Some(Card::Print(_)) => {
                self.print_key(key);
                return;
            }
            _ => {}
        }
        if card.is_none()
            && (self.note_key(key)
                || self.context_menu_key(key)
                || self.commands_key(key)
                || self.about_key(key)
                || self.comments_key(key)
                || self.finds_key(key)
                || self.signatures_key(key)
                || self.tools_key(key)
                || self.line_key(key)
                || (*key == Key::Named(NamedKey::F6) && self.enter_the_signatures()))
        {
            return;
        }
        // **A field being typed into takes every key, Escape included** (ADR 0201), so it is
        // asked here, before the sound, the cards and the key table that give Escape, `o`, `/`
        // and `?` meanings of their own; Escape inside a field abandons the typing (ADR 2756).
        // `window/headless.rs` holds the order to that: `a_typed_path_is_read_once_at_enter`
        // types a path holding `o` and `/` and reads every character back, and
        // `question_mark_and_escape_go_to_the_field_being_typed_into` presses the other two.
        if !self.keeps_the_key(key) {
            self.key_under_no_question(key, card);
        }
    }

    /// Whether something over the page takes every key that no field being typed into takes: a card, a
    /// menu, the find bar or a typed line.
    pub(crate) fn chrome_takes_the_keys(&self) -> bool {
        self.card_up().is_some()
            || self.menu.shown
            || self.commands.search.shown
            || self.context_menu.is_some()
            || self.line.has_the_keyboard()
            || self.panel.is_typed_into()
            || self.tool_state.has_the_keyboard()
            || self.find.shown
            || self.about.shown
            || self.typed_line_is_up()
            || self.note_takes_the_keys()
            || self.signatures.has_the_keyboard()
    }

    /// Whether a sound or a picture that plays, or waits to, takes `key`.
    fn a_sound_takes(&mut self, key: &Key<&str>) -> bool {
        // **A sound held at its start takes Space**, which plays it: Table 291's `/A` false
        // pauses it "when activated", and this is the control that resumes it (ADR 3351).
        if matches!(key, Key::Named(NamedKey::Space)) {
            let pictures = self.resume_the_pictures();
            if self.resume_the_sound() || pictures {
                return true;
            }
        }
        // **A synchronous sound or movie holds the reader** until it ends: every other key is
        // refused and said (Table 212's `/Synchronous`, ADR 3343; Table 307's, ADR 3853).
        if let Some(held) = self.held() {
            tell!("note: {held}");
            return true;
        }
        false
    }

    /// [`Self::pressed_at`], for a key that no question and no print panel takes and whose turn has come,
    /// `card` being the one that was up as it was pressed.
    pub(crate) fn key_under_no_question(&mut self, key: &Key<&str>, card: Option<Card>) {
        // An editable combo box is the one field with both a caret and a list: its characters are
        // typed and its arrows select, as a native one's do (ADR 10053).
        if self.typing.is_some() && (self.arrow_in_a_combo(key) || self.typed(key)) {
            return;
        }
        // **An open list takes the key that dismisses it and the two that move it.** It is a
        // control over the page rather than a modal card, so a person who has opened one has not
        // stopped reading the document — but Escape has to reach it before the table turns Escape into
        // "clear the selection", or the only way to close a list would be to press somewhere else.
        if self.choosing.is_some()
            && matches!(key, Key::Named(NamedKey::Escape))
            && self.close_choices()
        {
            return;
        }
        // **A sound that is sounding takes Escape**, before the table turns it into "clear the
        // selection": the one key a person reaches for to silence a window (ADR 3301).
        // A clip's pictures stop with it, and a silent clip's pictures take the key alone (ADR
        // 3545).
        if matches!(key, Key::Named(NamedKey::Escape)) {
            let pictures = self.stop_the_pictures();
            if self.stop_the_sound() || pictures {
                return;
            }
            if self.step_back_in_the_tools() {
                return;
            }
        }
        // Enter with the *Text Box* or the *Note* tool in the hand puts one in the middle of the page (ADR
        // 11313).
        if matches!(key, Key::Named(NamedKey::Enter))
            && (self.box_by_key() || self.note_tool_by_key())
        {
            return;
        }
        // The frame of *Black Out…* moves by the arrows and marks at Enter (ADR 11410).
        if let Some(stated) = viewer_ui::winit_input::stated(key)
            && self.black_out_key(stated, self.held_now())
        {
            return;
        }
        if self.a_sound_takes(key) {
            return;
        }
        // **And the up and down arrows, which move its selection** (ADR 1786): the keys a native
        // list takes, so that Table 199's `/K` sees the selection an arrow made in this window too.
        if self.choosing.is_some()
            && let Key::Named(arrow @ (NamedKey::ArrowUp | NamedKey::ArrowDown)) = key
            && self.arrow_on_choices(*arrow == NamedKey::ArrowDown)
        {
            return;
        }
        // **And Space, on a multiple-selection list an arrow has walked**, which toggles the
        // option the walk is on (ADR 7938).
        if self.choosing.is_some()
            && matches!(key, Key::Named(NamedKey::Space))
            && self.space_on_choices()
        {
            return;
        }
        // **§7.6.4.1's card takes every key while it is up**, and it takes them before the find
        // bar and before the page: the document behind it is not open, so there is nothing for any
        // other key to be about. It is checked after the field above only because the two are never
        // up together — a document nobody has authenticated has no §12.7 field to type into.
        if card == Some(Card::Password) {
            self.password_key(key);
            return;
        }
        // **And so does the menu**, which is modal for the reason a menu is modal in every
        // toolkit: the keys that move between its entries are the keys that move between pages.
        if self.menu.shown {
            self.menu_key(key);
            return;
        }
        if card == Some(Card::List) {
            self.list_key(key);
            return;
        }
        if card == Some(Card::Smaller) {
            self.smaller_key(key);
            return;
        }
        // And the archive card, for the menu's reason (ADR 1966).
        if card == Some(Card::Archive) {
            self.archive_key(key);
            return;
        }
        // **The find bar takes every key while it is open**, for the same reason and in the same
        // place: a `/` typed into a search string is a slash. Whether a bar is on the screen is
        // chrome, and `viewer-core` has no opinion about chrome by construction (rule 5).
        if self.find.shown && self.find_key(key) {
            return;
        }
        // And the lines Ctrl + O and the file chords open, for the same reason: a path or a name
        // is typed into each (ADR 8887).
        if self.typed_line_key(key) {
            return;
        }
        let stated = viewer_ui::winit_input::stated(key);
        // **And the notices card is modal**, so the only keys that reach the page while it is up
        // are the two that take it down. A key press that turned a page nobody can see would be
        // answering the wrong question.
        if self.about.shown {
            if matches!(
                stated,
                Some(viewer_host::Key::Question | viewer_host::Key::Escape)
            ) {
                self.about.toggle();
                self.redraw();
            }
            if matches!(key, Key::Character("c" | "C")) {
                self.copy_the_first_notice();
            }
            // A list longer than the window is read with the keyboard too.
            let by = match key {
                Key::Named(NamedKey::ArrowDown) => 40.0,
                Key::Named(NamedKey::ArrowUp) => -40.0,
                Key::Named(NamedKey::PageDown | NamedKey::Space) => 400.0,
                Key::Named(NamedKey::PageUp) => -400.0,
                _ => return,
            };
            if let Some((_, height, scale)) = self.window() {
                let lines = self.on_the_card().lines().count();
                self.about.scroll(by, lines, height, scale);
                self.redraw();
            }
            return;
        }
        if let Some(stated) = stated
            && !(!self.control && !self.alt && self.panel_key(stated))
        {
            self.key_on_the_page(stated);
        }
    }

    /// The key trace a turn's timeline is read from: the key's arrival, against the command it becomes
    /// under `events` (ADR 2344).
    fn trace_the_arrival_of(&self, key: &Key<&str>) {
        if self.trace.on(Topic::Events) {
            let named = match key {
                Key::Named(named) => format!("{named:?}"),
                Key::Character(character) => (*character).to_owned(),
                other => format!("{other:?}"),
            };
            self.trace
                .say(Topic::Events, format_args!("key {named} arrives"));
        }
    }

    /// The card that is up and takes the keys.
    ///
    /// The question first, because the core holds something until it is answered (ADR 1145); the print
    /// panel before a field being typed into, because the grant that opened it came after the typing.
    pub(crate) fn card_up(&self) -> Option<Card> {
        if self.question.shown {
            Some(Card::Question)
        } else if let Some(panel) = self.print_panel.as_ref() {
            Some(Card::Print(panel.stage()))
        } else if self.password.shown {
            Some(Card::Password)
        } else {
            self.list_card
                .shown()
                .then_some(Card::List)
                .or_else(|| self.smaller_card.shown().then_some(Card::Smaller))
                .or_else(|| self.archive_card.shown().then_some(Card::Archive))
        }
    }

    /// A key pressed now, at the card on the screen.
    #[cfg(test)]
    pub(crate) fn pressed(&mut self, key: &Key<&str>) {
        let at = self.cards.pressed(self.card_up(), false);
        self.pressed_at(key, at);
    }

    /// Carries out what a key means once no chrome over the page has claimed it.
    fn key_on_the_page(&mut self, stated: viewer_host::Key) {
        let held = self.held_now();
        if self.is_typed_astray(stated, held) {
            return;
        }
        let mode = viewer_host::Mode::of(&self.presenting);
        let waiting = self.waiting();
        // A field §12.5.1's focus is on takes the keys that operate it before the page does, which
        // is the keyboard's half of the click the three windows share (ADRs 1357, 10053).
        let page = viewer_host::Keyboard::Page;
        self.do_what_was_decided(viewer_host::decide(
            viewer_ui::winit_input::SYSTEM,
            &self.viewer,
            stated,
            held,
            mode,
            waiting,
            page,
        ));
    }

    /// Does what a key, or a command chosen from the list, was found to mean.
    pub(crate) fn do_what_was_decided(&mut self, decided: viewer_host::Decided) {
        match decided {
            viewer_host::Decided::Activate { annotation, .. } => {
                self.dispatch(Command::Activate(annotation));
            }
            viewer_host::Decided::Comment(comment) => self.open_the_note(comment),
            viewer_host::Decided::Say(said) => tell!("note: {said}"),
            viewer_host::Decided::NotYet => {
                tell!("note: {}", viewer_host::answering::NOT_ANSWERED_YET);
            }
            viewer_host::Decided::Send(command) => self.send(command),
            viewer_host::Decided::Fill(commands) => {
                for command in commands {
                    self.dispatch(command);
                }
            }
            viewer_host::Decided::List { .. } => self.list_at_focus(),
            viewer_host::Decided::Window(act) => self.window_act(act),
            viewer_host::Decided::Nothing => {}
        }
    }

    /// A message the key table produced whole, on its way to the core.
    ///
    /// What happens after [`App::dispatch`] is the toolkit's half of §12.5.1's tab walk: the field
    /// the walk landed on is given the keyboard. Whether the message is sent at all was
    /// [`viewer_host::decide`]'s (ADR 2092).
    fn send(&mut self, command: Command) {
        let walked = matches!(command, Command::Focused(_));
        // A Tab takes the keyboard out of the field it is in, as a page turned does (ADR 7939).
        if walked {
            self.leave_field(None);
            self.typing = None;
            self.obscured = None;
        }
        let marked = Self::marks_all(&command);
        self.dispatch(command);
        if marked {
            self.words_were_marked(viewer_host::marked_bar::By::TheKeyboard);
        }
        if walked {
            self.aim_at_focus();
        }
    }

    /// §7.6.4.2's bit 3, and then RFC 0004 §6's preview, which is what this window has (ADRs 1180,
    /// 2157).
    fn print_or_end(&mut self) {
        match viewer_host::print_key(viewer_host::Printer::Preview {
            standing: self.printing,
        }) {
            viewer_host::PrintKey::Ask(command) => self.dispatch(command),
            viewer_host::PrintKey::End(said) => {
                self.finish_the_print();
                tell!("note: {said}");
            }
        }
    }

    /// ISO 19005's conversion: the target and profile are this window's, chosen by `--archive` or
    /// on the card this puts up where none was (ADRs 1954, 1966).
    fn archive_or_choose(&mut self) {
        match viewer_host::archiving::pressed(self.archive.as_ref()) {
            viewer_host::archiving::Pressed::Convert(command) => self.dispatch(command),
            viewer_host::archiving::Pressed::Choose(choosing) => {
                self.show_the_archive_card(choosing);
            }
        }
    }

    /// The find bar comes up. This only ever *opens* it: while the bar is shown it has the keyboard, so
    /// neither `f` nor `/` reaches the key table at all (see [`App::pressed_at`]), and Escape inside the
    /// bar is what closes it and sends `Find::Stop`.
    fn open_the_find_bar(&mut self) {
        if !self.find.shown {
            self.find.toggle();
            self.redraw();
        }
    }

    /// The panel comes up at the list a person asked for by name, with the keyboard in it.
    fn show_the_panel(&mut self, tab: viewer_host::Tab) {
        self.panel.show(tab);
        if tab == viewer_host::Tab::Finds && self.find.needle.is_empty() {
            // There is nothing in the list before words stand in the bar.
            self.open_the_find_bar();
        } else {
            // Nothing but a key or a click can reach the list here.
            self.panel.take_the_keyboard();
        }
        self.resize_page();
    }

    /// §12.9's measuring taken up or put down. No pixel of the page is different: what the mode changes is
    /// that a press is a point rather than the start of the text selection.
    fn measure_or_stop(&mut self) {
        let on = self.measuring.toggle();
        self.measured = viewer_host::measuring::switched(on);
        tell!("note: {}", self.measured);
        self.retitle();
    }

    /// The half of the key table that is this window's rather than the document's.
    ///
    /// Matched exhaustively and with no catch-all arm, which is `doc/ui-boundary.md`'s rule
    /// applied one layer out: a binding added to [`viewer_host::keys`] has to fail to compile in
    /// all three hosts, or the level-hosts decision is a sentence with no instrument again.
    pub(crate) fn window_act(&mut self, act: viewer_host::WindowAct) {
        match act {
            // Logical pixels out of the table and device pixels into the command, which is the
            // whole reason the table states a scroll rather than building the message itself.
            viewer_host::WindowAct::ScrollBy(by) => {
                self.dispatch(viewer_host::scroll_by(by, self.scale()));
            }
            viewer_host::WindowAct::Copy => self.copy_selection(),
            // The strip of open documents, whose *order* is this window's and whose focus is a
            // message. One document is its own next, so the key is harmless before anything has
            // opened a second (ADR 1264).
            viewer_host::WindowAct::NextDocument => {
                let next = self.documents.next_id();
                self.show_document(next);
            }
            viewer_host::WindowAct::CloseDocument => self.close_document(),
            viewer_host::WindowAct::OpenDocument => self.choose_a_document(),
            // §7.11.4's three file commands, each on a typed line where the toolkit windows put a
            // dialogue (ADR 8887).
            viewer_host::WindowAct::Files(files) => self.ask_for_files(files),
            viewer_host::WindowAct::SaveCopy => self.ask_for_a_copy(None),
            viewer_host::WindowAct::CleanCopy => self.ask_for_a_clean_copy(),
            viewer_host::WindowAct::MakeSmaller => self.make_smaller(),
            viewer_host::WindowAct::LockedCopy => self.ask_for_a_lock(false),
            viewer_host::WindowAct::CopyForPeople => self.ask_for_the_people(),
            viewer_host::WindowAct::UnlockedCopy => self.ask_for_a_lock(true),
            viewer_host::WindowAct::EarlierStates => self.list_the_earlier_states(),
            viewer_host::WindowAct::Remembered(wants) => self.wanted_of_the_files(wants),
            viewer_host::WindowAct::Find => self.open_the_find_bar(),
            viewer_host::WindowAct::FindAgain { backward } => self.find_again(backward),
            viewer_host::WindowAct::ShowPanel(tab) => self.show_the_panel(tab),
            viewer_host::WindowAct::ShowChanges => self.show_the_changes(),
            viewer_host::WindowAct::BlackOut(act) => self.black_out_act(act),
            viewer_host::WindowAct::Panel => {
                self.panel.toggle();
                self.resize_page();
            }
            viewer_host::WindowAct::Notices => {
                self.notices = None;
                self.about.toggle();
                self.redraw();
            }
            viewer_host::WindowAct::Measure => self.measure_or_stop(),
            viewer_host::WindowAct::Restrictions => {
                self.put_up_the_settings(viewer_host::settings_dialogue::Which::ThisDocument, 0);
            }
            viewer_host::WindowAct::Present => self.present_or_stop(),
            viewer_host::WindowAct::LeaveFullScreen => {
                self.leave_full_screen();
            }
            viewer_host::WindowAct::NextLayout => {
                self.lay_out(viewer_host::next_layout(self.layout));
            }
            viewer_host::WindowAct::Layout(layout) => self.lay_out(layout),
            // **The one binding this host answers by saying why it has nothing to do**, and it is
            // a fact about the tier rather than a gap. `viewer_host::ControlFit` compares a
            // *toolkit's* minimum size against the `/Rect` the document states, and this host
            // sends no `Command::Delegate` and places no toolkit control: what it draws is the
            // widget's own appearance stream, which is inside that rectangle by construction. So
            // the answer is the same one the native hosts give for a page whose controls all fit.
            viewer_host::WindowAct::FitControls => {
                tell!("note: every field on this page has room as it is");
            }
            // §12.5.6.6: whether the next drag draws a text box is a mode this host is in, and
            // `viewer-core` has no opinion about chrome by construction (rule 5). The command
            // goes out on the *release*, with both corners.
            viewer_host::WindowAct::Print => self.print_or_end(),
            viewer_host::WindowAct::AbortDrawing => self.stop_the_long_draw(),
            viewer_host::WindowAct::StopArchive => self.stop_archiving(),
            viewer_host::WindowAct::Archive => self.archive_or_choose(),
            viewer_host::WindowAct::ChooseArchive => self.choose_the_archive_again(),
            viewer_host::WindowAct::Preferences => {
                self.put_up_the_settings(viewer_host::settings_dialogue::Which::Settings, 0);
            }
            // §10.8.3: the state is this window's, because it is a preference a person toggles
            // and `viewer-core` holds none; what crosses is the answer (ADR 1228).
            viewer_host::WindowAct::Separations => {
                self.separations = !self.separations;
                self.dispatch(Command::Separations(self.separations));
                tell!("note: {}", viewer_host::separations_note(self.separations));
            }
            // §14.11.2.2, for `Separations`' reason (ADR 2440).
            viewer_host::WindowAct::Guidelines => {
                self.guidelines = !self.guidelines;
                self.dispatch(Command::Guidelines(self.guidelines));
                tell!("note: {}", viewer_host::guidelines_note(self.guidelines));
            }
            // The trusted lists' fetch, under the level the menu holds (ADR 2886).
            viewer_host::WindowAct::TrustedLists => self.fetch_trusted_lists(),
            // The revocation status fetched under the same level, and what was fetched saved into
            // the document by the core's save (ADR 4216).
            viewer_host::WindowAct::FetchRevocation => self.fetch_revocation(),
            viewer_host::WindowAct::SaveRevocation => self.dispatch(Command::SaveRevocation),
            viewer_host::WindowAct::SignedRevision => self.show_signed_revision(),
            viewer_host::WindowAct::Arrange | viewer_host::WindowAct::DeleteHeld => {
                self.arranging_act(act);
            }
            viewer_host::WindowAct::Note => self.note_act(),
            viewer_host::WindowAct::InTheBox(_) | viewer_host::WindowAct::Decide(_) => {
                self.note_named(act);
            }
            viewer_host::WindowAct::SignatureLayer
            | viewer_host::WindowAct::IsThisSigned
            | viewer_host::WindowAct::AsSigned(_)
            | viewer_host::WindowAct::ChangedPlace { .. } => {
                self.about_the_signatures(act);
            }
            viewer_host::WindowAct::FindCommand => self.find_a_command(),
            viewer_host::WindowAct::GoToPage => self.type_a_page(),
            viewer_host::WindowAct::FreeText => {
                self.drawing = if self.drawing.is_some() {
                    tell!("note: {}", viewer_host::tools::PUT_DOWN);
                    None
                } else {
                    tell!("note: {}", viewer_host::annotating::TOOL_IN_THE_HAND);
                    Some(Drawing::Armed)
                };
            }
        }
        // Whichever way a tool was taken up or put down, it was one of these.
        self.mind_the_tools();
    }

    /// ISO 19005's card over the page, with the choice as it begins (ADR 1966).
    fn show_the_archive_card(&mut self, choosing: viewer_host::archiving::Choosing) {
        self.cards.put_up();
        self.archive_card.show(choosing);
        tell!(
            "note: {}: {}",
            viewer_host::archiving::CHOOSING_TITLE,
            viewer_host::archiving::CHOOSING
        );
        self.redraw();
    }

    /// The card again in a window that has chosen, on the choice the window holds (ADR 2001):
    /// Enter makes what is chosen on it the window's, and Escape leaves the choice the window held
    /// (ADR 1985).
    fn choose_the_archive_again(&mut self) {
        let choosing = viewer_host::archiving::Choosing::starting_on(self.archive.as_ref());
        self.show_the_archive_card(choosing);
    }

    /// This window's display scale, or one where there is no window yet.
    fn scale(&self) -> f32 {
        self.state.as_ref().map_or(1.0, |state| {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a display's scale factor is a small ratio"
            )]
            let scale = state.window.scale_factor() as f32;
            scale
        })
    }
}

impl App {
    /// The two reads this loop waits on, each taken in on the turn round the loop that finds it
    /// ended — and answers whether one is still out, with the loop's wait for it set.
    fn waiting_for_a_read(&mut self, event_loop: &ActiveEventLoop) -> bool {
        // A document still opening past `WARN`: its bar, until the tick that finds it ready, and
        // nothing else this loop does — every branch below is about a document this window does
        // not have yet (ADR 1811).
        if self.state.is_some() && self.opening.is_some() {
            if self
                .opening
                .as_ref()
                .is_some_and(viewer_host::Loading::ended)
            {
                self.take_the_opening();
            } else {
                self.mind_the_opening();
                self.show_the_read();
                let now = std::time::Instant::now();
                let wake = now.checked_add(viewer_host::loading::TICK).unwrap_or(now);
                event_loop.set_control_flow(ControlFlow::WaitUntil(wake));
                return true;
            }
        }
        // A turn's read, and while it is out nothing but the frames of a view moved beside it
        // (ADR 10139): what else the loop would do is a command, which waits for the read. The
        // reading thread wakes the loop when the read ends; a loop with no proxy to be woken by
        // looks every `viewer_host::drawing::POLL` (ADR 2360).
        self.take_the_turn();
        if self.turning.is_none() {
            return false;
        }
        let now = std::time::Instant::now();
        let mut wake = self
            .waker
            .is_none()
            .then(|| now.checked_add(viewer_host::drawing::POLL).unwrap_or(now));
        // `come_to_rest`'s own frame, owed on the surface's cadence. A window that withholds its
        // frames owes them until the read is in, and waits for that instead of for a tick that
        // would put nothing up.
        if (self.stale.showing_approximation() || self.cadence.owes()) && !self.withholds_frames() {
            if self.cadence.due(now) {
                self.redraw();
            }
            let next = self.cadence.next();
            wake = Some(wake.map_or(next, |wake| wake.min(next)));
        }
        event_loop.set_control_flow(wake.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
        true
    }

    /// Sends the tick a document's script timers are owed, where one is due, and answers when the
    /// next is: `None` while no document holds a timer, or while a presentation's clock carries
    /// the time or §12.6.4.15's one effect is drawn — the two toolkit windows keep one clock for
    /// both and wait the effect out, and this one does as they do — so a still window waits for
    /// an event and nothing else (ADR 1702).
    ///
    /// **A tick runs between frames, never instead of one** (ADR 1957). While a render of a page
    /// on the screen has not reached the window, a due timer waits for it: the frame that lands
    /// wakes this loop (ADR 1926), and the ticker goes on counting, so the tick after it carries
    /// the time the wait took and ADR 1702's late timer runs once. A timer whose run costs more
    /// than its period otherwise asked for a page each tick and was given none, because each
    /// tick's page replaced the one still being drawn. A tab behind the front draws nothing until
    /// it is brought forward, so its renders hold no timer back.
    fn script_timers(&mut self) -> Option<std::time::Instant> {
        // A parked presentation tells the core nothing, so the timers carry the time while the
        // window is hidden, as they do in the other three windows (ADR 2300).
        if (self.presentation.is_some() && !self.hidden) || self.effect.is_some() {
            self.script_ticker.stand_down();
            return None;
        }
        if self
            .requests
            .iter()
            .any(|request| self.unacknowledged.contains(&request.token))
        {
            return None;
        }
        let now = std::time::Instant::now();
        if self.script_ticker.wake(&self.viewer, now)?.is_zero()
            && let Some(millis) = self.script_ticker.tick(now)
        {
            self.dispatch(Command::Tick { millis });
        }
        let now = std::time::Instant::now();
        let wait = self.script_ticker.wake(&self.viewer, now)?;
        now.checked_add(wait)
    }
}

impl App {
    /// Takes in the document the opening thread opened, and tells it the window's size.
    ///
    /// Called by `resumed` for a document ready inside `WARN`, which is the launch path exactly as
    /// it was, and by `about_to_wait` for one that was not — where the size is the window's *now*,
    /// because a person may have resized it while the bar was up and the core was told nothing.
    fn take_the_opening(&mut self) {
        if let Some(opening) = self.opening.take() {
            match opening.join() {
                Ok((viewer, events, hearing)) => {
                    self.hearing = Some(hearing);
                    self.take_in(viewer, events);
                }
                Err(_) => self.say_the_opening_stopped(),
            }
        }
        self.retitle();
        let Some(state) = self.state.as_ref() else {
            return;
        };
        let size = state.window.inner_size();
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a display's scale factor is a small ratio"
        )]
        let scale = state.window.scale_factor() as f32;
        // The window's size is the first thing the core has been told about the viewport, and
        // it is what makes page one render. **Less the sidebar**, which Table 29's `/PageMode`
        // may already have opened: the document was opened before this window existed, so the
        // first `Resize` is the first chance to say how much of it the page has.
        self.give_the_line_its_row();
        self.dispatch(Command::Resize {
            width: self.page_width(size.width),
            height: size.height.saturating_sub(self.room.row()).max(1),
            scale,
        });
        self.move_as_asked_before();
    }

    /// Carries out what a person asked of the view while the document was still being opened (ADR 11574).
    pub(super) fn move_as_asked_before(&mut self) {
        for command in self.before_the_document.take() {
            self.dispatch(command);
        }
    }

    /// Takes in the viewer the opening thread opened, and what its open said.
    fn take_in(&mut self, viewer: viewer_seat::Seat, events: Vec<viewer_core::Event>) {
        self.viewer = viewer;
        // What a clip's window of its own can be here (ISO 32000-2 Table 294's `/W` 0 and 1,
        // §13.2.7.5), before any rendition is judged (ADR 3587).
        drop(
            self.viewer
                .handle(Command::OpensMediaWindows(self.media_screens)),
        );
        self.launch.mark("document joined");
        // Page one as it was drawn while it was read goes to the renderer whose first frame of
        // it is finished from that drawing (ADR 1855).
        if let Some(ahead) = self.ahead.take() {
            if let Some(window) = self.device_window() {
                window.draw_ahead(ahead);
            } else if let Some(composer) = self.composer() {
                composer.draw_ahead(ahead);
            }
        }
        if self.loading.take().is_some() {
            tell!("note: {}", viewer_host::loading::READ);
        }
        // **What page one does not need is read beside it** (ADR 1543): the outline and the
        // placed page tree, which the open no longer reads, on a thread of their own while
        // this one draws. Taken before `receive`, so that the panel's lists do not ask for
        // the outline on this thread first.
        self.prepare();
        // A list of commands that is up, and what is typed in it, was asked of a window that held no
        // document, so this one takes no other's place under it (ADR 11602).
        let searching = std::mem::take(&mut self.commands.search);
        self.receive(events);
        self.commands.search = searching;
    }

    /// Starts the thread that reads what page one does not need, or makes a signed document's report
    /// where a person waits for it (ADR 10232).
    pub(super) fn prepare(&mut self) {
        self.viewer.reports_beside(true);
        self.preparing = self.viewer.preparation().map(|preparation| {
            let waker = self.waker.clone();
            viewer_host::Preparing::start(preparation, move || {
                if let Some(waker) = waker {
                    let _ = waker.send_event(());
                }
            })
        });
    }

    /// The opening thread ended in a panic, whose own words the panic hook has already put on the
    /// terminal. **The window says the document could not be opened and stays up**, as it does for
    /// a document the core refused (ADR 0564): the viewer it holds is the one it was made with,
    /// which holds no document, and the reader is told why the window is empty rather than met
    /// with a second panic at the join.
    fn say_the_opening_stopped(&mut self) {
        self.loading = None;
        self.ahead = None;
        let said = viewer_host::cannot_open(&self.title, OPENING_STOPPED);
        say!("{said}");
        self.refused.say(said);
    }

    /// Tells page one's drawing ahead how large the window is, while the document is opening —
    /// the target it draws into is this window's (ADR 1855).
    fn tell_the_opening(&self) {
        let (Some(ahead), Some(_), Some(window)) = (
            self.ahead.as_ref(),
            self.opening.as_ref(),
            self.window_now(),
        ) else {
            return;
        };
        ahead.window_is(viewer_host::loading::Window {
            line: Some(self.line_to_come()),
            ..window
        });
    }

    /// The window as a drawing ahead is told about it: its size, the panel's inset and its scale.
    pub(crate) fn window_now(&self) -> Option<viewer_host::loading::Window> {
        let state = self.state.as_ref()?;
        let size = state.window.inner_size();
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a display's scale factor is a small ratio"
        )]
        let scale = state.window.scale_factor() as f32;
        Some(viewer_host::loading::Window {
            width: size.width.max(1),
            height: size.height.max(1),
            inset: self.panel.inset(scale),
            row: self.room.row(),
            line: None,
            scale,
        })
    }

    /// Puts page one up as it stands while it is read, where a newer look at it has been drawn
    /// (ADR 1855): sends the look to be uploaded, and puts up the last one that has been. Nothing
    /// is answered to the core, which has no document yet; the frame that answers is the first.
    /// Under `--cpu` the look is copied onto the window as it is: there is nothing to upload.
    fn show_the_read(&mut self) {
        let Some(ahead) = self.ahead.clone() else {
            return;
        };
        let trace = self.trace;
        let extent = self.state.as_ref().map(|state| {
            let size = state.window.inner_size();
            (size.width.max(1), size.height.max(1))
        });
        let shown = if let Some(window) = self.device_window() {
            window.show_read(&ahead);
            // What arrived is taken in here: no frame is in flight to take it in with.
            drop(window.collect());
            window
                .present_as_built()
                .map(|shown| shown.map(|_| ()))
                .map_err(|problem| problem.to_string())
        } else if let (Some(composer), Some(extent)) = (self.composer(), extent) {
            composer
                .show_read(&ahead, extent)
                .map(|shown| shown.map(|_| ()))
                .map_err(|problem| problem.to_string())
        } else {
            return;
        };
        match shown {
            Ok(Some(())) => {
                let commands = ahead.look().map_or(0, |look| look.commands);
                trace.say(
                    Topic::Frames,
                    format_args!("page 1 shown as it is read, {commands} commands drawn"),
                );
                if !self.read_shown {
                    self.read_shown = true;
                    self.launch.mark("page shown as it is read");
                }
            }
            Ok(None) => {}
            Err(problem) => trace.say(
                Topic::Frames,
                format_args!("page 1 as it is read was not put up: {problem}"),
            ),
        }
    }

    /// Puts the opening's bar in the title, and says so once on the way in.
    ///
    /// The title is where this window says everything about a wait (`App::mind_a_long_draw`),
    /// because it has no status band; it is rewritten only when the sentence changes.
    fn mind_the_opening(&mut self) {
        let Some(reading) = self
            .opening
            .as_ref()
            .and_then(viewer_host::Loading::showing)
        else {
            return;
        };
        let sentence = viewer_host::loading::reading(reading);
        let said = match viewer_host::loading::bar(reading, BAR_CELLS) {
            Some(bar) => format!("{bar} {sentence}"),
            None => sentence.clone(),
        };
        if self.loading.as_deref() == Some(said.as_str()) {
            return;
        }
        if self.loading.is_none() {
            tell!("note: {sentence}");
        }
        self.loading = Some(said);
        self.retitle();
    }
}

/// How many characters the title's bar is: a twentieth of the page each, which is as fine as a
/// title bar's text can be read and short enough to leave the document's name in front of it.
const BAR_CELLS: usize = 20;

/// Why the window is empty when the thread opening the document panicked: the reason
/// [`viewer_host::cannot_open`] puts after the document's name. A defect in this program rather
/// than in the file, and said as one.
const OPENING_STOPPED: &str = "the thread opening it stopped on a defect in this program";

#[cfg(test)]
#[path = "window/headless.rs"]
mod headless;
/// The check a test makes before it spawns another package's worker program (trap 10, ADR 4750).
#[cfg(test)]
#[path = "../../../../../tools/conformance/test-support/worker_programs.rs"]
mod worker_programs;
