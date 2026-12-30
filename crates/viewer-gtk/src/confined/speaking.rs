//! §14.7's structure on AT-SPI from the confined window, through the bridge the in-process window
//! publishes through (ADR 5214).
//!
//! **The reading is the in-process window's, asked of the worker's answers**:
//! [`viewer_accessibility::Reading::of`] reads [`viewer_host::answering::Answering`], so the
//! questions it asks are asked of [`super::heard::Heard`], which holds what the worker answered
//! in the batch that wanted them. A screen reader is therefore told the same thing of a page
//! whichever window a person opened it in, and this side never parses the document to say it.
//!
//! **Asked when the tree can have changed, never in front of page one** (`CLAUDE.md`'s startup
//! rule): the bridge comes up after the first frame is on the screen, and the questions go out
//! with the next exchange only where the page or the viewport moved ([`Showing`]) or a command the
//! tree follows was sent ([`viewer_accessibility::republishes`]) — the in-process window's two
//! conditions.
//!
//! **A client's click waits one exchange for the worker's hit test** (ADR 0235): §12.7.5.2's
//! toggle is decided by [`viewer_host::clicked`] from `Query::FieldAt` at the click's point, which
//! only the worker can answer, so the point goes out as the batch's pointer and the click is
//! carried out when the answer about that point comes back.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use gtk4::glib;
use gtk4::prelude::*;
use viewer_accessibility::{Act, Bridge, Reading, Showing};
use viewer_core::{Command, PointerAction};
use viewer_host::trace::Topic;

use super::ConfinedWindow;

/// The bridge and what was last published through it.
#[derive(Default)]
pub(super) struct Speaking {
    /// AT-SPI's adapter, brought up after the first frame.
    bridge: Option<Bridge>,
    /// Set by the bridge's own thread when a client asked for something.
    pending: Arc<AtomicBool>,
    /// What the last reading asked for was of, and where the page area sat in the window.
    pub(super) spoken: Option<(Showing, (f32, f32))>,
    /// The window's title as the last reading gave it.
    named: String,
    /// The reading's questions are wanted with the next exchange.
    pub(super) wanted: bool,
    /// The drain of a client's requests, and the interval it runs at.
    draining: Option<(glib::SourceId, i32)>,
    /// A client's click, waiting for the worker's answer about its point.
    click: Option<(f32, f32)>,
    /// The reading last given to the bridge, which is what an assistive technology reads until the
    /// next. The answers it was built from last only until the next exchange replaces
    /// [`super::heard::Heard`], so a test that asks what was published asks this (ADR 5293).
    #[cfg(test)]
    pub(super) published: Option<Reading>,
    /// A test's stand-in for an assistive technology's arrival, which a test has no bus to make:
    /// [`ConfinedWindow::listened_to`] reads it in place of the bridge's own flag.
    #[cfg(test)]
    pub(super) listening: bool,
}

impl std::fmt::Debug for Speaking {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Speaking")
            .field("bridge", &self.bridge.is_some())
            .field("spoken", &self.spoken)
            .field("wanted", &self.wanted)
            .field("click", &self.click)
            .finish_non_exhaustive()
    }
}

impl Speaking {
    /// Whether the bridge is up, which is whether anything is published at all.
    pub(super) const fn is_up(&self) -> bool {
        self.bridge.is_some()
    }

    /// A new worker holds the document: what was published is asked for again.
    pub(super) fn forget(&mut self) {
        self.spoken = None;
        self.click = None;
    }
}

