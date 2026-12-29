//! The rasteriser on a thread of its own, and the finished pages that cross back.
//!
//! # What this is for, and what it is not
//!
//! A tier-1 host is handed [`viewer_core::Event::NeedsRender`] and owes the viewer a
//! [`viewer_core::Command::RenderReady`]. Both native windows used to do the whole of that
//! *inside* the arm that received the event, on the toolkit's main thread — so a page written to
//! be expensive took the window with it. Nothing bounds the number of commands in a display list
//! (ADR 0650): 1567 bytes of PDF amplify to ten thousand page-covering fills and 27.6 s of
//! drawing, and for the whole of it there was no repaint, no key and no way to say stop.
//!
//! [`pdf_render::Interrupt`] is a flag *another* thread raises, so a window with one thread had
//! nothing to raise it from and nothing to raise it about. **The answer is not a watchdog**: a
//! thread whose only job is to raise the flag after a fixed duration is the automatic deadline
//! ADR 0657 measured and refused, and the corpus says no threshold separates the two populations —
//! at twice device scale the median first page of `doc/pdf.js` draws in 2.2 ms, the p99 in
//! 73.9 ms and the slowest of 957 in 252.1 ms, against 27 600 ms for the amplification fixture, so
//! a deadline low enough to catch the fixture refuses one legitimate first page in sixteen.
//! [`WARN`] is a duration and is **not** that watchdog: nothing in this module raises the flag
//! when it passes, and what happens instead is that a person is told and given the key.
//!
//! What a window needs is a thread, which `viewer-ui` has had since ADR 0461. This is that
//! arrangement for the hosts that place somebody else's widgets, and it is **one** arrangement in
//! `viewer-host` rather than two copies in two crates — `doc/todo/30`'s "all three hosts stay
//! level", applied to the thing a host does most.
//!
//! # Which thread owns what
//!
//! | | the toolkit's thread | the drawing thread |
//! |---|---|---|
//! | holds | the viewer, the widgets, the textures | one [`viewer_core::RenderRequest`] at a time |
//! | does | asks, collects, answers the viewer, repaints | `render-cpu` over one page's display list |
//! | costs | a channel drain, measured in nanoseconds | a page, measured in milliseconds to seconds |
//!
//! What crosses is a request one way and a [`Finished`] the other — and, for a draw somebody is
//! looking at, its [`render_cpu::Glimpse`]s — and all are owned: the page by the
//! `Arc<DisplayList>` that is its identity, the pixels by value. The thread never sees a
//! `Document`, a `Viewer` or a widget, which is what keeps `interpret` the pure function of the
//! bytes and the view state the oracle's whole comparison rests on.
//!
//! # When the thread is taken back — the rule, and why it is exact here
//!
//! **A draw is abandoned exactly where the viewer has already stopped wanting its answer**, which
//! for a tier-1 host is a question with a provable answer rather than a judgement:
//! `viewer_core::Viewer` holds one outstanding request per page of Table 29's arrangement and
//! drops a `RenderReady` whose token is not the one outstanding. So a draw whose token the viewer
//! no longer holds cannot change a pixel however long it runs. Two things take a token away and
//! this module acts on both:
//!
//! - **a newer request for the same page** — a resize, a zoom, a re-interpretation. The viewer
//!   overwrites that page's outstanding request as it issues the new one, so the old token is dead
//!   before the host sees the event. [`Drawing::ask`] raises the interrupt for it, and needs
//!   nothing from the host to know.
//! - **the page leaving the arrangement** — a page turn under Table 29's `SinglePage`, where the
//!   whole entry goes and the token with it. That one is [`Drawing::superseded`], because whether
//!   the arrangement still shows a page is `viewer_core::Query::PageGeometry`'s answer and this
//!   crate holds no viewer to ask.
//!
//! **And there is a third, which is not a rule but a person** ([`Drawing::abandon`]). The two
//! above are provable: the viewer has stopped wanting the answer, so finishing buys nothing. The
//! third is a draw whose answer is still wanted and which somebody has decided not to wait for —
//! the owner's *"warn the user and allow the user to abort, however don't block"*. It is offered
//! only behind [`Drawing::overlong`], which is the warning, so the key never changes meaning
//! without the window having said so first; and it stays outside the rule above because a host
//! may not decide it, [`WARN`] being the one clock this module reads and it decides nothing.
//!
//! **An abandoned draw is answered to nobody**, which is trap 20 and is the half that is easy to
//! get wrong: `viewer_core::Rendered::Failed` records a page as answered for — the scheduler stops
//! asking, deliberately, because a rasteriser that refused this page at this size will refuse it
//! again — and reporting a *failure* for a draw this host merely chose not to finish would freeze
//! the page. So [`Finished::outcome`] is an `Option` and `None` means nothing is owed.
//!
//! # How a host learns that a frame has landed
//!
//! It asks, on a timer that does not exist while nothing is being drawn. **Pulled rather than
//! pushed, because one of the two toolkits cannot be pushed to**: `viewer-qt`'s C++ owns the
//! `Host` for the life of `QApplication::exec` and Rust never calls a Qt object, which is what
//! keeps that crate to one hand-written `unsafe` token (ADRs 0470, 0519, 0526). It is the shape
//! [`crate::Clock`] and `viewer-qt`'s accessibility drain already have, for the same reason: the
//! interval is this crate's decision and the timer is the toolkit's.
//!
//! [`POLL`] is the interval and [`Drawing::interval`] is `None` at rest, so a window with
//! nothing being drawn wakes for this exactly never.
//!
//! # The one place a host does not pull, and why the launch is that place
//!
//! A poll asks the toolkit's loop for a turn, and at launch the toolkit's loop is inside its own
//! first frame and does not give one. Measured (ADR 0678): page one of a five-page document draws
//! in 3.3 ms and `viewer-gtk` waited **57 to 61 ms** for it, because GSK's first frame holds the
//! main loop for that long under `Xvfb`'s software Vulkan — so the whole of the toolkit's most
//! expensive frame landed *in front of* page one instead of beside it, and the launch cost 53 ms
//! against 9.5 where it had rasterised inside the allocation. `viewer-qt` showed none of it, which
//! is what says the fault is the toolkit's first frame rather than this arrangement.
//!
//! [`Drawing::settle`] is the answer and it is deliberately small: a host with **nothing on the
//! screen yet** waits for the page rather than polling for it, for at most [`SETTLE`] over
//! the whole launch. Nothing is interrupted, so a page that outlasts the budget arrives through the
//! poll exactly as before; what the budget buys is that page one is in the toolkit's first frame
//! rather than its second.
//!
//! # A page that draws for seconds is shown as it is built
//!
//! A draw still running [`GLIMPSE_AFTER`] after it was handed over is asked for its picture so
//! far, and again every [`GLIMPSE_EVERY`] until it lands: [`render_cpu::Glance`] is the flag, and
//! what comes back is the page drawn through its first so many commands, finished as the page will
//! be ([`render_cpu::Glimpse`]). [`Drawing::partial`] holds the latest, [`Drawing::glimpsed`] says
//! a new one has arrived, and [`over_frames`] puts it where the page belongs, so a window shows the
//! page filling in rather than a blank for the length of the draw — the project owner's "step by
//! step … better than waiting". **A look changes nothing the viewer is told**: the `RenderReady` is
//! the finished raster as before, and a partial is shown only for the request in flight, at the
//! size the arrangement now places that page at. ADR 1825.

use std::collections::VecDeque;
use std::ops::Range;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use pdf_render::{
    DisplayList, Interrupt, Raster, RasterFormat, Rasterizer as _, TargetSpec, Transform,
};
use render_cpu::{CpuRasterError, CpuRasterizer, Glance, Glimpse};
use viewer_core::{FrameView, PageGeometry, PagePixels, RenderRequest, Rendered};

use crate::oversize::Window;

/// What one drawing needs to know about the page it was asked for.
///
/// [`viewer_core::RenderRequest`] is the request every tier-1 host holds, and for as long as
/// there were only tier-1 hosts it was this module's only shape. The two windows on
/// `viewer-confined`'s boundary hold the same three facts — which page, which marks, which target —
/// in a type of their own, because no viewer asked them for the pixels and so there is nobody their
/// request answers to. (A host may name such a request itself and use that type all the same:
/// `viewer_core::RenderToken::of_the_host`, ADR 10460.) The arrangement — one job in flight, a queue
/// keyed by page, the two rules for taking the thread back — is the same on both sides of that
/// difference, and a second copy of it is where two hosts stop agreeing, which is this crate's own
/// reason to exist.
///
/// So the *request* is the parameter and the arrangement is not: implement this for whatever a
/// host queues, and [`Drawing`] treats it exactly as it treats the viewer's own.
pub trait DrawRequest: Send + 'static {
    /// Which page this drawing is of — with [`Self::document`], the identity [`Drawing::ask`]
    /// replaces a queued request by, and the one it raises the interrupt for.
    fn page(&self) -> usize;
    /// Which document that page is of, for a window holding more than one.
    ///
    /// **Page zero of two documents is two pages**, and a window with tabs asks for both: the
    /// document opened beside the first is drawn, and the first is asked for again the moment it is
    /// given back the front. Keyed by page alone, the second request took the first's place, the
    /// viewer went on holding the first's token, and the tab it belonged to never drew — found by
    /// driving a window with three documents open (ADR 1275). `None` for a host that draws one
    /// document, which is every host this trait had before tabs.
    fn document(&self) -> Option<viewer_core::DocumentId> {
        None
    }
    /// The marks to draw.
    fn list(&self) -> &Arc<DisplayList>;
    /// The pixels to draw them into, and the transform to them.
    fn target(&self) -> TargetSpec;
    /// Which state of the document's ink [`Self::list`] was drawn from: with the page and the
    /// document, the identity of the picture, which a lane prices and remembers a refusal by
    /// (`viewer_core::RenderRequest::ink` says why the list alone cannot be that identity).
    ///
    /// Equal for two requests means the same marks; a host that cannot know the viewer's count
    /// counts the lists it was sent of a page instead, which errs only towards a new picture.
    fn ink(&self) -> u64;
    /// Whether the marks are a first look, which is no picture of the page itself under the same ink
    /// (`viewer_core::RenderRequest::first_look`). No, where a host takes none.
    fn first_look(&self) -> bool {
        false
    }
}

impl DrawRequest for RenderRequest {
    fn page(&self) -> usize {
        self.page
    }

    fn document(&self) -> Option<viewer_core::DocumentId> {
        Some(self.document)
    }

    fn list(&self) -> &Arc<DisplayList> {
        &self.list
    }

    fn target(&self) -> TargetSpec {
        self.target
    }

    fn ink(&self) -> u64 {
        self.ink
    }

    fn first_look(&self) -> bool {
        self.first_look
    }
}

/// One page's rasterisation, on its way to the drawing thread.
#[derive(Debug)]
struct Job<R> {
    /// Everything the drawing needs; a [`DrawRequest`] is self-contained on purpose.
    request: R,
    /// The flag the toolkit's thread raises to take this thread back.
    interrupt: Interrupt,
    /// The flag it raises to see the page so far — see [`GLIMPSE_AFTER`].
    glance: Glance,
    /// Which job this is, so that a glimpse arriving after its job is known for a stale one.
    serial: u64,
    /// The page already drawn through all but its last part while it was read, where this is
    /// the request it was drawn for (ADR 1855): finished rather than drawn.
    ahead: Option<render_cpu::Underway>,
    /// The rows of the target the window shows, where the host said ([`Drawing::ask_showing`]):
    /// drawn first, as a band of their own, and the rest of the page after (ADR 1868).
    seen: Option<Range<u32>>,
    /// The part of the target to draw instead of all of it, for a page zoomed past its window
    /// ([`Drawing::ask_window`], `crate::oversize`, ADRs 1892, 1930).
    window: Option<Window>,
}

