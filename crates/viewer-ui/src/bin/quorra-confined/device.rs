//! The graphics device behind the confined window, and the thread that keeps it off the loop.
//!
//! **This is what the marks crossed the pipe for** (ADRs 0607, 0725): the confined process
//! cannot hold a device — its first `ioctl` under the confinement is a kill — so a page's
//! display list crosses to this side and the device here draws it. Until this module existed
//! the window presented through the processor, and the tier change's whole payload arm ended in
//! a CPU rasteriser; now a page shipped as marks is drawn by `render-raster` into textures this
//! module owns, and the pixels never cross back to the CPU.
//!
//! # The arrangement, and what it is a smaller copy of
//!
//! The flagship's `renderer` module split one device into a presenter the event thread keeps
//! and a renderer a thread of its own drives (raster's ADR 0056), because encoding a display
//! list is CPU work proportional to the list and the only path to the screen must not wait on
//! it. That argument is *sharper* here, not weaker: the lists this window draws are a hostile
//! document's, decoded from a pipe. So the same split, without the parts this window has no use
//! for — no retained page proxies, no supersampled sharpening pass, no cadence clock. Each of
//! those exists to serve the flagship's reprojection machinery, and this window reprojects
//! nothing: it shows the newest finished frame and asks for another when the state changes
//! (`doc/todo/37`'s show-what-it-had, with nothing reprojected).
//!
//! One job is in flight at a time and a newer ask replaces the waiting one, for the flagship's
//! reason: a queue would fill with answers to views the reader has already left. While a job is
//! in flight the host polls [`Device::collect`] at [`viewer_host::drawing::POLL`], the same
//! interval the fallback thread is polled at.
//!
//! # What a refusal does
//!
//! The render thread does **not** fall back to the processor itself, and that is a deliberate
//! departure from the flagship's `draw`: the interruptible drawing thread already exists in
//! this window (ADR 0650), and a hostile page must be drawn where an interrupt can reach it —
//! not on this thread, which nothing can take back short of exit. A refused frame comes home as
//! [`Landed::refused`] and the host hands the marks to that thread ([`super::screen`]'s
//! `fall_back`), out loud.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use pdf_render::{DisplayList, TargetSpec, Transform};
use raster_gpu::wgpu;
use render_raster::{FrameCost, PresentFrame, QuorraWindowRenderer, WindowTextures};
use viewer_device::lane::Swapchain;
use viewer_host::card_keys::Standing;

/// The two window-sized textures one frame is drawn into, travelling as one thing.
///
/// They travel rather than being reallocated (the flagship's pool, same argument): a window's
/// page texture is megabytes, and the event thread hands back whichever pair it has stopped
/// showing with the next job.
#[derive(Debug)]
struct Pair {
    page: wgpu::Texture,
    chrome: wgpu::Texture,
    width: u32,
    height: u32,
}

impl Pair {
    /// A fresh pair for a window of this size, or what the device refused of it (viewer ADR
    /// 4316).
    fn new(
        renderer: &QuorraWindowRenderer,
        width: u32,
        height: u32,
    ) -> Result<Self, render_raster::QuorraRasterError> {
        Ok(Self {
            page: renderer.layer_texture("the confined page", width, height)?,
            chrome: renderer.layer_texture("the confined chrome", width, height)?,
            width,
            height,
        })
    }

    /// Whether this pair can be drawn into for a window of that size.
    ///
    /// `Target::Texture` requires a target sized exactly to the viewport, so a pair from before
    /// a resize is dropped rather than reused — one allocation per resize, none per frame.
    fn fits(&self, width: u32, height: u32) -> bool {
        self.width == width && self.height == height
    }
}

/// One window frame the event thread asks the render thread to draw.
///
/// Everything in it is owned, because it crosses a thread: each page by the `Arc` whose address
/// is its identity for the retained scene (`render_raster::PresentFrame::pages`), the chrome by
/// value because the host rebuilds it from its own state anyway.
#[derive(Debug)]
struct Job {
    width: u32,
    height: u32,
    /// Every page of the arrangement the device draws, placed into the window —
    /// [`super::screen::Screen::device_pages`]'s answer.
    pages: Vec<(Arc<DisplayList>, TargetSpec)>,
    /// The chrome, in window pixels: §7.6.4.1's card is the one this window has.
    overlays: Vec<DisplayList>,
    /// The pair the event thread has finished with, for this frame to draw into.
    reuse: Option<Pair>,
}

