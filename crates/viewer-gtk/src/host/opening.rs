//! The launch: the viewport's first size opens the document, the opening thread is joined, page one's read is shown on the status bar while it runs, and the preparation is taken back.

use std::collections::VecDeque;
use std::time::Duration;

use gtk4::glib;
use gtk4::prelude::*;
use viewer_core::Event;

use viewer_host::native_window::{FirstSize, Joining, NativeWindow, Sizing};
use viewer_host::panel::Tab;
use viewer_host::trace::Topic;

use super::{DOCUMENT, Host};

/// GTK's part of the sizes a window takes: its first is an allocation, and it fits itself to
/// Table 147's `/FitWindow` (ADRs 1429, 2172).
const SIZING: Sizing = Sizing {
    first: FirstSize::Allocation,
};

/// How often a window looks at whether the worker it waits for takes long, which is said after a second.
const LOOKS_FOR_A_LONG_READ: Duration = Duration::from_millis(250);

impl Host {
    /// The viewport changed size, in logical pixels.
    ///
    /// The first one opens the document, which is what makes page one's raster the size of the
    /// window it will be shown in rather than of a guess.
    pub(super) fn resized(&mut self, width: i32, height: i32) {
        if let Some(size) = self.window_size() {
            self.state.takes_size(size);
        }
        self.scale = super::window::surface_scale(&self.ui.chrome);
        let scale = self.scale;
        self.chrome.borrow_mut().scale = scale;
        let Some((width, height)) =
            super::window::device_extent(&self.ui.chrome, width, height, scale)
        else {
            return;
        };
        if width == 0 || height == 0 {
            return;
        }
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a compositor's scale is a small ratio stated in 120ths \
                      (`wp_fractional_scale_v1`), which f32 holds to far below a pixel"
        )]
        let scale = scale as f32;
        if self.sized(width, height, scale, SIZING) == Joining::StillOpening {
            self.look_at_the_opening();
        }
        self.scroll_on_with_the_line();
    }

    /// The window's size when it is neither maximised nor full screen, which is what GTK's own
    /// default size is once the window is up.
    fn window_size(&self) -> Option<(u32, u32)> {
        let (width, height) = self.ui.window.default_size();
        Some((width.try_into().ok()?, height.try_into().ok()?))
    }

    /// The size the window goes with is kept for the next one, where the person gave it
    /// (ADR 11240).
    pub(super) fn leave_the_size(&mut self) {
        if let Some(size) = self.window_size() {
            self.state.closes_at(size);
        }
    }

    /// A look at the document still opening on every [`viewer_host::loading::TICK`], until
    /// [`NativeWindow::mind_the_opening`] has joined it: GTK's loop has no timer of its own already
    /// looking, as `viewer-qt`'s drawing pump and the C window's tick are (ADR 1811).
    fn look_at_the_opening(&self) {
        let me = self.me.clone();
        glib::timeout_add_local(viewer_host::loading::TICK, move || {
            let Some(host) = me.upgrade() else {
                return glib::ControlFlow::Break;
            };
            // A host busy with one of its own writes is asked again at the next look.
            let Ok(mut host) = host.try_borrow_mut() else {
                return glib::ControlFlow::Continue;
            };
            if host.mind_the_opening() {
                glib::ControlFlow::Continue
            } else {
                glib::ControlFlow::Break
            }
        });
    }

    /// Hides GTK's own bar where a document still opening put it up, and answers whether it was.
    pub(super) fn take_down_the_bar(&mut self) -> bool {
        let up = self.ui.loading.is_visible();
        if up {
            self.ui.loading.set_visible(false);
        }
        up
    }

    /// Puts how far page one has got on the status bar: the sentence on the label, the share on
    /// GTK's own bar beside it.
    pub(super) fn show_the_opening(&mut self) {
        let Some(reading) = self
            .state
            .anticipated
            .as_ref()
            .and_then(viewer_host::Loading::showing)
        else {
            return;
        };
        self.show_the_reading(reading);
    }

    /// A page one that a worker reads is looked at on every [`viewer_host::loading::TICK`] until it is
    /// there, as a document still opening is: its bar goes up once the wait is long.
    pub(super) fn look_at_the_reading(&mut self) {
        self.look_for_a_long_read();
        if self.looks_at_the_reading || !self.state.first_page_is_read() {
            return;
        }
        self.looks_at_the_reading = true;
        let me = self.me.clone();
        glib::timeout_add_local(viewer_host::loading::TICK, move || {
            let Some(host) = me.upgrade() else {
                return glib::ControlFlow::Break;
            };
            let Ok(mut host) = host.try_borrow_mut() else {
                return glib::ControlFlow::Continue;
            };
            if host.mind_the_reading() {
                glib::ControlFlow::Continue
            } else {
                glib::ControlFlow::Break
            }
        });
    }

    /// While a worker is waited for, a look now and then at whether it takes long.
    fn look_for_a_long_read(&mut self) {
        if self.looks_for_a_long_read || self.state.viewer.being_read().is_none() {
            return;
        }
        self.looks_for_a_long_read = true;
        let me = self.me.clone();
        glib::timeout_add_local(LOOKS_FOR_A_LONG_READ, move || {
            let Some(host) = me.upgrade() else {
                return glib::ControlFlow::Break;
            };
            let Ok(mut host) = host.try_borrow_mut() else {
                return glib::ControlFlow::Continue;
            };
            host.looks_for_a_long_read = host.mind_a_long_read();
            if host.looks_for_a_long_read {
                glib::ControlFlow::Continue
            } else {
                glib::ControlFlow::Break
            }
        });
    }

    /// One look at the page a worker reads; whether to look again.
    fn mind_the_reading(&mut self) -> bool {
        if let Some(reading) = self.state.first_page_being_read() {
            self.show_the_reading(reading);
        }
        self.looks_at_the_reading = self.state.first_page_is_read();
        if !self.looks_at_the_reading && self.take_down_the_bar() {
            self.say(viewer_host::loading::READ);
        }
        self.looks_at_the_reading
    }

    /// The sentence and the bar of a page that is being read.
    fn show_the_reading(&mut self, reading: pdf_model::progress::Reading) {
        let sentence = viewer_host::loading::reading(reading);
        if self.ui.status.text() != sentence.as_str() {
            // Not `say`: a sentence that changes every tick is not one for the terminal.
            if !self.ui.loading.is_visible() {
                viewer_host::tell!("note: {sentence}");
            }
            self.ui.status.set_text(&sentence);
            self.ui.status.set_tooltip_text(Some(&sentence));
        }
        match reading.fraction() {
            Some(fraction) => self.ui.loading.set_fraction(fraction),
            None => self.ui.loading.pulse(),
        }
        self.ui.loading.set_visible(true);
    }

    /// Reads what page one does not need beside it: §12.3.3's outline and §7.7.3's page tree,
    /// placed, which the open no longer reads (ADRs 1543, 1553).
    ///
    /// The thread holds a handle to the immutable file and nothing of the core's, and GTK's main
    /// loop looks for its answer at [`viewer_host::drawing::POLL`] — the interval chosen for a
    /// page's own latency, here for the caption's — and stops looking once it has one.
    ///
    /// Or a signed document's report, where a person waits for it (ADR 10232).
    pub(super) fn prepare(&mut self) {
        self.state.viewer.reports_beside(true);
        let Some(preparation) = self.state.viewer.preparation() else {
            return;
        };
        self.state.preparing = Some(viewer_host::Preparing::start(preparation, || {}));
        let me = self.me.clone();
        glib::timeout_add_local(viewer_host::drawing::POLL, move || {
            let Some(host) = me.upgrade() else {
                return glib::ControlFlow::Break;
            };
            // A host busy with one of its own writes is asked again at the next look.
            let Ok(mut host) = host.try_borrow_mut() else {
                return glib::ControlFlow::Continue;
            };
            host.take_the_preparation();
            if host.state.preparing.is_some() {
                glib::ControlFlow::Continue
            } else {
                glib::ControlFlow::Break
            }
        });
    }

    /// The launch document's outline and page tree, if the thread reading them has answered.
    ///
    /// The caption's section comes back as an `Event::PageChanged`, and the contents panel is
    /// built again from what has now been read.
    fn take_the_preparation(&mut self) {
        let Some(preparing) = self.state.preparing.as_ref() else {
            return;
        };
        let prepared = match preparing.try_take() {
            Ok(prepared) => prepared,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                // The thread ended without an answer; the first use reads it instead, and a report
                // a person waits for is made here.
                self.state.preparing = None;
                let events: Vec<Event> = self.state.viewer.report_in_place();
                let mut queue = VecDeque::new();
                for event in events {
                    self.react(event, &mut queue);
                }
                self.pump(queue);
                self.rebuild_panel(Tab::Contents);
                return;
            }
        };
        let outline = preparing.reads_the_outline();
        self.state.preparing = None;
        if outline {
            self.state
                .trace
                .say(Topic::Launch, format_args!("outline and page tree read"));
        }
        let events: Vec<Event> = self.state.viewer.prepared(prepared);
        let mut queue = VecDeque::new();
        for event in events {
            self.react(event, &mut queue);
        }
        self.pump(queue);
        if outline && self.state.documents.focused() == DOCUMENT {
            self.rebuild_panel(Tab::Contents);
        }
        self.prepare_what_waits();
    }
}