/// One page's rasterisation, on its way back.
#[derive(Debug)]
struct Done<R> {
    request: R,
    /// `None` where the interrupt came back instead of a picture — see [`Finished::outcome`].
    outcome: Option<Rendered>,
    /// See [`Finished::declined`].
    declined: Vec<viewer_core::Declined>,
    cost: Duration,
    /// [`Job::window`], where the job drew one.
    window: Option<Window>,
}

/// The job the toolkit's thread is waiting on, as it remembers it.
#[derive(Debug)]
struct InFlight {
    /// Which request, so that [`Drawing::ask`] can tell a newer one for the same page.
    page: usize,
    /// Which document that page is of, for the same reason ([`DrawRequest::document`]).
    document: Option<viewer_core::DocumentId>,
    /// When it was handed over, which is what [`Finished::waited`] is measured from.
    asked: Instant,
    /// Raised where the viewer has stopped wanting the answer, and never otherwise.
    interrupt: Interrupt,
    /// Asked on the poll once the draw has run [`GLIMPSE_AFTER`], every [`GLIMPSE_EVERY`].
    glance: Glance,
    /// When it was last asked, `None` before the first time.
    glanced: Option<Instant>,
    /// [`Job::serial`], which the glimpses coming back carry.
    serial: u64,
    /// The target the page is drawn at, which a glimpse's rows are rows of.
    target: TargetSpec,
    /// The rows of it the window shows, where the host said ([`Drawing::ask_showing`]), until
    /// the glimpses have shown every one of them finished.
    seen: Option<Range<u32>>,
    /// [`Job::window`], which a glimpse's rows are then rows of.
    window: Option<Window>,
}

/// The page being drawn, as it stood at the last glimpse of it.
///
/// Rows a strip has not answered for yet are transparent, so a window shows its own ground there
/// rather than a colour the page has not been given.
#[derive(Debug)]
pub struct Partial {
    page: usize,
    document: Option<viewer_core::DocumentId>,
    raster: PagePixels,
    /// Per run of rows answered for: its first row, its height, and how far through the page's
    /// commands it had got.
    bands: Vec<(u32, u32, usize, usize)>,
    /// The part of the page's target these pixels are, where the draw is of a window
    /// ([`Drawing::ask_window`]); `None` for the whole target.
    window: Option<Window>,
}

impl Partial {
    /// The part of the page's target this is a picture of, where the draw is of a window (ADR
    /// 1892) — which [`over_frames`] leaves to [`crate::oversize::Oversized`] to place.
    #[must_use]
    pub fn window(&self) -> Option<Window> {
        self.window
    }

    /// Which page this is a picture of.
    #[must_use]
    pub fn page(&self) -> usize {
        self.page
    }

    /// Which document that page is of, where the request said ([`DrawRequest::document`]).
    #[must_use]
    pub fn document(&self) -> Option<viewer_core::DocumentId> {
        self.document
    }

    /// The pixels, at the target the page is being drawn at.
    #[must_use]
    pub fn raster(&self) -> &PagePixels {
        &self.raster
    }

    /// How much of the page's drawing these pixels hold, weighted by the rows each strip owns —
    /// what a window's bar shows once the page has been read and is being drawn.
    #[must_use]
    pub fn fraction(&self) -> f64 {
        let rows = f64::from(self.raster.height.max(1));
        self.bands
            .iter()
            .map(|&(_, height, drawn, of)| {
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "a share of a command count, for a bar"
                )]
                let share = if of == 0 {
                    1.0
                } else {
                    drawn as f64 / of as f64
                };
                share * f64::from(height)
            })
            .sum::<f64>()
            / rows
    }

    /// Writes a strip's rows in, where they fit the target; a glimpse that does not is dropped.
    fn take(&mut self, glimpse: &Glimpse) {
        let stride = (self.raster.width as usize).saturating_mul(4);
        let start = (glimpse.top as usize).saturating_mul(stride);
        let end = start.saturating_add(glimpse.rows.data.len());
        if glimpse.rows.width != self.raster.width || end > self.raster.data.len() {
            return;
        }
        if let Some(rows) = self.raster.rows_mut().get_mut(start..end) {
            rows.copy_from_slice(&glimpse.rows.data);
        }
        let band = (glimpse.top, glimpse.rows.height, glimpse.drawn, glimpse.of);
        // A run of rows replaces every run it covers: a band drawn first answers in its own strips
        // as it goes and then once whole, and counting both would count its rows twice.
        let end = glimpse.top.saturating_add(glimpse.rows.height);
        self.bands
            .retain(|held| held.0 < glimpse.top || held.0.saturating_add(held.1) > end);
        self.bands.push(band);
    }

    /// Whether every row of `rows` has been shown finished — drawn through every command of the
    /// page.
    fn finished_over(&self, rows: &Range<u32>) -> bool {
        let mut finished: Vec<(u32, u32)> = self
            .bands
            .iter()
            .filter(|&&(_, _, drawn, of)| drawn >= of)
            .map(|&(top, height, _, _)| (top, top.saturating_add(height)))
            .collect();
        finished.sort_unstable();
        let mut reached = rows.start;
        for (top, end) in finished {
            if top > reached {
                break;
            }
            reached = reached.max(end);
        }
        reached >= rows.end
    }
}

/// A lane beside the drawing thread: one that draws a window's pages somewhere else and hands
/// back what it drew, or hands a request back for the drawing thread where it will not draw it
/// (ADR 2070).
///
/// **A trait here and its implementation elsewhere**, because the lane there is is the graphics
/// device read back (`viewer_device::renderer::ReadBack`, ADR 2049's G1 and Q1) and this crate may
/// not name a device: the confined worker's graph runs through it, and ADR 2053 keeps `wgpu` out of
/// that. A window that holds no lane draws every page on the drawing thread, exactly as before.
///
/// **What it hands back is answered by the same code as the drawing thread's pages**
/// (`NativeWindow::take_the_drawn`), so the stand-ins, the oversized windows and the answer to the
/// core cannot tell the two lanes apart — which is what `Rendered::Raster` was for.
pub trait PageLane<R: DrawRequest = RenderRequest>: std::fmt::Debug {
    /// Takes `request` to draw, or hands it back where the drawing thread is to draw it.
    ///
    /// `shown` is the part of the page the viewport shows where that is less than the page: a
    /// lane may draw it ahead of the page and hand it back in [`Handed::windows`] (ADR 2322).
    fn offer(&mut self, request: R, shown: Option<Window>) -> Option<R>;
    /// What the lane has finished since it was last asked, and the requests it hands back — after
    /// waiting at most `settle` for a page in flight, which only a window with nothing on the
    /// screen yet passes ([`Drawing::settle`]'s reason, and its budget, [`SETTLE`]).
    fn collect(&mut self, settle: Option<Duration>) -> Handed<R>;
    /// The drawing thread drew `request` in `cost`: the processor's price for the next forecast.
    fn processor_drew(&mut self, request: &R, cost: Duration);
    /// When the window should look again, or `None` while nothing is out — [`Drawing::interval`]'s
    /// rule, so a window at rest wakes for this exactly never.
    fn interval(&self) -> Option<Duration>;
    /// What the title says about the lane that drew the page in front, where it is owed — ADR
    /// 1831's sentence, and `None` where the lane drew it.
    fn title(&self) -> Option<&str>;
}

/// What a [`PageLane`] hands back to the window.
#[derive(Debug)]
pub struct Handed<R = RenderRequest> {
    /// The pages it drew, answered as the drawing thread's are.
    pub finished: Vec<Finished<R>>,
    /// The windows it drew ahead of their pages, each the part of its page the viewport showed
    /// when the page was offered: a picture of the request until the page lands, and no answer
    /// to the viewer (ADR 2322).
    pub windows: Vec<(Finished<R>, Window)>,
    /// The requests it hands to the drawing thread: refused, predicted slower, or with no device.
    pub back: Vec<R>,
    /// What changed about the lane that a person is told: on the terminal and in the status line.
    pub said: Vec<String>,
    /// The frames trace's lines: the adapter the device came up on, a lane chosen, a refusal in
    /// the adapter's words in full.
    pub traced: Vec<String>,
}

// Not derived: a derived `Default` would ask `R: Default`, and no request is.
impl<R> Default for Handed<R> {
    fn default() -> Self {
        Self {
            finished: Vec::new(),
            windows: Vec::new(),
            back: Vec::new(),
            said: Vec::new(),
            traced: Vec::new(),
        }
    }
}

/// One finished page, on its way to the viewer that asked for it.
#[derive(Debug)]
pub struct Finished<R = RenderRequest> {
    /// The request this answers.
    ///
    /// Handed back whole rather than as a token, because the arrival of a page's pixels means
    /// something to a host beyond the answer it owes: §12.4.4.1's transition takes its two faces
    /// from exactly this list and this target.
    pub request: R,
    /// What to tell the viewer, or **nothing at all**.
    ///
    /// `None` is a draw this host took back, and it is deliberately not
    /// [`viewer_core::Rendered::Failed`]: that one is a statement about the *page*, it sets the
    /// page's own record of what is shown, and the scheduler then stops asking. Saying it about a
    /// draw the host merely chose not to finish freezes the page (trap 20). Nothing is owed for an
    /// abandoned draw, because the token it would carry is one the viewer has already dropped.
    pub outcome: Option<Rendered>,
    /// The marks the draw left to the library's converter, in the words a host hands
    /// [`viewer_core::Command::Declined`] (ADRs 2280, 2290); empty for nearly every draw, and for
    /// one taken back.
    pub declined: Vec<viewer_core::Declined>,
    /// What drawing it cost on the drawing thread — the whole of it, abandoned or not.
    pub cost: Duration,
    /// How long the toolkit's thread waited for it, from the request being handed over.
    pub waited: Duration,
}

/// The channels to a running drawing thread, and the thread itself.
#[derive(Debug)]
struct Link<R> {
    jobs: Sender<Job<R>>,
    done: Receiver<Done<R>>,
    /// What the draw in flight shows when it is glanced at, with the job it belongs to.
    glimpses: Receiver<(u64, Glimpse)>,
    /// Joined on the way out, so the thread ends with the window rather than being abandoned.
    thread: Option<std::thread::JoinHandle<()>>,
}

impl<R> Drop for Link<R> {
    /// Ends the thread by taking its work away, then waits for it.
    ///
    /// **Dropping the sender is the signal**, which is why there is no stop flag: `recv` on a
    /// channel with no senders returns an error and the loop ends. A join that panicked is ignored
    /// deliberately — this runs while the window is closing, and a second panic there would
    /// replace whatever the first one said.
    fn drop(&mut self) {
        let (jobs, _) = channel();
        drop(std::mem::replace(&mut self.jobs, jobs));
        if let Some(thread) = self.thread.take() {
            drop(thread.join());
        }
    }
}

