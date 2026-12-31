//! The document opening on a thread of its own, and the bar a window shows while it does.
//!
//! # What this is for
//!
//! The project owner, on a valid one-page file whose content stream holds twenty-nine million
//! operators: "As long as it isn't a resource problem (only a time problem) we should allow it,
//! and possible display a loading bar." Every window here opens its document on a thread and has
//! page one interpreted there before the window asks for it (ADRs 0182, 1531) — and then *joined*
//! that thread, so the window waited for the interpretation however long it took: fifteen seconds
//! with no repaint, no key and no word about why.
//!
//! [`Loading`] is that thread, shared by the three windows, and it changes one thing: **the wait
//! is bounded by [`WARN`] and the rest is a bar.** A window asks [`Loading::wait`] with what is
//! left of `WARN` since the thread began; a document that is ready inside it — every document of
//! the launch gate and of `doc/pdf.js`'s first pages, by `WARN`'s own measurement — is joined
//! the moment it is ready, as before — a channel's wake in place of a join's. A document that is
//! not ready goes on opening on its thread while the window answers its toolkit, looks again
//! every [`TICK`], and shows [`Loading::showing`]'s figure: how much of page one's `/Contents`
//! has been read, from `pdf_model::progress`.
//!
//! # What it is not
//!
//! **Not a deadline.** Nothing here ends the opening: ADR 0657 refused the frame nobody will look
//! at, and a page that takes a minute takes a minute with a bar in front of it. The person's way
//! out is the window's own close, which no longer waits for the page, because the window is
//! answering its toolkit. ADR 1811.
//!
//! [`WARN`]: crate::drawing::WARN

use std::collections::{BTreeSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use pdf_model::progress::{Handed, Parts, Progress, Reading};
use pdf_model::view::QualifiedName;
use pdf_render::{DisplayList, TargetSpec};
use render_cpu::{CpuRasterizer, Underway};
use viewer_core::{
    Anticipated, Command, DocumentId, Edit, Event, Foreseen, PagePixels, PointerAction, ReadOut,
    Viewer,
};

use crate::drawing::{GLIMPSE_AFTER, GLIMPSE_EVERY, WARN};
use crate::in_order::Behind;

/// How often a window that is showing the bar looks at the thread again.
///
/// **Two 60 Hz refreshes**, bounded from both sides. From above: the look is also when the
/// finished page is noticed, so this is added at most once to a wait that is already longer than
/// [`WARN`] — three hundredths of a second at the least. From below: a bar that moves more often
/// than a person can read it moves for nobody, and a look costs one `try_recv` and one title or
/// label written. Nothing is armed for it outside a wait that has outlasted `WARN`.
pub const TICK: Duration = Duration::from_nanos(1_000_000_000 / 30);

/// A document opening on a thread of its own, with the figure of how far its first page has got.
#[derive(Debug)]
pub struct Loading<T> {
    /// The thread, until a window joins it.
    thread: JoinHandle<T>,
    /// Told when the thread's work has ended, however it ended.
    ended: Receiver<()>,
    /// Written by the interpretation, read by the window.
    progress: Progress,
    /// When the thread was started, which [`WARN`] is counted from.
    began: Instant,
}

/// Tells the window the work has ended, on the way out of the thread however it is left.
struct Ended(Sender<()>);

impl Drop for Ended {
    fn drop(&mut self) {
        // A window that has gone has nobody to tell.
        let _ = self.0.send(());
    }
}

impl<T: Send + 'static> Loading<T> {
    /// Starts `work` on a thread of its own, with a figure installed for it to publish to.
    ///
    /// # Panics
    ///
    /// Where the operating system refuses a thread, as `std::thread::spawn` does — the one
    /// failure every window here already treats as the end of the launch.
    #[must_use]
    pub fn start(work: impl FnOnce() -> T + Send + 'static) -> Self {
        Self::start_reporting(|_| work())
    }

    /// [`Self::start`], for work whose page is interpreted somewhere this thread's figure cannot
    /// see — a confined worker — and which is therefore handed the figure to report into.
    ///
    /// # Panics
    ///
    /// As [`Self::start`].
    #[must_use]
    pub fn start_reporting(work: impl FnOnce(Progress) -> T + Send + 'static) -> Self {
        let progress = Progress::new();
        let (tell, ended) = channel();
        let watched = progress.clone();
        let thread = std::thread::spawn(move || {
            let _ended = Ended(tell);
            let reported = watched.clone();
            watched.watch(move || work(reported))
        });
        Self {
            thread,
            ended,
            progress,
            began: Instant::now(),
        }
    }

    /// Waits for the work for at most what is left of [`WARN`], and answers whether it ended.
    ///
    /// **The launch path's one wait, and it is the wait every window already made** — for any
    /// document that is ready before `WARN` has passed, which is every document a launch gate
    /// measures, this returns the moment the thread ends, exactly as the join it replaces did.
    /// What changes is a document that is not ready: the window stops waiting at `WARN` and shows
    /// the bar instead of a frozen frame.
    #[must_use]
    pub fn wait(&self) -> bool {
        let left = WARN.saturating_sub(self.began.elapsed());
        match self.ended.recv_timeout(left) {
            Ok(()) | Err(RecvTimeoutError::Disconnected) => true,
            Err(RecvTimeoutError::Timeout) => false,
        }
    }

    /// [`Self::wait`], bounded by `bound` since the thread began where that is sooner than
    /// [`WARN`] — for a window that has something to show before `WARN`: page one as it is drawn
    /// while it is read, from [`GLIMPSE_AFTER`] ([`Ahead`]).
    #[must_use]
    pub fn wait_within(&self, bound: Duration) -> bool {
        let left = WARN.min(bound).saturating_sub(self.began.elapsed());
        match self.ended.recv_timeout(left) {
            Ok(()) | Err(RecvTimeoutError::Disconnected) => true,
            Err(RecvTimeoutError::Timeout) => false,
        }
    }

    /// Whether the work has ended, without waiting at all — what a window asks on each [`TICK`].
    #[must_use]
    pub fn ended(&self) -> bool {
        self.thread.is_finished()
    }

    /// What the work produced.
    ///
    /// Blocks only where the work has not ended, which a window that asked [`Self::wait`] or
    /// [`Self::ended`] first never meets.
    ///
    /// # Errors
    ///
    /// The thread's panic, as `JoinHandle::join` answers it.
    pub fn join(self) -> std::thread::Result<T> {
        self.thread.join()
    }

    /// How far the first page has got, once [`WARN`] has passed — `None` before, so that a window
    /// never shows a bar for a document that is about to arrive anyway.
    #[must_use]
    pub fn showing(&self) -> Option<Reading> {
        (self.began.elapsed() >= WARN).then(|| self.progress.read())
    }
}

/// What a window says while it waits for the page it opens at: how much of it has been read, and
/// how many operators that was.
///
/// **The share is of the page's own stream and the count is a count** (`pdf_model::progress` says
/// why the two differ), so the sentence never pretends the operators are a fraction. Before the
/// page's stream has begun there is no share, and the sentence says only that it is reading.
#[must_use]
pub fn reading(reading: Reading) -> String {
    match reading.fraction() {
        Some(fraction) => format!(
            "reading the page: {} of its contents, {} operators so far",
            percent(fraction),
            operators(reading.operators),
        ),
        None => "reading the document".to_owned(),
    }
}

