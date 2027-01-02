//! The window itself: what the title bar and the status line say, where Table 147 puts the window
//! and how large, which chrome Table 29 and §12.2 let it show, and the viewport's size (filed here
//! by ADR 1908).

use viewer_host::native_window::{Extents, FirstSize, NativeWindow, Placement, Sizing};
use viewer_host::trace::Topic;

use crate::bridge::ffi::{QtChrome, QtFirstSize, QtWindowExtents};

use super::{DELIVERED, Host, level};

/// Qt's part of the sizes a window takes: its first is a resize, and it fits itself to Table 147's
/// `/FitWindow` at the frame [`Host::place_window`] is asked at (ADRs 1429, 2172).
const SIZING: Sizing = Sizing {
    first: FirstSize::Resize,
};

impl Host {
    /// The viewport changed size, in device pixels.
    pub(crate) fn resized(&mut self, width: u32, height: u32, scale: f32) {
        if width == 0 || height == 0 || !scale.is_finite() || scale <= 0.0 {
            return;
        }
        self.scale = scale;
        // Qt's drawing pump looks at a document still opening, so nothing is armed for it here.
        let _ = self.sized(width, height, scale, SIZING);
        self.scroll_on_with_the_line();
    }

    /// Which pieces of chrome this window may show, and whether it is full screen.
    pub(crate) fn chrome(&self) -> QtChrome {
        let chrome = self.state.presenting.chrome();
        QtChrome {
            full_screen: self.state.presenting.full_screen(),
            menu_bar: chrome.menu_bar,
            // The document's wish and the reader's own (ADR 10757).
            tool_bar: chrome.tool_bar && !self.state.tools.hidden,
            window_ui: chrome.window_ui,
            // **Two conditions rather than one since ADR 0526**: Table 29's permission, and the
            // reader's own wish, which `o` moves. Composed here so that leaving full screen puts
            // back what the reader had rather than what the document last permitted.
            other_windows: chrome.other_windows && self.panel_shown && !self.grid_is_open(),
        }
    }

    /// The panel to turn to, as a tab index, answered once for each time a document asks: when it
    /// opens, and when full screen ends with §12.2's `/NonFullScreenPageMode` naming one. `-1` where
    /// nothing asks, which leaves the reader on the panel they chose (ADR 9772).
    pub(crate) fn panel_wanted(&mut self) -> i32 {
        self.panel_asked
            .take()
            .and_then(|tab| i32::try_from(tab.index()).ok())
            .unwrap_or(-1)
    }