/// A host's half of the arrangement: what is queued, what is being drawn, and the thread drawing
/// it.
///
/// Lives on the toolkit's thread and never leaves it.
///
/// Generic over what a host queues — see [`DrawRequest`] — and `viewer_core::RenderRequest` is
/// the default because the two tier-1 windows are the population this was built for. A field or
/// a binding written `viewer_host::Drawing` means exactly what it meant before the parameter
/// existed.
#[derive(Debug)]
pub struct Drawing<R: DrawRequest = RenderRequest> {
    /// `None` until the first request, which is `CLAUDE.md` section 2's startup rule: a thread
    /// spawned as the window is built is a cost on the launch path, and a thread spawned by the
    /// first page that needs drawing is not.
    link: Option<Link<R>>,
    /// The job the thread is inside, or `None` while it is idle.
    in_flight: Option<InFlight>,
    /// What has been asked for and not yet handed over.
    ///
    /// **A queue rather than one slot**, which is where this differs from `viewer-ui`'s composer
    /// and is forced by the tier: that host draws Table 29's whole arrangement into one window
    /// raster and a superseded frame is simply not drawn, while this one is asked for each page
    /// separately and *owes an answer for every one of them* — a request dropped on the floor is a
    /// page whose outstanding request is never satisfied and which therefore never draws again.
    ///
    /// Each with the rows of its target the window shows, where the host said
    /// ([`Drawing::ask_showing`]).
    queued: VecDeque<(R, Option<Range<u32>>, Option<Window>)>,
    /// Pages drawn on this thread because there was no other one — see [`Drawing::dispatch`].
    landed: Vec<Finished<R>>,
    /// Windows of pages zoomed past them, finished — see
    /// [`Drawing::windows`].
    windows: Vec<(Finished<R>, Window)>,
    /// The page in flight as it stood at its last glimpse — see [`Drawing::partial`].
    partial: Option<Partial>,
    /// Whether a glimpse has arrived since a host last asked [`Drawing::glimpsed`].
    fresh: bool,
    /// The page whose rows the window shows have all been shown finished, and how long after it
    /// was asked for, until a host asks [`Drawing::seen_drawn`].
    seen_drawn: Option<(usize, Duration)>,
    /// The next [`Job::serial`].
    serial: u64,
    /// Page one drawn while it was read, until the request it was drawn for is dispatched —
    /// see [`Drawing::draw_ahead`].
    ahead: Option<crate::loading::Ahead>,
    /// How many pages were finished from such a drawing.
    finished_ahead: u32,
    /// How much of [`SETTLE`] has been spent waiting — see [`Drawing::settle`].
    ///
    /// **Time actually spent blocked, and nothing else.** A launch's budget is a bound on how long
    /// the window may decline to answer, so what fills it is waiting rather than elapsing: a
    /// thousand-page document whose §7.5 cross-reference table takes fourteen milliseconds to read
    /// has not spent any of this, because during those milliseconds there was nothing in flight to
    /// wait for.
    spent: Duration,
}

/// How long a host waits before asking whether the drawing thread has finished.
///
/// **A millisecond, and the number is bounded from both sides rather than picked.** From
/// below: what a poll costs is one `try_recv` on an empty channel, and the timer does not
/// exist at all while nothing is being drawn ([`Drawing::interval`]), so a window at rest pays
/// nothing. From above: this interval is added to every page's latency, and the median page of
/// `doc/pdf.js`'s first pages draws in about two milliseconds — so a poll at one refresh
/// period, the obvious alternative, would be most of a median page turn again.
///
/// A module constant rather than `Drawing`'s own, since the type became generic: an associated
/// constant on a generic type cannot be named without saying which `Drawing` it is of, and this
/// number is the same for every one of them.
pub const POLL: Duration = Duration::from_millis(1);

/// The whole of what a window with nothing on the screen may spend waiting for page one.
///
/// **One 60 Hz refresh, and it is a budget for the launch rather than a per-page timeout** —
/// see [`Drawing::settle`], which is the only thing that reads it and which a host calls with
/// what is left of it. The two sides of the choice:
///
/// - *why wait at all*: a poll cannot be dispatched while the toolkit's own main loop is
///   inside its first frame, and that frame is the expensive one — GTK's is about 55 ms under
///   `Xvfb`'s software Vulkan, which page one waited through in full (ADR 0678).
/// - *why no longer than this*: the wait is time in which the window answers nothing, and one
///   refresh is the longest that is invisible. It is also where the corpus puts the
///   population: at twice device scale 93.9% of `doc/pdf.js`'s first pages draw inside one
///   60 Hz period (ADR 0657), so this admits page one to the toolkit's first frame for nearly
///   all of them and gives up on the rest rather than growing to fit them — the slowest of the
///   957 takes 252 ms and a document written to be expensive takes 27 600, so no bound reaches
///   those without becoming a freeze.
pub const SETTLE: Duration = Duration::from_nanos(1_000_000_000 / 60);

/// How long a draw runs before the window tells the person that it is running.
///
/// **A clock, and ADR 0657 refused one — so the difference between the two is the whole of the
/// argument for this number.** What that decision refused is a *deadline*: a duration after which
/// the program abandons a draw by itself. No such duration exists, because nothing separates the
/// two populations. Measured again for this constant with `viewer-confined`'s
/// `examples/host_draw` at twice device scale over `doc/pdf.js`'s 957 first pages: the median
/// draws in 1.8 ms, the 99th percentile in 85.6 ms and the slowest in 315.9 ms, while a
/// 1567-byte document written to be expensive draws for 27 600 ms (ADR 0650). The legitimate
/// tail runs continuously up to its own end, so a deadline placed anywhere inside it throws away
/// pages somebody asked for.
///
/// This decides nothing, which is why a number is admissible here and was not there. It is when a
/// *sentence* appears; the abort behind the sentence is the person's, through
/// [`crate::keys::Key::Escape`]. So the cost of firing on a page somebody wanted is one line of
/// chrome they ignore, and the cost of a deadline firing on it is the page. The two are not
/// comparable, and nothing here is interrupted when this passes.
///
/// **A second**, which is three times the slowest of those 957 and above every one of them —
/// 0.00% at half of it — and is about where a person stops assuming that a window is working. It
/// is deliberately not tuned finer: what it has to clear is the *legitimate* population, and on
/// the other side a document chooses its own cost, so nothing is bought by moving it closer to
/// either.
///
/// **What it is not is a claim that a slower page is hostile.** A person may magnify a legitimate
/// page until it draws for seconds, and this will say so; that is a sentence about the wait
/// rather than about the document, and [`crate::status::still_drawing`] is worded for that.
pub const WARN: Duration = Duration::from_secs(1);

/// How long a draw runs before the window asks to see it as it stands.
///
/// **Half of [`WARN`], and the population that decides it is `WARN`'s own**: over `doc/pdf.js`'s
/// 957 first pages at twice device scale the slowest draws in 315.9 ms and none at all outlasts
/// half a second, so no page of that population is ever looked at — and a look is a cost on the
/// draw (ADR 1825). Below it, a page that is about to arrive whole would be shown half-drawn for
/// the moment before it did, which is a flicker rather than progress. Above it, the page this was
/// built for — a drawing that draws for six seconds — is blank for longer than a person waits
/// before assuming the window is stuck.
pub const GLIMPSE_AFTER: Duration = Duration::from_millis(500);

/// How often a draw past [`GLIMPSE_AFTER`] is looked at again.
///
/// **Four times a second**: often enough that a page filling in reads as moving, and rare enough
/// that the looks cost the draw little — each copies the target's rows and finishes them on the
/// drawing thread, which ADR 1825 measures on the owner's drawing.
pub const GLIMPSE_EVERY: Duration = Duration::from_millis(250);

impl<R: DrawRequest> Default for Drawing<R> {
    fn default() -> Self {
        Self {
            link: None,
            in_flight: None,
            queued: VecDeque::new(),
            landed: Vec::new(),
            windows: Vec::new(),
            partial: None,
            fresh: false,
            seen_drawn: None,
            serial: 0,
            ahead: None,
            finished_ahead: 0,
            spent: Duration::ZERO,
        }
    }
}

impl<R: DrawRequest> Drawing<R> {
    /// A host that has drawn nothing yet, and has no thread.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether `request` would be finished from the page drawn while it was read rather than
    /// drawn (ADR 1855) — which keeps it on this thread whatever lane a window would otherwise
    /// give it, because that frame is already all but drawn (ADR 2070).
    #[must_use]
    pub fn finishes_ahead(&self, request: &R) -> bool {
        self.ahead
            .as_ref()
            .is_some_and(|ahead| ahead.holds(request.list(), request.target()))
    }

    /// How many pages were finished from the drawing made while they were read. Zero after a page that
    /// was read for long says that its early drawing was made for nothing.
    #[must_use]
    pub const fn finished_ahead(&self) -> u32 {
        self.finished_ahead
    }

    /// Hands over page one as it was drawn while it was read (ADR 1855): the request for it at
    /// the target it was drawn at is finished from it rather than drawn, and every other request
    /// is drawn as before.
    pub fn draw_ahead(&mut self, ahead: crate::loading::Ahead) {
        self.ahead = Some(ahead);
    }

    /// Takes a request the viewer has made, and starts it where the thread is free.
    ///
    /// **This is the first half of the rule at the head of this module**: a request for a page one
    /// is already being drawn for is the viewer having replaced that page's outstanding request,
    /// so the draw in flight is answering a question nobody holds any more and the thread is taken
    /// back for the new one. Nothing about cost is asked, and no clock is read.
    pub fn ask(&mut self, request: R) {
        self.ask_showing(request, None);
    }

    /// [`Self::ask`], for a request of which the window shows only `seen`, the rows of its target
    /// that lie inside the viewport (`seen_rows`): those rows are drawn first as a band of their
    /// own and shown the moment they are drawn, and the rest of the page after, into the one page
    /// raster the viewer is answered with (ADR 1868).
    ///
    /// **The viewer is asked nothing new and told nothing new**: the request is for the whole page
    /// and its answer is the whole page, so every other host on this boundary reads both as before.
    /// What changes is the order the drawing thread draws the page's rows in, and that the rows a
    /// person is looking at are on the screen, finished, before the rows nobody is.
    pub fn ask_showing(&mut self, request: R, seen: Option<Range<u32>>) {
        if let Some(in_flight) = self.in_flight.as_ref()
            && in_flight.page == request.page()
            && in_flight.document == request.document()
        {
            in_flight.interrupt.raise();
        }
        // A queued request for the same page is dead for the same reason and has not cost anything
        // yet; it is replaced rather than drawn and thrown away.
        self.queued.retain(|(queued, _, _)| {
            queued.page() != request.page() || queued.document() != request.document()
        });
        self.queued.push_back((request, seen, None));
        self.dispatch();
    }

    /// [`Self::ask`], for the part `window` of a request's target: a page zoomed past its window,
    /// drawn as much as the window shows of it (`crate::oversize`, ADRs 1892, 1930).
    ///
    /// **The same arrangement as every other request**: one job in flight, a newer request for the
    /// page taking the thread back from it, glimpses of it as it is drawn. What comes back is
    /// [`Self::windows`]'s and not [`Self::collect`]'s, because it is not the viewer's answer: a
    /// host told the viewer it took this page's list (`viewer_core::Rendered::Listed`), and the
    /// pixels are the host's own to place.
    pub fn ask_window(&mut self, request: R, window: Window) {
        if let Some(in_flight) = self.in_flight.as_ref()
            && in_flight.page == request.page()
            && in_flight.document == request.document()
        {
            in_flight.interrupt.raise();
        }
        self.queued.retain(|(queued, _, _)| {
            queued.page() != request.page() || queued.document() != request.document()
        });
        self.queued.push_back((request, None, Some(window)));
        self.dispatch();
    }

    /// The windows ([`Self::ask_window`]) that have finished or been abandoned since this was last
    /// asked, each with the part of the target it is — a `None` outcome is abandoned, as in
    /// [`Finished::outcome`].
    pub fn windows(&mut self) -> Vec<(Finished<R>, Window)> {
        std::mem::take(&mut self.windows)
    }

    /// Which page the drawing thread is inside, where it is inside one.
    ///
    /// Asked by a host so that it can answer [`Self::superseded`]: whether Table 29's arrangement
    /// still shows a page is `viewer_core::Query::PageGeometry`'s answer, and this crate holds no
    /// viewer to ask.
    #[must_use]
    pub fn inside(&self) -> Option<usize> {
        self.in_flight.as_ref().map(|in_flight| in_flight.page)
    }