/// What a window says once the page it showed a bar for has been read, which takes the bar back.
///
/// Said only where [`reading`] was, so an ordinary launch is as silent as it was; the page is then
/// drawn like any other, and a draw that outlasts `WARN` in its turn says
/// [`crate::status::still_drawing`].
pub const READ: &str = "the page has been read, and is being drawn";

/// A bar of `cells` characters for a window that has no widget to draw one with — `quorra`'s
/// title — or `None` where there is no share to draw.
#[must_use]
pub fn bar(reading: Reading, cells: usize) -> Option<String> {
    let fraction = reading.fraction()?;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "a share in [0, 1] of a few dozen cells"
    )]
    let full = ((fraction * cells as f64).round() as usize).min(cells);
    Some(format!(
        "{}{}",
        "\u{2588}".repeat(full),
        "\u{2591}".repeat(cells.saturating_sub(full)),
    ))
}

/// A share as a whole percentage, rounded down so that a page is never "100 %" before it is.
fn percent(fraction: f64) -> String {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a share in [0, 1], times a hundred"
    )]
    let whole = (fraction * 100.0).floor() as u32;
    format!("{whole} %")
}

/// An operator count as a person reads one: millions past a million, the count below it.
fn operators(count: u64) -> String {
    if count >= 1_000_000 {
        #[expect(
            clippy::cast_precision_loss,
            reason = "one decimal of a count in millions"
        )]
        let millions = count as f64 / 1_000_000.0;
        format!("{millions:.1} million")
    } else {
        count.to_string()
    }
}

/// Page one drawn while it is read: its display list handed over in parts as it is read, and each
/// part painted on a thread of its own into the target the first frame will be asked at (ADR 1855).
///
/// # What this is for
///
/// A page that reads for seconds showed a bar for all of them, and then drew: on the project
/// owner's drawing the read is three quarters of the first frame (ADR 1845 §1). Here the opening
/// thread reads the page as before while a second thread draws it as it is read — pdf.js's
/// operator list flushed in chunks, taken as evidence about the approach — so a window shows the
/// page as it stands at [`GLIMPSE_AFTER`] instead of a bar, and the first frame's request finds the
/// page already drawn through all but its last part.
///
/// # When it draws, and when it does not
///
/// **Nothing is drawn ahead until the read has run [`GLIMPSE_AFTER`]**, ADR 1825's wait: no page
/// of `doc/pdf.js`'s first pages reads that long, so no launch any gate measures pays a thread's
/// drawing beside its read, and a page read past it is the page a person is waiting for. Nor is
/// anything drawn before the window has said how large it is ([`Ahead::window_is`]), because the
/// target is the window's. The parts that came in the meantime are waiting for the drawer and are
/// drawn first.
///
/// **The pixels are the page's at the drawing's own cuts**, by `render_cpu::Underway`'s
/// construction: as many even strips as the pool is wide, where the whole draw balances its own
/// (`Underway::in_strips`). Every page where that is not known — a part taken back by the reader,
/// a soft mask, a mark across a cut, a page finished with a plane of its own, a request at another
/// target than the one drawn — is drawn whole by the drawing thread exactly as before. What a
/// page drawn ahead costs that one drawn after does not is the reader sharing the pool with the
/// drawing of each part for the length of the read.
#[derive(Clone)]
pub struct Ahead {
    shared: Arc<AheadShared>,
    /// Whether [`Self::anticipate`]'s read waits for the drawing beside it: [`Self::holding_the_read`].
    holds_the_read: bool,
}

/// What the opening thread and the window share.
struct AheadShared {
    /// How the window places the page in the target it draws, from where the core will ask for it.
    place: Place,
    /// The rasteriser the window's first frame is drawn with, whose settings the page drawn ahead
    /// must share — a window's ground, for one.
    rasterizer: CpuRasterizer,
    window: Mutex<Option<Window>>,
    look: Mutex<Option<Look>>,
    drawn: Mutex<Option<(Parts, Underway)>>,
}

/// How a window turns the core's forecast into the target it draws the page into: the page's own
/// target for a window that places page rasters ([`Ahead::page_sized`]), or the window's extent
/// with the page placed in it for one that composes the arrangement into one raster.
pub type Place = Box<dyn Fn(Foreseen, Window) -> TargetSpec + Send + Sync>;

/// What a window tells the opening thread about itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Window {
    /// Its extent, in device pixels.
    pub width: u32,
    /// Its extent, in device pixels.
    pub height: u32,
    /// How much of its width the core is not told about — a panel's — in device pixels.
    pub inset: u32,
    /// How much of its height, at the top, the core is not told about — the tools' and the line's that says
    /// something above the page — in device pixels.
    pub row: u32,
    /// While a document opens: how tall [`Self::row`] is for a document that will have something to say,
    /// and for no other. Only the thread that opens the document knows
    /// which it is, so it settles [`Self::row`] itself (ADR 11214). `None` once a document is there.
    pub line: Option<u32>,
    /// Its scale factor.
    pub scale: f32,
}

impl Window {
    /// The window as it will be once the document that opens is in it.
    #[must_use]
    pub const fn holding(self, something_to_say: bool) -> Self {
        match self.line {
            Some(line) => Self {
                row: if something_to_say { line } else { self.row },
                line: None,
                ..self
            },
            None => self,
        }
    }

    /// The viewport the core is told about: the window less its inset.
    #[must_use]
    pub fn viewport(self) -> (u32, u32) {
        (
            self.width.saturating_sub(self.inset).max(1),
            self.height.saturating_sub(self.row).max(1),
        )
    }
}

/// The page drawn ahead, as it stood at its last look.
#[derive(Debug, Clone)]
pub struct Look {
    /// Counts the looks, so a window puts up each one once.
    pub serial: u64,
    /// The pixels, at [`Self::target`].
    pub raster: Arc<PagePixels>,
    /// The target they are of.
    pub target: TargetSpec,
    /// How many of the page's commands they hold.
    pub commands: usize,
    /// Which page they are of, counted from zero.
    pub page: usize,
    /// Where the core will place the page's first frame in the viewport, in device pixels — the
    /// forecast the target was taken from ([`Foreseen::origin`]), so a window that places page
    /// rasters puts the look exactly where the frame that replaces it will be.
    pub origin: (f32, f32),
    /// How tall the row above the viewport will be, which the window has not given yet while there is no
    /// document: the page stands that much lower, so that it does not move when the row comes.
    pub row: u32,
}

impl Look {
    /// The look as a window that places page rasters shows it: at its own size, where the core
    /// will place the first frame (ADR 1867), until there is a document to say where the page is.
    ///
    /// `geometry` is `viewer_core::Query::PageGeometry`'s answer, and once it has one the look is
    /// placed by it as every other stand-in is ([`crate::stand_in::placed`]): a page read is
    /// zoomed and scrolled before its first frame is drawn, and its controls move with it (ADR 10231).
    #[must_use]
    pub fn placed(
        &self,
        geometry: impl FnOnce(usize) -> Option<viewer_core::PageGeometry>,
    ) -> crate::stand_in::Placed<'_> {
        let now = geometry(self.page);
        #[expect(
            clippy::cast_precision_loss,
            reason = "the height of a line of words in pixels"
        )]
        let beneath_the_row = (self.origin.0, self.origin.1 + self.row as f32);
        crate::stand_in::scaled(
            viewer_core::FrameView {
                page: self.page,
                raster: &self.raster,
                origin: now.map_or(beneath_the_row, |placed| placed.origin),
            },
            now,
        )
    }
}

