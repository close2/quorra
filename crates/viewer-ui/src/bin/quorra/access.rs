//! §14.7's structure handed to AccessKit, and the window position AT-SPI needs with it.
//!
//! Separate from the frame it follows because the ordering is a rule rather than a convenience:
//! nothing here may run before the first page has been presented, and what it costs is measured
//! beside the frame rather than inside it. The three questions it asks are the three only a host
//! knows — what the window is called, which page is showing, and what the page could not draw.

use viewer_accessibility::Act;
use viewer_core::{Answer, Command, PointerAction, Query};
use viewer_host::card_keys::Card;

use crate::app::App;
use crate::trace::Topic;

impl App {
    /// Brings the accessibility bridge up, once, and keeps it in step with the page.
    ///
    /// **Called from the first present and from every one after it, and never before one.** That
    /// ordering is `CLAUDE.md`'s startup rule made concrete: `Bridge::new` spawns a thread that
    /// connects to the session bus, and page one may not wait behind a D-Bus round trip for a
    /// screen reader that is probably not there. What it costs after the first frame is one
    /// comparison per frame, and while somebody is attending a reading for each frame that shows
    /// the page somewhere else (ADR 10055).
    ///
    /// **Asking it on every page turn cost 2.0 ms on average and 3.9 at worst** (ADR 0228). Not
    /// §14.7's tree: `Query:: AccessibilityTree` is 0.13 to 0.25 ms on this document and the whole
    /// of [`App::speak`] — both queries, the tree built and the bridge given it — is 0.17 to 0.33.
    /// It is [`App::place_window`], at **1.8 to 3.2 ms**, which is two synchronous X11 round trips
    /// for a window position that **does not change when a page turns**. So it is asked where it
    /// can change — when the window moves, and when it is resized — and once when an assistive
    /// technology arrives, because until then it is asked for nobody; the page turn is left with
    /// the query that is actually about the page.
    pub(crate) fn attend(&mut self) {
        if self.accessibility.is_none() {
            // What the bridge wakes this loop with. `EventLoopProxy` is the only thing winit gives
            // a foreign thread, and a request that arrived without one would wait for whatever
            // else made the loop come round — which on a window resting in `ControlFlow::Wait` is
            // nothing at all.
            let waker = self.waker.clone();
            self.accessibility = Some(viewer_accessibility::Bridge::new(move || {
                if let Some(waker) = waker.as_ref() {
                    // The loop has exited: the program is closing and there is nobody to wake.
                    let _ = waker.send_event(());
                }
            }));
            // **One of these two sentences used to be false, and ADR 0227 settled which.**
            // The Windows trace printed `note: this build has no accessibility bridge` at line
            // 2 and `trace: accessibility bridge up` at line 46. The note was right:
            // `Bridge::new` builds an `accesskit_unix::Adapter` on Linux and, on every other
            // platform, a struct with no adapter in it at all — so what came "up" there was a
            // tree with nowhere to publish it. The line now asks `shortfall`, which is the same
            // function the note came from, so the two cannot disagree again.
            // exact words: for a trace, which no window shows.
            let said = match viewer_accessibility::Bridge::shortfall() {
                None => "accessibility bridge up",
                Some(_) => {
                    "accessibility: no bridge on this platform — nobody can attend, so \
                     §14.7's tree is not built, and the note above says so"
                }
            };
            self.trace.say(Topic::Access, format_args!("{said}"));
            // It has not been told whether the window has the keyboard, which winit has been tracking from the
            // window system's own focus events since the window was made (ADR 1565).
            let active = self
                .state
                .as_ref()
                .is_some_and(|state| state.window.has_focus());
            self.window_focused(active);
        }
        let attended = self
            .accessibility
            .as_ref()
            .is_some_and(viewer_accessibility::Bridge::attended);
        if attended && !self.attended {
            // Whoever has just arrived has never been told where the window is, and no move or
            // resize before now asked the display server (ADR 10298).
            self.attended = true;
            self.place_window();
        }
        if self.attend_to_the_card(attended) {
            return;
        }
        let Some(window) = self.window() else {
            return;
        };
        let Some(now) = self.to_be_spoken(window) else {
            return;
        };
        // Nothing is gathered for nobody: the reading is several queries and a walk of every
        // element, and a page turn no assistive technology hears is not the place to pay for it
        // (ADR 8568). `spoken` stays as it was, so the first frame or drain after a client
        // arrives finds the page unspoken and speaks it.
        if self.spoken == Some(now) || !attended {
            return;
        }
        self.spoken = Some(now);
        self.speak();
    }

