//! The processor on a thread of its own, and the finished window rasters that cross back.
//!
//! **This module is [`crate::renderer`]'s argument, made a second time for the window that has no
//! graphics device.** That one exists because the device is idle for 99.85% of a frame while a
//! processor walks the display list on the calling thread; here there is no device at all and the
//! walk *is* the frame, so the case is stronger rather than weaker (ADR 0461). A `--cpu` frame run
//! to completion inside `App::present` would present nothing for the whole of it, a stand-in would
//! have to be drawn *in front of* the frame it stood in for, and the pages the other window retains
//! could not exist here at all without a thread that draws them while idle.
//!
//! # Which thread owns what
//!
//! | | the event thread | the composing thread |
//! |---|---|---|
//! | holds | [`viewer_ui::software::SoftwareSurface`], the base and the retained pages | the display lists of the frame it is drawing |
//! | does | resamples, composites the chrome, copies to the window | `render-cpu` over Table 29's arrangement |
//! | costs | a resample, measured in tens of milliseconds | a frame, measured in hundreds |
//!
//! **What crosses between them is a [`Job`] one way and a [`Finished`] the other**, and both are
//! owned: the pages by the `Arc`s that are their identity, the pixels by value. The thread never
//! sees a `Document`, a `Viewer` or an `App`, so `interpret` stays the pure function of the bytes
//! and the view state the oracle's whole comparison rests on — the same boundary
//! [`crate::renderer`] keeps, for the same reason.
//!
//! # Rule 4 is still a question here, and the render thread changed what it bounds
//!
//! On the window with a device a stand-in is three textured quads and costs the frame it stands in
//! for nothing, which is why ADR 0391 deleted rule 4 there. A resample on this surface is a window
//! of pixels walked by the processor — tens of milliseconds — and it is drawn by the thread that
//! *presents*. So it is not free, and what it can cost is no longer the whole of itself:
//!
//! - the render begins at the tick that noticed the view change and finishes `frame` later, on the
//!   other thread, whatever this one does;
//! - the resample occupies this thread for `resample`, and the true frame is presented at the first
//!   tick after **both** are done.
//!
//! So standing in costs the real frame `max(0, resample − frame)` rather than `resample`. Rule 4's
//! inequality is unchanged — `resample + period ≤ frame`, ADR 0384's form, no constant in it — and
//! what changed is its derivation: it used to say *the resample is added to the frame, so it must
//! buy the refresh it spends*, and it now says *the resample runs beside the frame, so it must be
//! finished a refresh before the frame lands or it is a picture nobody sees and a frame that is
//! late by the difference*. ADR 0461.
//!
//! # When the event thread takes this one back — ADR 0657
//!
//! `pdf_render::Interrupt` exists because nothing bounds the *number* of commands in a display
//! list (ADR 0650): 1567 bytes of PDF amplify to ten thousand page-covering fills and 27.6 s of
//! drawing. Until this module took one, nothing in the tree decided when to raise it.
//!
//! **The policy is one rule and it reads no clock.** A frame in flight is interrupted exactly
//! where a finished picture of it could be neither presented nor stood in with —
//! [`crate::stale::could_stand_in`] — which is a page turn, a resize, a re-interpretation or a
//! zoom of a column, and never a scroll or a zoom of a single page. What that costs is the
//! remainder of a frame nobody would have looked at; what a *deadline* would cost is legitimate
//! pages, because nothing predicts a draw and a document chooses its own cost: at twice device
//! scale 6.1% of `doc/pdf.js`'s first pages take longer than one 60 Hz period, the slowest of 957
//! takes 252 ms, and the amplification fixture takes 27 600 ms — so no threshold separates them.
//!
//! And the *answer* is the other half of the rule. An abandoned frame is reported to nobody:
//! `viewer_core::Rendered::Failed` marks a page shown and stops the scheduler asking again, which
//! is right for a page that will not rasterise and would freeze a page this host merely chose not
//! to finish. See [`Drawn`], and `crate::surface`'s `adopt_composed`.
//!
//! # What this thread does when nothing is asked of it
//!
//! The same thing [`crate::renderer`]'s does: one whole page at [`crate::stale::PROXY_EDGE`] per
//! idle turn, so that a page turn, a `GoTo` and a resize have pixels to show. Nothing on the launch
//! path makes one — the thread does not exist until the first job, and it draws that job first.
//!
//! # What a person sees while a frame is drawn for seconds — ADRs 1831 and 1855
//!
//! The thread draws under [`viewer_ui::software::compose_pages_watched`]'s looks and sends each
//! one back as [`Finished::Partial`]; the event thread puts it up only where the window holds no
//! picture of those pages — the first frame, a page turn — which is the device window's rule
//! (`crate::renderer::Window::shows_as_built`). And page one is drawn while it is read
//! ([`viewer_host::Ahead`]): the window puts each look up while the document opens
//! ([`Composer::show_read`]), and the first frame of that page at that target is finished from
//! the drawing rather than drawn ([`Job::ahead`]).
//!
//! # What tells the event thread that something landed
//!
//! The same wake [`crate::renderer`]'s thread sends: a finished frame and a look each wake the
//! event loop as they are sent, so the window takes them when they land rather than at the next
//! tick of the clock it keeps while a frame is out (ADRs 1926, 1936). A retained page wakes
//! nothing, as on the other surface: it is a picture for a view nobody has asked for yet.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use pdf_render::{DisplayList, Interrupt, Raster, TargetSpec, Transform};
use viewer_ui::software::{SoftwareError, SoftwareSurface};

/// One window frame the event thread asks the composing thread to draw.
///
/// Everything in it is **owned**, because it crosses a thread: each page by the `Arc` whose
/// address is its identity for as long as something pins it, and its placement travels with it
/// because it is that page's and nothing on the other side can recompute one.
#[derive(Debug)]
struct Job {
    /// Every page of Table 29's arrangement and where each goes, in the window's own pixels.
    pages: Vec<crate::stale::Placed>,
    /// The flag the event thread raises to take this thread back — see [`InFlight`].
    interrupt: Interrupt,
    /// Page one as it was drawn while it was read, where this job is that page's first frame at
    /// the target it was drawn at — finished from it rather than drawn (ADR 1855).
    ahead: Option<render_cpu::Underway>,
}

