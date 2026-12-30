//! The window's own state: bringing up what puts pixels on it, its size, its title and its redraw.
//!
//! Methods of [`crate::Host`], which this file continues (ADR 2352).

use std::sync::Arc;
use std::time::Instant;

use render_raster::QuorraWindowRenderer;
use viewer_host::trace::Topic;
use viewer_ui::software::SoftwareSurface;
use winit::window::Window;

use crate::device::Device;
use crate::exchange::Held;
use crate::{Host, Presentation};

impl Host {
    /// Brings up whatever will put pixels on this window (ADR 0725).
    ///
    /// The device path first, unless `--cpu` kept the driver unloaded: the instance thread is
    /// joined, the renderer built on it, the surface detached and configured (`Ungrounded`
    /// carries that argument). Every refusal on the way falls to the processor's path, out
    /// loud — the second of the two jobs `CLAUDE.md` keeps the CPU backend for.
    pub(crate) fn bring_up(&mut self, window: &Arc<Window>) -> Presentation {
        if let Some(instancing) = self.instancing.take() {
            let Ok(instance) = instancing.join() else {
                viewer_host::say!(
                    "the thread creating the graphics instance panicked; drawing on the \
                     processor instead"
                );
                return self.software(window);
            };
            self.trace
                .say(Topic::Launch, format_args!("graphics instance"));
            let began = Instant::now();
            match QuorraWindowRenderer::with_instance(&instance, Arc::clone(window)) {
                Ok(renderer) => {
                    let size = window.inner_size();
                    match Device::split(renderer, (size.width.max(1), size.height.max(1))) {
                        Ok(ungrounded) => match ungrounded.ground() {
                            Ok(device) => {
                                let device = Box::new(device);
                                self.trace.say(
                                    Topic::Launch,
                                    format_args!(
                                        "graphics device in {:.1} ms, surface configured; \
                                         rendering with {}",
                                        began.elapsed().as_secs_f64() * 1e3,
                                        device.description()
                                    ),
                                );
                                self.trace.say(
                                    Topic::Launch,
                                    format_args!("bring-up parts: {:?}", device.startup()),
                                );
                                return Presentation::Device(device);
                            }
                            Err(why) => viewer_host::say!(
                                "the graphics device could not put anything on this window \
                                 ({why}); drawing on the processor instead"
                            ),
                        },
                        Err(renderer) => viewer_host::say!(
                            "the graphics device came up with no surface to present through \
                             ({}); drawing on the processor instead",
                            renderer.adapter_description()
                        ),
                    }
                }
                Err(problem) => viewer_host::say!(
                    "no graphics device for this window ({problem}); drawing on the processor \
                     instead"
                ),
            }
        }
        self.software(window)
    }

    /// The processor's surface, which is the one launch failure this window cannot show past.
    fn software(&self, window: &Arc<Window>) -> Presentation {
        match SoftwareSurface::new(Arc::clone(window)) {
            Ok(surface) => {
                self.trace
                    .say(Topic::Launch, format_args!("software surface"));
                Presentation::Software(surface)
            }
            Err(problem) => {
                // Nothing can put pixels on this window; a blank window for ever is the worse
                // answer.
                viewer_host::say!("no software surface for this window: {problem}");
                std::process::exit(1);
            }
        }
    }

    /// A frame reached the window. It is the *first* frame only once a page is in it: the window
    /// presents the bare surround while its worker draws (ADR 1827), and the launch stamp, the
    /// presentation gate and the document's report all mean the reader's page.
    pub(crate) fn shown(&mut self, extent: winit::dpi::PhysicalSize<u32>) {
        if !self.screen.shows_a_page() {
            return;
        }
        if self.presented.is_none() {
            self.trace
                .say(Topic::Launch, format_args!("first frame presented"));
        }
        self.presented = Some((extent.width, extent.height));
    }

    pub(crate) fn redraw(&self) {
        if let Some(window) = self.window.as_ref() {
            window.request_redraw();
        }
    }

    pub(crate) fn retitle(&self) {
        if let Some(window) = self.window.as_ref() {
            window.set_title(&self.title());
        }
    }

    /// The whole title: the unsaved mark, the heading, what stopped the worker or what is being
    /// waited for, the notes about the drawing, and the confinement's word last.
    pub(crate) fn title(&self) -> String {
        // A window on the processor's surface has no device lane at all, and says so as the
        // toolkit windows and `quorra` say it (ADRs 3984, 8341).
        let lane = if matches!(self.presentation, Some(Presentation::Software(_))) {
            Some(viewer_host::native_window::NO_DEVICE_TITLE)
        } else {
            self.on_the_processor.as_deref()
        };
        let mut drawn = lane.map_or_else(String::new, |said| format!(" — {said}"));
        if let Some(spoken) = self.spoken.title() {
            drawn.push_str(" — ");
            drawn.push_str(&spoken);
        }
        if self.checking && self.stopped.is_none() {
            drawn.push_str(" — ");
            drawn.push_str(viewer_host::status::CHECKING_SIGNATURES);
        }
        if let Some(shadings) = viewer_host::status::function_shadings(&self.function_refusals) {
            drawn.push_str(" — ");
            drawn.push_str(&shadings);
        }
        if let Some(declined) = viewer_host::status::declined_pages(&self.declined) {
            drawn.push_str(" — ");
            drawn.push_str(&declined);
        }
        let loading = self
            .loading
            .as_deref()
            .or_else(|| self.waiting_said())
            .map_or_else(String::new, |said| format!(" — {said}"));
        // The mark the toolkit windows and `quorra` put first (review 2394, U09).
        let mark = self.edits.mark();
        if let Some(lost) = self.edits.note() {
            drawn.push_str(" — ");
            drawn.push_str(lost);
        }
        match &self.stopped {
            Some(said) => viewer_host::terminal::title(format_args!(
                "{mark}{} — {said}{drawn} — confined",
                self.heading
            )),
            None => viewer_host::terminal::title(format_args!(
                "{mark}{}{loading}{drawn} — confined",
                self.heading
            )),
        }
    }

    /// What the window says as it closes, where an edit is still unsaved: the worker and its
    /// document end with the window, so what was typed and not saved is lost, and the reader is
    /// told so rather than left to find out (review 2394, U09).
    pub(crate) fn closing_said(&self) -> Option<&'static str> {
        self.edits.closed(
            viewer_host::unsaved::Closing::Window,
            self.would_lose_work(),
        )
    }

    /// Whether ending the worker now loses something the person did: read as the window closes and
    /// by the title that offers Escape, so that both say the same of one wait.
    ///
    /// What waits behind a busy worker counts where it may be a change: a key while a field may have
    /// the keyboard, and a button let go, because only the worker knows what is under it. A click on
    /// bare page is then one sentence too many, the price ADR 10320 takes for never one too few.
    pub(crate) fn would_lose_work(&self) -> bool {
        self.holds_unsaved_work()
            || self.held.iter().any(|held| match held {
                Held::Command { command, .. } => viewer_host::kept_edits::is_a_change(command),
                Held::Key { .. } => self.typing.is_some() || self.may_be_a_fields(),
                Held::Click { state, .. } => *state == winit::event::ElementState::Released,
                _ => false,
            })
    }

    /// The file's own name, for the title.
    pub(crate) fn name(&self) -> String {
        self.file.name().to_owned()
    }

    /// The card changed: the picture is the card over the screen, so a device frame carries it
    /// (`--cpu` composes at present time and needs only the redraw).
    pub(crate) fn card_changed(&mut self) {
        self.ask_frame();
        self.redraw();
    }
}
