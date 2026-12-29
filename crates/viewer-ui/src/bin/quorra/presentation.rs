//! §12.4.4's presentation: the window, the clock this host drives, and the transition it draws.
//!
//! `viewer-core` has no clock by rule 3, so what the core supplies is the *shape* of a transition
//! frame; when to draw it, and out of which two pages, is a wall-clock question and therefore a
//! host's. Since ADR 0316 the core does keep the presentation **mode**, because §12.4.4.2
//! conditions a state machine on it.
//!
//! **And since ADR 0470 there is a window.** Table 29's `/PageMode /FullScreen` is "\[f]ull-screen
//! mode, with no menu bar, window controls, or any other window visible", §12.2's three hide flags
//! are the same subject in the smaller, and `/NonFullScreenPageMode` is the way back out —
//! `viewer_host::Presenting` is all four sentences, shared with the other two hosts, and what is
//! this host's is `winit`'s `set_fullscreen` and which key asks for it.

use std::sync::Arc;

use pdf_render::{Point, Rect, TargetSpec, Transform};
use viewer_core::{Answer, Command, PresentationMode, Query, RenderRequest};

use crate::app::App;
use crate::trace::Topic;

/// §12.4.4's presentation, while this window is driving one.
///
/// **The existence of this value is what "presentation mode" means here**, which is ADR 0135's
/// answer rather than this round's: `viewer-core` has no clock and no mode, so "is a presentation
/// running" is answered by whether a host is ticking. `p` starts and stops it.
///
/// **What a tick means and how long a transition has left are [`viewer_host::Clock`]'s** since
/// the two native hosts were given a clock of their own: the four questions §12.4.4.1 asks —
/// how often to look at a wall clock, what a tick carries, whether the clock runs during a
/// transition, and when Table 164's `/D` has run out — have the same answer in all three hosts
/// and a different spelling in each event loop. What is left here is winit's.
pub(crate) struct Presentation {
    /// §12.4.4.1's clock, shared with `viewer-gtk` and `viewer-qt`.
    pub(crate) clock: viewer_host::Clock,
    /// When the next tick is due, which is what the event loop waits until.
    pub(crate) wake: std::time::Instant,
    /// The transition in flight and its two pages, for the one frame its clock does not draw.
    pub(crate) end: Option<End>,
}

/// What the frame at a transition's progress 1 is drawn from: Table 164's style and its two pages.
///
/// **[`viewer_host::Clock::frame`] ends a transition by drawing nothing**, so a window that showed
/// only what the clock drew would leave the last frame it happened to draw — a fraction short of
/// the end, a sliver of the page being left still on the screen — up until the page's own frame
/// landed. The end state is the page arriving, placed where it is about to be drawn, and this
/// window draws it once as the transition's last frame (ADR 1853). Kept beside the clock rather
/// than in it because the other two windows draw a transition frame on the toolkit thread and put
/// the page up in the same turn, so a frame left over is a quorra question.
pub(crate) struct End {
    /// The transition, whose frame at progress 1 decides what the end looks like.
    transition: pdf_model::navigation::Transition,
    /// The two pages, the same pictures the clock draws its frames from.
    faces: viewer_core::transition::Faces,
}

impl End {
    /// The transition's own frame at progress 1, which `viewer_core::transition` draws as the
    /// arriving page alone, where it was rasterised.
    fn draw(&self, viewport: Rect) -> Option<pdf_render::DisplayList> {
        let shaped = viewer_core::transition::frame(&self.transition, viewport, 1.0)?;
        match shaped.draw(viewport, &self.faces) {
            Ok(list) => Some(list),
            Err(problem) => {
                viewer_host::tell!("note: transition: its last frame would not draw: {problem}");
                None
            }
        }
    }
}

/// The far corner of a window, as a point in its own device pixels.
#[expect(
    clippy::cast_precision_loss,
    reason = "window dimensions are far below f32's exact integer range"
)]
fn whole(width: u32, height: u32) -> Point {
    Point::new(width as f32, height as f32)
}

/// A card a document raised, waiting its turn or about to go up.
///
/// Table 29's `FullScreen` is "\[f\]ull-screen mode, with no menu bar, window controls, or any
/// other window visible", and this window already reads its own panel, find bar and About card as
/// that other window ([`App::apply_chrome`]); a question card drawn over the slide is one too, so
/// the three cards wait in the queue the toolkit windows' dialogues wait in (ADRs 2329, 9741).
pub(crate) type Card = viewer_host::question_queue::Held<crate::app::Pending>;