/// The job the composing thread is inside, as the event thread remembers it.
///
/// **What is new here is the last field**, and it is the whole of ADR 0657's mechanism on this
/// side: the pages so that this thread can ask whether the frame being drawn is still worth
/// anything, and the interrupt so that it can say no.
#[derive(Debug)]
struct InFlight {
    /// When it was asked for, which is what [`Landed::waited`] is measured from.
    asked: Instant,
    /// The arrangement it is drawing, for [`crate::stale::could_stand_in`].
    pages: Vec<crate::stale::Placed>,
    /// Raised where that answers `false`, and never otherwise.
    interrupt: Interrupt,
}

/// What became of a frame the composing thread was given.
///
/// **Three outcomes rather than a `Result`, because the third is not a failure**, and reporting it
/// as one would be wrong in a way the person sees. `viewer_core::Rendered::Failed` records a page
/// as answered for — `Viewer::rendered` sets `shown` to the request's own target and revision — so
/// the scheduler stops asking, deliberately, because a rasteriser that refused this page at this
/// size will refuse it again. That premise is true of [`Self::Refused`] and false of
/// [`Self::Abandoned`], which says nothing about the page at all: it is a decision this host made
/// about its own thread, and the frame that replaces it is already being asked for. ADR 0657.
#[derive(Debug)]
enum Drawn {
    /// The window's own pixels, in the arrangement's placements, and the pages whose draw left
    /// marks to the library's converter with what each declined (ADR 2290).
    Frame(Box<Raster>, Declined),
    /// A page of the arrangement would not rasterise, in the processor's own words.
    Refused(String),
    /// The event thread raised the interrupt it handed over, and this thread honoured it.
    Abandoned,
}

/// The pages of a frame whose draw left marks to the library's converter, each with what it
/// declined — what the window tells the viewer by `viewer_core::Command::Declined` (ADR 2290).
type Declined = Vec<(crate::stale::Picture, Vec<viewer_core::Declined>)>;

/// One finished window frame, on its way back to the thread that will present it.
#[derive(Debug)]
struct Done {
    /// Whether it was finished from the page drawn while it was read ([`Job::ahead`]).
    finished_ahead: bool,
    pages: Vec<crate::stale::Placed>,
    /// The window's own pixels, what refused to draw them, or the interrupt coming back.
    ///
    /// A page that will not rasterise is a fact about the document that the core has to be told:
    /// it becomes `Rendered::Failed` on the tick that adopts this, exactly as it did when the
    /// frame was drawn inside `App::present`. An abandoned draw is not, and [`Drawn`] says why the
    /// two may not share a variant.
    drawn: Drawn,
    /// What drawing it cost on this thread — the whole of it, abandoned or not.
    cost: Duration,
    /// When this thread finished it — the end of [`Landed::waited`]'s span, for the
    /// reason `crate::renderer`'s `Done::finished` states: measuring to collection
    /// quantised every wait up to a refresh.
    finished: Instant,
}

/// What the composing thread sends back: a window frame, or a page it drew while it was idle.
///
/// **One channel rather than two**, for [`crate::renderer`]'s reason: the order the thread
/// produced them in is the order the event thread reads them in, so a retained page that arrived
/// before a frame cannot be adopted after it.
#[derive(Debug)]
enum Finished {
    /// A window frame, boxed because it is much the larger of the two and a channel's item is as
    /// wide as its widest variant.
    Frame(Box<Done>),
    /// A whole page at [`crate::stale::PROXY_EDGE`], drawn while nothing else was asked for.
    Page(crate::stale::Retained<Arc<Raster>>),
    /// The frame in flight as it stands, at a look (ADR 1831).
    Partial(Box<AsBuilt>),
}

/// A window frame part-way through its draw: the arrangement it is of, and the picture so far,
/// whose rows no strip has answered for yet are transparent.
#[derive(Debug)]
struct AsBuilt {
    pages: Vec<crate::stale::Placed>,
    picture: Raster,
    /// How much of the arrangement's drawing it holds, in `[0, 1]`.
    fraction: f64,
}

/// Whether two arrangements are the same picture at the same placements.
///
/// The comparison [`Composer::depicts`] has always made, named because [`Composer::declined`]
/// asks it of a second list: each page by the `Arc` whose address is its identity, because a page
/// turn at an unchanged magnification is a different picture at the same placement; the targets by
/// value, because a resize is a different frame at the same transform; and the count with them,
/// because a scroll that brings a further row of a column on leaves every page already up exactly
/// where it was.
fn same_arrangement(one: &[crate::stale::Placed], other: &[crate::stale::Placed]) -> bool {
    one.len() == other.len()
        && one.iter().zip(other).all(|(left, right)| {
            Arc::ptr_eq(&left.list, &right.list) && left.target == right.target
        })
}

