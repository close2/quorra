//! ISO 32000-2 §14.7's structure on AT-SPI, from a Qt window.
//!
//! # Why this is AccessKit and not `QAccessible`
//!
//! Qt has an accessibility layer of its own and a screen reader on this desktop talks to AT-SPI
//! either way, so what is being chosen here is the route rather than the destination. It goes
//! through [`viewer_accessibility`] — the crate `viewer-ui` and `viewer-gtk` also drive — for two
//! reasons, and the second is this crate's own.
//!
//! **The standard's reason.** §14.7.3's role map is a `shall` on this reader and §14.8.4's
//! forty-one types are then mapped onto a platform vocabulary; doing that mapping once is what
//! makes three windows say the same thing about one document. A `QAccessibleInterface` per element
//! would map §14.8.4 onto `QAccessible::Role` and let Qt map that onto AT-SPI, which is a second
//! vocabulary in the middle that can only lose.
//!
//! **And this crate's reason, which is stated in [`crate::bridge`] and is not negotiable here.**
//! C++ owns the [`crate::Host`] for the life of `QApplication::exec` and **Rust never calls a Qt
//! object**; the whole crate holds one hand-written `unsafe` token, asserted by
//! `tests/unsafe_position.rs`. `QAccessible` is a Qt object, and a `QAccessibleInterface` subclass
//! is C++ — so publishing through it would mean either a table of new `unsafe extern "C++"`
//! declarations or a second implementation of §14.8.4 in the one language in this tree that has no
//! test harness. AccessKit's Linux adapter takes three handlers and two rectangles and names no
//! toolkit at all, so it is reached from safe Rust with nothing crossing the bridge in that
//! direction. ADR 0623.
//!
//! # What crosses, and in which direction
//!
//! Everything here is C++ calling Rust, which is what `extern "Rust"` already is: the window tells
//! this side where it is (`window_placed`), asks how long to wait before draining
//! (`accessibility_wait`) and drains (`accessibility_pump`). **This host can place its nodes on
//! the screen and `viewer-gtk` cannot** — `QWidget::frameGeometry` is in screen coordinates and
//! GTK4 exposes no window position at all — which is a difference between two platforms rather
//! than between two hosts, and is recorded rather than hidden.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use viewer_accessibility::{Act, Bridge, Reading, Showing};
use viewer_core::{Command, PointerAction};
use viewer_host::native_window::NativeWindow;
use viewer_host::trace::Topic;

use crate::bridge::ffi::QtPlace;
use crate::host::Host;

/// Where a window is on the screen: its frame, then its contents, each as two corners.
///
/// The shape [`Bridge::placed`] takes, kept in the host because a `moveEvent` arrives before the
/// first paint and the adapter does not exist until after it.
pub(crate) type WindowPlace = ((f32, f32, f32, f32), (f32, f32, f32, f32));

impl Host {
    /// Brings the bridge up after the first frame, and keeps it in step with the page.
    ///
    /// **Called from [`Host::painted`] and never before it**, which is `CLAUDE.md`'s startup rule
    /// made concrete: [`Bridge::new`] spawns a thread that connects to the session bus, and page
    /// one may not wait behind a D-Bus round trip for a screen reader that is probably not there.
    pub(crate) fn attend(&mut self) {
        if self.accessibility.is_none() {
            let pending = Arc::clone(&self.access_pending);
            self.accessibility = Some(Bridge::new(move || {
                pending.store(true, Ordering::Relaxed);
            }));
            // exact words: for a trace, which no window shows.
            let said = match Bridge::shortfall() {
                None => "accessibility bridge up",
                Some(_) => {
                    "accessibility: no bridge on this platform — nobody can attend, so \
                     §14.7's tree is not built"
                }
            };
            self.state.trace.say(Topic::Access, format_args!("{said}"));
            // Whatever the window last told this side about its own place, which it may have done
            // before there was an adapter to hand it to.
            self.tell_the_adapter_where_the_window_is();
            // And whether it has the keyboard, for the same reason (ADR 1565).
            let active = self.window_active;
            self.window_activated(active);
        }
        let (width, height) = self.state.viewport;
        let Some(showing) = Showing::of(&self.state.viewer, width, height) else {
            return;
        };
        let attended = self.accessibility.as_ref().is_some_and(Bridge::attended);
        // Nothing is gathered for nobody: the reading is several queries and a walk of every
        // element, and a page turn no assistive technology hears is not the place to pay for it
        // (ADR 8568). `spoken` stays as it was, so the first frame or drain after a client
        // arrives finds the page unspoken and speaks it.
        if self.spoken == Some(showing) || !attended {
            return;
        }
        self.spoken = Some(showing);
        self.speak();
    }