impl App {
    /// Puts `card` up, or holds it and says that it waits: for the presentation to end, or for the
    /// answer to the card that is up — this window draws one, whose yes is for the words on it.
    pub(crate) fn ask_or_hold(&mut self, card: Card) {
        let standing = self.a_card_is_up();
        let waits = self
            .held
            .raise(card, self.presenting.full_screen(), |_| standing);
        if let Some(waits) = waits {
            viewer_host::tell!("note: {waits}");
        }
        self.put_up_what_was_held();
    }

    /// Whether the question card or the password card is up. One answer for every kind, because
    /// both are drawn in the middle of the window and take the keyboard whole.
    const fn a_card_is_up(&self) -> bool {
        self.asked.is_some() || self.password.shown
    }

    /// Follows `event`: where a file has gone from its tab, the questions it raised go with it —
    /// those that wait, the card that is up and the ones answered whose answer waits for a print to
    /// end — and are said withdrawn; what is on the wire for it is imported into no other file (ADRs
    /// 9837, 9930).
    pub(crate) fn follow_the_files(
        &mut self,
        event: &viewer_core::Event,
        queue: &mut std::collections::VecDeque<Command>,
    ) {
        let Some(document) = self.files.follow(event) else {
            return;
        };
        self.submitter.file_gone(document);
        if matches!(event, viewer_core::Event::Opened { .. }) {
            use viewer_host::kept_edits;
            // What waited behind a page's read was given for the file that stood here (ADR 9993).
            let waited = kept_edits::take_what_waits_for_the_last_file(queue, document);
            if let Some(said) = kept_edits::not_done(&waited, kept_edits::ANOTHER_OPENED) {
                viewer_host::tell!("note: {said}");
            }
        }
        let waiting = self.held.withdraw(|card| match card {
            Card::Question { about, .. } => about.goes_with(document, event),
            Card::Script { document: asks, .. } => *asks == document,
            // About a file that has not opened, so no file that has gone raised it.
            Card::Password { .. } => false,
        });
        let up = self
            .asked
            .take_if(|about| about.goes_with(document, event))
            .is_some();
        if up {
            self.script_wait = None;
            self.question.answered();
            self.redraw();
        }
        let kept = self.answered_during_the_print.len();
        self.answered_during_the_print
            .retain(|(about, _)| !about.goes_with(document, event));
        let answered = kept.saturating_sub(self.answered_during_the_print.len());
        let withdrawn = waiting
            .saturating_add(usize::from(up))
            .saturating_add(answered);
        if withdrawn > 0 {
            viewer_host::tell!("note: {}", viewer_host::asker::withdrawn(withdrawn));
        }
    }

    /// Puts up what was held, in the order it was raised, once the window is out of full screen:
    /// one card at a time, the next after the one up is answered.
    ///
    /// Run from every turn of the event loop rather than from each way out of full screen —
    /// Escape, `p`, a tab whose document is not presenting — and from each answer, because one
    /// place cannot miss a way that is added later.
    pub(crate) fn put_up_what_was_held(&mut self) {
        loop {
            let standing = self.a_card_is_up();
            let Some(card) = self
                .held
                .take_next(self.presenting.full_screen(), |_| standing)
            else {
                return;
            };
            match card {
                Card::Question { about, words } => self.show_the_question(about, &words),
                Card::Script {
                    document,
                    question,
                    number,
                } => self.show_script_question(document, question, number),
                Card::Password { document } => self.ask_again(document),
            }
        }
    }