    /// What a reading of the page in a window of `window`'s extent and scale would be of, or `None` where no
    /// document is open: another one is a page to be said again.
    pub(crate) fn to_be_spoken(&self, window: (u32, u32, f32)) -> Option<Spoken> {
        let (corner, (width, height)) = self.viewport_in(window);
        viewer_accessibility::Showing::of(&self.viewer, width, height)
            .map(|showing| Spoken { showing, corner })
    }

    /// Says the card that is up in place of the page, and the page again once it is gone (ADR 10705).
    /// Answers whether a card is up.
    ///
    /// Compared as the page is, so that a frame that changes nothing on the card says nothing: what does
    /// change it is a key, and each key draws a frame.
    pub(crate) fn attend_to_the_card(&mut self, attended: bool) -> bool {
        let asked = self.card_aloud();
        if !attended || asked == self.card_spoken {
            return asked.is_some();
        }
        self.card_spoken = asked;
        if let Some(asked) = &self.card_spoken {
            let window = self.window_named();
            if let Some(bridge) = self.accessibility.as_mut() {
                bridge.ask(&window, asked);
            }
            self.trace.say(
                Topic::Access,
                format_args!("accessibility: a card of {} part(s)", asked.parts.len()),
            );
            return true;
        }
        // Said even where no document is open, since the card would stand in the tree otherwise.
        self.spoken = None;
        self.speak();
        false
    }

    /// The card that is up, as it is read out: the one that has the keys. The archive card is not said yet.
    fn card_aloud(&self) -> Option<viewer_accessibility::Asked> {
        let Some(card) = self.card_up() else {
            return match &self.context_menu {
                Some(open) => Some(open.card.aloud()),
                None => self
                    .menu
                    .aloud()
                    .or_else(|| self.commands.aloud(&self.command_lines()))
                    .or_else(|| self.note_aloud())
                    .or_else(|| self.signatures_aloud())
                    .or_else(|| self.tools_aloud())
                    .or_else(|| self.line_aloud())
                    .or_else(|| self.panel_aloud())
                    .or_else(|| self.find_aloud()),
            };
        };
        match card {
            Card::Question => self.question.aloud(),
            Card::Password => self.password.aloud(),
            Card::Print(_) => self
                .print_panel
                .as_ref()
                .map(viewer_ui::chrome::panel_aloud),
            Card::List => self.list_card.aloud(),
            Card::Smaller => self.smaller_card.aloud(),
            Card::Archive => None,
        }
    }

    /// What the window is called.
    fn window_named(&self) -> String {
        format!("{} — {}", self.named(), self.caption)
    }