/// The channels to a running composing thread, and the thread itself.
#[derive(Debug)]
struct Link {
    jobs: Sender<Job>,
    done: Receiver<Finished>,
    /// The interrupt of the job last sent, raised as the window closes.
    drawing: Option<Interrupt>,
    /// Raised as the window closes, and never otherwise: it takes back a whole page the thread is
    /// drawing while idle, and tells the loop to begin nothing more.
    closing: Interrupt,
    /// Joined on the way out, so the thread ends with the program rather than being abandoned.
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for Link {
    /// Ends the thread by taking its work back and away, then waits for it.
    ///
    /// **The processor's draws are taken back first** (review 2479, K08; ADR 8287): a window closed
    /// during a frame, which on the processor can take seconds, waited for the whole of it. The job's
    /// interrupt was made before the job was sent, so a raise cannot fall between its arrival and
    /// its draw; `closing` reaches the idle whole-page draw and the loop's next turn.
    ///
    /// Dropping the sender is still what ends a thread that was idle. A join that panicked is
    /// ignored deliberately — this runs while the program is exiting, and a second panic there
    /// would replace whatever the first one said.
    fn drop(&mut self) {
        self.closing.raise();
        if let Some(interrupt) = self.drawing.take() {
            interrupt.raise();
        }
        let (jobs, _) = channel();
        drop(std::mem::replace(&mut self.jobs, jobs));
        if let Some(thread) = self.thread.take() {
            drop(thread.join());
        }
    }
}

/// What one adopted frame tells the host about itself.
///
/// Handed back by [`Composer::collect`] rather than read off a field, for [`crate::renderer`]'s
/// reason: every one of these is a fact about *that* frame, and a caller reading them a tick later
/// would be describing the frame after it.
#[derive(Debug)]
pub(crate) struct Landed {
    /// The pages it drew and where, for [`crate::stale`] to record as the view now settled.
    pub(crate) pages: Vec<crate::stale::Placed>,
    /// What drawing it cost on the composing thread — the frame line's own number.
    pub(crate) cost: Duration,
    /// How long the frame took from the ask to the composing thread finishing it, which
    /// is what rule 5 predicts the next one by. Not "until collected": see [`Done::finished`].
    pub(crate) waited: Duration,
    /// What refused, where the page would not draw at all.
    pub(crate) refused: Option<String>,
    /// Whether this was the interrupt the event thread raised, coming back.
    ///
    /// Separate from [`Self::refused`] rather than a third string, because the caller does two
    /// different things with them: a refusal is answered to the core and an abandonment is not
    /// answered at all. See [`Drawn`].
    pub(crate) abandoned: bool,
    /// Whether it was finished from the page drawn while it was read, so that what it cost — its
    /// last part — predicts nothing about the next frame (trap 143, ADR 1855).
    pub(crate) finished_ahead: bool,
    /// See [`Declined`]; empty for a frame that refused or was taken back.
    pub(crate) declined: Declined,
}

/// This window's half of the arrangement: the surface, the pixels it is showing, and a handle on
/// the thread that draws.
///
/// Lives on the event thread and never leaves it.
pub(crate) struct Composer {
    /// What copies a raster onto a window with no device behind it.
    surface: SoftwareSurface,
    /// The newest finished frame's own pixels — the base a stand-in resamples.
    ///
    /// **It is kept in step with `Stale::settled` by being written in the same breath**, which is
    /// the arrangement ADR 0385 arrived at the hard way: a base and the record of what it is a
    /// picture of, updated by two different events, parted company and the window showed nothing
    /// for want of pixels it was holding. [`Self::collect`] hands back both or neither.
    held: crate::stale::Canvas,
    /// What those pixels are a picture of, which is what says whether this view needs a new frame.
    shown: Vec<crate::stale::Placed>,
    /// The whole pages this window is holding a low-resolution picture of.
    ///
    /// A second copy of what the composing thread holds, and a copy on purpose for
    /// [`crate::renderer`]'s reason: that thread is the authority about which page to draw next,
    /// and what crosses is a finished picture, so the two can differ only by whatever is in the
    /// channel.
    proxies: crate::stale::Proxies<Arc<Raster>>,
    thread: Option<Link>,
    /// The frame now being drawn, or `None` when the thread is idle.
    ///
    /// **One job in flight at a time**, exactly as on the other surface: a queue would fill at the
    /// tick rate while a frame takes tens of ticks, and every job in it would be answering a view
    /// the person had already left.
    in_flight: Option<InFlight>,
    /// The arrangement the **person** stopped drawing, which is not asked for again.
    ///
    /// **Without this the abort is a loop rather than an abort**, and the difference is where the
    /// two tiers part: a native window's outstanding request is the *viewer's*, and a viewer whose
    /// token was never answered does not re-issue it, so abandoning is the whole of stopping
    /// there. This surface asks for itself, once a tick, for as long as the pixels on hand are not
    /// of this view — so a frame abandoned at one tick was asked for again at the next, drawn for
    /// another second, warned about again and stopped again, forever. Photographed doing exactly
    /// that before this field existed.
    ///
    /// Emptied by any *other* arrangement being asked for, which is what "it will be drawn again
    /// when the view changes" means in [`viewer_host::stopped_drawing`]: a scroll, a zoom, a page
    /// turn and a resize all produce placements this does not match.
    declined: Vec<crate::stale::Placed>,
    /// Whether the pixels on hand have reached the window at all, in any form.
    ///
    /// **The window may hold a rendering it has never shown, and that is what this exists to
    /// notice** (ADR 0461). A frame lands at a tick where the view has already moved on: the plan
    /// is then a view change rather than [`crate::stale::Plan::Render`], and where the stand-in is
    /// refused the tick presents nothing — so the window goes on showing a picture that is *older*
    /// than the one in this struct, for as long as the refusal lasts. A rendering that has never
    /// been on the window is strictly truer than the one before it at the same placement, so it
    /// goes up unmoved rather than being held back.
    ///
    /// **Both ways of reaching the window set it**, and the second is what keeps this from being a
    /// jump backwards: a stand-in *is* these pixels, moved, so a tick that stood in has shown them
    /// and putting them up unmoved afterwards would move the picture back to where the view no
    /// longer is.
    presented: bool,
    /// Page one drawn while it is read (ADR 1855), handed over when the document is taken in: the
    /// first ask for that page at that target takes the drawing, and any other leaves it.
    ahead: Option<viewer_host::Ahead>,
    /// The serial of the last look at page one being read that went up, so each goes up once.
    read_looked: u64,
    /// The frame in flight as it last stood, and whether that look has not been up yet.
    partial: Option<(AsBuilt, bool)>,
    /// What the composing thread wakes the event loop with, handed to it when the first job
    /// starts it; `None` where the loop has none to give (ADR 1936).
    waker: Option<winit::event_loop::EventLoopProxy<()>>,
}

impl std::fmt::Debug for Composer {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Composer")
            .field("drawing", &self.in_flight.is_some())
            .field("retained", &self.proxies.len())
            .finish_non_exhaustive()
    }
}