    /// Enters or leaves §12.4.4's presentation: the window, the clock, and the mode the core keeps.
    ///
    /// **Three things, on ADR 0316's amendment of ADR 0135.** Whether something is driving the
    /// clock does not answer "is a presentation running", because §12.4.4.2 conditions a state
    /// machine on the mode itself: NOTE 3 respects the navigation nodes "only when in presentation
    /// mode", and a person stepping through a slide show by hand drives no clock at all. So the key
    /// sends `Command::Present` as well, and what the core does with it is the nodes, the groups
    /// NOTE 2 asks to be saved, and the `/Trans` of a page turned to by hand.
    ///
    /// **And the third is the window** (ADR 0470). This doc comment used to say full screen was
    /// "deliberately still not part of it" because "§12.4.4.1 … says nothing about a window", and
    /// that was true of §12.4.4 and false of the standard: Table 29 names `FullScreen` — "with no
    /// menu bar, window controls, or any other window visible" — and §12.2 states both the
    /// smaller flags and the page mode to come back to. That the two acts are *one* key is this
    /// program's documented choice, argued in [`viewer_host::presentation`].
    pub(crate) fn present_or_stop(&mut self) {
        if self.presenting.toggle() {
            self.begin_presentation();
        } else {
            self.leave_full_screen();
        }
    }

    /// Starts the presentation the window is already in full screen for.
    ///
    /// Separate from [`App::present_or_stop`] because a document may ask for it: Table 29's
    /// `/PageMode /FullScreen` is a statement about how the document opens, so this runs with no
    /// key pressed and with [`viewer_host::Presenting`] already saying full screen.
    pub(crate) fn begin_presentation(&mut self) {
        if self.presentation.is_some() {
            return;
        }
        self.start_the_clock();
        self.dispatch(Command::Present(PresentationMode::On));
        self.apply_chrome();
    }

    /// The presentation's own state, begun now, and the sentence that says so.
    fn start_the_clock(&mut self) {
        let now = std::time::Instant::now();
        self.presentation = Some(Presentation {
            clock: viewer_host::Clock::started(now),
            wake: now,
            end: None,
        });
        viewer_host::tell!(
            "presentation: this is shown on the whole screen. Pages turn by themselves where the \
             document says so, the arrow keys show the steps of a page before they turn it, and \
             Escape comes back."
        );
    }

    /// Puts the window under the presentation of the document now in front, after a tab change
    /// that is not a document opened behind (which takes the front only to give it back and keeps
    /// the front's clock, ADR 1303).
    ///
    /// The clock, the face and the armed transition of the document left go with it: the document
    /// left is not displayed, so its slide's time stops (§12.4.4.1), and a transition from its
    /// page would be a picture of a page nobody is reading any more. The arriving document's own
    /// [`viewer_host::Presenting`] then decides — a fresh clock where it is full screen, the core
    /// told the mode either way, and the chrome it may show (ADRs 2200, 2300 §3; the other three
    /// windows do the same through `viewer_host::PresentationPump`).
    pub(crate) fn bring_the_presentation_forward(&mut self) {
        let mode = self.the_presentation_in_front();
        self.dispatch(mode);
        self.apply_chrome();
    }

    /// [`Self::bring_the_presentation_forward`]'s own half, and the command that tells the core, for a pump
    /// that has the document's `Command::Focus` still to carry out.
    pub(crate) fn the_presentation_in_front(&mut self) -> Command {
        self.presentation = None;
        self.effect = None;
        self.arming = None;
        self.presented = None;
        if self.presenting.full_screen() {
            self.start_the_clock();
            Command::Present(PresentationMode::On)
        } else {
            Command::Present(PresentationMode::Off)
        }
    }

    /// Leaves full screen and §12.4.4's mode with it, putting back what §12.2 says to.
    ///
    /// Answers whether there was a presentation to leave, because Escape is bound to several
    /// things in this window and the one that took the key has to say so.
    pub(crate) fn leave_full_screen(&mut self) -> bool {
        if !self.presenting.leave() && self.presentation.is_none() {
            return false;
        }
        self.presentation = None;
        self.dispatch(Command::Present(PresentationMode::Off));
        // §12.2: "[t]he document's page mode, specifying how to display the document on exiting
        // full-screen mode". `None` is Table 147's own condition unmet — the catalog did not ask
        // to open full screen — and then what goes back is what the reader had, which is a choice
        // rather than a reading (ADR 0470).
        if let Some(mode) = self.presenting.on_exit() {
            viewer_host::tell!(
                "presentation: stopped — this is shown in its window again, in the way the \
                 document asks for (ISO 32000-2 §12.2's /NonFullScreenPageMode: {mode:?})"
            );
            self.show_page_mode(mode);
        } else {
            viewer_host::tell!("presentation: stopped — no clock is being driven");
        }
        self.apply_chrome();
        true
    }