    /// Carries out whatever an assistive technology has asked for since this was last called.
    ///
    /// **Called from the loop's user event and from nowhere else**, which is the fix for a drain
    /// that could not run: the requests used to be read inside [`App::speak`], and `speak` runs
    /// only when the page or the window changes — so a request arriving while a person read one
    /// page sat in the queue until they turned it, and on a window nobody touched, for ever.
    ///
    /// Everything a request means is a **place**, in the same device pixels a pointer works in
    /// (`viewer_accessibility::Act`), so this is three existing commands and no new message.
    /// A request this program cannot place is printed by name rather than dropped, which is what
    /// the whole of this function used to be (trap 5).
    pub(crate) fn act(&mut self) {
        if self.accessibility.is_none() {
            return;
        }
        // A client that has just arrived is given the page it is looking at: its arrival is one
        // of the wakes that bring the loop here (ADR 8568).
        self.attend();
        let Some(bridge) = self.accessibility.as_mut() else {
            return;
        };
        let asked = bridge.requested();
        for one in asked {
            let Some(means) = one.means else {
                viewer_host::tell!(
                    "note: an assistive technology asked for {:?} on node {:?}, which this host \
                     does not carry out",
                    one.action,
                    one.node
                );
                continue;
            };
            match means {
                Act::Show { at } => self.show(at),
                Act::Click { at } => self.click_for_a_client(at),
                // A press puts the anchor down and a drag carries it to the other end, which is
                // exactly what a person's drag sends. A caret is the degenerate case where the
                // two points are equal, and then the drag is not sent at all: `Command::Pointer`
                // with `Dragged` at the anchor would set a selection of nothing, which is what a
                // press has already done.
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
        self.redraw();
    }

    /// Tells the bridge whether this window has the keyboard, which is what a screen reader follows
    /// between applications (ADR 1565).
    ///
    /// Called from `WindowEvent::Focused` and once when the bridge comes up; before then there is
    /// nobody to tell, and the bridge asks winit for the state it missed.
    pub(crate) fn window_focused(&mut self, active: bool) {
        if let Some(bridge) = self.accessibility.as_mut() {
            bridge.focused(active);
            self.trace.say(
                Topic::Access,
                format_args!(
                    "accessibility: the window is {}",
                    if active { "active" } else { "inactive" }
                ),
            );
        }
    }

    /// Brings a rectangle of the page into the viewport, which is AT-SPI's `Component.ScrollTo`.
    ///
    /// **The smallest scroll that makes it visible**, rather than one that centres it: a magnifier
    /// following a caret down a page should move the page as little as it can, and a rectangle
    /// already on the screen should not move it at all. A rectangle taller or wider than the
    /// viewport is aligned to its top-left corner, because the beginning of an element is what a
    /// person is being taken to.
    ///
    /// `Command::Scroll`'s `dy` is positive to move the *content* up, so bringing something below
    /// the viewport into view is a positive delta.
    fn show(&mut self, at: [f32; 4]) {
        let Some(window) = self.window() else {
            return;
        };
        let viewport = in_pixels(self.viewport_in(window).1);
        let dx = delta(at[0], at[2], viewport.0);
        let dy = delta(at[1], at[3], viewport.1);
        if dx == 0.0 && dy == 0.0 {
            return;
        }
        self.dispatch(Command::Scroll { dx, dy });
    }

    /// Tells the bridge where the window is, which is what AT-SPI needs to place a node.
    ///
    /// A node's place crosses in the window's own pixels and AT-SPI reports it in the screen's too,
    /// so the adapter adds the window's position: the window's alone, since where the page begins
    /// in the window is in the tree already ([`App::reading`]). Under Wayland an application cannot learn its
    /// own position and winit says so by refusing the call; there is nothing to be done about
    /// that here and nothing is claimed instead.
    ///
    /// **Called when the answer can have changed and not otherwise**: on `WindowEvent::Moved`, on
    /// `WindowEvent::Resized`, when the page's corner moved in the window ([`App::resize_page`]), and when an assistive technology arrives. The two winit calls below
    /// are two synchronous X11 round trips — 1.8 to 3.2 ms — so a page turn, which cannot move the
    /// window, does not ask (ADR 0228), and with nobody attending nothing does (ADR 10298): the
    /// first frame and every step of a drag of the window went without an answer anybody read.
    pub(crate) fn place_window(&mut self) {
        if !self.its_place_is_wanted() {
            return;
        }
        let Some(state) = self.state.as_ref() else {
            return;
        };
        let outer = state.window.outer_size();
        let inner = state.window.inner_size();
        let (Ok(outer_at), Ok(inner_at)) =
            (state.window.outer_position(), state.window.inner_position())
        else {
            return;
        };
        let outer = extents(outer_at.into(), outer.into());
        let inner = extents(inner_at.into(), inner.into());
        if let Some(bridge) = self.accessibility.as_mut() {
            bridge.placed(outer, inner);
        }
    }

    /// Whether anybody would read where the window is.
    ///
    /// Asked of the crate that has the adapter rather than decided here, because the answer is
    /// about AT-SPI's screen coordinates rather than about having a bridge at all — see
    /// `Bridge::wants_window_bounds`, which is where the two part company when `doc/todo/31`
    /// wires the Windows and macOS adapters in.
    pub(crate) const fn its_place_is_wanted(&self) -> bool {
        viewer_accessibility::Bridge::wants_window_bounds()
            && self.accessibility.is_some()
            && self.attended
    }

    /// Hands §14.7's structure for every page on the screen to the platform's accessibility API.
    ///
    /// **The fifth of the five things `doc/ui-boundary.md` lists as blocked on the `viewer-core`
    /// boundary, and the last.** `Query::AccessibilityTree` answers (ADR 0134); this asks. What
    /// crosses is `viewer-accessibility`'s business — §14.8.4's types onto AccessKit's roles, and
    /// AT-SPI underneath that — and what is this host's is the three things only a host knows: what
    /// the window is called, which pages are showing, and what each of them could not draw.
    ///
    /// **One entry per page Table 29's arrangement is showing.** Under a column, the current page's
    /// tree alone while the window shows four would tell a screen reader the document was one page
    /// long — the sharpest form of trap 5, because the person it misleads is the one for whom the
    /// picture is no answer.
    ///
    /// **What to ask, and in what order, is [`viewer_accessibility::Reading`]'s** (ADR 0623): the
    /// six queries and the assembly are one decision for three hosts that publish — which is
    /// `viewer_host`'s founding sentence applied to a crate that is not `viewer_host` only because
    /// nothing may depend on `accesskit_unix` by accident. What is left here is the three things a
    /// *host* knows: what the window is called, how large the viewport is, and what the document is
    /// called.
    ///
    /// Does nothing until [`App::accessibility`] exists, which is after the first present.
    fn speak(&mut self) {
        if self.accessibility.is_none() {
            return;
        }
        let Some(window) = self.window() else {
            return;
        };
        let current = match self.viewer.query(Query::CurrentPage) {
            Answer::Page { index, .. } => index,
            _ => 0,
        };
        let reading = self.reading(window);
        self.trace.say(
            Topic::Access,
            format_args!(
                "accessibility: {} page(s) on screen, {} element(s), {} widget(s), {} report(s), \
                 {} unreadable code(s), current page {}",
                reading.pages_shown(),
                reading.elements(),
                reading.widgets(),
                reading.reports(),
                reading.unreadable(),
                current.saturating_add(1)
            ),
        );
        if let Some(bridge) = self.accessibility.as_mut() {
            bridge.stands(self.line.said_aloud.as_deref());
            bridge.hears(self.signatures.news.as_deref());
            bridge.speak(&reading);
        }
    }

    /// The pages on the screen as a window of `window`'s extent and scale publishes them, with every node's
    /// place counted from the window's corner.
    ///
    /// The viewer answers in the page's own viewport, which begins beside the panel and beneath the line
    /// above the page; the reading carries that corner as its document's transform (ADR 1516). So a client is
    /// told places in the window, while a request still resolves to one in the viewport, where
    /// [`App::act`] acts. What the window draws itself is published without places and is not moved.
    pub(crate) fn reading(&self, window: (u32, u32, f32)) -> viewer_accessibility::Reading {
        let (corner, size) = self.viewport_in(window);
        viewer_accessibility::Reading::of(
            &self.viewer,
            &self.window_named(),
            &self.named(),
            in_pixels(size),
        )
        .at(corner)
    }
}

/// What the page last handed to the bridge was, compared so that one is not published per frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Spoken {
    /// The page, the viewport's size and the page's place in it.
    showing: viewer_accessibility::Showing,
    /// Where the viewport began in the window. A line above the page or a panel moves every node with it,
    /// even where the page keeps its place in the viewport.
    corner: (f32, f32),
}

/// A viewport's size as the reading and a scroll take it.
#[expect(
    clippy::cast_precision_loss,
    reason = "a viewport in device pixels; f32 is exact to 2^24 and no display is"
)]
fn in_pixels((width, height): (u32, u32)) -> (f32, f32) {
    (width as f32, height as f32)
}

