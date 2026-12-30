//! ISO 32000-2 §14.7's structure on AT-SPI, from a GTK window.
//!
//! # Why this is AccessKit and not ATK
//!
//! GTK4 has an accessibility layer of its own, and a screen reader on this desktop talks to
//! AT-SPI either way — so the question this module answers is not *whether* to reach AT-SPI but
//! *through what*. It goes through [`viewer_accessibility`], the same crate `viewer-ui` drives,
//! for a reason that is about the standard rather than about the toolkit: §14.7.3's role map is a
//! `shall` on this reader, §14.8.4's forty-one types are then mapped onto a platform vocabulary,
//! and doing that mapping once is what makes three windows say the same thing about one document.
//! Publishing through `GtkAccessible` would map §14.8.4 onto `GtkAccessibleRole` and let GTK map
//! *that* onto AT-SPI — a second vocabulary in the middle that can only lose — and it would be a
//! second implementation beside the one `tools/state.sh accessibility` ratchets. ADR 0623 has the
//! argument, the alternative that was tried, and the cost this choice carries.
//!
//! # What GTK cannot do, said rather than left silent
//!
//! **This window cannot say where it is on the screen.** AT-SPI reports a node's extents in screen
//! coordinates and this program's are the viewport's, so an adapter needs the window's own origin
//! to add — which winit gives `viewer-ui` and Qt gives `viewer-qt`. GTK4 exposes it nowhere:
//! neither `GtkWindow`, nor `GdkSurface`, nor `GdkToplevel` has a position, and `gtk4-sys` has no
//! symbol for one either, which is a deliberate consequence of Wayland having no such concept. So
//! [`viewer_accessibility::Bridge::placed`] is never called here and a client reading
//! `Component.GetExtents` is told where an element is *in this window*. It is reported by name at
//! the moment the bridge comes up, because a coordinate system that is silently the wrong one is
//! worse than one a person is told about (trap 5).
//!
//! # Why a client's request is drained by a timer
//!
//! `accesskit_unix` calls back from its own D-Bus thread, and nothing in `gtk4-rs` carries a
//! `Weak<RefCell<Host>>` across a thread — the `Send` half of the toolkit's main loop takes a
//! `Send` closure, and this host is not `Send` by construction (ADR 0244). So the wake sets a flag
//! and a `glib::timeout_add_local` drains it, armed **only once an assistive technology has
//! attached** ([`viewer_accessibility::Bridge::attended`]). A window nobody is listening to arms
//! no source at all, which is the same discipline §12.4.4.1's clock keeps one module over.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use gtk4::glib;
use viewer_accessibility::{Act, Bridge, Reading, Showing};
use viewer_core::{Command, PointerAction};
use viewer_host::native_window::NativeWindow;
use viewer_host::trace::Topic;

use crate::host::{Host, with};