/// How often the opening thread looks for the window and the read while it waits to draw.
const AHEAD_POLL: Duration = Duration::from_millis(5);

impl Ahead {
    /// An arrangement for a window that draws `rasterizer`'s way and places the page with `place`.
    #[must_use]
    pub fn new(rasterizer: CpuRasterizer, place: Place) -> Self {
        Self {
            shared: Arc::new(AheadShared {
                place,
                rasterizer,
                window: Mutex::new(None),
                look: Mutex::new(None),
                drawn: Mutex::new(None),
            }),
            holds_the_read: false,
        }
    }

    /// The same, where [`Self::anticipate`] reads nothing of the page before the drawing beside the read
    /// begins: how a test has a page drawn while it is read, however fast its machine reads and however
    /// small the page is. No window asks for it. The drawing begins where it does in every window, once
    /// [`GLIMPSE_AFTER`] has passed and the window has said its size, so a read held for a window that
    /// never says one does not end.
    #[must_use]
    pub fn holding_the_read(self) -> Self {
        Self {
            holds_the_read: true,
            ..self
        }
    }

    /// For a window whose pages are page-sized rasters it places itself — the toolkit windows.
    #[must_use]
    pub fn page_sized() -> Self {
        Self::new(
            CpuRasterizer::new(),
            Box::new(|foreseen: Foreseen, _| foreseen.target),
        )
    }

    /// Tells the opening thread how large the window is; asked again whenever it changes.
    pub fn window_is(&self, window: Window) {
        *lock(&self.shared.window) = Some(window);
    }

    /// The page as it stood at the last look, where one has been taken.
    #[must_use]
    pub fn look(&self) -> Option<Look> {
        lock(&self.shared.look).clone()
    }

    /// Whether the page drawn ahead is the picture of `list` at `target` — [`Self::take_for`]'s
    /// question, asked without taking anything, by a window deciding which lane a request goes to
    /// (ADR 2070): a page finished from its drawing ahead is the drawing thread's.
    #[must_use]
    pub fn holds(&self, list: &Arc<DisplayList>, target: TargetSpec) -> bool {
        lock(&self.shared.drawn)
            .as_ref()
            .is_some_and(|(parts, underway)| parts.is(list) && underway.target() == target)
    }

    /// The page drawn ahead, for the request that asks for `list` at `target` — and `None` for
    /// any other, after which nothing is held for the list's page: a request for it at another
    /// target is a frame the page drawn ahead is not.
    #[must_use]
    pub fn take_for(&self, list: &Arc<DisplayList>, target: TargetSpec) -> Option<Underway> {
        let mut drawn = lock(&self.shared.drawn);
        let (parts, underway) = drawn.as_ref()?;
        if !parts.is(list) {
            return None;
        }
        let matches = underway.target() == target;
        let (_, underway) = drawn.take()?;
        drop(lock(&self.shared.look).take());
        matches.then_some(underway)
    }

    /// [`Viewer::anticipate`], with the page drawn on a thread of its own as it is read on this
    /// one — the call an opening thread makes in its place.
    ///
    /// # Panics
    ///
    /// Where the interpretation panicked, as [`Viewer::anticipate`] would have; or where the
    /// drawing thread did, with its panic.
    pub fn anticipate(&self, viewer: &mut Viewer) -> Vec<Event> {
        let something_to_say = viewer.front_may_have_something_to_say();
        let Some(anticipating) = viewer.anticipating() else {
            return viewer.anticipate().collect();
        };
        let parts = Parts::new();
        let reading = anticipating.reader();
        let (tell, ended) = channel();
        let (begins, begun) = channel::<()>();
        let holds_the_read = self.holds_the_read;
        // **The read stays on this thread and the drawing goes to a new one**, and the order is
        // a measurement: the read is the first frame's critical path, the opening thread is the
        // one a launch has already placed (`Viewer::anticipate`'s read runs here), and a new
        // thread may land on one of this machine's slower cores — the read lost a second to the
        // other order on the owner's display, where the drawer, which keeps up from either kind
        // of core, loses nothing that is waited for (ADR 1855 §4). The window's bar is fed as
        // before, by the figure installed on this thread.
        let (read, drawn) = std::thread::scope(|scope| {
            let (looking, handing) = (&anticipating, &parts);
            // Asked once, as the drawing begins; asked or not, `begins` goes with it.
            let foresee = move |window: Window| {
                let _begins = begins;
                let window = window.holding(something_to_say);
                let foreseen = looking.foresee(window.viewport(), window.scale)?;
                Some((foreseen, window))
            };
            let drawer = scope.spawn(move || self.draw_beside(foresee, handing, &ended));
            let read = {
                let _ended = Ended(tell);
                if holds_the_read {
                    // Nothing is sent: what ends the wait is the other end's going.
                    let _ = begun.recv();
                }
                reading.read(&parts)
            };
            (read, drawer.join())
        });
        let drawn = match drawn {
            Ok(drawn) => drawn,
            Err(panic) => std::panic::resume_unwind(panic),
        };
        let events = viewer.anticipated(read, Some(&parts)).collect();
        *lock(&self.shared.drawn) = drawn.map(|underway| (parts, underway));
        events
    }

    /// A page turn's read, run on a thread of its own with the page drawn beside it as
    /// [`Self::anticipate`] draws it, so that the window's own thread goes on answering its
    /// toolkit while the page is read (ADR 2344).
    ///
    /// **The read leaves the window's thread here, where [`Self::anticipate`] keeps it on the
    /// opening thread**, and trap 154's measurement is why the two differ: at launch the read is
    /// the first frame's critical path and the opening thread is the one the launch placed, while
    /// at a turn the window's thread is the toolkit's, and a read held there froze the window —
    /// the retained picture of the page, its key's release and its close included — for the
    /// length of the read (ADR 2328). The window takes the read in with [`Turning::land`] once
    /// [`Turning::ended`] says so, and `ended` is called on the reading thread as soon as it does
    /// — however the read ended — for a window whose loop waits to be woken rather than polling:
    /// `quorra`'s (ADR 2360).
    ///
    /// # Panics
    ///
    /// Where the operating system refuses a thread, as `std::thread::spawn` does.
    #[must_use]
    pub fn read_out(self, read_out: ReadOut, ended: impl FnOnce() + Send + 'static) -> Turning {
        let page = read_out.page();
        let ahead = self.clone();
        let done = Arc::new(AtomicBool::new(false));
        let ends = Ends(Arc::clone(&done), Some(ended));
        let thread = std::thread::spawn(move || {
            let _ends = ends;
            ahead.read_beside(&read_out)
        });
        Turning {
            thread,
            done,
            ahead: self,
            page,
            began: Instant::now(),
        }
    }