    /// Which document the page [`Self::inside`] names is of, where the request said.
    ///
    /// Asked beside it because `viewer_core::Query::PageGeometry` answers about the *focused*
    /// document: a draw for a tab behind it is not measured against the front's arrangement, and
    /// taking the thread back from one would leave its tab with a request nothing answers.
    #[must_use]
    pub fn inside_document(&self) -> Option<viewer_core::DocumentId> {
        self.in_flight
            .as_ref()
            .and_then(|in_flight| in_flight.document)
    }

    /// The second half of the rule: takes the thread back from a page the arrangement has stopped
    /// showing.
    ///
    /// `shown` is what `viewer_core::Query::PageGeometry` answered for [`Self::inside`] — a page
    /// the arrangement does not show has no place on the screen and answers
    /// `viewer_core::Answer::None`. Ignored where nothing is being drawn, and where the interrupt
    /// is already up.
    ///
    /// **What abandoning cannot cost, and the one thing it can.** The page the viewer stopped
    /// showing lost its outstanding request with its place in the arrangement, so nothing is owed
    /// and nothing freezes: coming back to that page rebuilds the entry, interprets it again and
    /// asks again. The one case where `shown` is false for another reason is a page whose
    /// *re-interpretation* has newly failed, and there the picture already on the screen is left
    /// exactly as it is — this host answers nothing, so `viewer_core` neither records the page as
    /// shown nor drops the pixels it is holding, and a later interpretation that succeeds issues a
    /// fresh request. That is strictly better than the alternative trap 20 names.
    ///
    /// Which page has been in flight for longer than [`WARN`], where one has.
    ///
    /// **The third reason a host looks at this type, and the only one that reads a clock.** The
    /// two above it decide whether to take the thread back and are exact; this one decides
    /// nothing at all — it is the question a host asks so that it can put
    /// [`crate::status::still_drawing`] in front of a person, which is the *warn* half of the
    /// owner's "warn the user and allow the user to abort, however don't block". [`WARN`] carries
    /// the argument for the duration and for why a clock is admissible here.
    ///
    /// A host asks it on the poll it already has ([`Self::interval`]), so nothing new wakes for
    /// it and a window with nothing being drawn never asks at all.
    #[must_use]
    pub fn overlong(&self) -> Option<usize> {
        self.overlong_after(WARN)
    }

    /// [`Self::overlong`] against a stated wait rather than the shipped one.
    ///
    /// **Private because the wait is a policy and the policy is one for all three windows**: a
    /// host that could choose its own would be a host whose Escape key changed meaning at a
    /// different moment from its neighbours', which is what [`crate::keys`] exists to prevent. It
    /// is separate from the constant so that a *test* can ask the mechanical question without
    /// asserting anything about a clock — ADR 0714's rule, and this is the only method here that
    /// reads one.
    fn overlong_after(&self, wait: Duration) -> Option<usize> {
        self.in_flight
            .as_ref()
            .filter(|in_flight| !in_flight.interrupt.raised() && in_flight.asked.elapsed() >= wait)
            .map(|in_flight| in_flight.page)
    }

    /// Takes the drawing thread back because the **person** asked — the abort half of the pair.
    ///
    /// This is the third and last thing that raises the interrupt, and it is the only one that is
    /// not derivable from the viewer's own state: the two rules at the head of this module say
    /// when a finished picture would be worth nothing, and this one says that somebody looking at
    /// the window has decided they would rather not wait for a picture that *is* still worth
    /// something. So it is deliberately not automatic, it is offered only where
    /// [`Self::overlong`] has already put a sentence on the screen, and a host asks for it from
    /// [`crate::keys::WindowAct::AbortDrawing`].
    ///
    /// **What it costs the page is nothing that lasts, for the reason [`Self::superseded`]
    /// states.** An abandoned draw is answered to nobody (trap 20), so `viewer_core` neither
    /// records the page as shown nor drops the pixels it is holding, and the page keeps whatever
    /// picture it had. It draws again as soon as the view changes, because a changed view is a
    /// new request with a new token — which is also why this does **not** empty the queue behind
    /// it: the pages waiting there are innocent of this one's cost, and a person who meant to stop
    /// them too has the key again a moment later.
    ///
    /// Answers which page it took back, or `None` where nothing was being drawn — which is the
    /// race between the key and the last command of the draw, and is a page the person can have.
    pub fn abandon(&mut self) -> Option<usize> {
        let in_flight = self.in_flight.as_ref()?;
        if in_flight.interrupt.raised() {
            return None;
        }
        in_flight.interrupt.raise();
        Some(in_flight.page)
    }

    /// Answers whether it raised an interrupt, for the trace.
    pub fn superseded(&mut self, shown: bool) -> bool {
        if shown {
            return false;
        }
        let Some(in_flight) = self.in_flight.as_ref() else {
            return false;
        };
        if in_flight.interrupt.raised() {
            return false;
        }
        in_flight.interrupt.raise();
        true
    }

    /// Takes whatever has finished, and starts the next thing that is waiting.
    ///
    /// Everything in the answer is owed to the viewer except a [`Finished`] whose
    /// [`outcome`](Finished::outcome) is `None`, which is owed to nobody.
    pub fn collect(&mut self) -> Vec<Finished<R>> {
        self.look();
        let mut finished = std::mem::take(&mut self.landed);
        let mut arrived = Vec::new();
        if let Some(link) = self.link.as_ref() {
            // A thread that has gone is a thread this cannot restart from here; `dispatch` is
            // where that is noticed, so nothing here distinguishes an empty channel from a closed
            // one.
            while let Ok(done) = link.done.try_recv() {
                arrived.push(done);
            }
        }
        for done in arrived {
            let asked = self.in_flight.take().map(|in_flight| in_flight.asked);
            self.partial = None;
            self.land(done, asked, &mut finished);
        }
        self.dispatch();
        finished
    }

    /// Puts one finished job where it is owed: a window to [`Self::windows`], every other draw to
    /// `finished`.
    fn land(&mut self, done: Done<R>, asked: Option<Instant>, finished: &mut Vec<Finished<R>>) {
        let window = done.window;
        let finished_job = landed(done, asked);
        match window {
            Some(window) => self.windows.push((finished_job, window)),
            None => finished.push(finished_job),
        }
    }

    /// Takes in what the draw in flight has shown, and asks it again when a look is due.
    ///
    /// On the poll a host already runs while something is drawn, so nothing new wakes for it.
    fn look(&mut self) {
        self.look_after(GLIMPSE_AFTER, GLIMPSE_EVERY);
    }

    /// [`Self::look`] against stated waits rather than the shipped ones — private for
    /// [`Self::overlong_after`]'s reason, so that a test asks the mechanical question without
    /// asserting anything about a clock (ADR 0714).
    fn look_after(&mut self, after: Duration, every: Duration) {
        let Some(in_flight) = self.in_flight.as_mut() else {
            return;
        };
        if let Some(link) = self.link.as_ref() {
            while let Ok((serial, glimpse)) = link.glimpses.try_recv() {
                // A glimpse of a job that has since landed or been replaced shows nothing the
                // window is still waiting for.
                if serial != in_flight.serial {
                    continue;
                }
                let partial = self.partial.get_or_insert_with(|| Partial {
                    page: in_flight.page,
                    document: in_flight.document,
                    raster: PagePixels::new(Raster {
                        width: in_flight.target.width,
                        height: in_flight.target.height,
                        format: RasterFormat::Rgba8,
                        data: vec![
                            0;
                            (in_flight.target.width as usize)
                                .saturating_mul(in_flight.target.height as usize)
                                .saturating_mul(4)
                        ],
                    }),
                    bands: Vec::new(),
                    window: in_flight.window,
                });
                partial.take(&glimpse);
                self.fresh = true;
                if in_flight
                    .seen
                    .take_if(|seen| partial.finished_over(seen))
                    .is_some()
                {
                    self.seen_drawn = Some((in_flight.page, in_flight.asked.elapsed()));
                }
            }
        }
        let due = !in_flight.interrupt.raised()
            && in_flight.asked.elapsed() >= after
            && in_flight
                .glanced
                .is_none_or(|glanced| glanced.elapsed() >= every);
        if due {
            in_flight.glance.ask();
            in_flight.glanced = Some(Instant::now());
        }
    }

    /// The page being drawn as it stood at its last glimpse, where it has been looked at.
    ///
    /// Only ever the request in flight: the partial goes when its draw lands, is abandoned or is
    /// replaced, so a window that shows it shows the page it is waiting for. [`over_frames`] is
    /// where it goes on the screen.
    #[must_use]
    pub fn partial(&self) -> Option<&Partial> {
        self.partial.as_ref()
    }

    /// Whether a glimpse has arrived since this was last asked — which is when a window repaints
    /// for one, and never otherwise.
    pub fn glimpsed(&mut self) -> bool {
        std::mem::take(&mut self.fresh)
    }

    /// The page in flight whose rows the window shows have all been shown finished since this was
    /// last asked, and how long after the request — once a draw, for a window's trace: the moment
    /// a person looking at the window has the page they asked for, before the page has landed
    /// (ADR 1868).
    pub fn seen_drawn(&mut self) -> Option<(usize, Duration)> {
        self.seen_drawn.take()
    }

    /// [`Self::collect`], having first waited for the page in flight out of a `budget`.
    ///
    /// **For a window that has not put a frame on the screen yet, and for nothing else.** A host
    /// that has presented something owes a person a live window and must not block its toolkit's
    /// loop at all; a host that has presented nothing has no frame to spoil and no input to lose,
    /// and the thing it is waiting for is the only thing it exists to show. ADR 0678 is the
    /// measurement that put this here and [`SETTLE`] is what a host passes.
    ///
    /// **`budget` is the whole launch's rather than this call's**, which is why the accounting is
    /// here and not in the two hosts: Table 29's arrangement asks for every page it shows, so a
    /// column asks two or three times before the first frame and a per-call bound would multiply
    /// by however many pages a document chose to open in. A host calls this with the same
    /// [`SETTLE`] each time and the remainder shrinks.
    ///
    /// **This is not a deadline on the drawing and takes no thread back.** Nothing is interrupted
    /// and nothing is abandoned: a page still unfinished when the budget runs out stays in flight
    /// and arrives through [`Self::interval`]'s poll exactly as it did before, one toolkit frame
    /// later. So the two conditions in this module's head are still the only two that raise an
    /// interrupt, and the automatic deadline ADR 0657 refused is still refused.
    pub fn settle(&mut self, budget: Duration) -> Vec<Finished<R>> {
        let left = budget.saturating_sub(self.spent);
        let arrived = match (self.in_flight.as_ref(), self.link.as_ref()) {
            // Nothing in flight, or no thread because `dispatch` fell back to drawing on this one
            // — in both cases whatever there is to have is already in `landed` or in the channel,
            // and a `recv_timeout` here would be a window frozen for the budget over nothing.
            (Some(_), Some(link)) if !left.is_zero() => {
                let began = Instant::now();
                let arrived = link.done.recv_timeout(left).ok();
                self.spent = self.spent.saturating_add(began.elapsed());
                arrived
            }
            _ => None,
        };
        if let Some(done) = arrived {
            let asked = self.in_flight.take().map(|in_flight| in_flight.asked);
            self.partial = None;
            let mut landed_here = Vec::new();
            self.land(done, asked, &mut landed_here);
            self.landed.extend(landed_here);
        }
        self.collect()
    }

    /// How long the host should wait before asking again, or `None` while there is nothing to ask
    /// about.
    ///
    /// **`None` is the whole of what keeps this off a resting window**: a host arms a one-shot from
    /// this and arms nothing where it answers `None`, so a window showing a drawn page wakes for
    /// this exactly never.
    #[must_use]
    pub fn interval(&self) -> Option<Duration> {
        let waiting = self.in_flight.is_some()
            || !self.queued.is_empty()
            || !self.landed.is_empty()
            || !self.windows.is_empty();
        waiting.then_some(POLL)
    }