impl Composer {
    /// A window drawn on by the processor, retaining `proxy_pages` whole pages, whose finished
    /// frames and looks wake the event loop through `waker`.
    pub(crate) fn new(
        surface: SoftwareSurface,
        proxy_pages: usize,
        waker: Option<winit::event_loop::EventLoopProxy<()>>,
    ) -> Self {
        Self {
            surface,
            held: crate::stale::Canvas::default(),
            shown: Vec::new(),
            proxies: crate::stale::Proxies::new(proxy_pages),
            thread: None,
            in_flight: None,
            declined: Vec::new(),
            presented: false,
            ahead: None,
            read_looked: 0,
            partial: None,
            waker,
        }
    }

    /// Page one as it is drawn while it is read, and the frame of it to be finished from that
    /// drawing (ADR 1855) — handed over by the window when it takes its document in.
    pub(crate) fn draw_ahead(&mut self, ahead: viewer_host::Ahead) {
        self.ahead = Some(ahead);
    }

    /// Puts page one up as it stands while it is read, where a newer look at it has been drawn at
    /// this window's `extent` — and answers how many of its commands the look holds where it went
    /// up. Nothing is answered to the core, which has no document yet (ADR 1855).
    ///
    /// # Errors
    ///
    /// Whatever the software surface refused.
    pub(crate) fn show_read(
        &mut self,
        ahead: &viewer_host::Ahead,
        extent: (u32, u32),
    ) -> Result<Option<usize>, SoftwareError> {
        let Some(look) = ahead.look().filter(|look| look.serial != self.read_looked) else {
            return Ok(None);
        };
        if (look.target.width, look.target.height) != extent {
            return Ok(None);
        }
        self.read_looked = look.serial;
        self.surface.present(&look.raster, &[])?;
        Ok(Some(look.commands))
    }

    /// Whether the frame in flight is to be put up as it stands: a look of exactly this
    /// arrangement has arrived, and the window holds no picture of any of its pages — the first
    /// frame, a page turn — which is the device window's rule (ADR 1831).
    pub(crate) fn shows_as_built(&self, pages: &[crate::stale::Placed]) -> bool {
        let Some((partial, _)) = self.partial.as_ref() else {
            return false;
        };
        partial.pages.len() == pages.len()
            && partial
                .pages
                .iter()
                .zip(pages)
                .all(|(drawn, asked)| drawn.is(asked))
            && !self
                .shown
                .iter()
                .any(|held| pages.iter().any(|asked| asked.of == held.of))
    }

    /// Puts the newest look at the frame in flight on the window over the window's ground, where
    /// it has not been up yet — `Ok(Some(fraction))` with the share it holds where it went up.
    ///
    /// The held frame is left alone: a look is not a frame, and the frame that lands is what the
    /// window settles on.
    ///
    /// # Errors
    ///
    /// Whatever the software surface refused.
    pub(crate) fn put_up_as_built(
        &mut self,
        overlays: &[&DisplayList],
    ) -> Result<Option<f64>, SoftwareError> {
        let Some((partial, news)) = self.partial.as_mut().filter(|(_, news)| *news) else {
            return Ok(None);
        };
        *news = false;
        let picture = viewer_ui::software::over_the_ground(&partial.picture)?;
        let fraction = partial.fraction;
        self.surface.present(&picture, overlays)?;
        Ok(Some(fraction))
    }

    /// Whether the window is holding a rendering it has never put up.
    ///
    /// See [`Self::presented`]: the answer to a refused stand-in, and the reason a moving view on
    /// this surface still advances rather than freezing until it comes to rest.
    pub(crate) fn unshown(&self) -> bool {
        !self.presented && self.held.frame().is_some()
    }

    /// Whether a frame is being drawn right now — rule 5's second way of knowing that one missed.
    /// How long the frame asked for at an earlier tick has been out, or `None` where
    /// none is — rule 5's observation, as `crate::renderer`'s `out_for` states it.
    pub(crate) fn out_for(&self) -> Option<Duration> {
        self.in_flight
            .as_ref()
            .map(|in_flight| in_flight.asked.elapsed())
    }

    /// Whether the frame in flight has been out for longer than `viewer_host::drawing::WARN`.
    ///
    /// **The one question this window asks a clock**, and it decides nothing: it is what puts
    /// `viewer_host::still_drawing` in front of a person, which is the *warn* half of the owner's
    /// "warn the user and allow the user to abort, however don't block". The duration, the
    /// wording and the key are all `viewer-host`'s, so this window and the two native ones warn at
    /// the same moment and offer the same key — the difference is only what a warning is *about*,
    /// which here is a whole frame rather than one page, because that is what this thread draws.
    ///
    /// The automatic deadline ADR 0657 refused is still refused: nothing here raises the
    /// interrupt, and [`Self::superseded`] is still the only rule that does.
    pub(crate) fn overlong(&self) -> bool {
        self.out_for()
            .is_some_and(|out| out >= viewer_host::drawing::WARN)
            && self
                .in_flight
                .as_ref()
                .is_some_and(|in_flight| !in_flight.interrupt.raised())
    }

    /// Takes the composing thread back because the **person** asked.
    ///
    /// The third thing that raises the interrupt on this surface, beside [`Self::superseded`]'s
    /// rule and nothing else — and the only one that is not derivable from the view, because it is
    /// a decision about how long somebody is prepared to wait for a frame that is still worth
    /// having. It is offered only behind [`Self::overlong`], so the key never changes meaning
    /// without the window having said so first.
    ///
    /// **The abandoned frame is reported to nobody**, exactly as a superseded one is: [`Drawn`]
    /// says why `Rendered::Failed` may not be used for a draw this host merely chose to stop, and
    /// the window goes on showing whatever it had until the view changes and asks again.
    ///
    /// Answers whether it took anything back, which is `false` for the race between the key and
    /// the last command of the frame.
    pub(crate) fn abandon(&mut self) -> bool {
        let Some(in_flight) = self.in_flight.as_ref() else {
            return false;
        };
        if in_flight.interrupt.raised() {
            return false;
        }
        in_flight.interrupt.raise();
        self.declined = in_flight.pages.clone();
        true
    }