/// A rectangle of the screen that begins `at` and is `size` large, by its left, top, right and bottom.
#[expect(
    clippy::cast_precision_loss,
    reason = "a window's position and size in device pixels; f32 is exact to 2^24"
)]
pub(crate) fn extents(at: (i32, i32), size: (u32, u32)) -> (f32, f32, f32, f32) {
    (
        at.0 as f32,
        at.1 as f32,
        at.0.saturating_add_unsigned(size.0) as f32,
        at.1.saturating_add_unsigned(size.1) as f32,
    )
}

/// How far the content must move along one axis to bring `low..high` inside `0..extent`.
///
/// Zero where it is already inside, which is what makes a client's repeated `ScrollTo` on the
/// element it is reading cost nothing.
fn delta(low: f32, high: f32, extent: f32) -> f32 {
    if low < 0.0 || high - low > extent {
        // Above the viewport, or too large to fit: take the near edge to the near edge.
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
    ///
    /// The zero case is the one worth a test rather than a comment: a client that reads a page
    /// asks `Component.ScrollTo` on every element it speaks, so an implementation that centred
    /// each one would move the page under a person on every word. Verified on a real bus — a link
    /// already on the screen answered `ScrollTo` with its extents unchanged.
    #[test]
    fn a_span_already_in_the_viewport_is_not_scrolled_to() {
        assert_eq!(delta(10.0, 40.0, 100.0), 0.0);
        assert_eq!(delta(0.0, 100.0, 100.0), 0.0);
        // Below: the far edge comes to the far edge.
        assert_eq!(delta(120.0, 140.0, 100.0), 40.0);
        // Above: the near edge comes to the near edge, and the delta is negative.
        assert_eq!(delta(-30.0, -10.0, 100.0), -30.0);
        // Larger than the viewport: the beginning of it is what a person is being taken to.
        assert_eq!(delta(20.0, 400.0, 100.0), 20.0);
    }
}