    /// The read ahead of a page that has come onto the screen before its read ended, as the read a
    /// turn hands out: the page drawn beside what is left of it, taken in with [`Turning::land`]
    /// (`doc/questions/A2806`, ADR 10247). `arrived` is [`Viewer::read_ahead_arrived`]'s answer, which
    /// a window asks for where it holds `reading`, and `ended` is [`Self::read_out`]'s.
    ///
    /// The page goes on being read on the one thread that read it from the start; the thread begun
    /// here only waits for that one and draws.
    ///
    /// # Panics
    ///
    /// Where the operating system refuses a thread, as `std::thread::spawn` does.
    #[must_use]
    pub fn take_over(
        self,
        reading: ReadingAhead,
        arrived: viewer_core::Arrived,
        ended: impl FnOnce() + Send + 'static,
    ) -> Turning {
        let ahead = self.clone();
        let done = Arc::new(AtomicBool::new(false));
        let ends = Ends(Arc::clone(&done), Some(ended));
        let (page, foreseen, parts) = (arrived.page, arrived.foreseen, arrived.parts);
        let thread = std::thread::spawn(move || {
            let _ends = ends;
            let (read, drawn) = ahead.drawn_beside(foreseen, &parts, || reading.thread.join());
            match read {
                Ok(read) => (read.arrived(), parts, drawn),
                Err(panic) => std::panic::resume_unwind(panic),
            }
        });
        Turning {
            thread,
            done,
            ahead: self,
            page,
            began: Instant::now(),
        }
    }

    /// [`Self::read_out`]'s thread: the read here, the drawing on a thread beside it, exactly as
    /// [`Self::anticipate`] arranges the two.
    fn read_beside(&self, read_out: &ReadOut) -> (Anticipated, Parts, Option<Underway>) {
        let parts = Parts::new();
        let (read, drawn) =
            self.drawn_beside(read_out.foreseen(), &parts, || read_out.read(&parts));
        (read, parts, drawn)
    }

    /// What `read` answers, run on this thread, and the page as far as a drawer beside it drew it
    /// from `parts`, at the place foretold for it.
    fn drawn_beside<T>(
        &self,
        foreseen: Option<Foreseen>,
        parts: &Parts,
        read: impl FnOnce() -> T,
    ) -> (T, Option<Underway>) {
        let (tell, ended) = channel();
        let (read, drawn) = std::thread::scope(|scope| {
            let drawer = scope.spawn(move || {
                self.draw_beside(
                    |window| foreseen.map(|foreseen| (foreseen, window)),
                    parts,
                    &ended,
                )
            });
            let read = {
                let _ended = Ended(tell);
                read()
            };
            (read, drawer.join())
        });
        match drawn {
            Ok(drawn) => (read, drawn),
            Err(panic) => std::panic::resume_unwind(panic),
        }
    }

    /// The drawer's side: waits for the read to have run [`GLIMPSE_AFTER`] and for the window's
    /// size, then draws every part as it arrives and takes a look every [`GLIMPSE_EVERY`] —
    /// `None` where nothing was drawn ahead, or what was drawn is not the page. `foresee` is
    /// where the page's first frame will be asked for a window of the size given, and that window as it
    /// will be then.
    fn draw_beside(
        &self,
        foresee: impl FnOnce(Window) -> Option<(Foreseen, Window)>,
        parts: &Parts,
        read_ended: &Receiver<()>,
    ) -> Option<Underway> {
        let began = Instant::now();
        // Woken by the read's end the moment it comes, so a page read inside the wait — every
        // page a launch gate measures — is taken in as soon as it is read, as `anticipate` takes
        // it, and nothing about it waits for a poll.
        let window = loop {
            // The rest of the wait, then a look for the window's size every poll.
            let wait = Some(GLIMPSE_AFTER.saturating_sub(began.elapsed()))
                .filter(|left| !left.is_zero())
                .unwrap_or(AHEAD_POLL);
            match read_ended.recv_timeout(wait) {
                Ok(()) | Err(RecvTimeoutError::Disconnected) => return None,
                Err(RecvTimeoutError::Timeout) => {}
            }
            if began.elapsed() >= GLIMPSE_AFTER
                && let Some(window) = *lock(&self.shared.window)
            {
                break window;
            }
        };
        let (foreseen, window) = foresee(window)?;
        let target = (self.shared.place)(foreseen, window);
        // In strips on the pool, so that the rest of the page is drawn there once the read ends:
        // on the owner's drawing one thread finished the frame later than the pool draws the
        // page whole after the read (ADR 1896).
        let mut underway = Underway::in_strips(&self.shared.rasterizer, target)?;
        let mut looked: Option<Instant> = None;
        let mut serial = 0_u64;
        loop {
            // Every part that is waiting is drawn in one pass over the strips, which reaches more
            // of the page than one part's marks do (`Underway::take_all`).
            let mut waiting = Vec::new();
            let mut ended = None;
            let mut wait = AHEAD_POLL;
            while let Some(handed) = parts.take(wait) {
                match handed {
                    Handed::Part(part) => waiting.push(part),
                    Handed::Ended(result) => {
                        ended = Some(result.is_ok());
                        break;
                    }
                }
                wait = Duration::ZERO;
            }
            if !waiting.is_empty() && !underway.take_all(waiting) {
                return None;
            }
            match ended {
                Some(true) => return Some(underway),
                Some(false) => return None,
                None => {}
            }
            if looked.is_none_or(|looked| looked.elapsed() >= GLIMPSE_EVERY)
                && underway.drawn().commands > 0
                && let Some(raster) = underway.look()
            {
                serial = serial.wrapping_add(1);
                *lock(&self.shared.look) = Some(Look {
                    serial,
                    raster: Arc::new(raster.into()),
                    target,
                    commands: underway.drawn().commands,
                    page: foreseen.page,
                    origin: foreseen.origin,
                    row: window.row,
                });
                looked = Some(Instant::now());
            }
        }
    }
}

/// A page turn's read running on a thread of its own, with the page drawn beside it, until the
/// window takes it in (ADR 2344) — [`Ahead::read_out`]'s answer.
#[derive(Debug)]
pub struct Turning {
    /// The thread reading, until the window joins it.
    thread: JoinHandle<(Anticipated, Parts, Option<Underway>)>,
    /// Set by the reading thread once its read has ended, before the window is told so.
    done: Arc<AtomicBool>,
    /// The drawing beside the read, which the frame of the page is finished from.
    ahead: Ahead,
    /// Which page is being read, counted from zero.
    page: usize,
    /// When the read was handed out.
    began: Instant,
}

impl Turning {
    /// Whether the read has ended, however it ended — one look, which blocks on nothing.
    ///
    /// **The flag and not only the thread's end**, because a window woken by [`Ahead::read_out`]'s
    /// `ended` looks at once, and the thread that woke it may not have returned yet; a look that
    /// found it still running would put the window back to sleep with nothing left to wake it.
    #[must_use]
    pub fn ended(&self) -> bool {
        self.done.load(Ordering::Acquire) || self.thread.is_finished()
    }

    /// Which page is being read, counted from zero.
    #[must_use]
    pub const fn page(&self) -> usize {
        self.page
    }

    /// How long ago the read was handed out.
    #[must_use]
    pub fn since(&self) -> Duration {
        self.began.elapsed()
    }

    /// Takes the read into `viewer` ([`Viewer::anticipated`]) and hands back what it raised with
    /// the drawing it was drawn beside, for the window's [`crate::Drawing::draw_ahead`] — after
    /// which the window owes the viewer its [`Viewer::read_the_rest`]. Joins the thread, so it is
    /// asked once [`Self::ended`] says the join waits for nothing.
    ///
    /// # Panics
    ///
    /// Where the interpretation or the drawing panicked, with its panic, as a read on the
    /// window's own thread would have.
    pub fn land(self, viewer: &mut Viewer) -> (Vec<Event>, Ahead) {
        let (read, parts, drawn) = match self.thread.join() {
            Ok(read) => read,
            Err(panic) => std::panic::resume_unwind(panic),
        };
        let events = viewer.anticipated(read, Some(&parts)).collect();
        *lock(&self.ahead.shared.drawn) = drawn.map(|underway| (parts, underway));
        (events, self.ahead)
    }
}