    /// Whether the pixels on hand are of exactly this arrangement, at exactly these placements.
    ///
    /// The same comparison [`crate::surface`] makes on the other surface and for the same reasons:
    /// each page by the `Arc` that makes its address mean something, because a page turn at an
    /// unchanged magnification is a different picture at the same placement; the targets by value,
    /// because a resize is a different frame at the same transform; and the count with them,
    /// because a scroll that brings a further row of a column on leaves every page already up
    /// exactly where it was.
    pub(crate) fn depicts(&self, pages: &[crate::stale::Placed]) -> bool {
        same_arrangement(&self.shown, pages)
    }

    /// Whether this is the arrangement the person stopped drawing — see [`Self::declined`].
    ///
    /// Asked beside [`Self::depicts`] at the one place a frame is asked for, so that an abort
    /// stops the drawing rather than restarting it.
    pub(crate) fn declined(&self, pages: &[crate::stale::Placed]) -> bool {
        !self.declined.is_empty() && same_arrangement(&self.declined, pages)
    }

    /// **ADR 0657's rule 1**: takes the drawing thread back where finishing would buy nothing.
    ///
    /// Asked once a tick, before [`Self::ask`], with the arrangement this tick wants. It raises
    /// the interrupt on the frame in flight exactly when [`crate::stale::could_stand_in`] says a
    /// finished picture of that frame could be neither presented nor stood in with — a page turn,
    /// a resize, a re-interpretation, a zoom of a column — and never on a scroll or a zoom of a
    /// single page, whose frame is still a base for the view being asked for.
    ///
    /// **Why the condition is that one and not a clock.** Nothing in this tree predicts what a
    /// display list will cost to draw (ADR 0650 section 2), and the corpus says a deadline could
    /// not separate the two populations even if something did: at twice device scale 6.1% of
    /// `doc/pdf.js`'s first pages draw for longer than one 60 Hz period and the slowest of the 957
    /// takes 252 ms, while a 1567-byte document written to be expensive takes 27.6 s — so a
    /// deadline anywhere between them refuses legitimate pages and admits a document that chose
    /// its cost to sit under it. This condition asks nothing about cost. It asks whether the
    /// answer is still wanted, which is a question this host can answer exactly.
    ///
    /// Answers whether it raised one, for the trace.
    pub(crate) fn superseded(&mut self, wanted: &[crate::stale::Placed]) -> bool {
        let Some(in_flight) = self.in_flight.as_ref() else {
            return false;
        };
        if in_flight.interrupt.raised() || crate::stale::could_stand_in(&in_flight.pages, wanted) {
            return false;
        }
        in_flight.interrupt.raise();
        true
    }

    /// Takes whatever the composing thread has finished, and keeps the newest of it.
    ///
    /// **Newest rather than each in turn**: a frame that has been overtaken is a picture nobody
    /// will ever see. In practice there is at most one, because [`Self::ask`] keeps one job in
    /// flight.
    pub(crate) fn collect(&mut self) -> Option<Landed> {
        let mut newest = None;
        let mut arrived = Vec::new();
        {
            let link = self.thread.as_ref()?;
            // A thread that has gone is a thread nothing here can restart, so nothing here
            // distinguishes an empty channel from a closed one.
            while let Ok(finished) = link.done.try_recv() {
                match finished {
                    Finished::Frame(done) => newest = Some(done),
                    // Every one of these is kept, unlike the frames: a retained page is a picture
                    // of a page rather than of a moment, so an older one is not superseded by a
                    // newer one of a *different* page.
                    Finished::Page(page) => arrived.push(page),
                    Finished::Partial(partial) => self.partial = Some((*partial, true)),
                }
            }
        }
        for page in arrived {
            self.proxies.keep(page);
        }
        let done = newest?;
        // The frame the looks were of has landed, so they are pictures of nothing in flight.
        self.partial = None;
        let waited = self.in_flight.take().map_or(Duration::ZERO, |in_flight| {
            done.finished.saturating_duration_since(in_flight.asked)
        });
        let mut refused = None;
        let mut abandoned = false;
        let mut declined = Vec::new();
        match done.drawn {
            Drawn::Frame(raster, said) => {
                declined = said;
                self.held.keep(*raster);
                self.shown.clone_from(&done.pages);
                self.presented = false;
            }
            // The pixels on hand are left alone: a page that would not draw says nothing about the
            // picture already on the window, and replacing it with a blank one would be this
            // program throwing away the last true thing it had.
            Drawn::Refused(problem) => refused = Some(problem),
            // The same treatment of the pixels on hand and a different answer to the core: see
            // [`Drawn`], and `crate::surface::adopt_composed` for the half that is the difference.
            Drawn::Abandoned => abandoned = true,
        }
        Some(Landed {
            pages: done.pages,
            cost: done.cost,
            waited,
            refused,
            abandoned,
            finished_ahead: done.finished_ahead,
            declined,
        })
    }