    /// Puts the window in the state [`viewer_host::Presenting`] says the document asked for.
    ///
    /// Three of [`viewer_host::Chrome`]'s four fields have nothing to hide in this host and one
    /// has three: winit draws no menu bar, no tool bar and no scroll bars, so what Table 29's "any
    /// other window visible" reaches here is the sidebar, the find bar and the About card. The
    /// three it cannot obey are said out loud once by [`App::report_unobeyable_chrome`] rather
    /// than dropped, which is trap 5 in an interface.
    pub(crate) fn apply_chrome(&mut self) {
        let chrome = self.presenting.chrome();
        if let Some(state) = self.state.as_ref() {
            state.window.set_fullscreen(
                self.presenting
                    .full_screen()
                    .then_some(winit::window::Fullscreen::Borderless(None)),
            );
        }
        if !chrome.other_windows {
            self.panel.shown = false;
            self.about.shown = false;
            if self.opener.shown {
                self.opener.toggle();
            }
            self.close_filing();
            self.close_the_find_bar();
        }
        // The page's viewport is the window less the panel, so a panel that appeared or went is a
        // resize as far as the core is concerned — and this also redraws.
        self.resize_page();
    }

    /// Says which of §12.2's flags this window has no chrome to obey.
    ///
    /// Once, when the document opens, and only for what it actually asked for: a document that
    /// says nothing gets no line. Table 147's three are a tool bar, a menu bar and the window's
    /// own scroll bars and navigation controls, and this window draws none of the three — its
    /// panel, find bar and cards are Table 29's "other window", and its restriction levels are a
    /// card a key opens rather than a menu bar. That is a fact about this window rather than a
    /// reading, and it is not what the other two windows do: they hide their tool bars, status line
    /// and command menus, and keep the menu holding the reader's restriction levels (ADR 6189).
    pub(crate) fn report_unobeyable_chrome(&self) {
        let Answer::Preferences(preferences) = self.viewer.query(Query::Preferences) else {
            return;
        };
        let asked: Vec<&str> = [
            (preferences.hide_toolbar, "the row of tools"),
            (preferences.hide_menubar, "the menus"),
            (preferences.hide_window_ui, "the window's other controls"),
        ]
        .into_iter()
        .filter_map(|(stated, name)| stated.then_some(name))
        .collect();
        if !asked.is_empty() {
            viewer_host::tell!(
                "note: this document asks to hide {}, and this window has none of them to hide \
                 (ISO 32000-2 §12.2)",
                asked.join(", ")
            );
        }
    }

    /// Obeys Table 147's `/FitWindow` and `/CenterWindow` at a frame of a document opened in
    /// front, while [`viewer_host::Presenting::place`] says they are owed.
    ///
    /// The size is [`viewer_host::fitted`]'s — the panel kept, the page's viewport made the size of
    /// the page it shows — and a window that does not fit yet is asked to, and the next frame
    /// measures again. A window that fits is centred with [`viewer_host::centred`] over the
    /// monitor it is on, frame included, and nothing more is owed. Both are requests to the
    /// platform: a window manager may refuse either, and a Wayland compositor gives no client its
    /// position at all, which winit then ignores without an error.
    pub(crate) fn place_the_window(&mut self) {
        let page = match self.viewer.query(Query::View) {
            Answer::View(viewing) => viewing.page,
            _ => 0,
        };
        let Some(placing) = self.presenting.place(page) else {
            return;
        };
        let Some((width, height, _)) = self.window() else {
            return;
        };
        let (inset, row) = (self.inset(), self.room.row());
        let drawn = match self.viewer.query(Query::PageGeometry(page)) {
            Answer::Geometry(geometry) => Some((geometry.width, geometry.height)),
            _ => None,
        };
        let Some(state) = self.state.as_ref() else {
            return;
        };
        let monitor = state.window.current_monitor();
        let inner = (f64::from(width), f64::from(height));
        if placing.fit
            && let Some((page_wide, page_tall)) = drawn
        {
            let wanted = viewer_host::fitted(
                inner,
                (
                    f64::from(width.saturating_sub(inset)),
                    f64::from(height.saturating_sub(row)),
                ),
                (f64::from(page_wide), f64::from(page_tall)),
                monitor.as_ref().map(|monitor| {
                    let size = monitor.size();
                    (f64::from(size.width), f64::from(size.height))
                }),
            );
            if (wanted.0 - inner.0).abs() > 1.0 || (wanted.1 - inner.1).abs() > 1.0 {
                // The size a document asks for is not one the person gave the window (ADR 11240).
                let asked = winit::dpi::PhysicalSize::new(wanted.0, wanted.1)
                    .to_logical::<u32>(state.window.scale_factor());
                self.keeper.sized((asked.width, asked.height));
                let _unchanged_now = state
                    .window
                    .request_inner_size(winit::dpi::PhysicalSize::new(wanted.0, wanted.1));
                return;
            }
        }
        self.presenting.placed();
        if !placing.centre {
            return;
        }
        if !positions(&state.window) {
            viewer_host::tell!("note: {}", viewer_host::native_window::NOT_CENTRED);
            self.uncentred = true;
            self.retitle();
            return;
        }
        let Some(monitor) = monitor else {
            viewer_host::tell!(
                "note: this document asks for its window in the centre of the screen (§12.2's \
                 /CenterWindow), and this window cannot tell which screen it is on"
            );
            return;
        };
        let outer = state.window.outer_size();
        let (at, size) = (monitor.position(), monitor.size());
        let (x, y) = viewer_host::centred(
            (f64::from(outer.width), f64::from(outer.height)),
            (
                f64::from(at.x),
                f64::from(at.y),
                f64::from(size.width),
                f64::from(size.height),
            ),
        );
        state
            .window
            .set_outer_position(winit::dpi::PhysicalPosition::new(x, y));
    }