impl Host {
    /// Brings the bridge up after the first frame, and keeps it in step with the page.
    ///
    /// **Called from the end of [`Host::refresh`] and never before one**, which is
    /// `CLAUDE.md`'s startup rule made concrete: [`Bridge::new`] spawns a thread that connects to
    /// the session bus, and page one may not wait behind a D-Bus round trip for a screen reader
    /// that is probably not there. After that it costs one [`Showing`] comparison per frame,
    /// and while somebody is attending a reading of the page for each frame that shows it somewhere
    /// else.
    pub(crate) fn attend(&mut self) {
        if self.accessibility.is_none() {
            let pending = Arc::clone(&self.access_pending);
            let (wake, woken) = async_channel::bounded::<()>(1);
            self.accessibility = Some(Bridge::new(move || {
                pending.store(true, Ordering::Relaxed);
                // A full channel already holds a wake the loop has not taken, and a closed one
                // belongs to a window that is gone: neither needs a second.
                let _ = wake.try_send(());
            }));
            // **The drain at once, not at the listening timer's next tick** (ADR 8721): a client's
            // arrival and each of its requests wake this future on the main loop, which drains as
            // the timer does. It awaits and costs nothing while nobody is there, and ends with the
            // bridge, whose closure holds the only sender.
            let me = self.me();
            glib::MainContext::default().spawn_local(async move {
                while woken.recv().await.is_ok() {
                    with(&me, |host| {
                        host.act();
                        host.attend();
                    });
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
            self.state.trace.say(Topic::Access, format_args!("{said}"));
            // The half of AT-SPI's geometry this toolkit has no answer for. Said once, at the
            // moment the claim starts being made, rather than per page.
            if Bridge::wants_window_bounds() {
                self.state.trace.say(
                    Topic::Access,
                    format_args!(
                        "accessibility: this window cannot report its own position — GTK4 \
                         exposes none — so a node's extents are this window's pixels, as GTK's \
                         own widgets' are, rather than the screen's"
                    ),
                );
            }
            // Whether the window has the keyboard, which GTK has known since the window was shown
            // and the bridge was not there to be told (ADR 1565).
            let active = self.window_active();
            self.window_focused(active);
        }
        let (width, height) = self.state.viewport;
        let Some(showing) = Showing::of(&self.state.viewer, width, height) else {
            return;
        };
        let origin = self.viewport_origin();
        let attended = self.accessibility.as_ref().is_some_and(Bridge::attended);
        // Nothing is gathered for nobody: the reading is several queries and a walk of every
        // element, and a page turn no assistive technology hears is not the place to pay for it
        // (ADR 8568). `spoken` stays as it was, so the first frame or drain after a client
        // arrives finds the page unspoken and speaks it.
        if self.spoken == Some((showing, origin)) || !attended {
            self.pump_accessibility();
            return;
        }
        self.spoken = Some((showing, origin));
        self.name_the_controls(&viewer_host::form::fields(&self.state.viewer));
        self.speak(origin);
        self.pump_accessibility();
    }

    /// Tells the bridge whether this window has the keyboard, which is what a screen reader follows
    /// between applications (ADR 1565).
    ///
    /// Called from `GtkWindow:is-active` and once when the bridge comes up; before then there is
    /// nobody to tell, and the bridge asks GTK for the state it missed.
    pub(crate) fn window_focused(&mut self, active: bool) {
        if let Some(bridge) = self.accessibility.as_mut() {
            bridge.focused(active);
            self.state.trace.say(
                Topic::Access,
                format_args!(
                    "accessibility: the window is {}",
                    if active { "active" } else { "inactive" }
                ),
            );
        }
    }

    /// Hands §14.7's structure for every page on the screen to AT-SPI.
    ///
    /// The four things only a host knows — what the window is called, how large the viewport is,
    /// where it sits in the window, and what the document is called — and nothing else: what to ask the viewer, and in what
    /// order, is [`Reading`]'s, shared with the other two windows so that a screen reader is told
    /// the same thing whichever of them a person opened the file in.
    fn speak(&mut self, origin: (f32, f32)) {
        let document = self.named();
        let window = format!("{document} — {}", self.caption());
        #[expect(
            clippy::cast_precision_loss,
            reason = "a viewport in device pixels; f32 is exact to 2^24 and no display is"
        )]
        let viewport = (self.state.viewport.0 as f32, self.state.viewport.1 as f32);
        let reading = Reading::of(&self.state.viewer, &window, &document, viewport)
            .at(origin)
            .beside_the_controls(self.controlled());
        self.state.trace.say(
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
        if let Some(bridge) = self.accessibility.as_mut() {
            bridge.speak(&reading);
        }
    }

    /// Keeps the drain armed at whatever interval the bridge asks for.
    ///
    /// **`Host::pump_presentation`'s shape one clause family over, and Qt's `pumpAccessibility` is
    /// the same three lines** — which is the point: the interval is a decision and it is
    /// [`Bridge::wait_millis`]'s, so the two native hosts wake at the same rate for the same
    /// reason and only the toolkit call differs. Re-armed rather than repeating, because the
    /// interval changes exactly once in a window's life: when a client attaches.
    fn pump_accessibility(&mut self) {
        let wait = match self.accessibility.as_ref() {
            Some(bridge) => bridge.wait_millis(),
            None => return,
        };
        if self.access_interval == Some(wait) && self.access_draining.is_some() {
            return;
        }
        self.disarm_the_drain();
        self.state.trace.say(
            Topic::Access,
            format_args!("accessibility: draining a client's requests every {wait} ms"),
        );
        self.access_interval = Some(wait);
        let me = self.me();
        let every = std::time::Duration::from_millis(wait.unsigned_abs().into());
        self.access_draining = Some(glib::timeout_add_local(every, move || {
            with(&me, |host| {
                host.act();
                // A client that has just arrived is given the page it is looking at.
                host.attend();
            });
            glib::ControlFlow::Continue
        }));
    }

    /// Takes the drain's source down, if there still is one.
    ///
    /// `SourceId::remove` panics on a source that is already gone — it unwraps a `Result` — so the
    /// identifier is looked up first, which is what `Host::disarm` does for §12.4.4.1's clock.
    fn disarm_the_drain(&mut self) {
        let Some(armed) = self.access_draining.take() else {
            return;
        };
        if let Some(source) = glib::MainContext::default().find_source_by_id(&armed) {
            source.destroy();
        }
    }

    /// Carries out whatever an assistive technology has asked for since this was last called.
    ///
    /// Everything a request means is a **place**, in the same device pixels a pointer works in
    /// ([`Act`]), so this is three commands this host already sends and no new message. A request
    /// this program cannot place is said by name in the window's status line rather than dropped
    /// (trap 5): the person who asked is the one least able to read a terminal (ADR 8270).
    ///
    /// The match over [`Act`] is exhaustive in all three windows, which is what makes a fourth
    /// action a compile error in three places rather than a silent no-op in two.
    pub(crate) fn act(&mut self) {
        if !self.access_pending.swap(false, Ordering::Relaxed) {
            return;
        }
        let Some(bridge) = self.accessibility.as_mut() else {
            return;
        };
        for one in bridge.requested() {
            let Some(means) = one.means else {
                self.state.trace.say(
                    Topic::Access,
                    format_args!("refused: {:?} on node {:?}", one.action, one.node),
                );
                self.say(&not_carried_out(one.action));
                continue;
            };
            match means {
                Act::Show { at } => self.show(at),
                // A press and a release at one point, which is what a mouse click already is
                // here — **with §12.7.5.2's toggling in front of it, which is what a click on a
                // check box or a radio button *is*.** This host delegates the widget's appearance
                // and a real `GtkCheckButton` is what a person's click lands on, so a synthetic
                // press at a page coordinate goes past it to the page underneath; the value is
                // therefore given to the field directly, by the same `Edit::Turn` the control's own
                // callback sends, decided by the same function (ADRs 0630, 10147).
                Act::Click { at } => {
                    if !self.keep_what_is_at(at, viewer_host::Press::Click(at)) {
                        self.click_at(at);
                    }
                }
                // A press puts the anchor down and a drag carries it to the other end, which is
                // what a person's drag sends. A caret is the degenerate case where the two points
                // are equal, and the drag is then not sent at all: it would set a selection of
                // nothing over what the press has already done.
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
            self.state
                .trace
                .say(Topic::Access, format_args!("carried out {:?}", one.action));
        }
    }

    /// A client's click at `at`: what [`Self::click_page`] turns, or the press and the release it is.
    pub(crate) fn click_at(&mut self, at: (f32, f32)) {
        if self.click_page(at) {
            return;
        }
        for action in [PointerAction::Pressed, PointerAction::Released] {
            self.dispatch(Command::Pointer { at, action });
        }
    }

    /// §12.7.5.2's half of a click, at a point of the page's own viewport.
    ///
    /// **The other half of the delegated click, and it needed no message** (ADR 0630). A person's
    /// click on a check box lands on a real [`gtk4::CheckButton`] this host placed; an assistive
    /// technology's `Action.DoAction` names a §14.8.4.7.2 `Form` element, which
    /// [`viewer_accessibility::Act::Click`] resolves to a *point on the page* — and a point on the
    /// page is under the control rather than on it. So the value goes to the field directly, which
    /// is the same [`viewer_core::Edit::Turn`] the control's own callback sends, decided by the
    /// same [`viewer_host::clicked`] so that the two cannot become different clicks. The control
    /// then follows the field, because `Host::place_fields` writes a toggle's state back on the
    /// frame the edit causes.
    ///
    /// **The match is exhaustive in all three windows**, which is what makes a case added to
    /// [`viewer_host::Clicked`] a compile error in three places rather than a silent no-op in two.
    ///
    /// Answers whether the click turned a button, whose edit does what a press and a release do.
    fn click_page(&mut self, at: (f32, f32)) -> bool {
        let clicked = viewer_host::clicked(&self.state.viewer, at);
        if let Some(said) = clicked.note() {
            self.state
                .trace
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
                self.state.trace.say(
                    Topic::Access,
                    format_args!("setting the field {} to {value}", name.shown()),
                );
                self.dispatch(viewer_host::form::turned(
                    annotation,
                    name.qualified,
                    entered,
                    None,
                ));
                return true;
            }
            viewer_host::Clicked::Aimed { name, annotation } => self.aim(&name, annotation),
            // Said above, or the pointer's: §12.6.3's triggers and §12.5.5's appearance are what
            // a click on a push button, a signature or the page itself comes to, and the press
            // and release below carry those in every host.
            viewer_host::Clicked::ReadOnly { .. }
            | viewer_host::Clicked::Stays { .. }
            | viewer_host::Clicked::Unnamed { .. }
            | viewer_host::Clicked::Pointed { .. }
            | viewer_host::Clicked::Page => {}
        }
        false
    }

    /// Brings a rectangle of the page into the viewport, which is AT-SPI's `Component.ScrollTo`.
    ///
    /// **The smallest scroll that makes it visible**, rather than one that centres it: a client
    /// asks this of every element it speaks, so an implementation that centred each one would move
    /// the page under a person on every word.
    fn show(&mut self, at: [f32; 4]) {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a viewport in device pixels; f32 is exact to 2^24 and no display is"
        )]
        let viewport = (
            self.state.viewport.0.max(1) as f32,
            self.state.viewport.1.max(1) as f32,
        );
        let dx = delta(at[0], at[2], viewport.0);
        let dy = delta(at[1], at[3], viewport.1);
        if dx == 0.0 && dy == 0.0 {
            return;
        }
        self.dispatch(Command::Scroll { dx, dy });
    }
}