    /// Asks for a frame, spawning the composing thread if this is the first.
    ///
    /// Does nothing while one is already being drawn — see [`Self::in_flight`], and
    /// [`Self::superseded`] for what takes the thread back so that this can send.
    pub(crate) fn ask(&mut self, pages: Vec<crate::stale::Placed>, now: Instant) {
        if self.in_flight.is_some() || pages.is_empty() {
            return;
        }
        // Whatever is being asked for now is not what was declined — the caller has already
        // checked that — so the decline has been outlived by a view change and goes.
        self.declined.clear();
        if self.thread.is_none() {
            // The first job is what starts the thread, which is `CLAUDE.md`'s startup rule: a
            // spawn in `resumed` would put a scheduler decision in front of a launch milestone.
            self.thread = Some(spawn(self.proxies.extent(), self.waker.clone()));
        }
        let Some(link) = self.thread.as_mut() else {
            return;
        };
        // **One interrupt per job**, never one per composer: a flag that outlived the draw it was
        // raised on would abandon the frame after it before that frame had drawn a command.
        let interrupt = Interrupt::new();
        let ahead = match (self.ahead.as_ref(), pages.as_slice()) {
            (Some(ahead), [placed]) => ahead.take_for(&placed.list, placed.target),
            _ => None,
        };
        let job = Job {
            pages: pages.clone(),
            interrupt: interrupt.clone(),
            ahead,
        };
        // A send that fails is a thread that has ended; the frame is not in flight, so the window
        // keeps presenting what it has and asks again.
        if link.jobs.send(job).is_ok() {
            link.drawing = Some(interrupt.clone());
            self.in_flight = Some(InFlight {
                asked: now,
                pages,
                interrupt,
            });
        }
    }

    /// Where each retained page goes so that it depicts this arrangement — [`crate::stale`]'s
    /// answer, asked here because the store lives here.
    pub(crate) fn underlay(&self, pages: &[crate::stale::Placed]) -> Vec<(usize, Transform)> {
        self.proxies.placements(pages)
    }

    /// How many whole pages this window is holding a picture of, for the trace.
    pub(crate) fn retained(&self) -> usize {
        self.proxies.len()
    }

    /// Puts the pixels on hand on the window as they are, under `overlays`.
    ///
    /// **The frame that is of the view being asked for pays no resample at all**, which is why
    /// this is its own method rather than [`Self::stand_in`] at the identity: on the other surface
    /// the identity is a textured quad the device draws either way, and here it would be a walk of
    /// every pixel in the window for a picture that is already correct.
    ///
    /// `Ok(false)` where nothing has been drawn yet, which is every tick between the window
    /// appearing and the first frame landing.
    ///
    /// # Errors
    ///
    /// Whatever the software surface refused.
    pub(crate) fn put_up(&mut self, overlays: &[&DisplayList]) -> Result<bool, SoftwareError> {
        let Some(frame) = self.held.frame() else {
            return Ok(false);
        };
        self.surface.present(frame, overlays)?;
        self.presented = true;
        Ok(true)
    }

    /// Puts the chrome on a window that has no page under it at all.
    ///
    /// **The window before any document is open**, which is a window with something to say
    /// (ADR 0545): §7.6.4.1's card is drawn over a document that has not authenticated, and there
    /// is no held frame to compose it onto — [`Self::put_up`] answers `Ok(false)` for exactly that
    /// state.
    ///
    /// Nothing is retained and nothing is marked as presented: these pixels are not a picture of
    /// any page, so no later view change may carry them or stand in with them.
    ///
    /// # Errors
    ///
    /// Whatever the software surface or the rasteriser refused.
    pub(crate) fn put_up_without_a_page(
        &mut self,
        extent: (u32, u32),
        overlays: &[&DisplayList],
    ) -> Result<(), SoftwareError> {
        let ground = viewer_ui::software::surround(extent.0, extent.1)?;
        self.surface.present(&ground, overlays)
    }

    /// Draws the layers a stand-in is made of into one window raster and puts that on the window.
    ///
    /// `base` is [`crate::stale::Stale::reproject`]'s answer and `None` where the sharp layer was
    /// refused; `under` is [`Self::underlay`]'s. What comes back is what the two halves cost —
    /// **the resample and the copy apart**, because they are two different questions: what a
    /// resample of a window of pixels costs is this program's to improve, and what a copy onto the
    /// window costs is the frame's own price, paid again by the true frame a moment later. Rule 4
    /// is judged on the sum, which is what the person waits.
    ///
    /// `Ok(None)` where there was nothing to draw from either layer.
    ///
    /// # Errors
    ///
    /// Whatever the software surface refused.
    pub(crate) fn stand_in(
        &mut self,
        extent: (u32, u32),
        base: Option<Transform>,
        under: &[(usize, Transform)],
        overlays: &[&DisplayList],
    ) -> Result<Option<(Duration, Duration)>, SoftwareError> {
        let began = Instant::now();
        let picture = {
            let layers: Vec<(&Raster, Transform)> = under
                .iter()
                .filter_map(|(index, moved)| {
                    self.proxies
                        .get(*index)
                        .map(|retained| (retained.pixels.as_ref(), *moved))
                })
                .collect();
            self.held.stand_in(extent, base, &layers)
        };
        let Some(picture) = picture else {
            return Ok(None);
        };
        let resample = began.elapsed();
        self.surface.present(&picture, overlays)?;
        // These pixels have been on the window, moved — see [`Self::presented`] for why putting
        // them up unmoved afterwards would be a step backwards rather than forwards.
        self.presented = true;
        Ok(Some((resample, began.elapsed())))
    }
}

/// Starts the composing thread, and hands back the channels to it.
fn spawn(proxy_pages: usize, waker: Option<winit::event_loop::EventLoopProxy<()>>) -> Link {
    let (jobs, incoming) = channel::<Job>();
    let (outgoing, done) = channel::<Finished>();
    let closing = Interrupt::new();
    let closed = closing.clone();
    // A spawn this machine refuses is a machine with no thread to spare, and the window then
    // presents whatever it has and asks for frames nobody answers — which is what `Link::jobs.send`
    // failing already means, so there is one path rather than two.
    let thread = std::thread::Builder::new()
        .name("page composer".to_owned())
        .spawn(move || {
            // A wake sent to a loop that has exited is nothing: the window is closing, and the
            // send that follows each wake's news is what notices.
            let wake = || {
                if let Some(waker) = &waker {
                    let _ = waker.send_event(());
                }
            };
            compose_until_told_to_stop(proxy_pages, &wake, &closed, &incoming, &outgoing);
        })
        .ok();
    Link {
        jobs,
        done,
        drawing: None,
        closing,
        thread,
    }
}