impl ConfinedWindow {
    /// Brings the bridge up once a frame is on the screen, publishes a reading the last exchange
    /// carried, and asks for one where the page or the viewport moved — the in-process window's
    /// `attend`, with the asking one exchange ahead of the publishing.
    pub(super) fn attend(&mut self, shown: bool) {
        if self.speaking.bridge.is_none() {
            if !shown {
                return;
            }
            self.bring_the_bridge_up();
        }
        let read = self.heard.has_reading();
        if read {
            self.speak();
        }
        self.finish_the_click();
        if let (Some((page, _, _)), Some((width, height, _))) = (&self.at, self.viewport) {
            let showing = Showing {
                page: *page,
                width,
                height,
                place: self.heard.place_of(*page),
                read: usize::from(self.is_all_read()),
            };
            let origin = self.origin();
            // The reading was asked for before the worker had said where the page would be, and the
            // same exchange answered both: what was just published is of this place, and of the page as
            // far as it was read then.
            if read
                && let Some((spoken, _)) = self.speaking.spoken.as_mut()
                && (spoken.page, spoken.width, spoken.height) == (*page, width, height)
            {
                spoken.place = showing.place;
                spoken.read = showing.read;
            }
            let attended = self.listened_to();
            // Nothing is gathered for nobody: the reading is several queries and a walk of every
            // element, and a page turn no assistive technology hears is not the place to pay for it
            // (ADR 8568). `spoken` stays as it was, so the first frame or drain after a client
            // arrives finds the page unspoken and speaks it.
            // A title that has changed since the last reading, the mark for unsaved changes in it, is
            // what the window is called now, and nobody has told the reader.
            let renamed = !read
                && self.speaking.spoken.is_some()
                && self.window.title().as_deref() != Some(self.speaking.named.as_str());
            if attended && (renamed || self.speaking.spoken != Some((showing, origin))) {
                self.speaking.spoken = Some((showing, origin));
                // The controls that stood before a client arrived.
                crate::controls::named_aloud(&self.placed, &viewer_host::form::fields(&self.heard));
                self.speaking.wanted = true;
                self.reask = true;
            }
        }
        self.pump_accessibility();
    }

    /// Whether the pages on the screen are read, by the worker's last answer: until they are, the tree says
    /// nothing of what is on them.
    fn is_all_read(&self) -> bool {
        self.worker
            .as_ref()
            .is_some_and(|worker| worker.reading_since.is_none())
    }

    /// [`Bridge::new`] and the two sentences the in-process window says when it comes up.
    fn bring_the_bridge_up(&mut self) {
        let pending = Arc::clone(&self.speaking.pending);
        let (wake, woken) = async_channel::bounded::<()>(1);
        self.speaking.bridge = Some(Bridge::new(move || {
            pending.store(true, Ordering::Relaxed);
            // A full channel already holds a wake the loop has not taken, and a closed one
            // belongs to a window that is gone: neither needs a second.
            let _ = wake.try_send(());
        }));
        // The drain at once rather than at the listening timer's next tick, as the in-process
        // window does (ADR 8721).
        let me = self.me.clone();
        glib::MainContext::default().spawn_local(async move {
            while woken.recv().await.is_ok() {
                let Some(this) = me.upgrade() else {
                    return;
                };
                if let Ok(mut this) = this.try_borrow_mut() {
                    this.drain();
                }
            }
        });
        // exact words: for a trace, which no window shows.
        let said = match Bridge::shortfall() {
            None => "accessibility bridge up",
            Some(_) => {
                "accessibility: no bridge on this platform — nobody can attend, so \
                 §14.7's tree is not built"
            }
        };
        self.trace.say(Topic::Access, format_args!("{said}"));
        if Bridge::wants_window_bounds() {
            self.trace.say(
                Topic::Access,
                format_args!(
                    "accessibility: this window cannot report its own position — GTK4 exposes \
                     none — so a node's extents are this window's pixels, as GTK's own widgets' \
                     are, rather than the screen's"
                ),
            );
        }
        let active = self.window.is_active();
        self.window_focused(active);
    }

    /// Tells the bridge whether this window has the keyboard (ADR 1565).
    pub(super) fn window_focused(&mut self, active: bool) {
        if let Some(bridge) = self.speaking.bridge.as_mut() {
            bridge.focused(active);
        }
    }