    /// The third-party notices this binary is obliged to carry, for the window `?` opens.
    ///
    /// **A licence obligation with a surface, and this host had neither half of it until ADR
    /// 0526**: `pdf-font` compiles the standard 14 font programs (§9.6.2.2) into every binary in
    /// this tree, both of their licences require a binary distribution to reproduce their notices,
    /// and `quorra-qt` reproduced them nowhere at all. The text is `viewer_host::NOTICE`,
    /// shared with the other two hosts.
    #[expect(
        clippy::unused_self,
        reason = "the bridge's Rust side is a set of methods on Host, so a constant answer is \
                  still a method — an associated function would need a second declaration"
    )]
    pub(crate) fn notices(&self) -> String {
        viewer_host::NOTICE.to_owned()
    }

    /// What the title bar should say.
    ///
    /// Through `viewer_host::untrusted`, because a file's name and its `dc:title` are the
    /// document's words and a title is read by a window manager and a task bar, not by this
    /// window's plain labels (ADRs 4040, 4044).
    pub(crate) fn title(&self) -> String {
        let mark = if self.state.showing.dirty { "• " } else { "" };
        // ADR 1831's sentence, where a page was drawn on the processor rather than the device, and
        // the pages whose marks a draw left to the library's converter (ADR 2290).
        let lane = self.state.title_notes();
        let title = if self.state.showing.caption.is_empty() {
            format!("{mark}{}{lane}", self.named())
        } else {
            format!(
                "{mark}{} — {}{lane}",
                self.named(),
                self.state.showing.caption
            )
        };
        viewer_host::untrusted::said(&title, viewer_host::untrusted::SENTENCE_BYTES)
    }

    /// Where the window goes and how large it is, for Table 147's `/FitWindow` and
    /// `/CenterWindow` — asked by the window when `placement` is set, with its own extents in
    /// logical pixels ([`QtWindowExtents`]).
    ///
    /// Answers `[resize, width, height, move, x, y]`, a flag before each pair, or nothing where no
    /// placement is owed or none is left to make. The decision is
    /// [`NativeWindow::place_the_window`]'s, shared with the C window; what is Qt's is the `resize`
    /// and the `move`, both requests the platform may refuse, and on Wayland, where `move` places
    /// nothing, the window says so instead of asking (ADRs 1429, 2308).
    pub(crate) fn place_window(&mut self, extents: QtWindowExtents) -> Vec<i32> {
        let QtWindowExtents {
            window_width,
            window_height,
            frame_width,
            frame_height,
            screen_left,
            screen_top,
            screen_width,
            screen_height,
            positions,
        } = extents;
        let extents = Extents {
            window: (window_width, window_height),
            frame: (frame_width, frame_height),
            screen: (screen_left, screen_top, screen_width, screen_height),
            positions,
        };
        match self.place_the_window(self.scale, extents) {
            Some(Placement::Resize { width, height }) => vec![1, width, height, 0, 0, 0],
            Some(Placement::Move { x, y }) => vec![0, 0, 0, 1, x, y],
            Some(Placement::Placed) | None => Vec::new(),
        }
    }

    /// The most recent sentence for a person.
    pub(crate) fn status(&self) -> String {
        self.message.clone()
    }

    /// The window's initial size in logical pixels.
    ///
    /// A method on the host rather than a constant in the C++, because the two hosts asking for
    /// the same window is the thing that makes their launch numbers comparable, and a number
    /// written down twice is a number that stops agreeing.
    ///
    /// The person's own size where they left one (ADR 11240), and `kept` then, so that the C++ side
    /// holds it to the screen there is now: it may have been left on a larger one.
    pub(crate) fn window_size(&self) -> QtFirstSize {
        let kept = self.state.look.window_size;
        let (width, height) = kept.unwrap_or(DELIVERED.window_size); // not a repair: none is kept.
        QtFirstSize {
            width: width.cast_signed(),
            height: height.cast_signed(),
            kept: kept.is_some(),
        }
    }

    /// The window's inside took this size, in logical pixels, neither full screen nor maximised.
    pub(crate) fn window_takes(&mut self, width: i32, height: i32) {
        if let Some(size) = whole(width, height) {
            self.state.takes_size(size);
        }
    }

    /// The window closes, its inside at this size when neither full screen nor maximised.
    pub(crate) fn window_closes_at(&mut self, width: i32, height: i32) {
        if let Some(size) = whole(width, height) {
            self.state.closes_at(size);
        }
    }

    /// What the page area shows where no page lies: `pdf_render::SURROUND`, as three bytes.
    ///
    /// **Not §11.4.7's 𝑊.** The page's own colour is the standard's, is white, and is composited
    /// by the rasteriser inside §14.11.2.1's crop box; this is the ground a window lays the pages
    /// on, which no clause of ISO 32000-2 discusses — `pdf_render::medium` has the search that
    /// establishes the silence and the argument for the value. Read from there rather than
    /// restated here, for the same reason `window_size` is a method: a number written down twice
    /// is a number that stops agreeing, and this one has to agree with `viewer-gtk`, with
    /// `viewer-ui` and with all three rasterisers.
    #[expect(
        clippy::unused_self,
        reason = "`cxx` carries methods on the opaque type; a free function would need a second \
                  entry in the bridge for a value that belongs to this host"
    )]
    pub(crate) fn surround(&self) -> Vec<u8> {
        let colour = pdf_render::SURROUND;
        vec![level(colour.r), level(colour.g), level(colour.b)]
    }

    /// One sentence from the C++ side.
    pub(crate) fn note(&self, what: &str) {
        self.state.trace.say(Topic::Panel, format_args!("{what}"));
    }

    /// One sentence the window says to a person, said as the host's own are.
    pub(crate) fn say_for_the_window(&mut self, what: &str) {
        self.say(what);
    }

    /// One sentence for a person, in the status bar and on standard output.
    ///
    /// Both, because the status bar is what a person sees and the terminal is what a test reads —
    /// and the `Xvfb` runs this project checks a window with read the terminal.
    ///
    /// The terminal's copy goes through `viewer_host::untrusted`, because a sentence may quote the
    /// document and a terminal reads control sequences (ADR 4040); the status line is a widget,
    /// and `window.cpp`'s labels read it as plain text (ADR 4044).
    pub(super) fn say(&mut self, what: &str) {
        if what.is_empty() {
            return;
        }
        viewer_host::tell!("note: {what}");
        viewer_host::plain::plain(what)
            .as_ref()
            .clone_into(&mut self.message);
        self.update.status = true;
    }
}

/// A size in Qt's signed pixels, or `None` for one that is no size.
fn whole(width: i32, height: i32) -> Option<(u32, u32)> {
    Some((width.try_into().ok()?, height.try_into().ok()?))
}