/// One finished frame — or one refusal — on its way back to the thread that presents.
#[derive(Debug)]
struct Done {
    /// `None` where the device would not make the frame's pair, which `refused` names.
    textures: Option<Pair>,
    cost: FrameCost,
    /// The device's refusal, where nothing was drawn and the textures carry no frame.
    refused: Option<String>,
    /// One ground per §8.7.4.5.2 shading the device declined, each drawn from the grid instead.
    function_refusals: Vec<String>,
    /// When the render thread finished, taken there rather than at collection — a finished
    /// frame sits in the channel until the next poll reads it, and measuring to that moment
    /// would charge the wait to the frame (the flagship's `Done::finished`, same argument).
    finished: Instant,
}

/// What one collected frame tells the host about itself.
#[derive(Debug)]
pub(crate) struct Landed {
    /// The device's refusal — `None` for a frame that was drawn and adopted. The host's answer
    /// to `Some` is [`super::screen::Screen::fall_back`], and saying so.
    pub(crate) refused: Option<String>,
    /// What the frame cost on the render thread, in the parts raster measures it in.
    pub(crate) cost: FrameCost,
    /// From the ask to the render thread finishing it.
    pub(crate) waited: Duration,
    /// One ground per §8.7.4.5.2 shading the device declined and drew from the processor's grid
    /// (ADR 0376), which the host says out loud (review 2338 finding V04).
    pub(crate) function_refusals: Vec<String>,
}

/// The channels to a running render thread, and the thread itself.
#[derive(Debug)]
struct Link {
    jobs: Sender<Job>,
    /// Inside the device's lifetime section (ADR 4313): a frame sent and never collected holds a
    /// pair, released after the join and so after the device.
    done: raster_gpu::InSection<Receiver<Done>>,
    /// Joined on the way out, so the device is shut down rather than abandoned.
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for Link {
    /// Ends the thread by taking its work away, then waits for it.
    ///
    /// Dropping the sender is the signal (no stop flag): `recv` on a channel with no senders
    /// returns an error, the loop ends, and the device is dropped on the thread that owns it.
    /// The join waits for at most the frame being drawn — whose encode is bounded by the wire's
    /// own message budget, since everything in it crossed the pipe. A join that panicked is
    /// ignored deliberately: this runs while the program is exiting, and a second panic would
    /// replace whatever the first one said.
    fn drop(&mut self) {
        let (jobs, _) = channel();
        drop(std::mem::replace(&mut self.jobs, jobs));
        if let Some(thread) = self.thread.take() {
            drop(thread.join());
        }
    }
}

/// One ask waiting for the render thread to come free: the pages and the chrome, newest only.
#[derive(Debug)]
struct Pending {
    pages: Vec<(Arc<DisplayList>, TargetSpec)>,
    overlays: Vec<DisplayList>,
    /// The card among the chrome.
    card: Option<Standing>,
}

/// What a present attempt came to, for the event loop to act on.
///
/// The three non-terminal arms are `viewer_device::lane::swapchain`'s reading of the same states,
/// the one `quorra` reads too (review 2394, U08): a swapchain state is an event rather than a
/// failure, and which one decides what the next tick does.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Presented {
    /// The frame on hand reached the window.
    Shown,
    /// There is nothing to show yet — before the first frame lands, the grounded medium stays.
    Nothing,
    /// The swapchain has been replaced under the present; ask for a redraw at once and the next
    /// acquire finds a fresh one.
    AskAgain,
    /// Occluded, or every swapchain image still in flight: the next redraw is soon enough.
    Waited,
    /// A refusal trying again does not clear, in the device's words.
    Refused(String),
}