/// The composing thread's whole life: draw what is asked for, send it back, and draw a whole page
/// at a fraction of the size while nothing else is asked of it.
///
/// Ends when the event thread drops its sender, which is when the window is closing.
///
/// **The order is `CLAUDE.md`'s startup rule here, and it is [`crate::renderer`]'s order.** A job
/// always wins: the channel is asked first, a retained page is drawn only when it is empty, and one
/// page is drawn per idle turn so that a view change arriving mid-way waits for one low-resolution
/// frame rather than for a set of them.
///
/// `wake` tells the event loop that a frame or a look has been sent (ADR 1936); once `closing` is
/// raised nothing more is begun, and a whole page being drawn is taken back (ADR 8287).
fn compose_until_told_to_stop(
    proxy_pages: usize,
    wake: &dyn Fn(),
    closing: &Interrupt,
    jobs: &Receiver<Job>,
    done: &Sender<Finished>,
) {
    use std::sync::mpsc::TryRecvError;

    let mut proxies: crate::stale::Proxies<Arc<Raster>> = crate::stale::Proxies::new(proxy_pages);
    // What the last frame drew, which is the only set of pages this thread has display lists for.
    let mut showing: Vec<crate::stale::Placed> = Vec::new();
    let mut waiting: Option<Job> = None;
    loop {
        if closing.raised() {
            return;
        }
        let job = match waiting.take() {
            Some(job) => Some(job),
            None => match jobs.try_recv() {
                Ok(job) => Some(job),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => return,
            },
        };
        if let Some(job) = job {
            showing.clone_from(&job.pages);
            let finished = compose(job, done, wake);
            // A send that fails is an event thread that has gone, and there is nobody left to draw
            // for.
            if done.send(Finished::Frame(Box::new(finished))).is_err() {
                return;
            }
            // Woken so that the window takes the frame when it lands rather than at the next tick
            // (ADR 1936) — and only after the send, never before it: a loop woken first would find
            // the channel empty and rest until whatever woke it next (ADR 2854).
            wake();
            continue;
        }
        if let Some(page) = proxies.wanted(&showing)
            && let Some(retained) = draw_whole_page(&page, closing)
        {
            // Kept here as well as sent, because this thread is the one that decides what to draw
            // next and a store that forgot would draw the same page for ever.
            proxies.keep(crate::stale::Retained {
                of: retained.of,
                target: retained.target,
                pixels: Arc::clone(&retained.pixels),
            });
            if done.send(Finished::Page(retained)).is_err() {
                return;
            }
            continue;
        }
        match jobs.recv() {
            Ok(job) => waiting = Some(job),
            Err(_) => return,
        }
    }
}

/// One job, drawn: Table 29's arrangement into one window-sized raster.
///
/// The chrome is deliberately not here. It is drawn in window pixels at the identity, it does not
/// move with the page, and it is composited by the thread that presents — which is what lets a
/// stand-in put fresh chrome over an old page, and what makes the raster this hands back the
/// window's own picture *without* the chrome, which is exactly what the other surface's base is.
///
/// Drawn under its looks, each sent back as [`Finished::Partial`] (ADR 1831) — or, where it is
/// page one's first frame at the target it was drawn at while it was read, finished from that
/// drawing (ADR 1855).
fn compose(job: Job, done: &Sender<Finished>, wake: &dyn Fn()) -> Done {
    let Job {
        pages,
        interrupt,
        ahead,
    } = job;
    let began = Instant::now();
    // A drawing ahead that cannot become this frame is drawn whole, as every other frame is.
    let finished = match (ahead, pages.as_slice()) {
        (Some(ahead), [placed]) => ahead
            .finish(&placed.list)
            .ok()
            .map(|finished| (placed.of, finished)),
        _ => None,
    };
    let finished_ahead = finished.is_some();
    let drawn = if let Some((picture, finished)) = finished {
        let declined = viewer_host::drawing::said(&finished.declined);
        Drawn::Frame(
            Box::new(finished.raster),
            [(picture, declined)]
                .into_iter()
                .filter(|(_, declined)| !declined.is_empty())
                .collect(),
        )
    } else {
        let borrowed: Vec<(&DisplayList, TargetSpec)> = pages
            .iter()
            .map(|placed| (placed.list.as_ref(), placed.target))
            .collect();
        let looked = |assembly: &viewer_ui::software::Assembly| {
            if interrupt.raised() {
                return;
            }
            // A send that fails is an event thread that has gone; the frame's own send says so.
            if done
                .send(Finished::Partial(Box::new(AsBuilt {
                    pages: pages.clone(),
                    picture: assembly.picture().clone(),
                    fraction: assembly.fraction(),
                })))
                .is_ok()
            {
                wake();
            }
        };
        match viewer_ui::software::compose_pages_watched(
            &borrowed,
            Some(&interrupt),
            viewer_ui::software::Looks::SHIPPED,
            looked,
        ) {
            Ok(composed) => Drawn::Frame(
                Box::new(composed.raster),
                pages
                    .iter()
                    .zip(&composed.declined)
                    .filter(|(_, declined)| !declined.is_empty())
                    .map(|(placed, declined)| (placed.of, viewer_host::drawing::said(declined)))
                    .collect(),
            ),
            // **Asked of the error rather than of the flag**, and that is not fastidiousness: the
            // flag can be raised in the moment between the last command and the return, and a
            // frame that was finished before it went up is a frame this window can present.
            Err(problem) if viewer_ui::software::was_interrupted(&problem) => Drawn::Abandoned,
            Err(problem) => Drawn::Refused(problem.to_string()),
        }
    };
    Done {
        finished_ahead,
        cost: began.elapsed(),
        pages,
        drawn,
        finished: Instant::now(),
    }
}