    /// Tells the core how long the page has been up, where a presentation is running.
    ///
    /// The arithmetic — including the rule that the clock is *held* while a transition is being
    /// drawn, which is §12.4.4.1's EXAMPLE rather than a convenience — is
    /// [`viewer_host::Clock::tick`]'s, shared with the other two hosts. What is this host's is
    /// when the loop comes round to ask.
    pub(crate) fn drive_the_clock(&mut self) {
        // A page in a window nobody can see is not displayed (§12.4.4.1), so the time it is hidden
        // is not told to the core (ADR 2300).
        if self.hidden {
            return;
        }
        let now = std::time::Instant::now();
        let Some(millis) = self
            .presentation
            .as_mut()
            .and_then(|presentation| presentation.clock.tick(now))
        else {
            return;
        };
        self.dispatch(Command::Tick { millis });
    }

    /// Whether nobody can see the window: winit said it is occluded, or the platform states it
    /// minimised — X11's `_NET_WM_STATE_HIDDEN`, Windows' iconic state, macOS's miniaturised one.
    /// Wayland states neither to a client, so `is_minimized` is `None` there and only an occlusion
    /// parks.
    ///
    /// **Read, not told, for the minimised half**: winit raises no event when a window manager
    /// iconifies a window under X11 — an unmap brings no `VisibilityNotify`, which is the one
    /// source of `Occluded` there — so the presentation asks at each of its own wakes. It costs one
    /// property read of the X server per [`viewer_host::Clock::RESTING`], and only while a
    /// presentation runs; a window reading a document never asks.
    pub(crate) fn window_hidden(&self) -> bool {
        self.occluded
            || self
                .state
                .as_ref()
                .is_some_and(|state| state.window.is_minimized() == Some(true))
    }

    /// winit's word that the window is hidden from view entirely, or is back.
    pub(crate) fn occlusion(&mut self, occluded: bool) {
        self.occluded = occluded;
        self.window_shown(!self.window_hidden());
    }

    /// The window was hidden or shown again: parks §12.4.4.1's clock, or counts from now again,
    /// in `viewer_host::PresentationPump::window_shown`'s words for the other windows (ADR 2300).
    ///
    /// `Clock::resume` both ways, so the time hidden is never told to the core and a transition
    /// in flight ends on its page — Table 164 states a visual effect, and no frame of it was seen.
    /// The end frame [`End`] holds goes with it, so the window shows the page and not a picture of
    /// the transition's last moment. A document's script timers keep running: while the clock is
    /// parked it tells the core nothing, so `script_timers` carries the time (ADR 1702).
    pub(crate) fn window_shown(&mut self, shown: bool) {
        if self.hidden != shown {
            return;
        }
        self.hidden = !shown;
        let now = std::time::Instant::now();
        let mut held = false;
        for playing in [self.presentation.as_mut(), self.effect.as_mut()]
            .into_iter()
            .flatten()
        {
            playing.clock.resume(now);
            playing.end = None;
            held = true;
        }
        let (window, clock) = if shown {
            ("shown", "turns again")
        } else {
            ("hidden", "is parked")
        };
        // exact words: for a trace, which no window shows.
        let held = if held {
            "§12.4.4.1's clock"
        } else {
            "no clock, and nothing"
        };
        self.trace.say(
            Topic::Frames,
            format_args!("PRESENTATION the window is {window}: {held} {clock}"),
        );
        if shown {
            self.redraw();
        }
    }