/// This window's half of the arrangement: the surface, and a handle on the thread that draws.
///
/// Lives on the event thread and never leaves it. What it owns of raster is a
/// [`raster_gpu::Presenter`] — the surface, its swapchain, one pipeline — which no `&mut Device`
/// stands in front of.
pub(crate) struct Device {
    presenter: raster_gpu::Presenter,
    /// One opaque texel of the window's surround, scaled over the window under every frame.
    ///
    /// This and the pairs below are kept inside the device's lifetime section (ADR 4313): the
    /// device is dropped on the render thread when [`Self::thread`] is joined, and a texture
    /// released after that is device memory freed outside the hold a hook takes for it.
    medium: raster_gpu::InSection<wgpu::Texture>,
    /// The renderer, until the first job moves it to a thread of its own.
    ///
    /// `CLAUDE.md`'s startup rule as a field, exactly as the flagship keeps it: a thread spawned
    /// while the window comes up would put a scheduler decision in front of a launch milestone;
    /// one spawned by the first job costs the launch nothing and the first frame one spawn.
    idle: Option<QuorraWindowRenderer>,
    thread: Option<Link>,
    /// The newest finished frame, which is what every present puts up.
    shown: raster_gpu::InSection<Option<Pair>>,
    /// The pair the last adopted frame displaced, going back with the next job.
    spare: raster_gpu::InSection<Option<Pair>>,
    /// When the frame now being drawn was asked for, or `None` while the thread is idle.
    in_flight: Option<Instant>,
    /// The ask that arrived while one was in flight — the newest only, for the reason the
    /// module comment gives: a queue would be a queue of views the reader has left.
    wanted: Option<Pending>,
    /// The card in the frame being drawn, and the one in [`Self::shown`]'s: a key answers a card only
    /// once a frame of it is on the screen (ADR 10370).
    card_in_flight: Option<Standing>,
    /// See [`Self::card_in_flight`].
    card_shown: Option<Standing>,
    /// The window's size in device pixels, as the presenter was last told it.
    size: (u32, u32),
    /// The adapter raster selected, read before the device left this thread.
    description: String,
    /// What bringing the device up cost — `pipeline_compilation` is `None` for ever here,
    /// because nothing on the launch path waits for warmth.
    startup: raster_gpu::StartupTimings,
    /// What the device has said that no call returned, taken once per present.
    uncaptured: Arc<render_raster::UncapturedErrors>,
}

impl std::fmt::Debug for Device {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Device")
            .field("size", &self.size)
            .field("drawing", &self.in_flight.is_some())
            .field("shown", &self.shown.is_some())
            .finish_non_exhaustive()
    }
}

/// A presenter whose surface has never been configured — the only way to reach a [`Device`].
///
/// The type exists for the abort the flagship's `Ungrounded` documents in full: wgpu answers an
/// acquire that finds an unconfigured surface with a **panic** — the fatal branch is reachable
/// on the first configure of a process and never again — and `wgpu::Surface::configure` can fail
/// exactly when another thread submits beside it. [`Device::ask`] is what spawns the render
/// thread, and a `Device` cannot exist before [`Ungrounded::ground`] has configured the surface
/// with the queue provably empty; nothing is left to race.
pub(crate) struct Ungrounded(Device);

impl Ungrounded {
    /// Puts the window's own surround on the surface, which is what configures it.
    ///
    /// Not a probe frame: nothing waits for warmth and no page is drawn. It is the window's
    /// first honest picture — the surround a page will be placed on — at the one moment the
    /// device's queue is provably empty (the flagship's `ground`, whose comment carries the
    /// whole argument).
    ///
    /// # Errors
    ///
    /// The presenter's refusal, or the device's words where it refused nothing — the sentence a
    /// caller reports before drawing on the processor instead. An occluded or busy swapchain is
    /// not one (`viewer_device::lane::grounding`).
    pub(crate) fn ground(mut self) -> Result<Device, String> {
        let (width, height) = self.0.size;
        #[expect(
            clippy::cast_precision_loss,
            reason = "window dimensions are far below f32's exact integer range"
        )]
        let extent = Transform::scale(width as f32, height as f32);
        let layers = [raster_gpu::Layer {
            texture: &self.0.medium,
            placement: affine(extent),
            filter: raster_scene::ImageFilter::Nearest,
            within: None,
        }];
        let refused = self.0.presenter.present(&layers).err();
        // Taken whether the present refused or not: `Surface::configure` returns `()`, so a
        // configure that failed under a present that then succeeded would be silent — and this
        // is the one call here that knows a failure is not survivable.
        let said = self.0.uncaptured.take();
        viewer_device::lane::grounding(refused, said).map(|()| self.0)
    }
}