/// Draws one whole page into a raster of its own, for the layer under the base.
///
/// `None` where the page states no usable extent or would not draw — **and it is deliberately
/// silent**, exactly as [`crate::renderer`]'s is, because this is a picture nobody asked for: a
/// refusal costs a stand-in that will not be as good and nothing else, and reporting it would be a
/// note about work the person did not request. It cannot spin: the caller falls through to a
/// blocking `recv` when this answers `None`. What its draw declines is not said either: the frame
/// of the view the reader asked for says its own, at the size they see it, and a stand-in's told
/// first would spend the page's one sentence for its condition on a picture nobody looked at
/// (ADR 2316).
///
/// `closing` takes the draw back as the window closes; a page so abandoned is `None` as well.
fn draw_whole_page(
    page: &crate::stale::Placed,
    closing: &Interrupt,
) -> Option<crate::stale::Retained<Arc<Raster>>> {
    let target = crate::stale::proxy_target(&page.list)?;
    let raster = viewer_ui::software::compose_pages_interruptibly(
        &[(page.list.as_ref(), target)],
        Some(closing),
    )
    .ok()?;
    Some(crate::stale::Retained {
        of: page.of,
        target,
        pixels: Arc::new(raster),
    })
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use pdf_render::{
        BlendMode, Color, Command, DisplayList, FillRule, Interrupt, Paint, Path, PathCommand,
        Point, Size, TargetSpec, Transform,
    };
    use viewer_core::DocumentId;

    use super::{Finished, Job, compose_until_told_to_stop, spawn};
    use crate::stale::{Depicts, Picture, Placed};

    /// Every wake the composing thread sends comes after the news it wakes for is in the channel,
    /// so a tick it wakes always finds something, and the wake for the frame finds the frame
    /// (ADRs 1936, 2854).
    ///
    /// **Asked on the composing thread, at the moment of each wake**, because that is where the
    /// order is decided: the wake here drains the channel before it returns, so a wake sent before
    /// its news finds the channel empty whatever the scheduler does. Asked from this thread after
    /// the first wake, the answer depended on *which* wake came first — a look
    /// (`Finished::Partial`) is sent and woken for whenever the draw runs past
    /// `viewer_host::drawing::GLIMPSE_AFTER`, which even an empty page does on a starved machine.
    #[test]
    fn every_wake_comes_after_the_news_it_is_for_is_sent() {
        let (jobs, incoming) = channel::<Job>();
        let (outgoing, done) = channel::<Finished>();
        let done = Arc::new(Mutex::new(done));
        let (woken, wakes) = channel::<Vec<&'static str>>();
        let thread = {
            let done = Arc::clone(&done);
            std::thread::spawn(move || {
                let wake = || {
                    let found = done
                        .lock()
                        .expect("only the composing thread takes the channel")
                        .try_iter()
                        .map(|finished| match finished {
                            Finished::Frame(_) => "frame",
                            Finished::Partial(_) => "look",
                            Finished::Page(_) => "page",
                        })
                        .collect();
                    let _ = woken.send(found);
                };
                compose_until_told_to_stop(0, &wake, &Interrupt::new(), &incoming, &outgoing);
            })
        };
        let page = Placed {
            of: Picture::new(DocumentId(1), 0, 0),
            list: Arc::new(DisplayList::new(Size::new(595.0, 842.0))),
            target: TargetSpec {
                width: 60,
                height: 84,
                transform: Transform::scale(0.1, -0.1).then(Transform::translate(0.0, 84.2)),
            },
            depicts: Depicts::Page,
        };
        jobs.send(Job {
            pages: vec![page],
            interrupt: Interrupt::new(),
            ahead: None,
        })
        .expect("the composing thread is running");
        loop {
            let found = wakes
                .recv_timeout(Duration::from_mins(1))
                .expect("a frame was drawn and nothing woke the loop");
            assert!(
                !found.is_empty(),
                "a wake came before the news it is for was sent"
            );
            assert!(
                !found.contains(&"page"),
                "no whole page is drawn without proxy pages, found {found:?}"
            );
            if found.contains(&"frame") {
                break;
            }
        }
        drop(jobs);
        thread
            .join()
            .expect("the composing thread ends when its jobs do");
    }

    /// **A close during a frame returns without waiting for it** (review 2479, K08; ADR 8287): the
    /// link's drop raises the job's interrupt before it joins. Before, the composing thread drew the
    /// whole frame first — twenty thousand whole-window fills at 2000 × 1500 on the processor.
    #[test]
    fn a_close_during_a_frame_returns_without_waiting_for_it() {
        let size = Size::new(400.0, 300.0);
        let mut whole = Path::new();
        whole.extend(&[
            PathCommand::MoveTo(Point::new(0.0, 0.0)),
            PathCommand::LineTo(Point::new(size.width, 0.0)),
            PathCommand::LineTo(Point::new(size.width, size.height)),
            PathCommand::LineTo(Point::new(0.0, size.height)),
            PathCommand::Close,
        ]);
        let whole = Arc::new(whole);
        let mut list = DisplayList::new(size);
        for _ in 0..20_000 {
            list.push(Command::Fill {
                path: Arc::clone(&whole),
                transform: Transform::IDENTITY,
                fill_rule: FillRule::NonZero,
                paint: Paint::Solid(Color::rgb(0.2, 0.4, 0.6)),
                clip: None,
                mask: None,
                blend: BlendMode::Multiply,
            });
        }
        let page = Placed {
            of: Picture::new(DocumentId(1), 0, 0),
            list: Arc::new(list),
            target: TargetSpec {
                width: 2000,
                height: 1500,
                transform: Transform::scale(5.0, -5.0).then(Transform::translate(0.0, 1500.0)),
            },
            depicts: Depicts::Page,
        };
        let mut link = spawn(0, None);
        let interrupt = Interrupt::new();
        link.jobs
            .send(Job {
                pages: vec![page],
                interrupt: interrupt.clone(),
                ahead: None,
            })
            .expect("the composing thread is running");
        link.drawing = Some(interrupt);
        // Long enough for the thread to have taken the job and begun drawing it.
        std::thread::sleep(Duration::from_millis(300));
        let closed_at = std::time::Instant::now();
        drop(link);
        let took = closed_at.elapsed();
        viewer_host::tell!("the close took {took:?}");
        assert!(
            took < Duration::from_secs(2),
            "the close waited for the frame: {took:?}"
        );
    }
}