    /// Hands the next queued request to the thread, spawning one if this is the first.
    ///
    /// **The fallback draws on the calling thread and is not a second policy.** A machine that will
    /// not spawn a thread, or a thread that has ended under this one, would otherwise leave a page
    /// with an outstanding request nothing will ever answer — and a page that never draws again is
    /// worse than a page drawn slowly. What that arm gives up is the ability to be interrupted,
    /// which is what a host without a second thread has to give up anyway; it is the arrangement
    /// this module replaced, reached only where the arrangement is unavailable.
    fn dispatch(&mut self) {
        while self.in_flight.is_none() {
            let Some((request, seen, window)) = self.queued.pop_front() else {
                return;
            };
            let watched = seen.clone();
            if self.link.is_none() {
                self.link = spawn();
            }
            let interrupt = Interrupt::new();
            let glance = Glance::new();
            let asked = Instant::now();
            let page = request.page();
            let document = request.document();
            // A window's glimpses are rows of the window, so it is the target they are sized by.
            let target = window.map_or(request.target(), |window| {
                window.target_of(request.target())
            });
            let serial = self.serial;
            self.serial = self.serial.wrapping_add(1);
            // A new draw is a new picture; the last one's glimpses are of something else.
            self.partial = None;
            let ahead = self
                .ahead
                .as_ref()
                .filter(|_| window.is_none())
                .and_then(|ahead| ahead.take_for(request.list(), target));
            if ahead.is_some() {
                self.finished_ahead = self.finished_ahead.saturating_add(1);
            }
            let job = Job {
                request,
                interrupt: interrupt.clone(),
                glance: glance.clone(),
                serial,
                ahead,
                seen,
                window,
            };
            let returned = match self.link.as_ref() {
                Some(link) => link.jobs.send(job).err().map(|refused| refused.0),
                None => Some(job),
            };
            let Some(job) = returned else {
                self.in_flight = Some(InFlight {
                    page,
                    document,
                    asked,
                    interrupt,
                    glance,
                    glanced: None,
                    serial,
                    target,
                    seen: watched,
                    window,
                });
                return;
            };
            self.link = None;
            let done = draw(job, None);
            let mut landed_here = Vec::new();
            self.land(done, Some(asked), &mut landed_here);
            self.landed.extend(landed_here);
        }
    }
}

/// One finished job, with what the wait cost added to what the drawing cost.
///
/// `asked` is `None` only for a job whose record the host has already taken, which cannot happen
/// while there is one job in flight at a time — the wait is reported as zero rather than guessed.
fn landed<R>(done: Done<R>, asked: Option<Instant>) -> Finished<R> {
    Finished {
        request: done.request,
        outcome: done.outcome,
        declined: done.declined,
        cost: done.cost,
        waited: asked.map_or(Duration::ZERO, |asked| asked.elapsed()),
    }
}

/// Starts the drawing thread, and hands back the channels to it.
///
/// `None` where the machine refused the spawn, which [`Drawing::dispatch`] answers by drawing the
/// page itself.
fn spawn<R: DrawRequest>() -> Option<Link<R>> {
    let (jobs, incoming) = channel::<Job<R>>();
    let (outgoing, done) = channel::<Done<R>>();
    let (shown, glimpses) = channel::<(u64, Glimpse)>();
    let thread = std::thread::Builder::new()
        .name("page rasteriser".to_owned())
        .spawn(move || draw_until_told_to_stop(&incoming, &outgoing, &shown))
        .ok()?;
    Some(Link {
        jobs,
        done,
        glimpses,
        thread: Some(thread),
    })
}

/// The drawing thread's whole life: draw what is asked for and send it back.
///
/// Ends when the host drops its sender, which is when the window is closing.
fn draw_until_told_to_stop<R: DrawRequest>(
    jobs: &Receiver<Job<R>>,
    done: &Sender<Done<R>>,
    shown: &Sender<(u64, Glimpse)>,
) {
    while let Ok(job) = jobs.recv() {
        // A send that fails is a host that has gone, and there is nobody left to draw for.
        if done.send(draw(job, Some(shown))).is_err() {
            return;
        }
    }
}

/// One page, drawn.
///
/// **A rasteriser per job rather than one held across them**, which costs nothing — `CpuRasterizer`
/// is a handful of settings and no state — and buys the one thing this needs:
/// [`CpuRasterizer::interruptible`] takes the flag by value, and a flag that outlived the draw it
/// was raised for would abandon the *next* page before it had drawn a command.
///
/// **`render-cpu` by name rather than a `Rasterizer` behind a parameter**, and that is the same
/// decision ADR 0650 took one layer down: it is the only backend in this tree that can be
/// interrupted at all, because the loop is ours and a hostile document arrives in it as data. A
/// device backend was deliberately given no such method rather than one it would ignore, so a
/// parameter here would be a choice between one implementation and one that silently could not
/// stop.
///
/// **`shown` is `None` only for the draw on the host's own thread** ([`Drawing::dispatch`]'s
/// fallback), which nobody can glance at because the thread that would ask is the one drawing.
fn draw<R: DrawRequest>(job: Job<R>, shown: Option<&Sender<(u64, Glimpse)>>) -> Done<R> {
    let Job {
        request,
        interrupt,
        glance,
        serial,
        ahead,
        seen,
        window,
    } = job;
    let began = Instant::now();
    if let Some(window) = window {
        return draw_window(&request, window, interrupt, (shown, glance, serial))
            .into_done(request, began, window);
    }
    // Page one drawn while it was read is finished here, from the list it was read into; a page
    // whose drawing ahead cannot be its picture is drawn whole below, as every page is (ADR 1855).
    if let Some(Ok(finished)) = ahead.map(|ahead| ahead.finish(request.list())) {
        return Done {
            request,
            outcome: Some(Rendered::Raster(finished.raster)),
            declined: said(&finished.declined),
            cost: began.elapsed(),
            window: None,
        };
    }
    // The rows the window shows first, as a look of their own, where it shows less than half the
    // page (ADR 1868) — and then the page whole, as before, which is the frame. A page whose band
    // was drawn is not glanced at again: its rows on the screen are finished, a look at the page
    // part-way would put them back part-way, and the rest of it is off the screen.
    let band = shown
        .zip(seen.and_then(|seen| band_of(request.target(), &seen)))
        .is_some_and(|(shown, band)| {
            draw_band(
                request.list(),
                request.target(),
                &band,
                &interrupt,
                (shown, &glance, serial),
            )
        });
    let mut rasteriser = CpuRasterizer::new().interruptible(interrupt);
    if let Some(shown) = shown.filter(|_| !band) {
        let shown = shown.clone();
        rasteriser = rasteriser.showing(glance, move |glimpse| {
            // A host that has gone has nobody to show.
            let _ = shown.send((serial, glimpse));
        });
    }
    let outcome = match rasteriser.rasterize(request.list(), request.target()) {
        Ok(raster) => Some(Rendered::Raster(raster)),
        // **Asked of the error rather than of the flag**, which is not fastidiousness: the flag can
        // go up in the moment between the last command and the return, and a page that was finished
        // before it did is a page this window can show.
        Err(problem) if was_interrupted(&problem) => None,
        // Trap 5: a host that quietly kept the previous page would be telling a person something
        // false about this one.
        Err(problem) => Some(Rendered::Failed(problem.to_string())),
    };
    Done {
        request,
        outcome,
        declined: said(rasteriser.declined()),
        cost: began.elapsed(),
        window: None,
    }
}

/// What the marks a draw left to the library's converter are called where a host says them — the
/// condition and `render_cpu::UnionDecline`'s own sentence (ADR 2290).
#[must_use]
pub fn said(declined: &[render_cpu::UnionDecline]) -> Vec<viewer_core::Declined> {
    declined
        .iter()
        .map(|decline| viewer_core::Declined::new(decline.condition, decline))
        .collect()
}

/// What drawing a window came to, before it is a [`Done`]: the outcome, and what the draw declined.
struct WindowDrawn(Option<Rendered>, Vec<viewer_core::Declined>);

impl WindowDrawn {
    fn into_done<R>(self, request: R, began: Instant, window: Window) -> Done<R> {
        Done {
            request,
            outcome: self.0,
            declined: self.1,
            cost: began.elapsed(),
            window: Some(window),
        }
    }
}

/// The part `window` of a request's target, drawn as a target of its own (ADR 1892).
///
/// `CpuRasterizer` draws every target from the marks that reach it (ADR 1841), so a window deep
/// inside a page costs the marks it shows and not the page. Glimpsed like any draw, its rows the
/// window's. An interrupt is `None`, as everywhere in this module, and a failure is said.
fn draw_window<R: DrawRequest>(
    request: &R,
    window: Window,
    interrupt: Interrupt,
    (shown, glance, serial): (Option<&Sender<(u64, Glimpse)>>, Glance, u64),
) -> WindowDrawn {
    let mut rasteriser = CpuRasterizer::new().interruptible(interrupt);
    if let Some(shown) = shown {
        let shown = shown.clone();
        rasteriser = rasteriser.showing(glance, move |glimpse| {
            // A host that has gone has nobody to show.
            let _ = shown.send((serial, glimpse));
        });
    }
    let outcome =
        match rasteriser.rasterize_window(request.list(), request.target(), window.shown()) {
            Ok(raster) => Some(Rendered::Raster(raster)),
            Err(problem) if was_interrupted(&problem) => None,
            Err(problem) => Some(Rendered::Failed(problem.to_string())),
        };
    WindowDrawn(outcome, said(rasteriser.declined()))
}

/// The rows of `target` a viewport `viewport_height` device pixels tall shows, where the
/// arrangement places the page at `geometry` — what a host hands [`Drawing::ask_showing`] for a
/// request, from `viewer_core::Query::PageGeometry`'s answer for its page.
///
/// `None` where the arrangement places the page at another size than the target's — the request
/// is then not for the page the window shows — or where the viewport shows none of its rows. A row
/// `r` of the target is on the screen at `geometry.origin.1 + r`.
#[must_use]
pub fn seen(
    target: TargetSpec,
    geometry: PageGeometry,
    viewport_height: u32,
) -> Option<Range<u32>> {
    ((geometry.width, geometry.height) == (target.width, target.height))
        .then(|| seen_rows(geometry.origin.1, target.height, viewport_height))
        .flatten()
}

/// The rows of a raster `height` rows tall, placed at `origin_y` in a viewport `viewport_height`
/// rows tall, that the viewport shows.
fn seen_rows(origin_y: f32, height: u32, viewport_height: u32) -> Option<Range<u32>> {
    // Rows are counted in whole pixels, the first a row any part of which is inside the viewport
    // and the last likewise, so the band never leaves a sliver of the window undrawn.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "a page's origin is a few thousand pixels either side of the viewport, and the \
                  clamp to the raster's rows comes before the cast"
    )]
    let row = |y: f32| y.clamp(0.0, height as f32) as u32;
    let top = row((-origin_y).floor());
    #[expect(
        clippy::cast_precision_loss,
        reason = "a viewport is a few thousand pixels tall"
    )]
    let bottom = row((viewport_height as f32 - origin_y).ceil());
    (top < bottom).then_some(top..bottom)
}

/// The rows of `target` to draw first for a window showing `seen` of them — the rows it shows —
/// or `None` where it shows half the page or more.
///
/// **Half, because the band is paid for twice.** The band is a look and not the frame: the page is
/// then drawn whole as before, so what the band costs is added to the frame's landing and bought
/// back only in how soon the rows a person is looking at are finished. On the owner's drawing the
/// processor's whole draw is about half planning — the strip planner reads every command's extent,
/// on one thread — and a band showing half the page or more costs nearly what the page does
/// (ADR 1868, `examples/band_first`). Every page at its fit is here, so a launch's first frame is
/// never drawn twice.
///
/// **A page zoomed past its window is not drawn whole at all** (`crate::oversize`, ADR 1930), so
/// the page that reaches this is one a window of would cost more than: a tall page a few notches
/// into a wide window, whose rows the window shows are under half of it and whose columns are all
/// of it, or a neighbour scrolled mostly out of a continuous arrangement.
fn band_of(target: TargetSpec, seen: &Range<u32>) -> Option<Range<u32>> {
    let shown = u64::from(seen.end.saturating_sub(seen.start));
    let rows = seen.start.min(target.height)..seen.end.min(target.height);
    (!rows.is_empty() && shown.saturating_mul(2) < u64::from(target.height)).then_some(rows)
}