/// The end of a [`Turning`]'s read, said on its thread when the read is dropped however it ended,
/// the flag first and the window's wake after it.
struct Ends<F: FnOnce()>(Arc<AtomicBool>, Option<F>);

impl<F: FnOnce()> Drop for Ends<F> {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
        if let Some(ended) = self.1.take() {
            ended();
        }
    }
}

/// How often a window looks for a read ahead's end while one is out (ADR 4243).
///
/// **Four milliseconds, a quarter of a 60 Hz frame**, rather than [`crate::drawing::POLL`]'s one:
/// nobody waits on this read, so taking it in a few milliseconds late costs nothing a reader sees,
/// while a window looking every millisecond through a read of a hundred and more would wake its
/// toolkit a hundred times for it. A command that comes before the look has the read taken in first.
pub const READ_AHEAD_POLL: Duration = Duration::from_millis(4);

/// The page the reader comes to next, read on a thread of its own while the window rests or scrolls,
/// until the window takes it in (`doc/questions/A1203` and `A2806`, ADRs 4227, 4243 and 10246) —
/// [`Self::spawn`]'s answer. Where the view reaches the page first, [`Ahead::take_over`] makes it the
/// read the screen waits for.
#[derive(Debug)]
pub struct ReadingAhead {
    /// The thread reading, until the window joins it.
    thread: JoinHandle<viewer_core::AheadRead>,
    /// Set by the reading thread once its read has ended, before the window is told so.
    done: Arc<AtomicBool>,
    /// Which page is being read, counted from zero.
    page: usize,
    /// When the read was handed out.
    began: Instant,
}

impl ReadingAhead {
    /// Reads `ahead` on a thread of its own, `ended` said on that thread once the read has
    /// ended, however it ended — for a window whose loop waits to be woken (ADR 2360's reason).
    ///
    /// # Errors
    ///
    /// Where the operating system refuses a thread: the window then reads nothing ahead, which
    /// costs a turn only what a turn always cost.
    pub fn spawn(
        ahead: viewer_core::ReadAhead,
        ended: impl FnOnce() + Send + 'static,
    ) -> std::io::Result<Self> {
        let page = ahead.page();
        let done = Arc::new(AtomicBool::new(false));
        let ends = Ends(Arc::clone(&done), Some(ended));
        let thread = std::thread::Builder::new()
            .name("read-ahead".to_owned())
            .spawn(move || {
                let _ends = ends;
                ahead.read()
            })?;
        Ok(Self {
            thread,
            done,
            page,
            began: Instant::now(),
        })
    }

    /// Whether the read has ended — one look, which blocks on nothing; [`Turning::ended`]'s
    /// reason for the flag.
    #[must_use]
    pub fn ended(&self) -> bool {
        self.done.load(Ordering::Acquire) || self.thread.is_finished()
    }

    /// Which page is being read, counted from zero.
    #[must_use]
    pub const fn page(&self) -> usize {
        self.page
    }

    /// How long ago the read was handed out.
    #[must_use]
    pub fn since(&self) -> Duration {
        self.began.elapsed()
    }

    /// Takes the read into `viewer` ([`Viewer::read_ahead_done`]) and says whether the page is
    /// now kept — `None` where the reading thread panicked, which keeps nothing and which the
    /// window tells the reader in [`read_ahead_stopped`]'s sentence. Joins the thread, so it is
    /// asked once [`Self::ended`] says the join waits for nothing.
    ///
    /// **`None` exists only where a panic unwinds.** The build a person runs is
    /// `[profile.release]`, whose `panic = "abort"` ends the process at the panic, read ahead or
    /// not: a page whose reading panics there ends the window while the reader is still on the
    /// page before it, where the turn onto it would have ended it one page later. That is the
    /// release profile's decision about every panic, and not this read's to undo (ADR 8634); a
    /// panic is a defect in this program, and the confined viewer is where a document's bytes
    /// cannot end the window.
    pub fn land(self, viewer: &mut Viewer) -> Option<bool> {
        self.thread
            .join()
            .ok()
            .map(|read| viewer.read_ahead_done(read))
    }
}

/// What a window tells the reader where the read ahead of `page` (counted from zero) panicked —
/// [`ReadingAhead::land`]'s `None`: a defect in this program met on a page the reader has not
/// asked for, said rather than traced alone, because principle 1 lets no error pass in silence
/// (review 2470-V13, ADR 8634).
#[must_use]
pub fn read_ahead_stopped(page: usize) -> String {
    format!(
        "page {} could not be read ahead: reading it stopped at a fault in this program, and \
         nothing is kept of it; turning to it reads it again",
        page.saturating_add(1)
    )
}

/// Whether a command may bring a page on whose read [`Viewer::read_out`] hands out: a turn; a
/// tick, inside which §12.4.4.1's `/Dur` and §12.4.4.2's navigation node advance the page (ADR
/// 2360); and every command that can follow a destination (§12.3.2) to a page — an annotation,
/// outline item or thread bead activated (§12.6.4.2's `GoTo` among its actions), a box turned with
/// what it does (ADR 10147), a find that lands on its hit, a step along the history of views (ADR
/// 8342), and the place of a change gone to (ADR 11281); and every command that can [`uncover`](uncovers) an unread page beside a read one
/// (ADR 8365). A window handles one with its read left to it ([`Viewer::handle_unread`]); while a
/// read is out, [`waits`] says which of them wait behind it.
#[must_use]
pub fn may_turn(command: &Command) -> bool {
    uncovers(command)
        || matches!(
            command,
            Command::GoTo(_)
                | Command::Tick { .. }
                | Command::Activate(_)
                | Command::Edit(Edit::Turn { .. })
                | Command::Find(_)
                | Command::History(_)
                | Command::ShowChange(_)
                | Command::ShowComment { .. }
        )
}

/// Whether a command moves the view over the arrangement without naming a page: a scroll, a
/// zoom, a resize or a turn of the view, which can uncover a page that is not read yet beside the one
/// the view stands at, and the last of which has every page on the screen read again (ADR 11248). Its read is handed out where [`Viewer::read_out`] has one — the uncovered page is read off
/// the window's thread as a turned-to page is — and the command is otherwise ended at once with
/// [`Viewer::read_the_rest`], whether or not it [`turned`] the page (ADR 8365).
#[must_use]
pub fn uncovers(command: &Command) -> bool {
    matches!(
        command,
        Command::Scroll { .. }
            | Command::Zoom { .. }
            | Command::Resize { .. }
            | Command::RotateView(_)
    )
}