impl Device {
    /// Splits a freshly built renderer into a presenter this thread keeps and a renderer a
    /// thread will take, or gives the renderer back where it has no surface to detach.
    ///
    /// What comes back is an [`Ungrounded`], and that type says why. The renderer comes back
    /// boxed on the failing path because a `Result` is as wide as its widest arm.
    pub(crate) fn split(
        mut renderer: QuorraWindowRenderer,
        size: (u32, u32),
    ) -> Result<Ungrounded, Box<QuorraWindowRenderer>> {
        let description = renderer.adapter_description().to_owned();
        let startup = renderer.startup();
        let medium = renderer.in_section(renderer.medium_texture());
        let uncaptured = renderer.uncaptured();
        let Some(mut presenter) = renderer.detach_presenter() else {
            return Err(Box::new(renderer));
        };
        presenter.resize(size.0, size.1);
        Ok(Ungrounded(Self {
            presenter,
            medium,
            thread: None,
            shown: renderer.in_section(None),
            spare: renderer.in_section(None),
            in_flight: None,
            wanted: None,
            card_in_flight: None,
            card_shown: None,
            size,
            description,
            startup,
            uncaptured,
            idle: Some(renderer),
        }))
    }

    /// The adapter raster selected, for reports.
    pub(crate) fn description(&self) -> &str {
        &self.description
    }

    /// What bringing the device up cost, in the parts raster measures it in.
    pub(crate) fn startup(&self) -> raster_gpu::StartupTimings {
        self.startup
    }

    /// Tells the presenter how big the window is now.
    pub(crate) fn resize(&mut self, width: u32, height: u32) {
        self.size = (width, height);
        self.presenter.resize(width, height);
    }

    /// Whether a frame is being drawn or waiting to be — what decides the event loop's poll.
    pub(crate) fn busy(&self) -> bool {
        self.in_flight.is_some() || self.wanted.is_some()
    }

    /// Asks for a frame of these pages under this chrome, newest ask winning.
    ///
    /// While a job is in flight the ask waits — replaced by any newer one — and goes out when
    /// the frame lands ([`Self::collect`]); the caller polls at
    /// [`viewer_host::drawing::POLL`] meanwhile, which [`Self::busy`] says to do.
    pub(crate) fn ask(
        &mut self,
        pages: Vec<(Arc<DisplayList>, TargetSpec)>,
        overlays: Vec<DisplayList>,
        card: Option<Standing>,
    ) {
        self.wanted = Some(Pending {
            pages,
            overlays,
            card,
        });
        self.pump();
    }

    /// Sends the waiting ask if the thread is free, spawning the thread for the first.
    fn pump(&mut self) {
        if self.in_flight.is_some() {
            return;
        }
        let (width, height) = self.size;
        if width == 0 || height == 0 {
            return; // minimised: nothing to draw into
        }
        let Some(Pending {
            pages,
            overlays,
            card,
        }) = self.wanted.take()
        else {
            return;
        };
        if self.thread.is_none() {
            // The first job is what starts the thread — `CLAUDE.md`'s startup rule.
            let Some(renderer) = self.idle.take() else {
                return; // the thread ended and its device went with it; nothing can restart it
            };
            self.thread = Some(spawn(renderer));
        }
        let Some(link) = self.thread.as_ref() else {
            return;
        };
        let job = Job {
            width,
            height,
            pages,
            overlays,
            reuse: self.spare.take(),
        };
        // A send that fails is a render thread that has ended, which is a device that has gone;
        // the window keeps presenting what it has.
        if link.jobs.send(job).is_ok() {
            self.in_flight = Some(Instant::now());
            self.card_in_flight = card;
        }
    }