/// The rows `rows` of `target`, as a target of their own: the page's transform with the band's
/// first row moved to the top.
fn band_target(target: TargetSpec, rows: &Range<u32>) -> TargetSpec {
    #[expect(
        clippy::cast_precision_loss,
        reason = "`rasterize` refuses a target beyond MAX_EXTENT = 2^24, which f32 holds exactly"
    )]
    let first = rows.start as f32;
    TargetSpec {
        width: target.width,
        height: rows.end.saturating_sub(rows.start),
        transform: target.transform.then(Transform::translate(0.0, -first)),
    }
}

/// The rows `band` of `target` that a window shows, drawn as a target of their own and sent to
/// `shown` the moment they are finished, with every glance at them meanwhile answered with their
/// rows where they belong in the page (ADR 1868).
///
/// **A look, and not part of the frame.** The band is drawn at its own origin, so where a curve
/// crosses its edge its rows are the page's only very nearly — the reason the processor's planner
/// cuts a page only where no curve crosses (ADRs 0139, 1819, 1837) — and so the frame the viewer
/// is answered with is the page drawn whole afterwards, exactly as before. Answers `false` where
/// the band was interrupted or failed: the whole draw then says which, as it always did.
fn draw_band(
    list: &DisplayList,
    target: TargetSpec,
    band: &Range<u32>,
    interrupt: &Interrupt,
    (shown, glance, serial): (&Sender<(u64, Glimpse)>, &Glance, u64),
) -> bool {
    let (sending, first) = (shown.clone(), band.start);
    let drawn = CpuRasterizer::new()
        .interruptible(interrupt.clone())
        .showing(glance.clone(), move |mut glimpse| {
            glimpse.top = glimpse.top.saturating_add(first);
            // A host that has gone has nobody to show.
            let _ = sending.send((serial, glimpse));
        })
        .rasterize(list, band_target(target, band));
    let Ok(rows) = drawn else {
        return false;
    };
    let of = list.commands().len();
    // A host that has gone has nobody to show.
    let _ = shown.send((
        serial,
        Glimpse {
            top: band.start,
            rows,
            drawn: of,
            of,
        },
    ));
    true
}

/// The frames a window shows: the viewer's, with the page being drawn put where it belongs as it
/// stands.
///
/// `geometry` is `viewer_core::Query::PageGeometry`'s answer for a page, which this crate holds no
/// viewer to ask. **The partial is shown only where the arrangement places that page at the size
/// it is being drawn at**, which is what makes it the page the window is waiting for rather than a
/// picture from before a zoom; and only for `focused`, the document in front, because a draw for a
/// tab behind it belongs to that tab. It takes the place of the page's pixels at this size — a
/// frame being drawn again under a new ink — and is added where the viewer holds nothing yet,
/// which is a first frame.
///
/// **A frame of another size stays, under it** (ADR 1868): the page at its last magnification,
/// which `crate::stand_in::placed` scales to the extent the page has now, is shown wherever the
/// partial holds no rows yet — the rows of a page drawn band first that are still to come, the
/// strips of one drawn in painting order that have not answered — and the partial over it, so a
/// look is a picture only of the rows it has drawn and the stand-in is a picture of the rest.
#[must_use]
pub fn over_frames<'a>(
    mut frames: Vec<FrameView<'a>>,
    partial: Option<&'a Partial>,
    focused: viewer_core::DocumentId,
    geometry: impl FnOnce(usize) -> Option<PageGeometry>,
) -> Vec<FrameView<'a>> {
    // A window's picture is placed by `crate::oversize`, at the part of the page it is of.
    let Some(partial) = partial.filter(|partial| {
        partial.window.is_none() && partial.document.is_none_or(|of| of == focused)
    }) else {
        return frames;
    };
    let Some(placed) = geometry(partial.page).filter(|placed| {
        (placed.width, placed.height) == (partial.raster.width, partial.raster.height)
    }) else {
        return frames;
    };
    let shown = FrameView {
        page: partial.page,
        raster: &partial.raster,
        origin: placed.origin,
    };
    let size = (partial.raster.width, partial.raster.height);
    match frames.iter().position(|frame| frame.page == partial.page) {
        Some(at)
            if frames
                .get(at)
                .is_some_and(|frame| (frame.raster.width, frame.raster.height) == size) =>
        {
            if let Some(frame) = frames.get_mut(at) {
                *frame = shown;
            }
        }
        // Drawn after the stand-in, so a window painting in order puts the partial over it.
        Some(at) => frames.insert(at.saturating_add(1), shown),
        None => {
            frames.push(shown);
            frames.sort_by_key(|frame| frame.page);
        }
    }
    frames
}