/// Whether `command` waits for the read a window has out, `behind` being the commands that already do.
///
/// **A turn waits and a view move does not** (ADR 10139). The core has no way to stop a read part-way,
/// so a second turn handed out would read two pages at once on the same cores (ADR 2344). A scroll, a
/// zoom or a resize hands out nothing while a read is out: the view moves over the pages already
/// read, the core leaves a page it uncovers unread, and [`read_on`] hands that page out once the read
/// is in. It buys the ticks of a scroll that arrive during a read, every one of which waited for the
/// read's end; it costs a stretch of the window's ground where a page is not read yet. It waits where
/// the read itself will move the view ([`Viewer::view_moves_beside_the_read`]). A check box or a radio
/// button turned passes on the same terms: it is an edit whose value a person sees at once, and the page
/// that what it does may lead to is left unread as an uncovered one is (ADR 10192).
///
/// **Nothing passes what waits, but for work on the document where only the view waits** (ADR 10181).
/// Commands are carried out in the order they were given, or a scroll would move the page a turn has
/// still to leave. An edit, an undo or an answer to a script's question has no such order with a turn
/// or a scroll: it says itself which field or annotation it is about, and does the same before the
/// page is turned as after. So it is carried out at once, which a window that reads a field's value
/// back at every key rests on. Behind anything that may change the document itself — a link
/// followed, a click, another document brought to the front — it keeps its place.
#[must_use]
pub fn waits(command: &Command, viewer: &Viewer, behind: &VecDeque<Behind>) -> bool {
    if behind.is_empty() {
        let moves = uncovers(command) || matches!(command, Command::Edit(Edit::Turn { .. }));
        return may_turn(command) && !(moves && viewer.view_moves_beside_the_read());
    }
    !(works_on_the_document(command) && behind.iter().all(only_moves_the_view))
}

/// Whether a command is work on the document that says for itself what it is about, so that it does the
/// same whichever page the view stands at: [`waits`]' one exception. A command that may turn the page
/// is none, whatever else it does.
///
/// What the work is done with is in it too — the clock an edit is dated by, the keys a script reads,
/// the language a save states — because a window sends those just before the work, and one left behind
/// would hold the next of them up.
fn works_on_the_document(command: &Command) -> bool {
    !may_turn(command)
        && matches!(
            command.bare(),
            Command::Edit(_)
                | Command::Undo
                | Command::Redo
                | Command::BackTo(_)
                | Command::TakeOut(_)
                | Command::CommitField { .. }
                | Command::CancelField { .. }
                | Command::AnswerScripts { .. }
                | Command::AnswerScript { .. }
                | Command::Answer { .. }
                | Command::Respond { .. }
                | Command::Unanswered { .. }
                | Command::Save
                | Command::Written { .. }
                | Command::OnDisk { .. }
                | Command::Clock(_)
                | Command::Keys(_)
                | Command::TypingLanguage(_)
        )
}

/// Whether a command that waits only moves the view, looks for something, says that time has passed or
/// answers a frame, so that work on the document may be carried out before it.
fn moves_only_the_view(command: &Command) -> bool {
    uncovers(command)
        || matches!(
            command,
            Command::GoTo(_)
                | Command::Tick { .. }
                | Command::Find(_)
                | Command::History(_)
                | Command::ShowChange(_)
                | Command::ShowComment { .. }
                | Command::RenderReady { .. }
                | Command::Declined { .. }
                | Command::Pointer {
                    action: PointerAction::Moved,
                    ..
                }
        )
}

/// [`moves_only_the_view`] of what waits. What a press comes to is not known, so it is none.
fn only_moves_the_view(waiting: &Behind) -> bool {
    waiting.command().is_some_and(moves_only_the_view)
}

/// The documents work waits for among `behind`: an edit or an undo the viewer has not been given, for
/// which it has raised no [`Event::Dirty`]. A window that is to be closed asks this beside whether each
/// document is dirty, or it would end that work without a word (ADRs 10054, 10181).
///
/// The document in front is the viewer's and not the window's: a tab chosen while something waits is in
/// front in the window at once, and in the viewer when its `Command::Focus` is carried out. So the
/// queue is walked with the document each of its commands will meet (ADR 10262). A press that is kept and
/// may come to an edit counts as one: asked about for nothing is better than lost (ADR 10734).
#[must_use]
pub fn documents_with_an_edit(behind: &VecDeque<Behind>, viewer: &Viewer) -> BTreeSet<DocumentId> {
    let mut front = viewer.in_front().map(|front| front.document());
    let mut worked_on = BTreeSet::new();
    for waiting in behind {
        // A press that is kept comes to an edit or to none, and nobody knows yet.
        let Some(command) = waiting.command() else {
            if waiting.press().is_some_and(crate::Press::may_edit) {
                worked_on.extend(front);
            }
            continue;
        };
        match command.bare() {
            Command::Focus(id) | Command::Open { id, .. } => front = Some(*id),
            Command::Close(id) => {
                worked_on.remove(id);
                if front == Some(*id) {
                    front = None;
                }
            }
            Command::Edit(_)
            | Command::Undo
            | Command::Redo
            | Command::BackTo(_)
            | Command::TakeOut(_)
            | Command::CommitField { .. } => {
                worked_on.extend(front);
            }
            _ => {}
        }
    }
    worked_on
}

/// The field whose value `command` changes, where that is what it does: typed or chosen, turned with
/// what its widget does, or a file chosen for it.
#[must_use]
pub fn field_changed_by(command: &Command) -> Option<&QualifiedName> {
    match command.bare() {
        Command::Edit(edit) => field_changed(edit),
        _ => None,
    }
}

/// [`field_changed_by`] of an edit.
#[must_use]
pub fn field_changed(edit: &Edit) -> Option<&QualifiedName> {
    // Every edit is named, so that one added to the vocabulary is placed here.
    match edit {
        Edit::SetField { field, .. }
        | Edit::Turn { field, .. }
        | Edit::ChooseFile { field, .. } => Some(field),
        Edit::Markup { .. }
        | Edit::Redact { .. }
        | Edit::DiscardRedactions
        | Edit::FreeText { .. }
        | Edit::SetFreeText { .. }
        | Edit::SetNoteText { .. }
        | Edit::Attach { .. }
        | Edit::Detach { .. }
        | Edit::SetInformation { .. }
        | Edit::TakeOutMetadata { .. }
        | Edit::Note { .. }
        | Edit::Reply { .. }
        | Edit::State { .. }
        | Edit::Comments { .. }
        | Edit::Delete { .. }
        | Edit::Move { .. }
        | Edit::Resize { .. } => None,
    }
}

/// The fields a value waits for among `behind`: what the viewer answers of such a field is what it held
/// before the person's last change to it. A window that places a toolkit's control over a field shows
/// that change in it already, and writes nothing back into it while it is named here: the next
/// character is added to what the control shows, and the next click turns what it shows, so an older
/// value written there would lose the one and undo the other (ADRs 10192, 10262).
#[must_use]
pub fn fields_changed_behind<'a>(
    behind: impl IntoIterator<Item = &'a Behind>,
) -> Vec<QualifiedName> {
    behind
        .into_iter()
        .filter_map(|waiting| waiting.command().and_then(field_changed_by))
        .cloned()
        .collect()
}

/// The text note whose words `command` changes, where that is what it does.
#[must_use]
pub fn note_changed_by(command: &Command) -> Option<pdf_syntax::ObjectId> {
    match command.bare() {
        Command::Edit(Edit::SetNoteText { annotation, .. }) => Some(*annotation),
        _ => None,
    }
}

/// Whether an edit sent now would wait behind one of `behind` ([`waits`]). A window that makes an edit
/// out of the value the viewer answers with takes the reads in first where this says so
/// ([`Turning::land`]): the viewer answers with the value as it was before whatever waits, and the
/// edit made from it would undo that (ADR 10181).
#[must_use]
pub fn holds_an_edit_up(behind: &VecDeque<Behind>) -> bool {
    !behind.iter().all(only_moves_the_view)
}