    /// Takes `transition` to be drawn as soon as there is a page to draw it to, or says why this
    /// program will not draw it at all.
    ///
    /// Two rasters are taken per transition and none per frame: the page being left, as it was
    /// last presented, and the page arriving, at the same size. Both are drawn by
    /// `viewer_host::face`'s CPU rasteriser — the one this host can ask for *pixels* rather than
    /// for a present — and each crosses to the graphics device once, because [`pdf_render::Image`]
    /// holds its samples behind an `Arc` and raster's caches are keyed by that pointer.
    ///
    /// The cost is therefore two page renders at the start of a transition and two image draws
    /// per frame after it, which is the trade this host makes deliberately: a transition frame
    /// that re-rasterised both pages would pay a page's interpretation sixty times a second.
    pub(crate) fn arm_transition(&mut self, transition: pdf_model::navigation::Transition) {
        let Some((width, height, _)) = self.window() else {
            return;
        };
        let viewport = Rect::from_corners(Point::new(0.0, 0.0), whole(width, height));
        if !viewer_host::Clock::shapes(&transition, viewport) {
            // The core has already said *why* through `Event::Reported`; a second sentence here
            // would say it twice.
            return;
        }
        // **Armed rather than begun, and the ordering is the reason.** `Viewer::handle` settles
        // *after* the command that turned the page, so the events arrive as page change,
        // transition, render request — and the arriving page's display list is in the last of
        // the three. A transition begun here would have rasterised the page being left twice
        // and animated it against itself, which is what the window showed before this was found.
        // §12.4.4.1's transition is one *to* a page, so waiting for that page's own request is
        // the clause's own order as well as this host's.
        //
        // §12.6.4.15 states no mode — a processor "shall render the state of the page viewing
        // area as it exists after completion of the previous action and display it using a
        // transition specified in the action dictionary" — so a window that is not presenting
        // gets a clock for the one effect, and drops it when it runs out (ADR 1216).
        if self.presentation.is_none() && self.effect.is_none() {
            let now = std::time::Instant::now();
            self.effect = Some(Presentation {
                clock: viewer_host::Clock::for_one_transition(now),
                wake: now,
                end: None,
            });
        }
        self.arming = Some(transition);
    }

    /// Draws the armed transition between the page last presented and the one just asked for.
    ///
    /// Two rasters are taken here and none per frame: see [`App::arm_transition`] for why this
    /// is not the moment the event arrived.
    pub(crate) fn begin_transition(
        &mut self,
        request: &RenderRequest,
        transition: pdf_model::navigation::Transition,
    ) {
        let began = std::time::Instant::now();
        let Some((width, height, _)) = self.window() else {
            return;
        };
        let Some((list, target)) = self.presented.clone() else {
            return;
        };
        let origin = match self.viewer.query(Query::PageGeometry(request.page)) {
            Answer::Geometry(geometry) => geometry.origin,
            _ => (0.0, 0.0),
        };
        let edge = self.corner();
        // The same composition `present` makes, because the page arriving has to be drawn where
        // it is about to be presented — otherwise the last frame of the transition would move.
        // `viewer_host::face_target` is that composition, shared with the two native hosts so
        // that three windows cannot disagree about where a transition leaves the page.
        let arriving = viewer_host::face_target(
            request.target,
            (origin.0 + edge.0, origin.1 + edge.1),
            (width, height),
        );
        let (Some(outgoing), Some(incoming)) = (
            viewer_host::face(&list, target),
            viewer_host::face(&request.list, arriving),
        ) else {
            viewer_host::tell!(
                "note: transition: {:?} was named but the pages behind it would not rasterise, \
                 so the page is shown at once",
                transition.style
            );
            return;
        };
        // The cost of starting one, which is where all of a transition's page work is: a frame
        // after this draws two images and interprets nothing.
        self.trace.say(
            Topic::Frames,
            format_args!(
                "TRANSITION {:?} over {} s: two {width}x{height} pages rasterised in {:?}",
                transition.style,
                transition.duration,
                began.elapsed()
            ),
        );
        if let Some(playing) = self.presentation.as_mut().or(self.effect.as_mut()) {
            // Two clones of an `Arc` each, so the end frame draws the same pictures (`End`).
            playing.end = Some(End {
                faces: viewer_core::transition::Faces::new(
                    &transition,
                    outgoing.clone(),
                    incoming.clone(),
                ),
                transition: transition.clone(),
            });
            playing
                .clock
                .begin(transition, outgoing, incoming, std::time::Instant::now());
        }
        self.redraw();
    }

