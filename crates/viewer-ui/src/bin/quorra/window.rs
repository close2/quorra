//! winit's side of the program: the window, the event loop's three callbacks, and the keyboard.
//!
//! Everything the toolkit calls is here and nothing else is, which is what makes the rest of this
//! program readable without knowing winit: an event arrives, is named, and is handed to the
//! module that owns the answer.
//!
//! **The key *table* is no longer here, and that is the point of ADR 0526.** What this module
//! holds is the two halves a toolkit genuinely owns — [`press`], which turns a
//! `winit::keyboard::Key` into the key [`viewer_host::keys`] states a meaning for, and
//! [`App::pressed`], which decides in what order this window's chrome claims a press before the
//! page ever sees it. What a press *means* is the same value in all three hosts.

use std::sync::Arc;

use viewer_core::{Answer, Command, Find, PointerAction, Query};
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

impl App {
    /// One pointer event of `e`'s mode at `at`, through `viewer_host::Annotating`: the edit it
    /// ends with sent, and the outline redrawn (ADR 8389).
    pub(crate) fn arrange(&mut self, at: (f32, f32), action: PointerAction) {
        if let viewer_host::Placed::Arranged(Some(command)) =
            self.arranging.pointer(&self.viewer, at, action)
        {
            self.dispatch(command);
        }
        self.redraw();
    }

    /// The pointer moved: while `e`'s mode holds a drag, the outline follows it.
    pub(crate) fn arranging_dragged(&mut self) {
        if self.dragging && self.arranging.is_arranging() {
            self.arrange(self.on_page(self.cursor), PointerAction::Dragged);
        }
    }

    /// `e`, and Delete: the mode toggled, or the held annotation deleted.
    fn arranging_act(&mut self, act: viewer_host::WindowAct) {
        if matches!(act, viewer_host::WindowAct::DeleteHeld) {
            match self.arranging.delete_held() {
                Some(command) => self.dispatch(command),
                None => println!("note: {}", viewer_host::annotating::NOTHING_HELD),
            }
        } else {
            println!("note: {}", self.arranging.toggle_arranging());
            self.drawing = None;
        }
        self.redraw();
    }

    /// Escape while `e`'s mode is on: it lets go, and the selection stays. Whether it was on.
    fn let_go_of_annotations(&mut self) -> bool {
        let arranging = self.arranging.let_go();
        if arranging {
            println!("note: the page's annotations are let go");
            self.redraw();
        }
        arranging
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
    /// [`App::act`], which sends a press and a release here. Two callers of one definition, so a
    /// screen reader's click cannot become a *different* click from a person's by drifting from
    /// it (ADR 0425).
    pub(crate) fn click_page(&mut self, at: (f32, f32), element: ElementState) {
        // `e`'s mode takes the press as §12.9's does: a person holding annotations has not said
        // "follow the link underneath" (ADR 8389).
        if self.arranging.is_arranging() {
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
            // §12.5.6.14's window is over the page too, and a note's takes the keyboard (ADR 1726).
            if self.press_on_note(at) {
                return;
            }
            self.aim_at_field(at);
            // And the other half of §12.7.5.4 (ADR 0596): a press on a choice field lists its
            // options, because picking one is what the clause's two controls are *for* and typing a
            // value is what Table 233 bit 19 permits for one of them.
            if self.open_choices(at) {
                return;
            }
            // And §12.7.5.2's other kind of press, which takes no keyboard: a click on a check
            // box or a radio button is what *gives* it a value. Nothing happens where the press
            // was not on one.
            self.toggle_button(at);
        } else if !self.dragging {
            // The press this release pairs with went to §12.7.5.4's list, which is *over* the
            // page, so the core never saw one. Sending the release alone would be a §12.6.3
            // mouse-up with no mouse-down under it, ending a selection drag nobody started.
            return;
        }
        self.dragging = element == ElementState::Pressed;
        self.dispatch(Command::Pointer {
            at,
            action: match element {
                ElementState::Pressed => PointerAction::Pressed,
                ElementState::Released => PointerAction::Released,
            },
        });
    }

    /// One more point of §12.9's measurement, and what the path comes to now.
    ///
    /// The points are this window's — a rubber band is chrome — and the arithmetic is the
    /// document's, which is the split [`viewer_core::Query::Measure`] exists for: Table 267's
    /// conversions and §12.9.2's formatting are a reading of the file, and no host holds either.
    fn measure(&mut self, at: (f32, f32)) {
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
        println!("note: {}", self.measured);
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
        self.come_to_rest(event_loop);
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

        // A4 and US Letter whole at the opening `FitPage`, inside a 1080-line display's work area
        // with the title bar; the counted first frame is taken at it (ADR 3105).
        let attributes = Window::default_attributes()
            .with_title(self.title.clone())
            .with_inner_size(winit::dpi::LogicalSize::new(800.0, 1000.0));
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
        if self.state.is_none() || self.media_window_took(id, &event) {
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
            WindowEvent::CloseRequested => event_loop.exit(),

            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        state: ElementState::Pressed,
                        logical_key,
                        ..
                    },
                ..
            } => self.pressed(&logical_key.as_ref()),

            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = (position.x, position.y);
                self.pointer_moved();
            }