    /// The page area's place in the window, which a reading carries as its document's transform
    /// (ADR 1516).
    fn origin(&self) -> (f32, f32) {
        let Some((x, y)) = self
            .area
            .root()
            .and_then(|root| self.area.translate_coordinates(&root, 0.0, 0.0))
        else {
            return (0.0, 0.0);
        };
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a widget's place in its window; f32 is exact to 2^24 and no window is that \
                      large"
        )]
        (x as f32, y as f32)
    }

    /// The reading of `answers` as this window publishes it: its title, its document's name, its
    /// viewport and the page area's place in it. Asked of the worker's answers by [`Self::speak`],
    /// and of the in-process viewer by the test that holds the two equal.
    pub(super) fn reading_of(
        &self,
        answers: &dyn viewer_host::answering::Answering,
    ) -> Option<Reading> {
        let (width, height, _) = self.viewport?;
        let window = self.window.title().map_or_else(String::new, String::from);
        #[expect(
            clippy::cast_precision_loss,
            reason = "a viewport in device pixels; f32 is exact to 2^24 and no display is"
        )]
        let viewport = (width as f32, height as f32);
        Some(
            Reading::of(answers, &window, self.file.name(), viewport)
                .at(self.origin())
                .beside_the_controls(self.placed.iter().map(|placed| placed.key.1)),
        )
    }

    /// Publishes the reading gathered from the answers the last exchange carried.
    fn speak(&mut self) {
        let Some(reading) = self.reading_of(&self.heard) else {
            return;
        };
        self.trace.say(
            Topic::Access,
            format_args!(
                "accessibility: {} page(s) on screen, {} element(s), {} widget(s), {} report(s), \
                 {} unreadable code(s)",
                reading.pages_shown(),
                reading.elements(),
                reading.widgets(),
                reading.reports(),
                reading.unreadable()
            ),
        );
        if let Some(bridge) = self.speaking.bridge.as_mut() {
            bridge.speak(&reading);
        }
        self.speaking.named = self.window.title().map_or_else(String::new, String::from);
        #[cfg(test)]
        {
            self.speaking.published = Some(reading);
        }
    }

    /// Whether an assistive technology has attached, which is when a reading is first gathered
    /// (ADR 8568).
    #[cfg(not(test))]
    pub(super) fn listened_to(&self) -> bool {
        self.speaking.bridge.as_ref().is_some_and(Bridge::attended)
    }

    /// Whether the test says one has. The bridge's own flag is the session's to raise — any
    /// session whose bus says `org.a11y.Status IsEnabled` raises it — so no test reads it (ADR
    /// 9572).
    #[cfg(test)]
    pub(super) fn listened_to(&self) -> bool {
        self.speaking.listening
    }

    /// Keeps the drain armed at the interval the bridge asks for, as the in-process window does.
    fn pump_accessibility(&mut self) {
        let Some(wait) = self.speaking.bridge.as_ref().map(Bridge::wait_millis) else {
            return;
        };
        if self
            .speaking
            .draining
            .as_ref()
            .is_some_and(|(_, every)| *every == wait)
        {
            return;
        }
        if let Some((armed, _)) = self.speaking.draining.take()
            && let Some(source) = glib::MainContext::default().find_source_by_id(&armed)
        {
            source.destroy();
        }
        let me = self.me.clone();
        let every = std::time::Duration::from_millis(wait.unsigned_abs().into());
        let source = glib::timeout_add_local(every, move || {
            let Some(this) = me.upgrade() else {
                return glib::ControlFlow::Break;
            };
            if let Ok(mut this) = this.try_borrow_mut() {
                this.drain();
            }
            glib::ControlFlow::Continue
        });
        self.speaking.draining = Some((source, wait));
    }

    /// Carries out a client's requests and, where one has just arrived, asks for the page it is
    /// looking at: what the timer and the wake both do.
    fn drain(&mut self) {
        self.act();
        if self.speaking.spoken.is_none() && self.listened_to() {
            self.attend(true);
        }
        self.send_held();
    }

    /// Carries out what an assistive technology asked for, as the in-process window's `act` does:
    /// a place, sent as the commands a person's pointer or scroll would send. The match is
    /// exhaustive here as there, so a fourth [`Act`] is a compile error in every window.
    pub(super) fn act(&mut self) {
        if !self.speaking.pending.swap(false, Ordering::Relaxed) {
            return;
        }
        let Some(bridge) = self.speaking.bridge.as_mut() else {
            return;
        };
        for one in bridge.requested() {
            let Some(means) = one.means else {
                self.trace.say(
                    Topic::Access,
                    format_args!("refused: {:?} on node {:?}", one.action, one.node),
                );
                self.say(&crate::access::not_carried_out(one.action));
                continue;
            };
            match means {
                Act::Show { at } => self.show(at),
                // The worker's hit test first: the click is finished by the exchange that
                // answers `FieldAt` about its point.
                Act::Click { at } => self.clicked_by_a_client(at),
                Act::Caret { from, to } => {
                    self.dispatch(Command::Pointer {
                        at: from,
                        action: PointerAction::Pressed,
                    });
                    if to != from {
                        self.dispatch(Command::Pointer {
                            at: to,
                            action: PointerAction::Dragged,
                        });
                    }
                    self.dispatch(Command::Pointer {
                        at: to,
                        action: PointerAction::Released,
                    });
                }
            }
            self.trace
                .say(Topic::Access, format_args!("carried out {:?}", one.action));
        }
    }

    /// A client's click at `at`, in device pixels of the viewport: its point goes out as the next
    /// batch's pointer, so that the worker answers `FieldAt` there.
    pub(super) fn clicked_by_a_client(&mut self, at: (f32, f32)) {
        self.speaking.click = Some(at);
        self.pointer = Some(at);
        self.reask = true;
    }

    /// A client's click whose point the last exchange answered about: §12.7.5.2's toggle by
    /// [`viewer_host::clicked`], or the press and the release where the click turned no button — the
    /// in-process window's `click_page` and its two pointer commands, in that order.
    fn finish_the_click(&mut self) {
        let Some(at) = self.speaking.click else {
            return;
        };
        if self.heard.pointed().is_none_or(|pointed| pointed.at != at) {
            return;
        }
        self.speaking.click = None;
        let clicked = viewer_host::clicked(&self.heard, at);
        if let Some(said) = clicked.note() {
            self.trace
                .say(Topic::Access, format_args!("refused: {said}"));
            self.say(&said);
        }
        match clicked {
            viewer_host::Clicked::Toggles {
                name,
                value,
                entered,
                annotation,
            } => {
                self.trace.say(
                    Topic::Access,
                    format_args!("setting the field {} to {value}", name.shown()),
                );
                // The whole of the click: the edit does what a press and a release do (ADR 10147).
                self.dispatch(viewer_host::form::turned(
                    annotation,
                    name.qualified,
                    entered,
                    None,
                ));
                return;
            }
            viewer_host::Clicked::Aimed { name, annotation } => self.aim(&name, annotation),
            viewer_host::Clicked::ReadOnly { .. }
            | viewer_host::Clicked::Stays { .. }
            | viewer_host::Clicked::Unnamed { .. }
            | viewer_host::Clicked::Pointed { .. }
            | viewer_host::Clicked::Page => {}
        }
        self.dispatch(Command::Pointer {
            at,
            action: PointerAction::Pressed,
        });
        self.dispatch(Command::Pointer {
            at,
            action: PointerAction::Released,
        });
    }

    /// The keyboard to the control placed over `annotation`, as the in-process window's `aim`.
    fn aim(&mut self, name: &pdf_model::view::FieldName, annotation: pdf_syntax::ObjectId) {
        let Some(control) = self
            .placed
            .iter()
            .find(|placed| placed.key.1 == annotation)
            .map(|placed| placed.widget.clone())
        else {
            let said = format!("the field {} has no control placed over it", name.shown());
            self.trace
                .say(Topic::Access, format_args!("refused: {said}"));
            self.say(&said);
            return;
        };
        self.trace.say(
            Topic::Access,
            format_args!("the keyboard goes to the field {}", name.shown()),
        );
        glib::idle_add_local_once(move || crate::controls::give_the_keyboard(&control));
    }

    /// AT-SPI's `Component.ScrollTo`: the smallest scroll that brings `at` into the viewport.
    fn show(&mut self, at: [f32; 4]) {
        let Some((width, height, _)) = self.viewport else {
            return;
        };
        #[expect(
            clippy::cast_precision_loss,
            reason = "a viewport in device pixels; f32 is exact to 2^24 and no display is"
        )]
        let viewport = (width.max(1) as f32, height.max(1) as f32);
        let dx = crate::access::delta(at[0], at[2], viewport.0);
        let dy = crate::access::delta(at[1], at[3], viewport.1);
        if dx == 0.0 && dy == 0.0 {
            return;
        }
        self.dispatch(Command::Scroll { dx, dy });
    }
}