/// Whether a window may put up a frame of the pages it holds, `held` naming them, while a read is out
/// and the view moves beside it (ADRs 10139, 10155).
///
/// One of them has to be on the screen, or the frame is bare ground where the last picture is a page.
/// **And none may have lost its reading**: a zoom takes it from a page whose marks the magnification
/// places or whose layers it switches, and what the window holds of that page is the old marks at the
/// old size. A page shown as it was read before the last change has one, and is asked for at every size
/// the view gives it (ADR 10181), so a zoom goes on showing it once one read of it is in.
pub fn draws_beside_the_read(
    viewer: &Viewer,
    held: &(impl Iterator<Item = usize> + Clone),
) -> bool {
    !held.clone().any(|page| viewer.is_unread(page))
        && held.clone().any(|page| {
            matches!(
                viewer.query(viewer_core::Query::PageGeometry(page)),
                viewer_core::Answer::Geometry(_)
            )
        })
}

/// Goes on from a read just taken in ([`Turning::land`]): what the viewer asks to be drawn now, and
/// the next read, where the view uncovered further pages while that one ran (ADR 10139) or the pages it
/// brought in were changed meanwhile (ADR 10181).
///
/// **`other_work` is whether the window's loop has work it does only while no read is out**: a search's
/// next step, a script's timer. The next read is then put off where every page it would be of has a
/// picture ([`Viewer::put_off_the_read`]), or somebody typing beside a slow page would keep that work
/// from ever being done. The window does one round of it and hands the read out with [`read_again`]
/// (ADR 10192).
///
/// `waiting` is the first command that waits behind the read, handled next. Where it [`may_turn`]
/// the page, what is unread is left for it, so that a page the turn leaves is not read first; a
/// window hands it out after the command, whether or not that turned
/// ([`Viewer::awaits_a_read`]). `window` is the window as it stands, or `None` before
/// its first layout, where the rest is read in place.
pub fn read_on(
    viewer: &mut Viewer,
    window: Option<Window>,
    waiting: Option<&Command>,
    other_work: bool,
) -> (Vec<Event>, Option<ReadOut>) {
    if waiting.is_some_and(may_turn) {
        return (viewer.ask_for_what_is_read().collect(), None);
    }
    if other_work && window.is_some() && viewer.put_off_the_read() {
        return (viewer.read_the_rest().collect(), None);
    }
    read_again(viewer, window)
}

/// The viewer of a window that reads its pages beside the drawing: one that shows a page with a slow
/// JPEG 2000 picture at a first look, and is then handed the page's own read
/// ([`Viewer::takes_a_first_look`], ADR 10665). `extent` is the window's, or nothing before it has one.
#[must_use]
pub fn viewer(extent: (u32, u32)) -> Viewer {
    let mut viewer = Viewer::new(extent.0, extent.1, 1.0);
    viewer.takes_a_first_look(true);
    viewer
}

/// The next read, [`read_on`] having put it off or not: handed out where the viewer has one, and what
/// is to be drawn asked for.
pub fn read_again(viewer: &mut Viewer, window: Option<Window>) -> (Vec<Event>, Option<ReadOut>) {
    // Before the rest is read, so that the pages handed out are left to their read.
    let next = window.and_then(|window| viewer.read_out(window.viewport(), window.scale));
    (viewer.read_the_rest().collect(), next)
}

/// Whether a command [`may_turn`] turns the page whatever it meets: only an outright turn. Every
/// other one is a turn only where it [`turned`] the page, and is otherwise ended at once with
/// [`Viewer::read_the_rest`], as [`Viewer::handle`] would have ended it — a link to a web page or a
/// field's toggle reads nothing off the window's thread (ADR 8342).
#[must_use]
pub fn turns_whatever_it_meets(command: &Command) -> bool {
    matches!(command, Command::GoTo(_))
}

/// Whether a tick, or another command that only may turn ([`turns_whatever_it_meets`]), handled
/// with its read left to the window turned the page, which is when its read is handed out; one
/// that turned nothing is ended with [`Viewer::read_the_rest`] at once, so a script timer's
/// re-read of a page stays where [`Viewer::handle`] made it (ADRs 1957, 2360, 8342).
#[must_use]
pub fn turned(events: &[Event]) -> bool {
    events
        .iter()
        .any(|event| matches!(event, Event::PageChanged { .. }))
}

impl std::fmt::Debug for Ahead {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Ahead")
            .field("window", &*lock(&self.shared.window))
            .field(
                "drawn",
                &lock(&self.shared.drawn)
                    .as_ref()
                    .map(|(_, underway)| underway.drawn()),
            )
            .finish_non_exhaustive()
    }
}