/// What the window says of an action an assistive technology asked for and this program does not
/// carry out: said in the status line, where the window's other refusals are, rather than only on
/// standard error, which a person using a screen reader on a desktop launch never hears (principle
/// 1, ADR 8270). Both GTK windows say it.
pub(crate) fn not_carried_out(action: impl std::fmt::Debug) -> String {
    format!("an assistive technology asked for {action:?}, which this window does not carry out")
}

/// How far the content must move along one axis to bring `low..high` inside `0..extent`.
///
/// Zero where it is already inside, which is what makes a client's repeated `ScrollTo` on the
/// element it is reading cost nothing. The same arithmetic all three windows use; it is four lines
/// and lives beside each host's own viewport rather than in a shared crate, because what differs
/// between the three is precisely what "the viewport" means — this host's page area is a widget
/// and `viewer-ui`'s is the window minus its own drawn sidebar.
pub(crate) fn delta(low: f32, high: f32, extent: f32) -> f32 {
    if low < 0.0 || high - low > extent {
        // Above the viewport, or too large to fit: the near edge comes to the near edge.
        low
    } else if high > extent {
        high - extent
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::{delta, not_carried_out};

    /// An action this window cannot place is said by name, as a sentence for the status line
    /// (ADR 8270), rather than printed on standard error alone.
    #[test]
    fn an_action_not_carried_out_is_said_by_name() {
        // `accesskit::Action`'s own `Debug`, which is a variant's name.
        #[derive(Debug)]
        enum Action {
            Expand,
        }
        assert_eq!(
            not_carried_out(Action::Expand),
            "an assistive technology asked for Expand, which this window does not carry out"
        );
    }

    /// The smallest move that brings a span inside the viewport, and none where it already is.
    #[test]
    fn a_span_already_in_the_viewport_is_not_scrolled_to() {
        assert_eq!(delta(10.0, 40.0, 100.0), 0.0);
        assert_eq!(delta(120.0, 140.0, 100.0), 40.0);
        assert_eq!(delta(-30.0, -10.0, 100.0), -30.0);
        assert_eq!(delta(20.0, 400.0, 100.0), 20.0);
    }
}