    /// Hands §14.7's structure for every page on the screen to AT-SPI.
    ///
    /// The four things only a host knows — what the window is called, how large the viewport is,
    /// where it sits in the window, and what the document is called — and nothing else: what to
    /// ask the viewer, and in what order, is [`Reading`]'s, shared with the other two windows.
    ///
    /// **Where it sits is the page area's place in the window's contents** (`page_placed`), not
    /// the contents' corner: AccessKit adds the contents' screen origin (`window_placed`) to every
    /// node's bounds, and the page area sits below the menu and the toolbar and beside the panel —
    /// so without it every node was that far up and to the left of the page (ADR 1528).
    fn speak(&mut self) {
        let document = self.named();
        let window = format!("{document} — {}", self.caption());
        #[expect(
            clippy::cast_precision_loss,
            reason = "a viewport in device pixels; f32 is exact to 2^24 and no display is"
        )]
        let viewport = (self.state.viewport.0 as f32, self.state.viewport.1 as f32);
        let reading = Reading::of(&self.state.viewer, &window, &document, viewport)
            .at(self.page_at)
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

    /// Where this window is on the screen, as Qt has just reported it.
    ///
    /// Kept whether or not there is an adapter yet: a `moveEvent` arrives before the first paint
    /// and the bridge does not exist until after it, so the value is stored and handed over when
    /// there is somewhere to hand it.
    pub(crate) fn window_placed(&mut self, outer: QtPlace, inner: QtPlace) {
        self.window_at = Some((corners(outer), corners(inner)));
        self.tell_the_adapter_where_the_window_is();
    }

    /// The refresh rate of the display the window is on, as Qt has just reported it, which is how
    /// long a zoom command's old picture is held (`viewer_host::stand_in::Hold`, ADR 2510).
    pub(crate) fn display_refreshed(&mut self, millihertz: i32) {
        self.state.hold.refresh_is(u32::try_from(millihertz).ok());
    }

    /// Where the page area now sits in the window's contents, in device pixels, as Qt has just
    /// reported it (ADR 1528).
    ///
    /// A move re-publishes the tree, as a change of page does, so a panel opened beside the page
    /// moves every node with it; before the first frame there is no bridge and the value waits.
    pub(crate) fn page_placed(&mut self, x: f32, y: f32) {
        if self.page_at == (x, y) {
            return;
        }
        self.page_at = (x, y);
        if self.accessibility.is_some() {
            self.spoken = None;
            self.attend();
        }
    }

    /// Whether this window has the keyboard, as Qt has just reported it, which is what a screen
    /// reader follows between applications (ADR 1565).
    ///
    /// Kept whether or not there is an adapter yet, for [`Self::window_placed`]'s reason, and
    /// handed over when the bridge comes up.
    pub(crate) fn window_activated(&mut self, active: bool) {
        self.window_active = active;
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

    /// Passes that on, if there is an adapter and this platform wants it.
    fn tell_the_adapter_where_the_window_is(&mut self) {
        if !Bridge::wants_window_bounds() {
            return;
        }
        let Some((outer, inner)) = self.window_at else {
            return;
        };
        if let Some(bridge) = self.accessibility.as_mut() {
            bridge.placed(outer, inner);
        }
    }

    /// How long the window should wait before draining, or `-1` while there is no bridge.
    ///
    /// `presentation_wait`'s shape one clause family over: the interval is a pull, so C++ owns the
    /// timer and this side owns the decision — which is [`Bridge::wait_millis`], shared with
    /// `viewer-gtk` so that the two native hosts wake at the same rate for the same reason.
    pub(crate) fn accessibility_wait(&self) -> i32 {
        self.accessibility.as_ref().map_or(-1, Bridge::wait_millis)
    }

    /// Carries out whatever an assistive technology has asked for since this was last called.
    ///
    /// Everything a request means is a **place**, in the same device pixels a pointer works in
    /// ([`Act`]), so this is three commands this host already sends and no new message. A request
    /// this program cannot place is printed by name rather than dropped (trap 5).
    ///
    /// The match over [`Act`] is exhaustive in all three windows, which is what makes a fourth
    /// action a compile error in three places rather than a silent no-op in two.
    pub(crate) fn accessibility_pump(&mut self) {
        if !self.access_pending.swap(false, Ordering::Relaxed) {
            return;
        }
        // A client that has just arrived is given the page it is looking at: its arrival is one
        // of the wakes that set the flag (ADR 8568).
        self.attend();
        let Some(bridge) = self.accessibility.as_mut() else {
            return;
        };
        for one in bridge.requested() {
            let Some(means) = one.means else {
                viewer_host::say!(
                    "note: an assistive technology asked for {:?} on node {:?}, which this host \
                     does not carry out",
                    one.action,
                    one.node
                );
                continue;
            };
            match means {
                Act::Show { at } => self.show(at),
                // A press and a release at one point, which is what a mouse click already is
                // here — **with §12.7.5.2's toggling in front of it, which is what a click on a
                // check box or a radio button *is*.** A real `QCheckBox` is what a person's click
                // lands on and a synthetic press at a page coordinate goes past it to the page
                // underneath, so the value is given to the field directly: the same
                // `Edit::Turn` `Host::toggle_control` sends, decided by the same function (ADRs 0630,
                // 10147).
                Act::Click { at } => {
                    if !self.keep_what_is_at(at, viewer_host::Press::Click(at)) {
                        self.click_at(at);
                    }
                }
                // A press puts the anchor down and a drag carries it to the other end. A caret is
                // the degenerate case where the two points are equal, and the drag is then not
                // sent: it would set a selection of nothing over what the press already did.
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
    /// **The other half of the delegated click, and it needed no message and no C++** (ADR 0630).
    /// A person's click on a check box lands on a `QCheckBox` this host placed and reaches
    /// [`Host::toggle_control`] through the toolkit's `toggled` signal; an assistive technology
    /// names a §14.8.4.7.2 `Form` element, which [`viewer_accessibility::Act::Click`] resolves to a
    /// *point on the page* — under the control rather than on it. So the value goes to the field
    /// directly, decided by the same [`viewer_host::clicked`] the other route uses, and the
    /// `QCheckBox` follows on the next `applyUpdates`, which writes a toggle's state back from
    /// `Query::Fields`. Nothing crosses the bridge in the forbidden direction: this is Rust
    /// deciding and Rust dispatching, called *from* C++ as `accessibility_pump` already was.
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
            // A link's or a field's words are the document's (ADR 4040).
            viewer_host::say!("note: {said}");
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
            viewer_host::Clicked::Aimed { name, annotation } => {
                // §12.7.5.3's text field or §12.7.5.4's choice: the keyboard goes to the control
                // placed over the widget, which C++ gives it once this pump has returned, because
                // Rust never calls a Qt object (ADR 1566).
                self.state.trace.say(
                    Topic::Access,
                    format_args!("the keyboard goes to the field {}", name.shown()),
                );
                self.aimed = Some((name, annotation));
            }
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

/// A Qt rectangle as the two corners [`Bridge::placed`] takes.
fn corners(place: QtPlace) -> (f32, f32, f32, f32) {
    (
        place.x,
        place.y,
        place.x + place.width,
        place.y + place.height,
    )
}

/// How far the content must move along one axis to bring `low..high` inside `0..extent`.
///
/// Zero where it is already inside, which is what makes a client's repeated `ScrollTo` on the
/// element it is reading cost nothing.
fn delta(low: f32, high: f32, extent: f32) -> f32 {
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
    use super::delta;

    /// The smallest move that brings a span inside the viewport, and none where it already is.
    #[test]
    fn a_span_already_in_the_viewport_is_not_scrolled_to() {
        assert_eq!(delta(10.0, 40.0, 100.0), 0.0);
        assert_eq!(delta(120.0, 140.0, 100.0), 40.0);
        assert_eq!(delta(-30.0, -10.0, 100.0), -30.0);
        assert_eq!(delta(20.0, 400.0, 100.0), 20.0);
    }
}