            WindowEvent::MouseInput {
                state: element,
                button: MouseButton::Left,
                ..
            } => {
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
                if self.question.shown || self.print_panel.is_some() {
                    return;
                }
                if self.menu.shown {
                    if element == ElementState::Pressed {
                        self.pressed_the_menu(at);
                    }
                    return;
                }
                if self.archive_card.shown() {
                    return self.pressed_the_archive_card(at, element);
                }
                // A press on a clip's controller bar is the bar's, and so is its release (ADR 3610).
                if element == ElementState::Pressed
                    && (self.pressed_the_strip(at) || self.press_the_bar(at))
                {
                    return;
                }
                if self.over_panel() {
                    // Answered once, on the press: a panel that acted on both ends of a click
                    // would follow a destination twice.
                    if element == ElementState::Pressed {
                        self.click_panel();
                    }
                    return;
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
                self.tell_the_opening();
                self.dispatch(Command::Resize {
                    width: size.width.saturating_sub(self.panel.inset(scale)).max(1),
                    height: size.height.max(1),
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
            WindowEvent::Focused(active) => self.window_focused(active),

            // Hidden from view entirely, or back: §12.4.4.1's clock parks (ADR 2300).
            WindowEvent::Occluded(occluded) => self.occlusion(occluded),

            // A file dropped on the window, and the events this window does not answer.
            other => self.dropped(other),
        }
        // Closing the last document is closing the window, and this is where that happens: the
        // key table hands out a `WindowAct` and has no event loop to reach (ADR 1264).
        if self.leaving {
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
            self.script_wait = None;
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
        if self.pages_left > 0 {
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
                self.read_ahead_while_idle();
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
    /// Shift and Control as the window holds them, remembered for this host's own keys and told to
    /// the core as they change: a script reads them at its event, Control being the reference's
    /// modifier here (ADRs 1762, 1771).
    fn modifiers_changed(&mut self, state: winit::keyboard::ModifiersState) {
        let held = modifiers_held(state);
        if (held.shift, held.ctrl) == (self.shift, self.control) {
            return;
        }
        self.control = held.ctrl;
        self.shift = held.shift;
        self.dispatch(Command::Keys(pdf_model::view::Keys {
            shift: held.shift,
            modifier: held.ctrl,
            arrows: false,
        }));
    }

    /// A key press that reached the window, in the order the chrome over the page claims it.
    ///
    /// **The ordering is this host's and the meaning is not** (ADR 0526). Which widget has the
    /// keyboard is a fact about a window that no shared value can know, so the three claims below
    /// are decided here; what a press means once it has got past them is
    /// [`viewer_host::keys::meaning`], which the other two hosts ask the same question of.
    fn pressed(&mut self, key: &Key<&str>) {
        // The key trace a turn's timeline is read from: the key's arrival, against the command
        // it becomes under `events` (ADR 2344).
        if self.trace.on(Topic::Events) {
            let named = match key {
                Key::Named(named) => format!("{named:?}"),
                Key::Character(character) => (*character).to_owned(),
                other => format!("{other:?}"),
            };
            self.trace
                .say(Topic::Events, format_args!("key {named} arrives"));
        }
        // **`CLAUDE.md`'s question takes every key while it is up, a field being typed into
        // included.** The core is *holding* something until it is answered, so a key that turned a
        // page while the question stood would leave a person reading somewhere else with an
        // unanswered question behind them (ADR 1145); and one can arrive while a field holds the
        // keyboard, because RFC 0008 section 6.3's *ask* is put at the first script, which a commit
        // runs as the focus moves on to the next field. The typing resumes once the card is
        // answered (ADR 1616).
        // And so does the print panel, for the archive card's reason (ADR 8998).
        if self.question_or_print_key(key) {
            return;
        }
        // **A field being typed into takes every key, Escape included** (ADR 0201), so it is
        // asked here, before the sound, the cards and the key table that give Escape, `o`, `/`
        // and `?` meanings of their own; Escape inside a field abandons the typing (ADR 2756).
        // `window/headless.rs` holds the order to that: `a_typed_path_is_read_once_at_enter`
        // types a path holding `o` and `/` and reads every character back, and
        // `question_mark_and_escape_go_to_the_field_being_typed_into` presses the other two.
        if self.typing.is_some() && self.typed(key) {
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
            if self.let_go_of_annotations() {
                return;
            }
        }
        // **A sound held at its start takes Space**, which plays it: Table 291's `/A` false
        // pauses it "when activated", and this is the control that resumes it (ADR 3351).
        if matches!(key, Key::Named(NamedKey::Space)) {
            let pictures = self.resume_the_pictures();
            if self.resume_the_sound() || pictures {
                return;
            }
        }
        // **A synchronous sound or movie holds the reader** until it ends: every other key is
        // refused and said (Table 212's `/Synchronous`, ADR 3343; Table 307's, ADR 3853).
        if let Some(held) = self.held() {
            println!("note: {held}");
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
        if self.password.shown {
            self.password_key(key);
            return;
        }
        // **And so does the menu**, which is modal for the reason a menu is modal in every
        // toolkit: the keys that move between its entries are the keys that move between pages.
        if self.menu.shown {
            self.menu_key(key);
            return;
        }
        // And the archive card, for the menu's reason (ADR 1966).
        if self.archive_card.shown() {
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
        let stated = press(key);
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
            return;
        }
        let Some(stated) = stated else { return };
        let mode = viewer_host::Mode::of(&self.presenting);
        let waiting = self.waiting();
        let held = viewer_host::Modifiers {
            shift: self.shift,
            ctrl: self.control,
        };
        // A push-button §12.5.1's focus is on takes Space and Enter before the page does, which
        // is the keyboard's half of the click the three windows share (ADR 1357).
        let page = viewer_host::Keyboard::Page;
        match viewer_host::decide(&self.viewer, stated, held, mode, waiting, page) {
            viewer_host::Decided::Activate { annotation, .. } => {
                self.dispatch(Command::Activate(annotation));
            }
            viewer_host::Decided::Say(said) => println!("note: {said}"),
            viewer_host::Decided::Send(command) => self.send(command),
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
        // A Tab or a page turned takes the keyboard out of the field it is in (ADR 7939).
        if walked || matches!(command, Command::GoTo(_) | Command::History(_)) {
            self.leave_field(None);
        }
        self.dispatch(command);
        if walked {
            self.aim_at_focus();
        }
    }

    /// The half of the key table that is this window's rather than the document's.
    ///
    /// Matched exhaustively and with no catch-all arm, which is `doc/ui-boundary.md`'s rule
    /// applied one layer out: a binding added to [`viewer_host::keys`] has to fail to compile in
    /// all three hosts, or the level-hosts decision is a sentence with no instrument again.
    fn window_act(&mut self, act: viewer_host::WindowAct) {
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
            // Only ever *opens*. While the bar is shown it has the keyboard, so neither `f` nor
            // `/` reaches the table at all (see [`App::pressed`]), and Escape inside the bar is
            // what closes it and sends `Find::Stop`.
            viewer_host::WindowAct::Find => {
                if !self.find.shown {
                    self.find.toggle();
                    self.redraw();
                }
            }
            viewer_host::WindowAct::Panel => {
                self.panel.toggle();
                self.resize_page();
            }
            viewer_host::WindowAct::Notices => {
                self.about.toggle();
                self.redraw();
            }
            // §12.9's measuring. No pixel of the page is different: what the mode changes is that
            // a press is a point rather than the start of the text selection.
            viewer_host::WindowAct::Measure => {
                let on = self.measuring.toggle();
                self.measured = viewer_host::measuring::switched(on);
                println!("note: {}", self.measured);
                self.retitle();
            }
            // The rows are taken as the menu goes up, because what it says is a function of two
            // policies that change while the window is up (ADR 1145).
            viewer_host::WindowAct::Restrictions => {
                let rows = self.restrictions.rows();
                self.menu.toggle(rows);
                self.redraw();
            }
            viewer_host::WindowAct::Present => self.present_or_stop(),
            viewer_host::WindowAct::LeaveFullScreen => {
                self.leave_full_screen();
            }
            viewer_host::WindowAct::NextLayout => self.cycle_layout(),
            // **The one binding this host answers by saying why it has nothing to do**, and it is
            // a fact about the tier rather than a gap. `viewer_host::ControlFit` compares a
            // *toolkit's* minimum size against the `/Rect` the document states, and this host
            // sends no `Command::Delegate` and places no toolkit control: what it draws is the
            // widget's own appearance stream, which is inside that rectangle by construction. So
            // the answer is the same one the native hosts give for a page whose controls all fit.
            viewer_host::WindowAct::FitControls => println!(
                "note: every §12.7 control on this page already fits its /Rect — this host draws \
                 the widget's own appearance rather than placing a toolkit control, so there is \
                 no minimum size to magnify for"
            ),
            // §12.5.6.6: whether the next drag draws a text box is a mode this host is in, and
            // `viewer-core` has no opinion about chrome by construction (rule 5). The command
            // goes out on the *release*, with both corners.
            // §7.6.4.2's bit 3, and then RFC 0004 §6's preview — which is what this window has
            // (ADRs 1180, 2157).
            viewer_host::WindowAct::Print => {
                match viewer_host::print_key(viewer_host::Printer::Preview {
                    standing: self.printing,
                }) {
                    viewer_host::PrintKey::Ask(command) => self.dispatch(command),
                    viewer_host::PrintKey::End(said) => {
                        self.dispatch(Command::Print(viewer_core::Printing::Finish));
                        self.printing = false;
                        println!("note: {said}");
                    }
                }
            }
            viewer_host::WindowAct::AbortDrawing => self.stop_the_long_draw(),
            viewer_host::WindowAct::StopArchive => self.stop_archiving(),
            // ISO 19005's conversion: the target and profile are this window's, chosen by
            // `--archive` or on the card this key puts up where none was (ADRs 1954, 1966).
            viewer_host::WindowAct::Archive => {
                match viewer_host::archiving::pressed(self.archive.as_ref()) {
                    viewer_host::archiving::Pressed::Convert(command) => self.dispatch(command),
                    viewer_host::archiving::Pressed::Choose(choosing) => {
                        self.show_the_archive_card(choosing);
                    }
                }
            }
            viewer_host::WindowAct::ChooseArchive => self.choose_the_archive_again(),
            // This window draws its own chrome and has no text entry to put a dialogue in, so the
            // key says where the two preferences are set instead (ADR 4191).
            viewer_host::WindowAct::Preferences => {
                println!("note: {}", viewer_host::preferences::IN_WORDS_ONLY);
            }
            // §10.8.3: the state is this window's, because it is a preference a person toggles
            // and `viewer-core` holds none; what crosses is the answer (ADR 1228).
            viewer_host::WindowAct::Separations => {
                self.separations = !self.separations;
                self.dispatch(Command::Separations(self.separations));
                println!("note: {}", viewer_host::separations_note(self.separations));
            }
            // §14.11.2.2, for `Separations`' reason (ADR 2440).
            viewer_host::WindowAct::Guidelines => {
                self.guidelines = !self.guidelines;
                self.dispatch(Command::Guidelines(self.guidelines));
                println!("note: {}", viewer_host::guidelines_note(self.guidelines));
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
            viewer_host::WindowAct::FreeText => {
                self.drawing = if self.drawing.is_some() {
                    println!("note: not drawing a free text annotation after all");
                    None
                } else {
                    println!("note: drag out a rectangle for a free text annotation (§12.5.6.6)");
                    Some(Drawing::Armed)
                };
            }
        }
    }

    /// ISO 19005's card over the page, with the choice as it begins (ADR 1966).
    fn show_the_archive_card(&mut self, choosing: viewer_host::archiving::Choosing) {
        self.archive_card.show(choosing);
        println!(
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

/// winit's modifier state as the two modifiers [`viewer_host::keys`] reads.
///
/// **A function rather than two lines in the event arm**, so that the one thing this host decides
/// about a modifier can be tested without a window: a `ModifiersState` is a set of bits and
/// nothing here calls winit. The other two hosts have the same seam.
///
/// **The table's `ctrl` is the platform's command modifier, named by its role** (ADRs 2048, 2072):
/// Control on Linux and Windows, ⌘ on macOS, where Control + wheel is the system's own screen
/// zoom and ⌘ is the key every program's save, copy and zoom are on. The other of the two, Alt,
/// and the rest are deliberately not folded into either: they belong to a window manager, and a
/// host that passed one of them as the command modifier would bind a key it was not given (ADRs
/// 1192, 2856).
fn modifiers_held(state: winit::keyboard::ModifiersState) -> viewer_host::Modifiers {
    viewer_host::Modifiers {
        shift: state.shift_key(),
        ctrl: state.contains(COMMAND),
    }
}

/// The modifier this platform's programs put their commands on: ⌘ on macOS, Control elsewhere.
const COMMAND: winit::keyboard::ModifiersState = if cfg!(target_os = "macos") {
    winit::keyboard::ModifiersState::SUPER
} else {
    winit::keyboard::ModifiersState::CONTROL
};

/// winit's key as the one [`viewer_host::keys`] states a meaning for, or nothing.
///
/// **This is the whole of what this host contributes to its key bindings**, which is the point of
/// ADR 0526: `winit::keyboard::Key` against `gdk::Key` against `Qt::Key` is what a toolkit is, and
/// what a press *means* is not. A letter arrives folded to lower case because none of the letters
/// the table binds means a second thing when shifted, and winit reports the shifted character.
fn press(key: &Key<&str>) -> Option<viewer_host::Key> {
    use viewer_host::Key as Stated;
    Some(match *key {
        Key::Named(NamedKey::Escape) => Stated::Escape,
        Key::Named(NamedKey::Delete) => Stated::Delete,
        Key::Named(NamedKey::Tab) => Stated::Tab,
        Key::Named(NamedKey::Space) => Stated::Space,
        Key::Named(NamedKey::Enter) => Stated::Enter,
        Key::Named(NamedKey::Home) => Stated::Home,
        Key::Named(NamedKey::End) => Stated::End,
        Key::Named(NamedKey::ArrowLeft) => Stated::Left,
        Key::Named(NamedKey::ArrowRight) => Stated::Right,
        Key::Named(NamedKey::ArrowUp) => Stated::Up,
        Key::Named(NamedKey::ArrowDown) => Stated::Down,
        Key::Named(NamedKey::PageUp) => Stated::PageUp,
        Key::Named(NamedKey::PageDown) => Stated::PageDown,
        Key::Character(text) => return character(text),
        _ => return None,
    })
}

/// The character keys, from whatever a layout produced.
///
/// Separate from [`press`] because winit reports these as text rather than as names, so the match
/// is on a string and the fold to lower case has to happen somewhere.
fn character(text: &str) -> Option<viewer_host::Key> {
    use viewer_host::Key as Stated;
    let mut characters = text.chars();
    let (first, rest) = (characters.next()?, characters.next());
    if rest.is_some() {
        // A dead key's composition or an input method's phrase. Nothing this table binds is more
        // than one character, and a page turn on the first letter of somebody's word would be a
        // key press this program invented.
        return None;
    }
    Some(match first.to_ascii_lowercase() {
        'a' => Stated::A,
        'b' => Stated::B,
        'c' => Stated::C,
        'd' => Stated::D,
        'e' => Stated::E,
        'f' => Stated::F,
        'h' => Stated::H,
        'k' => Stated::K,
        'l' => Stated::L,
        'm' => Stated::M,
        'o' => Stated::O,
        'p' => Stated::P,
        'r' => Stated::R,
        's' => Stated::S,
        't' => Stated::T,
        'w' => Stated::W,
        'y' => Stated::Y,
        'z' => Stated::Z,
        '0' => Stated::Zero,
        '+' => Stated::Plus,
        '-' => Stated::Minus,
        '=' => Stated::Equals,
        '/' => Stated::Slash,
        '?' => Stated::Question,
        _ => return None,
    })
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
        // A turn's read, and while it is out nothing else either: what the loop would do is a
        // frame or a command, and both wait for the read. The reading thread wakes the loop when
        // the read ends; a loop with no proxy to be woken by looks every
        // `viewer_host::drawing::POLL` (ADR 2360).
        self.take_the_turn();
        if self.turning.is_none() {
            return false;
        }
        let flow = if self.waker.is_some() {
            ControlFlow::Wait
        } else {
            let now = std::time::Instant::now();
            ControlFlow::WaitUntil(now.checked_add(viewer_host::drawing::POLL).unwrap_or(now))
        };
        event_loop.set_control_flow(flow);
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
                Ok((viewer, events)) => self.take_in(viewer, events),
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
        self.dispatch(Command::Resize {
            width: size.width.saturating_sub(self.panel.inset(scale)).max(1),
            height: size.height.max(1),
            scale,
        });
    }

    /// Takes in the viewer the opening thread opened, and what its open said.
    fn take_in(&mut self, viewer: viewer_core::Viewer, events: Vec<viewer_core::Event>) {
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
            println!("note: {}", viewer_host::loading::READ);
        }
        // **What page one does not need is read beside it** (ADR 1543): the outline and the
        // placed page tree, which the open no longer reads, on a thread of their own while
        // this one draws. Taken before `receive`, so that the panel's lists do not ask for
        // the outline on this thread first.
        self.preparing = self.viewer.preparation().map(|preparation| {
            let waker = self.waker.clone();
            viewer_host::Preparing::start(preparation, move || {
                if let Some(waker) = waker {
                    let _ = waker.send_event(());
                }
            })
        });
        self.receive(events);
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
        eprintln!("{said}");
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
        ahead.window_is(window);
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
            println!("note: {sentence}");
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

#[cfg(test)]
mod tests {
    use super::{modifiers_held, press};
    use winit::keyboard::{Key, NamedKey};

    /// Every key the shared table states has a `winit` key in this host.
    ///
    /// **This is the instrument the level-hosts decision never had** (ADR 0526). The match below
    /// is exhaustive over [`viewer_host::Key`], so a binding added to `viewer-host` fails to
    /// compile here until this host says which key produces it; and the assertion then checks that
    /// the *runtime* translation agrees, so a key named here and forgotten in [`press`] fails
    /// rather than drifting. `viewer-gtk` and `viewer-qt` carry the same test against their own
    /// toolkits.
    #[test]
    fn every_key_the_table_states_has_one_in_this_toolkit() {
        use viewer_host::Key as Stated;
        for stated in Stated::ALL {
            let key: Key<&str> = match stated {
                Stated::A => Key::Character("a"),
                Stated::B => Key::Character("b"),
                Stated::C => Key::Character("c"),
                Stated::D => Key::Character("d"),
                Stated::E => Key::Character("e"),
                Stated::F => Key::Character("f"),
                Stated::H => Key::Character("h"),
                Stated::K => Key::Character("k"),
                Stated::L => Key::Character("l"),
                Stated::M => Key::Character("m"),
                Stated::O => Key::Character("o"),
                Stated::P => Key::Character("p"),
                Stated::R => Key::Character("r"),
                Stated::S => Key::Character("s"),
                Stated::T => Key::Character("t"),
                Stated::W => Key::Character("w"),
                Stated::Y => Key::Character("y"),
                Stated::Z => Key::Character("z"),
                Stated::Zero => Key::Character("0"),
                Stated::Plus => Key::Character("+"),
                Stated::Minus => Key::Character("-"),
                Stated::Equals => Key::Character("="),
                Stated::Slash => Key::Character("/"),
                Stated::Question => Key::Character("?"),
                Stated::Escape => Key::Named(NamedKey::Escape),
                Stated::Delete => Key::Named(NamedKey::Delete),
                Stated::Tab => Key::Named(NamedKey::Tab),
                Stated::Space => Key::Named(NamedKey::Space),
                Stated::Enter => Key::Named(NamedKey::Enter),
                Stated::Home => Key::Named(NamedKey::Home),
                Stated::End => Key::Named(NamedKey::End),
                Stated::Left => Key::Named(NamedKey::ArrowLeft),
                Stated::Right => Key::Named(NamedKey::ArrowRight),
                Stated::Up => Key::Named(NamedKey::ArrowUp),
                Stated::Down => Key::Named(NamedKey::ArrowDown),
                Stated::PageUp => Key::Named(NamedKey::PageUp),
                Stated::PageDown => Key::Named(NamedKey::PageDown),
            };
            assert_eq!(
                press(&key),
                Some(*stated),
                "{stated:?} is stated by the table and this host does not produce it"
            );
        }
    }

    /// This host's whole contribution to what a modifier means, checked without a window.
    ///
    /// Three things, and each was wrong here before ADR 1192: Shift crosses, the platform's
    /// command modifier crosses (ADR 2856), and a modifier this program does not bind is folded
    /// into neither — which is what makes `viewer_host::ctrl_meaning` answer nothing for a key a
    /// window manager is about to take.
    #[test]
    fn both_modifiers_the_table_reads_cross_and_no_others_do() {
        use winit::keyboard::ModifiersState as Held;
        // Whichever of Control and ⌘ is not this platform's command modifier.
        let other = if cfg!(target_os = "macos") {
            Held::CONTROL
        } else {
            Held::SUPER
        };
        assert_eq!(modifiers_held(Held::empty()), viewer_host::Modifiers::NONE);
        assert_eq!(modifiers_held(Held::SHIFT), viewer_host::Modifiers::SHIFT);
        assert_eq!(modifiers_held(super::COMMAND), viewer_host::Modifiers::CTRL);
        assert_eq!(
            modifiers_held(Held::SHIFT | super::COMMAND),
            viewer_host::Modifiers {
                shift: true,
                ctrl: true
            }
        );
        assert_eq!(
            modifiers_held(Held::ALT | other),
            viewer_host::Modifiers::NONE,
            "a modifier this program does not bind is not passed off as one it does"
        );
    }

    /// A shifted letter is the same key, because none of them means a second thing shifted.
    #[test]
    fn a_capital_letter_is_the_same_key_as_its_lower_case() {
        assert_eq!(
            press(&Key::Character("A")),
            press(&Key::Character("a")),
            "winit reports the shifted character and the table binds the letter"
        );
    }

    /// An input method's phrase is not a key press this program invents a meaning for.
    #[test]
    fn a_composed_phrase_turns_no_page() {
        assert_eq!(press(&Key::Character("ss")), None);
        assert_eq!(press(&Key::Character("")), None);
    }
}