/// Whether what the rasteriser refused with is the interrupt coming back.
fn was_interrupted(problem: &CpuRasterError) -> bool {
    matches!(
        problem,
        CpuRasterError::Target(pdf_render::BackendError::Interrupted)
    )
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use pdf_render::{
        BlendMode, Color, Command as Mark, DisplayList, FillRule, Paint, Path as MarkPath,
        PathCommand, Point, Transform,
    };
    use pdf_render::{Rasterizer as _, TargetSpec};
    use viewer_core::{Command, DocumentId, Event, FrameView, RenderRequest, Rendered, Viewer};

    use super::{Drawing, Finished, POLL, Partial, SETTLE, WARN, over_frames};

    /// How long a test waits for a thread before calling it stuck.
    ///
    /// Generous on purpose: these run beside three other rounds on a shared machine, and a
    /// timeout tight enough to be a measurement would be a measurement of the load (749).
    const GIVE_UP: Duration = Duration::from_mins(2);

    /// A document committed in `doc/`, which every checkout has — the same one
    /// `viewer-core/tests/headless.rs` opens, and for the same reason: the corpus is an optional
    /// submodule and a test that skipped itself silently would be worse than no test.
    fn a_real_request() -> RenderRequest {
        let path: PathBuf =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN001-BPC.pdf");
        let bytes = std::fs::read(&path).expect("the document is committed beside this crate");
        let mut viewer = Viewer::new(600, 800, 1.0);
        let events: Vec<Event> = viewer
            .handle(Command::Open {
                id: DocumentId(1),
                bytes: bytes.into(),
                password: None,
                fragment: None,
            })
            .collect();
        events
            .into_iter()
            .find_map(|event| match event {
                Event::NeedsRender(request) => Some(request),
                _ => None,
            })
            .expect("opening a five-page document asks for its first page")
    }

    /// The same request, aimed at another page and over another display list.
    ///
    /// **The token stays the one the viewer minted**, since nothing here compares two tokens: what
    /// [`Drawing`] keys on is the page, and what a test asserts is the page.
    fn like(request: &RenderRequest, page: usize, list: &Arc<DisplayList>) -> RenderRequest {
        RenderRequest {
            page,
            list: Arc::clone(list),
            ..request.clone()
        }
    }

    /// A display list holding `fills` page-covering fills, at the request's own size.
    ///
    /// The construction `crates/viewer-confined/tests/support/amplification.rs` writes as a file,
    /// built here directly: nothing bounds the number of commands in a list, so what a page costs
    /// to draw is chosen by choosing how many of them to state (ADR 0650).
    fn amplified(request: &RenderRequest, fills: usize) -> Arc<DisplayList> {
        let size = request.list.page_size;
        let mut list = DisplayList::new(size);
        let mut path = MarkPath::new();
        path.push(PathCommand::MoveTo(Point::new(0.0, 0.0)));
        path.push(PathCommand::LineTo(Point::new(size.width, 0.0)));
        path.push(PathCommand::LineTo(Point::new(size.width, size.height)));
        path.push(PathCommand::LineTo(Point::new(0.0, size.height)));
        path.push(PathCommand::Close);
        let path = Arc::new(path);
        for _ in 0..fills {
            list.push(Mark::Fill {
                path: Arc::clone(&path),
                transform: Transform::IDENTITY,
                paint: Paint::Solid(Color::rgb(0.1, 0.25, 0.5)),
                fill_rule: FillRule::NonZero,
                clip: None,
                mask: None,
                blend: BlendMode::Normal,
            });
        }
        Arc::new(list)
    }

    /// Waits until something has been drawn, so that a test measures a drawing and not a
    /// scheduler.
    fn wait(drawing: &mut Drawing) -> Vec<Finished> {
        let began = Instant::now();
        loop {
            let finished = drawing.collect();
            if !finished.is_empty() {
                return finished;
            }
            assert!(
                began.elapsed() < GIVE_UP,
                "the drawing thread never answered"
            );
            std::thread::sleep(POLL);
        }
    }

    /// The point of the module: a page asked for comes back drawn, from somewhere else.
    #[test]
    fn a_page_asked_for_comes_back_as_a_raster() {
        let request = a_real_request();
        let mut drawing = Drawing::new();
        drawing.ask(request.clone());
        let finished = wait(&mut drawing);
        assert_eq!(finished.len(), 1);
        assert_eq!(finished[0].request.token, request.token);
        assert!(matches!(finished[0].outcome, Some(Rendered::Raster(_))));
    }

    /// `CLAUDE.md` section 2: nothing on the launch path that page one does not need.
    ///
    /// A host that has been built and asked for nothing has no thread and wants no wakeup.
    #[test]
    fn no_thread_exists_until_a_page_is_asked_for() {
        // Annotated because nothing else here constrains the request type: the default parameter
        // applies in a type position, which an expression is not.
        let drawing: Drawing = Drawing::new();
        assert!(drawing.link.is_none());
        assert_eq!(drawing.interval(), None);
    }

    /// ADR 0678: a window with nothing on the screen waits for page one rather than polling for
    /// it — and *waiting* is what is asserted, never how long it took.
    ///
    /// **No clock is in the assertions, and the previous shape's was** (ADR 0714): it passed
    /// [`SETTLE`] itself, so it asserted that 16.7 ms of wall clock was enough for a
    /// real page — true alone, and false whenever sibling rounds took the drawing thread's
    /// core, which is 749's rule arriving in a unit test: a duration on a shared machine
    /// measures the machine. What the requirement actually states is structural, and three
    /// choices state it that way:
    ///
    /// - **the test never polls** — no loop, no sleep — so a page in the answer can only have
    ///   arrived through the one `settle` call. That call *is* the requirement.
    /// - **the budget is the test's give-up bound, not [`SETTLE`]**: whether one
    ///   refresh suffices today is the machine's business; that the budget is spent once over
    ///   a launch, and that running it out abandons nothing, are the two tests below.
    /// - **the page is expensive on purpose**, so it provably cannot be finished in the gap
    ///   between `ask` and `settle` — which is what makes the pre-settle polling shape fail
    ///   here deterministically instead of slipping through a scheduler race (trap 13: this
    ///   test was run against that shape planted, `settle` degenerated to `collect`, and
    ///   failed every run, quiet and loaded alike).
    ///
    /// The last assertion is the wait itself having happened, which a poll never records
    /// however lucky its timing. It is skipped where no thread exists, because a machine that
    /// refuses the spawn draws on the calling thread inside `ask` — a launch that waited for
    /// nothing because there was nothing to wait for.
    #[test]
    fn a_launch_waits_for_page_one_instead_of_polling_for_it() {
        let request = a_real_request();
        let mut drawing = Drawing::new();
        drawing.ask(like(&request, 0, &amplified(&request, 5_000)));
        let finished = drawing.settle(GIVE_UP);
        assert_eq!(
            finished.len(),
            1,
            "one settle answered page one, with no poll in between"
        );
        assert_eq!(finished[0].request.token, request.token);
        assert!(matches!(finished[0].outcome, Some(Rendered::Raster(_))));
        if drawing.link.is_some() {
            assert!(
                drawing.spent > Duration::ZERO,
                "the wait itself happened inside the call"
            );
        }
    }

    /// And the budget is a budget rather than a deadline: a page that outlasts it is still being
    /// drawn, and the host's poll is still what brings it back.
    #[test]
    fn a_page_that_outlasts_the_budget_is_not_taken_back() {
        let request = a_real_request();
        let mut drawing = Drawing::new();
        drawing.ask(like(&request, 0, &amplified(&request, 20_000)));
        assert!(
            drawing.settle(Duration::ZERO).is_empty(),
            "nothing had finished"
        );
        assert_eq!(drawing.inside(), Some(0), "and it is still being drawn");
        assert_eq!(drawing.interval(), Some(POLL));
        let finished = wait(&mut drawing);
        assert!(
            matches!(finished[0].outcome, Some(Rendered::Raster(_))),
            "no interrupt was raised, so the page came back whole"
        );
    }

    /// And the budget is the launch's rather than the call's.
    ///
    /// Table 29's `OneColumn` asks for every page it shows, so a window asks two or three times
    /// before its first frame; a bound that started again on each call would multiply by however
    /// many pages a document chose to open in. Asserted on what was *spent* rather than on a
    /// clock, which is 749's rule.
    #[test]
    fn the_budget_is_spent_once_over_a_whole_launch() {
        let request = a_real_request();
        let mut drawing = Drawing::new();
        drawing.ask(like(&request, 0, &amplified(&request, 20_000)));
        assert!(
            drawing.settle(SETTLE).is_empty(),
            "the page outlasted the budget"
        );
        assert!(drawing.spent >= SETTLE, "and spent the whole of it");
        let spent = drawing.spent;
        assert!(drawing.settle(SETTLE).is_empty());
        assert_eq!(drawing.spent, spent, "so a second call waited for nothing");
    }

    /// A settle on a host that has asked for nothing is a settle that returns at once.
    ///
    /// The one that would hurt is a `recv_timeout` on a channel nobody will send to, which is a
    /// window frozen for the budget at every launch that has yet to ask for a page.
    #[test]
    fn a_settle_before_anything_is_asked_for_waits_for_nothing() {
        // Annotated for `no_thread_exists_until_a_page_is_asked_for`'s reason.
        let mut drawing: Drawing = Drawing::new();
        let began = Instant::now();
        assert!(drawing.settle(Duration::from_secs(30)).is_empty());
        assert!(began.elapsed() < GIVE_UP, "it did not wait for the budget");
    }

    /// And a window showing a drawn page goes back to wanting none.
    #[test]
    fn a_window_at_rest_asks_for_no_wakeups() {
        let mut drawing = Drawing::new();
        drawing.ask(a_real_request());
        assert_eq!(drawing.interval(), Some(POLL));
        let _ = wait(&mut drawing);
        assert_eq!(drawing.interval(), None);
    }

    /// The rule's first half: a newer request for the same page takes the thread back, and the
    /// draw it took back is answered to **nobody**.
    ///
    /// **Trap 20 is the assertion that matters.** A `Rendered::Failed` here would set that page's
    /// record of what is shown and stop the scheduler ever asking again, which is a freeze rather
    /// than a report.
    #[test]
    fn a_newer_request_for_a_page_takes_the_thread_back_and_owes_nothing() {
        let request = a_real_request();
        let expensive = amplified(&request, 20_000);
        let mut drawing = Drawing::new();
        drawing.ask(like(&request, 0, &expensive));
        drawing.ask(like(&request, 0, &request.list));
        let (mut abandoned, mut drawn) = (0_usize, 0_usize);
        let began = Instant::now();
        while drawn == 0 {
            for finished in drawing.collect() {
                match finished.outcome {
                    None => abandoned += 1,
                    Some(Rendered::Raster(_)) => drawn += 1,
                    Some(other) => panic!("the page refused to draw: {other:?}"),
                }
            }
            assert!(began.elapsed() < GIVE_UP, "nothing was ever drawn");
            std::thread::sleep(POLL);
        }
        assert_eq!(abandoned, 1, "the superseded draw was not taken back");
    }

    /// The rule's second half: a page Table 29's arrangement has stopped showing.
    #[test]
    fn a_page_that_left_the_arrangement_takes_the_thread_back() {
        let request = a_real_request();
        let expensive = amplified(&request, 20_000);
        let mut drawing = Drawing::new();
        drawing.ask(like(&request, 0, &expensive));
        assert_eq!(drawing.inside(), Some(0));
        assert!(drawing.superseded(false), "the interrupt was not raised");
        assert!(
            !drawing.superseded(false),
            "one draw was interrupted twice, so the trace would count two"
        );
        let finished = wait(&mut drawing);
        assert_eq!(finished.len(), 1);
        assert!(
            finished[0].outcome.is_none(),
            "an abandoned draw owes the viewer nothing"
        );
    }

    /// The warning fires on a draw that has outlasted the wait, and on nothing else.
    ///
    /// **No clock is asserted, which is ADR 0714's rule and matters more here than anywhere else
    /// in this module**: this is the one question that reads one. The two bounds are chosen so
    /// that neither can be wrong on a loaded machine — nothing in this suite has been drawing for
    /// an hour, and everything in it has been drawing for at least no time at all — and what is
    /// left in between is [`WARN`] itself, which is a policy rather than a mechanism.
    #[test]
    fn a_draw_is_warned_about_only_once_it_has_outlasted_the_wait() {
        let request = a_real_request();
        let mut drawing = Drawing::new();
        drawing.ask(like(&request, 0, &amplified(&request, 20_000)));
        assert_eq!(drawing.inside(), Some(0));
        assert_eq!(
            drawing.overlong_after(Duration::from_hours(1)),
            None,
            "no draw in this suite has been running for an hour"
        );
        assert_eq!(
            drawing.overlong_after(Duration::ZERO),
            Some(0),
            "and every draw has been running for at least no time at all"
        );
        assert!(
            WARN > Duration::ZERO && WARN < Duration::from_hours(1),
            "the shipped wait is between the two bounds this asserts"
        );
        assert_eq!(drawing.abandon(), Some(0));
        let _ = wait(&mut drawing);
    }

    /// A window drawing nothing warns about nothing, before a page and after one.
    #[test]
    fn a_window_that_is_not_drawing_warns_about_nothing() {
        let mut drawing = Drawing::new();
        assert_eq!(drawing.overlong_after(Duration::ZERO), None);
        drawing.ask(a_real_request());
        let _ = wait(&mut drawing);
        assert_eq!(
            drawing.overlong_after(Duration::ZERO),
            None,
            "the page had finished, so there was nothing to warn about"
        );
    }

    /// The person's abort takes the thread back, and — trap 20 — owes the viewer nothing.
    ///
    /// The third assertion is the one that keeps the sentence honest: a draw already interrupted
    /// is not warned about again, so a window cannot go on offering a key for work it has already
    /// stopped.
    #[test]
    fn the_persons_abort_takes_the_thread_back_and_owes_nothing() {
        let request = a_real_request();
        let mut drawing = Drawing::new();
        drawing.ask(like(&request, 0, &amplified(&request, 20_000)));
        assert_eq!(drawing.abandon(), Some(0), "the interrupt was not raised");
        assert_eq!(
            drawing.abandon(),
            None,
            "one draw was stopped twice, so the window would say so twice"
        );
        assert_eq!(
            drawing.overlong_after(Duration::ZERO),
            None,
            "a draw already stopped is not still being warned about"
        );
        let finished = wait(&mut drawing);
        assert_eq!(finished.len(), 1);
        assert!(
            finished[0].outcome.is_none(),
            "an abandoned draw owes the viewer nothing"
        );
    }

    /// An abort stops the draw the person was warned about and **nothing behind it**.
    ///
    /// Table 29's column asks for every page it shows, so the queue holds pages that have cost
    /// nothing yet; emptying it would leave each of them with an outstanding request nothing will
    /// ever answer, which is the freeze `every_page_of_an_arrangement_is_answered` is about.
    #[test]
    fn an_abort_leaves_the_pages_queued_behind_it_to_draw() {
        let request = a_real_request();
        let mut drawing = Drawing::new();
        drawing.ask(like(&request, 0, &amplified(&request, 20_000)));
        drawing.ask(like(&request, 1, &request.list));
        assert_eq!(drawing.abandon(), Some(0));
        let mut answered: Vec<(usize, bool)> = Vec::new();
        let began = Instant::now();
        while answered.len() < 2 {
            for finished in drawing.collect() {
                answered.push((finished.request.page, finished.outcome.is_some()));
            }
            assert!(began.elapsed() < GIVE_UP, "the queued page never drew");
            std::thread::sleep(POLL);
        }
        answered.sort_unstable();
        assert_eq!(
            answered,
            vec![(0, false), (1, true)],
            "the stopped page owes nothing and the one behind it was drawn"
        );
    }

    /// A key pressed a moment after the draw finished takes nothing back.
    #[test]
    fn an_abort_with_nothing_in_flight_stops_nothing() {
        let mut drawing: Drawing = Drawing::new();
        assert_eq!(drawing.abandon(), None);
    }

    /// A page the arrangement still shows is left alone, whatever it costs.
    #[test]
    fn a_page_the_arrangement_still_shows_is_left_alone() {
        let request = a_real_request();
        let mut drawing = Drawing::new();
        drawing.ask(request);
        assert!(!drawing.superseded(true));
        let finished = wait(&mut drawing);
        assert!(matches!(finished[0].outcome, Some(Rendered::Raster(_))));
    }

    /// Table 29's column asks for several pages at once and **every one of them is owed an
    /// answer**: a request dropped for want of a free thread is a page whose outstanding request
    /// is never satisfied, and which therefore never draws again.
    #[test]
    fn every_page_of_an_arrangement_is_answered() {
        let request = a_real_request();
        let mut drawing = Drawing::new();
        for page in 0..4 {
            drawing.ask(like(&request, page, &request.list));
        }
        let mut answered = Vec::new();
        let began = Instant::now();
        while answered.len() < 4 {
            for finished in drawing.collect() {
                assert!(finished.outcome.is_some(), "a page was left unanswered");
                answered.push(finished.request.page);
            }
            assert!(began.elapsed() < GIVE_UP, "not every page was answered");
            std::thread::sleep(POLL);
        }
        answered.sort_unstable();
        assert_eq!(answered, vec![0, 1, 2, 3]);
    }

    /// A page asked for twice while the thread is busy is drawn once, not twice.
    #[test]
    fn a_queued_request_is_replaced_rather_than_drawn_and_thrown_away() {
        let request = a_real_request();
        let slow = amplified(&request, 20_000);
        let mut drawing = Drawing::new();
        // Page 0 occupies the thread; pages 1 and 1 again queue behind it.
        drawing.ask(like(&request, 0, &slow));
        drawing.ask(like(&request, 1, &request.list));
        drawing.ask(like(&request, 1, &request.list));
        assert!(drawing.superseded(false));
        let mut pages = Vec::new();
        let began = Instant::now();
        while pages.len() < 2 {
            for finished in drawing.collect() {
                pages.push(finished.request.page);
            }
            assert!(began.elapsed() < GIVE_UP, "the queue never drained");
            std::thread::sleep(POLL);
        }
        assert_eq!(pages, vec![0, 1], "page 1 was drawn twice");
    }

    /// Page zero of two documents is two pages: neither takes the other's place, and both draw.
    ///
    /// Written against what driving a window with three tabs found (ADR 1275): the document opened
    /// beside the first asked for its page zero, the first was given the front back and asked for
    /// its own, and a queue keyed by page alone dropped one of the two — so one tab never drew.
    #[test]
    fn the_same_page_of_two_documents_is_two_requests() {
        let request = a_real_request();
        let slow = amplified(&request, 20_000);
        let mut drawing = Drawing::new();
        let beside = RenderRequest {
            document: DocumentId(2),
            ..like(&request, 0, &slow)
        };
        drawing.ask(beside);
        drawing.ask(like(&request, 0, &request.list));
        assert_eq!(drawing.inside_document(), Some(DocumentId(2)));
        let mut drawn = Vec::new();
        let began = Instant::now();
        while drawn.len() < 2 {
            for finished in drawing.collect() {
                assert!(
                    matches!(finished.outcome, Some(Rendered::Raster(_))),
                    "a draw for the other document was taken back"
                );
                drawn.push(finished.request.document);
            }
            assert!(began.elapsed() < GIVE_UP, "the queue never drained");
            std::thread::sleep(POLL);
        }
        assert_eq!(drawn, vec![DocumentId(2), DocumentId(1)]);
    }

    /// A draw that is looked at shows the page in flight as it stands, at the size it is drawn
    /// at, and the picture goes when the draw does (ADR 1825).
    ///
    /// No clock is asserted, for [`a_draw_is_warned_about_only_once_it_has_outlasted_the_wait`]'s
    /// reason: the look is asked with no wait at all, and what is asserted is what comes back.
    #[test]
    fn a_draw_looked_at_shows_its_page_as_it_stands_and_the_picture_goes_with_it() {
        let request = a_real_request();
        let target = request.target;
        let mut drawing = Drawing::new();
        drawing.ask(like(&request, 0, &amplified(&request, 20_000)));
        let began = Instant::now();
        while drawing.partial().is_none() {
            drawing.look_after(Duration::ZERO, Duration::ZERO);
            assert!(
                drawing.collect().is_empty(),
                "twenty thousand fills outlast a look"
            );
            assert!(
                began.elapsed() < GIVE_UP,
                "the draw never answered the look"
            );
            std::thread::sleep(POLL);
        }
        let partial = drawing.partial().expect("the loop above ends on one");
        assert_eq!(partial.page(), 0);
        assert_eq!(
            (partial.raster().width, partial.raster().height),
            (target.width, target.height)
        );
        assert!((0.0..=1.0).contains(&partial.fraction()));
        assert!(drawing.glimpsed(), "a glimpse that arrived is said once");
        assert!(!drawing.glimpsed(), "and only once");
        assert_eq!(drawing.abandon(), Some(0));
        let _ = wait(&mut drawing);
        assert!(
            drawing.partial().is_none(),
            "the picture goes with its draw"
        );
    }

    /// A draw nobody looks at sends nothing back but its page.
    #[test]
    fn a_draw_that_lands_before_a_look_has_no_partial() {
        let mut drawing = Drawing::new();
        drawing.ask(a_real_request());
        let finished = wait(&mut drawing);
        assert!(finished.iter().all(|done| done.outcome.is_some()));
        assert!(drawing.partial().is_none());
        assert!(!drawing.glimpsed());
    }

    /// The partial goes where the arrangement places its page, and only where the arrangement
    /// places it at the size it is being drawn at, for the document in front.
    #[test]
    fn a_partial_is_shown_only_where_its_page_is_placed_at_its_size() {
        let partial = Partial {
            page: 2,
            document: Some(DocumentId(1)),
            raster: pdf_render::Raster {
                width: 4,
                height: 3,
                format: pdf_render::RasterFormat::Rgba8,
                data: vec![7; 48],
            }
            .into(),
            bands: vec![(0, 3, 5, 10)],
            window: None,
        };
        let placed = |width, height| {
            move |page: usize| {
                (page == 2).then_some(viewer_core::PageGeometry {
                    page: pdf_render::Size::new(4.0, 3.0),
                    scale: 1.0,
                    width,
                    height,
                    origin: (10.0, 20.0),
                })
            }
        };
        let shown = over_frames(Vec::new(), Some(&partial), DocumentId(1), placed(4, 3));
        assert_eq!(shown.len(), 1);
        assert_eq!((shown[0].page, shown[0].origin), (2, (10.0, 20.0)));
        assert!(
            over_frames(Vec::new(), Some(&partial), DocumentId(1), placed(8, 6)).is_empty(),
            "a page placed at another size is not the page being drawn"
        );
        assert!(
            over_frames(Vec::new(), Some(&partial), DocumentId(2), placed(4, 3)).is_empty(),
            "a draw for a tab behind is that tab's"
        );
        assert!((partial.fraction() - 0.5).abs() < 1e-9);
    }

    /// A frame from before a zoom stays under the partial, so the rows the partial has not drawn
    /// show the stand-in rather than the ground; a frame at the partial's own size is replaced
    /// (ADR 1868).
    #[test]
    fn a_partial_is_drawn_over_a_frame_of_another_size_and_replaces_one_of_its_own() {
        let raster = |width: u32, height: u32| {
            viewer_core::PagePixels::from(pdf_render::Raster {
                width,
                height,
                format: pdf_render::RasterFormat::Rgba8,
                data: vec![7; (width * height * 4) as usize],
            })
        };
        let partial = Partial {
            page: 0,
            document: Some(DocumentId(1)),
            raster: raster(8, 6),
            bands: vec![(2, 2, 10, 10)],
            window: None,
        };
        let placed = |page: usize| {
            (page == 0).then_some(viewer_core::PageGeometry {
                page: pdf_render::Size::new(4.0, 3.0),
                scale: 2.0,
                width: 8,
                height: 6,
                origin: (0.0, 0.0),
            })
        };
        let before = raster(4, 3);
        let frame = |raster| FrameView {
            page: 0,
            raster,
            origin: (0.0, 0.0),
        };
        let shown = over_frames(vec![frame(&before)], Some(&partial), DocumentId(1), placed);
        assert_eq!(shown.len(), 2, "the stand-in and the partial over it");
        assert!(std::ptr::eq(shown[0].raster, &raw const before));
        assert!(std::ptr::eq(shown[1].raster, &raw const partial.raster));
        let same = raster(8, 6);
        let shown = over_frames(vec![frame(&same)], Some(&partial), DocumentId(1), placed);
        assert_eq!(shown.len(), 1);
        assert!(std::ptr::eq(shown[0].raster, &raw const partial.raster));
    }

    /// A band that answers in its strips and then once whole is counted once, and the rows the
    /// window shows are finished only when every one of them has been drawn through every command.
    #[test]
    fn a_band_answered_twice_is_counted_once_and_finishes_the_rows_it_covers() {
        let rows = |top: u32, height: u32, drawn: usize| render_cpu::Glimpse {
            top,
            rows: pdf_render::Raster {
                width: 1,
                height,
                format: pdf_render::RasterFormat::Rgba8,
                data: vec![9; (height * 4) as usize],
            },
            drawn,
            of: 10,
        };
        let mut partial = Partial {
            page: 0,
            document: None,
            raster: pdf_render::Raster {
                width: 1,
                height: 100,
                format: pdf_render::RasterFormat::Rgba8,
                data: vec![0; 400],
            }
            .into(),
            bands: Vec::new(),
            window: None,
        };
        partial.take(&rows(40, 10, 10));
        partial.take(&rows(50, 10, 4));
        assert!(partial.finished_over(&(40..50)));
        assert!(
            !partial.finished_over(&(40..60)),
            "rows 50..60 are part-way"
        );
        partial.take(&rows(40, 30, 10));
        assert_eq!(partial.bands.len(), 1, "the whole band replaces its strips");
        assert!((partial.fraction() - 0.3).abs() < 1e-9);
        assert!(partial.finished_over(&(45..70)));
        assert!(!partial.finished_over(&(30..50)));
    }

    /// The rows a viewport shows of a page placed above, across and below it, and none of a page
    /// placed at another size than the target's.
    #[test]
    fn the_rows_a_window_shows_are_the_rows_inside_its_viewport() {
        let target = TargetSpec {
            width: 100,
            height: 4000,
            transform: Transform::IDENTITY,
        };
        let at = |y: f32, height: u32| viewer_core::PageGeometry {
            page: pdf_render::Size::new(100.0, 4000.0),
            scale: 1.0,
            width: 100,
            height,
            origin: (0.0, y),
        };
        assert_eq!(
            super::seen(target, at(-1500.0, 4000), 1000),
            Some(1500..2500)
        );
        assert_eq!(
            super::seen(target, at(-1500.5, 4000), 1000),
            Some(1500..2501)
        );
        assert_eq!(super::seen(target, at(20.0, 4000), 1000), Some(0..980));
        assert_eq!(
            super::seen(target, at(-3500.0, 4000), 1000),
            Some(3500..4000)
        );
        assert_eq!(super::seen(target, at(1200.0, 4000), 1000), None);
        assert_eq!(super::seen(target, at(-1500.0, 2000), 1000), None);
    }

    /// A window showing less than half the page has those rows drawn first, as a look of their own
    /// that is the page's own rows within ADR 1758's bound, and the frame it is answered with is
    /// the page drawn whole, byte for byte; a window showing more draws it whole (ADR 1868).
    #[test]
    fn the_rows_a_window_shows_are_drawn_first_and_the_frame_is_the_page_drawn_whole() {
        let fit = a_real_request();
        let list = &fit.list;
        // The page at three times its fit, so that a window of the fit's height shows a third.
        let target = TargetSpec {
            width: fit.target.width * 3,
            height: fit.target.height * 3,
            transform: fit.target.transform.then(Transform::scale(3.0, 3.0)),
        };
        let seen = target.height / 3..target.height * 2 / 3;
        assert_eq!(super::band_of(target, &seen), Some(seen.clone()));
        assert_eq!(super::band_of(target, &(0..target.height / 2)), None);
        let whole = render_cpu::CpuRasterizer::new()
            .rasterize(list, target)
            .expect("the page drawn whole");

        let (shown, glimpses) = std::sync::mpsc::channel();
        let glance = render_cpu::Glance::new();
        let interrupt = pdf_render::Interrupt::new();
        assert!(super::draw_band(
            list,
            target,
            &seen,
            &interrupt,
            (&shown, &glance, 7)
        ));
        let (serial, band) = glimpses
            .try_recv()
            .expect("the band is sent when it is drawn");
        assert_eq!(
            (serial, band.top, band.rows.height),
            (7, seen.start, seen.end - seen.start)
        );
        assert_eq!(band.drawn, band.of);
        let stride = (whole.width * 4) as usize;
        let rows = &whole.data[seen.start as usize * stride..seen.end as usize * stride];
        let worst = band
            .rows
            .data
            .iter()
            .zip(rows)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap_or(0);
        let differing = band
            .rows
            .data
            .as_chunks::<4>()
            .0
            .iter()
            .zip(rows.as_chunks::<4>().0)
            .filter(|(a, b)| a != b)
            .count();
        println!("band {seen:?}: {differing} pixels differ from the page's, by at most {worst}");
        assert!(
            worst <= 3,
            "the band's rows are the page's within ADR 1758's bound"
        );

        let mut drawing = Drawing::new();
        drawing.ask_showing(
            RenderRequest {
                target,
                ..fit.clone()
            },
            Some(seen),
        );
        let finished = wait(&mut drawing);
        let Some(Rendered::Raster(frame)) =
            finished.into_iter().next().and_then(|done| done.outcome)
        else {
            panic!("the page lands as a raster");
        };
        assert!(
            frame.data == whole.data,
            "the frame is the page drawn whole"
        );
        assert!(
            drawing.seen_drawn().is_some(),
            "the rows the window shows were finished before the page landed"
        );
    }
}