    /// The frame of a transition in flight, or `None` when there is nothing being drawn.
    ///
    /// Table 164's `/D` decides when there is nothing left to draw, and so does the clock that
    /// restarts on the arriving page when there is not — both inside [`viewer_host::Clock`],
    /// which is where the other two hosts read the same two rules. **The tick that finds `/D` run
    /// out draws the frame at progress 1** ([`End`]), once, so the last picture of a transition is
    /// the page it moves to and the frame after it is that page's own.
    fn transition_frame(&mut self, width: u32, height: u32) -> Option<pdf_render::DisplayList> {
        let viewport = Rect::from_corners(Point::new(0.0, 0.0), whole(width, height));
        let now = std::time::Instant::now();
        let playing = self.presentation.as_mut().or(self.effect.as_mut())?;
        let shaped = playing.clock.frame(viewport, now);
        if !playing.clock.animating() {
            // Whatever ended it — `/D`, or a frame that would not build — the end is drawn at most
            // once, and only where `/D` ran out.
            let end = playing.end.take();
            if matches!(shaped, Ok(None)) {
                return end.and_then(|end| end.draw(viewport));
            }
        }
        match shaped {
            Ok(list) => list,
            Err(problem) => {
                // Not reachable from a frame — the largest one adds four clips — and said rather
                // than swallowed for the reason every refusal in this tree is.
                viewer_host::tell!("note: transition: this frame would not draw: {problem}");
                None
            }
        }
    }

    /// What this frame draws: a transition's own picture, or the page itself.
    ///
    /// A transition frame is already in the window's pixels — it is two page rasters placed by
    /// [`viewer_core::transition`] — so it draws at the identity transform where a page draws
    /// through its own placement.
    /// **The frame is handed over in an `Arc` because that is the identity the presenter reuses
    /// a scene by** (ADR 0351): `render_raster::PresentFrame::pages` pins what it is given, so a
    /// display list drawn once and dropped cannot have its address recycled under the entry
    /// keyed on it. A transition frame is a fresh list on every frame of the animation, so each
    /// one is a fresh `Arc` and each one rebuilds — which is what a moving picture is.
    pub(crate) fn frame_to_draw(
        &mut self,
        list: &Arc<pdf_render::DisplayList>,
        target: TargetSpec,
        width: u32,
        height: u32,
    ) -> (Option<Arc<pdf_render::DisplayList>>, TargetSpec) {
        if let Some(frame) = self.transition_frame(width, height) {
            return (
                Some(Arc::new(frame)),
                TargetSpec {
                    width,
                    height,
                    transform: Transform::IDENTITY,
                },
            );
        }
        // What the screen is about to show, kept so that the next transition has a page to move
        // *from*. Only the page itself: a transition frame is already a picture of two of them.
        // The **first** page of Table 29's arrangement, because §12.4.4's presentation mode shows
        // one page at a time and a transition is a picture between two of those.
        self.presented = Some((Arc::clone(list), target));
        (None, target)
    }
}

/// Whether this platform lets a client place its own window: not a Wayland compositor, which
/// gives no client its position, and where winit ignores `set_outer_position` without a word.
fn positions(window: &winit::window::Window) -> bool {
    use winit::raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
    !window
        .window_handle()
        .is_ok_and(|handle| matches!(handle.as_raw(), RawWindowHandle::Wayland(_)))
}