/// A lock whose holder cannot have left it half-written: every write above is one assignment.
fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A read ahead that panicked is said to the reader, by page** (review 2470-V13, ADR 8634):
    /// the sentence names the page as the reader counts it, says nothing was kept, and that the
    /// turn onto it reads it again.
    #[test]
    fn a_read_ahead_that_stopped_is_said_by_its_page() {
        let said = read_ahead_stopped(1);
        assert!(said.starts_with("page 2 could not be read ahead"), "{said}");
        assert!(said.contains("nothing is kept of it"), "{said}");
        assert!(said.ends_with("turning to it reads it again"), "{said}");
    }

    /// **A look follows the page once the document says where it is** (ADR 10231): at its own size
    /// where the first frame is foreseen until then, and at the page's place and extent after a zoom.
    #[test]
    fn a_look_goes_where_its_page_is() {
        let raster = pdf_render::Raster {
            width: 60,
            height: 80,
            format: pdf_render::RasterFormat::Rgba8,
            data: vec![255; 60 * 80 * 4],
        };
        let look = Look {
            serial: 1,
            raster: Arc::new(PagePixels::new(raster)),
            target: TargetSpec {
                width: 60,
                height: 80,
                transform: pdf_render::Transform::IDENTITY,
            },
            commands: 1,
            page: 0,
            origin: (20.0, 10.0),
            row: 32,
        };
        let before = look.placed(|_| None);
        assert_eq!(
            (before.frame.origin, before.extent),
            ((20.0, 42.0), (60, 80)),
            "beneath the row that is not given yet"
        );
        let zoomed = viewer_core::PageGeometry {
            page: pdf_render::Size {
                width: 60.0,
                height: 80.0,
            },
            scale: 2.0,
            width: 120,
            height: 160,
            origin: (-10.0, -30.0),
        };
        let after = look.placed(|_| Some(zoomed));
        assert_eq!(
            (after.frame.origin, after.extent),
            ((-10.0, -30.0), (120, 160))
        );
    }

    fn at(operators: u64, taken: u64, held: u64) -> Reading {
        Reading {
            operators,
            taken,
            held,
        }
    }

    #[test]
    fn the_sentence_states_a_share_of_the_stream_and_a_count_of_operators() {
        assert_eq!(
            reading(at(14_496_125, 19_766_752, 39_533_504)),
            "reading the page: 50 % of its contents, 14.5 million operators so far"
        );
        assert_eq!(reading(at(0, 0, 0)), "reading the document");
        assert_eq!(
            reading(at(999, 1, 1_000)),
            "reading the page: 0 % of its contents, 999 operators so far"
        );
    }

    #[test]
    fn the_bar_fills_by_the_share_and_is_absent_without_one() {
        assert_eq!(bar(at(1, 1, 4), 8).as_deref(), Some("██░░░░░░"));
        assert_eq!(bar(at(1, 4, 4), 4).as_deref(), Some("████"));
        assert_eq!(bar(at(0, 0, 0), 4), None);
    }

    #[test]
    fn a_page_is_not_a_hundred_percent_before_it_is() {
        assert_eq!(percent(0.999), "99 %");
        assert_eq!(percent(1.0), "100 %");
    }

    #[test]
    fn work_that_ends_inside_the_warning_is_joined_as_before() {
        let loading = Loading::start(|| 41 + 1);
        assert!(loading.wait());
        assert!(loading.showing().is_none());
        assert_eq!(loading.join().ok(), Some(42));
    }

    /// A document committed beside this crate, opened in a viewer with no viewport — the opening
    /// thread's state before page one is read.
    fn opened() -> Viewer {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN001-BPC.pdf");
        let bytes = std::fs::read(path).expect("the document is committed beside this crate");
        let mut viewer = Viewer::new(0, 0, 1.0);
        let _ = viewer
            .handle(Command::Open {
                id: DocumentId(1),
                bytes: bytes.into(),
                password: None,
                fragment: None,
            })
            .count();
        viewer
    }

    /// The first render request a viewer makes once it is told a viewport.
    fn first_request(viewer: &mut Viewer) -> viewer_core::RenderRequest {
        viewer
            .handle(Command::Resize {
                width: 600,
                height: 800,
                scale: 1.0,
            })
            .find_map(|event| match event {
                Event::NeedsRender(request) => Some(request),
                _ => None,
            })
            .expect("a viewport asks for page one")
    }

    /// A document's row above page one is known to the drawing before anything is drawn: a form's page
    /// is drawn ahead for the window less its line, and a page of a document with nothing to say for the
    /// window less what stands above every page, so both are what the first frame asks for (ADRs 11214,
    /// 11296).
    #[test]
    fn the_window_is_the_one_the_document_that_opens_will_have() {
        let told = Window {
            width: 600,
            height: 800,
            inset: 0,
            row: 40,
            line: Some(66),
            scale: 1.0,
        };
        assert_eq!(told.holding(true).viewport(), (600, 734));
        assert_eq!(told.holding(false).viewport(), (600, 760));
        let standing = Window { line: None, ..told };
        assert_eq!(standing.holding(true).viewport(), (600, 760));
    }

    /// A page read inside [`GLIMPSE_AFTER`] — every page a launch gate measures — is read on the
    /// opening thread's behalf and taken in exactly as `Viewer::anticipate` takes it, and nothing
    /// is drawn ahead of it (ADR 1855).
    #[test]
    fn a_page_read_inside_the_wait_is_taken_in_as_anticipate_takes_it_and_drawn_after() {
        let mut before = opened();
        let _ = before.anticipate().count();
        let asked_before = first_request(&mut before);

        let ahead = Ahead::page_sized();
        ahead.window_is(Window {
            width: 600,
            height: 800,
            inset: 0,
            row: 0,
            line: None,
            scale: 1.0,
        });
        let mut after = opened();
        drop(ahead.anticipate(&mut after));
        let asked_after = first_request(&mut after);

        assert_eq!(asked_after.target, asked_before.target);
        assert!(
            asked_after.list.as_ref() == asked_before.list.as_ref(),
            "the page read on its own thread is the page `anticipate` reads"
        );
        assert!(ahead.look().is_none(), "nothing was looked at");
        assert!(
            ahead
                .take_for(&asked_after.list, asked_after.target)
                .is_none(),
            "nothing was drawn ahead of a page read inside the wait"
        );
    }

    /// Two pages, page one carrying a §12.5.6.5 link whose `/Dest` (§12.3.2.2) is page two.
    fn a_link_to_page_two() -> Vec<u8> {
        let objects: [&[u8]; 7] = [
            b"<< /Type /Catalog /Pages 2 0 R >>",
            b"<< /Type /Pages /Count 2 /Kids [3 0 R 4 0 R] >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 6 0 R /Annots [5 0 R] >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 7 0 R >>",
            b"<< /Type /Annot /Subtype /Link /Rect [0 0 50 50] /Dest [4 0 R /Fit] >>",
            b"<< /Length 14 >>\nstream\n0 0 50 50 re f\nendstream",
            b"<< /Length 16 >>\nstream\n10 10 80 80 re f\nendstream",
        ];
        let mut out = b"%PDF-2.0\n".to_vec();
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", index.saturating_add(1)).as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        out.extend_from_slice(b"xref\n0 8\n0000000000 65535 f \n");
        for offset in offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!("trailer\n<< /Size 8 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
        );
        out
    }

    /// Review 2394's U04: a link followed to a page not yet read is handled as a turn is — the
    /// page it brings on is handed out to be read off the window's thread (ADR 8342) — and a
    /// command that turns nothing reads nothing out.
    #[test]
    fn a_link_to_an_unread_page_hands_its_read_out() {
        let link = Command::Activate(pdf_syntax::ObjectId::new(5, 0));
        assert!(may_turn(&link));
        assert!(!turns_whatever_it_meets(&link));
        let turned_box = Command::Edit(Edit::Turn {
            widget: pdf_syntax::ObjectId::new(5, 0),
            field: QualifiedName::root("box"),
            value: viewer_core::Entered::Cleared,
            at: None,
        });
        assert!(
            may_turn(&turned_box),
            "it performs its actions as a link does"
        );
        assert!(!turns_whatever_it_meets(&turned_box));
        let mut viewer = Viewer::new(300, 200, 1.0);
        let _ = viewer
            .handle(Command::Open {
                id: DocumentId(1),
                bytes: a_link_to_page_two().into(),
                password: None,
                fragment: None,
            })
            .count();
        let events: Vec<Event> = viewer.handle_unread(link).collect();
        assert!(turned(&events), "the link's destination turns the page");
        let read_out = viewer
            .read_out((300, 200), 1.0)
            .expect("the page the link brought on is handed out");
        assert_eq!(read_out.page(), 1);
    }

    /// Review 2394's U04's remainder: a scroll, zoom or resize may uncover an unread page beside
    /// a read one, so a window handles it with its read left to it, as a turn (ADR 8365); a
    /// command that moves no view is neither.
    #[test]
    fn a_scroll_a_zoom_and_a_resize_may_uncover_a_page_to_read_out() {
        let moving = [
            Command::Scroll { dx: 0.0, dy: 40.0 },
            Command::Zoom {
                zoom: viewer_core::Zoom::In,
                at: None,
            },
            Command::Resize {
                width: 300,
                height: 400,
                scale: 1.0,
            },
        ];
        for command in &moving {
            assert!(uncovers(command) && may_turn(command), "{command:?}");
            assert!(!turns_whatever_it_meets(command), "{command:?}");
        }
        assert!(!uncovers(&Command::GoTo(viewer_core::PageTarget::Next)));
        assert!(!uncovers(&Command::Presented) && !may_turn(&Command::Presented));
    }

    #[test]
    fn work_that_panics_still_ends_the_wait() {
        let loading = Loading::start(|| -> u8 { panic!("the work fell over") });
        assert!(loading.wait());
        assert!(loading.join().is_err());
    }
}