    /// The card in the frame on hand, which is what every present puts up.
    pub(crate) fn card_shown(&self) -> Option<Standing> {
        self.card_shown
    }

    /// Takes the finished frame if one has landed, adopting it for the next present.
    ///
    /// A refused frame is not adopted — its textures carry no picture — and comes back with the
    /// device's words for the caller to fall back on. Either way the waiting ask, if any, goes
    /// out now.
    pub(crate) fn collect(&mut self) -> Option<Landed> {
        let done = {
            let link = self.thread.as_ref()?;
            let mut newest = None;
            // At most one, because one job is in flight at a time; drained defensively anyway.
            while let Ok(done) = link.done.try_recv() {
                newest = Some(done);
            }
            newest?
        };
        Some(self.adopt(done))
    }

    /// Waits for the first frame, out of the launch's one-refresh budget (ADR 0678).
    ///
    /// The same rule and the same number as the fallback thread's settle: a window with nothing
    /// on the screen yet waits for page one rather than presenting a surround and replacing it
    /// a refresh later. Nothing here waits for pipeline warmth — what is waited for is a frame
    /// already asked for, and only while the budget lasts.
    pub(crate) fn settle(&mut self, budget: Duration) -> Option<Landed> {
        self.in_flight?;
        let done = {
            let link = self.thread.as_ref()?;
            link.done.recv_timeout(budget).ok()?
        };
        Some(self.adopt(done))
    }

    /// One landed frame, adopted or declined, and the waiting ask sent after it.
    fn adopt(&mut self, done: Done) -> Landed {
        let waited = self.in_flight.take().map_or(Duration::ZERO, |began| {
            done.finished.saturating_duration_since(began)
        });
        let Done {
            textures,
            cost,
            refused,
            function_refusals,
            ..
        } = done;
        match textures {
            // Nothing was drawn: the textures go back into the pool, the shown frame stays.
            Some(textures) if refused.is_some() => *self.spare = Some(textures),
            Some(textures) => {
                *self.spare = self.shown.replace(textures);
                self.card_shown = self.card_in_flight;
            }
            // The device would not make the pair, and `refused` says so; the shown frame stays.
            None => {}
        }
        self.pump();
        Landed {
            refused,
            cost,
            waited,
            function_refusals,
        }
    }

    /// Puts the frame on hand on the window: the surround, the pages, the chrome.
    ///
    /// Three layers, each at the placement it was drawn for: the medium scaled over the window
    /// (what a resize reveals before the next frame lands), the page texture at the identity —
    /// it is opaque and window-sized, so wherever it covers the window it wins — and the chrome
    /// at the identity on transparency. Nearest filtering throughout: at the identity the
    /// sampler lands on texel centres and nothing is resampled.
    ///
    /// `window` is told just before the present (`pre_present_notify`), winit's contract for a
    /// window that presents: on Wayland the frame callback is then requested with the commit, so
    /// the next redraw is paced by the compositor rather than by a FIFO acquire blocking the event
    /// thread; elsewhere the call does nothing (review 2394, U10; `quorra`'s half is ADR 9264's).
    /// Only where a frame is on hand, since a callback asked for with no commit is never answered.
    pub(crate) fn present(&mut self, window: &winit::window::Window) -> Presented {
        let outcome = {
            let Some(shown) = self.shown.as_ref() else {
                return Presented::Nothing;
            };
            #[expect(
                clippy::cast_precision_loss,
                reason = "window dimensions are far below f32's exact integer range"
            )]
            let extent = Transform::scale(self.size.0 as f32, self.size.1 as f32);
            let layers = [
                raster_gpu::Layer {
                    texture: &self.medium,
                    placement: affine(extent),
                    filter: raster_scene::ImageFilter::Nearest,
                    within: None,
                },
                raster_gpu::Layer {
                    texture: &shown.page,
                    placement: raster_scene::Affine::IDENTITY,
                    filter: raster_scene::ImageFilter::Nearest,
                    within: None,
                },
                raster_gpu::Layer {
                    texture: &shown.chrome,
                    placement: raster_scene::Affine::IDENTITY,
                    filter: raster_scene::ImageFilter::Nearest,
                    within: None,
                },
            ];
            window.pre_present_notify();
            self.presenter.present(&layers)
        };
        // The one place the device's uncaptured complaint is taken, present or refuse: a
        // `Surface::configure` failure reports only here (the flagship's `put_up`, same rule).
        let said = self.uncaptured.take();
        if let Some(said) = &said {
            viewer_host::say!("the graphics device said: {}", said.last.trim());
        }
        match outcome {
            Ok(()) => Presented::Shown,
            Err(raster_gpu::RenderError::SurfaceUnavailable { reason }) => {
                match viewer_device::lane::swapchain(reason, said.as_ref()) {
                    Swapchain::AskAgain => Presented::AskAgain,
                    Swapchain::Wait => Presented::Waited,
                    Swapchain::Refused(why) => Presented::Refused(why),
                }
            }
            Err(problem) => Presented::Refused(problem.to_string()),
        }
    }
}

/// Starts the render thread around a renderer, and hands back the channels to it.
fn spawn(renderer: QuorraWindowRenderer) -> Link {
    // Inside the device's lifetime section (ADR 4313): what the closure captured is released
    // after the renderer, and a queued job carries a pair to reuse.
    let (jobs, incoming) = channel::<Job>();
    let incoming = renderer.in_section(incoming);
    let (outgoing, done) = channel::<Done>();
    let (outgoing, done) = (renderer.in_section(outgoing), renderer.in_section(done));
    // A spawn this machine refuses is a machine with no thread to spare; the window then
    // presents whatever it has and asks for frames nobody answers — the same path a failed
    // `Link::jobs.send` already means, so there is one path rather than two.
    let thread = std::thread::Builder::new()
        .name("confined page renderer".to_owned())
        .spawn(move || {
            let mut renderer = renderer;
            while let Ok(job) = incoming.recv() {
                let finished = draw(&mut renderer, job);
                // A send that fails is an event thread that has gone; nobody is left to draw
                // for.
                if outgoing.send(finished).is_err() {
                    return;
                }
            }
        })
        .ok();
    Link { jobs, done, thread }
}

/// One job, drawn on the device — and *only* on the device.
///
/// A refusal comes home as [`Done::refused`] rather than being drawn on the processor here,
/// which is where this deliberately departs from the flagship's render thread: this window
/// already owns an interruptible CPU path (ADR 0650), and a hostile page belongs on the thread
/// an interrupt can reach.
fn draw(renderer: &mut QuorraWindowRenderer, job: Job) -> Done {
    let Job {
        width,
        height,
        pages,
        overlays,
        reuse,
    } = job;
    let made = match reuse.filter(|pair| pair.fits(width, height)) {
        Some(pair) => Ok(pair),
        None => Pair::new(renderer, width, height),
    };
    let textures = match made {
        Ok(pair) => pair,
        Err(problem) => {
            return Done {
                textures: None,
                cost: FrameCost::default(),
                refused: Some(problem.to_string()),
                function_refusals: Vec::new(),
                finished: Instant::now(),
            };
        }
    };
    let borrowed: Vec<&DisplayList> = overlays.iter().collect();
    let placed: Vec<(&Arc<DisplayList>, TargetSpec)> =
        pages.iter().map(|(list, target)| (list, *target)).collect();
    let refused = renderer
        .render(
            PresentFrame {
                width,
                height,
                pages: &placed,
                raster: None,
                overlays: &borrowed,
            },
            WindowTextures {
                page: &textures.page,
                chrome: &textures.chrome,
            },
        )
        .err()
        .map(|problem| problem.to_string());
    Done {
        textures: Some(textures),
        cost: renderer.last_frame(),
        refused,
        function_refusals: renderer.last_function_paints().refusals().to_vec(),
        finished: Instant::now(),
    }
}

/// raster's affine from this tree's transform — §8.3.3's six coefficients, in the same order.
fn affine(transform: Transform) -> raster_scene::Affine {
    raster_scene::Affine {
        a: transform.a,
        b: transform.b,
        c: transform.c,
        d: transform.d,
        e: transform.e,
        f: transform.f,
    }
}
