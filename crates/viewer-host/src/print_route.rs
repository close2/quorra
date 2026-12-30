//! Which way a granted print leaves a toolkit window, and the job that takes the press's way.
//!
//! The two toolkit windows print through their own dialogues, which paint this program's raster
//! into an RGB context (ADR 1180). RFC 0009 section 2.8's spool carries the page in its output
//! intent's colourants instead, through §14.11.5's "from CIE" table, and [`crate::print_submission`]
//! hands it to a printer over IPP. This module is the choice between the two and the job that
//! carries the second (ADR 8958).
//!
//! # The choice is the printer's answer
//!
//! A toolkit's dialogue names the printer a person chose by its CUPS queue name. [`Route::ask`]
//! asks that queue on this machine's CUPS what it takes, as [`crate::print_submission::Printer::accepts`]
//! asks any printer, and [`Route::of`] reads the answer: **the press's route only where the queue
//! takes PDF in colour** ([`Accepts::press_cmyk`]). Everything else keeps the toolkit's path, which
//! stays the default — no CUPS on this machine, a name no queue has (a dialogue's *Print to File*),
//! a queue that takes no PDF, one that says it prints no colour. Each of those is a sentence
//! ([`Route::Toolkit`]) rather than a silence, because a person who asked for the press's
//! colourants is owed the reason they did not get them.
//!
//! # The job runs off the toolkit's thread
//!
//! A window draws each page as it already draws a printed page — on a thread of its own, under the
//! reader's stop (`crate::printing::PrintingPage`, ADR 4127) — and hands the drawn page to a
//! [`PressJob`]. The job's own thread converts and compresses it into the spool
//! ([`crate::spool::SpoolingJob`]), and once the last page is in, submits the spool. So neither the
//! `B2A` conversion of a page at a printer's resolution nor the exchange with the printer is done
//! on the thread that reads keys. A confined window's page is its worker's marks and press as they
//! crossed, drawn on the window's side ([`PressPrint::start_crossed`], ADR 9054): the spool and the
//! submission are the same, and the worker holds no printer.

use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use pdf_model::icc::Rendering;
use pdf_model::output_intent::PrintPress;

use crate::print_submission::{
    Accepts, JobPaper, JobTemplate, PrintGrant, Printer, SubmissionError, Taken,
};
use crate::printing::PrintedSheet;
use crate::spool::{PaperLies, SpoolingJob};

/// Where this machine's CUPS answers IPP: RFC 3510 section 4's port on the loopback name, which is
/// where CUPS listens by default and the address its own clients use for a local queue.
const LOCAL_CUPS: &str = "ipp://localhost:631/printers/";

/// Where this machine's CUPS answers the operations about the whole print system, such as
/// CUPS-Get-Printers: the same port's root.
const LOCAL_CUPS_SERVER: &str = "ipp://localhost:631/";

/// The words a toolkit's print dialogue offers the press's route under, which both windows use: the
/// printer is sent a PDF in the colourants of the document's output intent (ISO 32000-2 §14.11.5).
pub const OFFER: &str = "Send this printer the inks of the press the document was made for, each \
                         page at its own size";

/// What a job says where the dialogue chose the current page or a selection.
pub const NOT_CURRENT: &str = "printing through the dialogue, as the screen shows the page: the \
                                  press's route prints every page or the ranges chosen";
/// What a job says where the dialogue chose even or odd pages alone.
pub const NOT_EVEN_ODD: &str = "printing through the dialogue, as the screen shows the page: \
                                  the press's route does not choose even or odd pages alone";
/// What a job says where the dialogue chose several pages a sheet.
pub const NOT_N_UP: &str = "printing through the dialogue, as the screen shows the page: the \
                                  press's route prints one page a sheet";
/// What a job says where the dialogue chose a scale.
pub const NOT_SCALED: &str = "printing through the dialogue, as the screen shows the page: the \
                                  press's route prints each page at its own size";
/// What a job says where the dialogue chose uncollated copies.
pub const NOT_UNCOLLATED: &str = "printing through the dialogue, as the screen shows the page: \
                                  the press's route sends collated copies";

/// What a job says where the dialogue chose an hour to print at that it did not hand to the print
/// system.
pub const NOT_AT_AN_HOUR: &str = "printing through the dialogue, as the screen shows the page: \
                                  the press's route was not told the hour to print at";

/// What a job says where the dialogue's paper is one this route cannot ask the printer for.
#[must_use]
pub fn not_on_that_paper(why: Unpapered) -> String {
    format!("printing through the dialogue, as the screen shows the page: {why}")
}

/// The way a granted print leaves the window.
#[derive(Debug, Clone)]
pub enum Route {
    /// The toolkit's own print path, in the screen's RGB, and the sentence that says why.
    Toolkit {
        /// Why the press's route is not this printer's, worded for the person who chose it.
        why: String,
    },
    /// RFC 0009 section 2.8's spool, over IPP, to a queue that takes PDF in colour.
    Press(PressRoute),
}

/// A CUPS queue that takes PDF in colour, and its answer.
#[derive(Debug, Clone)]
pub struct PressRoute {
    /// The queue's name, as the dialogue gave it.
    queue: String,
    /// Its IPP address.
    printer: Printer,
    /// What it said it takes, which [`Printer::submit_with`] is given rather than asking again.
    /// Shared, because a printer's list of papers is long and a route is cloned with its windows.
    accepts: Arc<Accepts>,
    /// What a test holds shut to keep the job's thread before the page it has just taken.
    #[cfg(test)]
    gate: Option<Arc<Mutex<()>>>,
}

mod paper;

pub use paper::{Paper, Unpapered};

impl PressRoute {
    /// The queue's name, as the dialogue gave it.
    #[must_use]
    pub fn queue(&self) -> &str {
        &self.queue
    }
}

impl Route {
    /// Asks the CUPS queue `queue` on this machine what it takes, and reads the answer
    /// ([`Self::of`]).
    ///
    /// Blocking: one exchange with the loopback address, which CUPS answers in milliseconds and a
    /// machine without CUPS refuses at once. It takes a grant, so it is asked only once the
    /// reader's level has let the print through.
    #[must_use]
    pub fn ask(grant: PrintGrant, queue: &str) -> Self {
        match cups_queue(queue) {
            Ok(printer) => {
                let answer = printer.accepts(grant);
                Self::of(queue, printer, answer)
            }
            Err(refused) => Self::Toolkit {
                why: not_a_queue(queue, &refused),
            },
        }
    }

    /// [`Self::ask`] for a window with no path of its own to fall back on: the press's route, or
    /// the reason it is not this queue's, with no consequence appended — the window that asked
    /// says what follows (ADR 8998).
    ///
    /// # Errors
    ///
    /// The reason, naming the queue, wherever [`Self::ask`] would keep the toolkit's path.
    pub fn ask_press(grant: PrintGrant, queue: &str) -> Result<PressRoute, String> {
        let printer = cups_queue(queue).map_err(|refused| not_a_queue(queue, &refused))?;
        let answer = printer.accepts(grant);
        press_or_reason(queue, printer, answer)
    }

    /// The route `printer`'s `answer` decides: the press's where it takes PDF in colour, the
    /// toolkit's otherwise, with the reason.
    #[must_use]
    pub fn of(queue: &str, printer: Printer, answer: Result<Accepts, SubmissionError>) -> Self {
        match press_or_reason(queue, printer, answer) {
            Ok(route) => Self::Press(route),
            Err(reason) => Self::Toolkit {
                why: format!(
                    "{reason}, so it prints through the dialogue, as the screen shows the page"
                ),
            },
        }
    }

    /// The press's route, where this is it.
    #[must_use]
    pub fn press(&self) -> Option<&PressRoute> {
        match self {
            Self::Press(route) => Some(route),
            Self::Toolkit { .. } => None,
        }
    }
}

/// The press's route where `answer` takes PDF in colour, and otherwise the reason it does not,
/// naming the queue: the one reading [`Route::of`] and [`Route::ask_press`] share.
fn press_or_reason(
    queue: &str,
    printer: Printer,
    answer: Result<Accepts, SubmissionError>,
) -> Result<PressRoute, String> {
    match answer {
        Ok(accepts) if accepts.press_cmyk() => Ok(PressRoute {
            queue: queue.to_owned(),
            printer,
            accepts: Arc::new(accepts),
            #[cfg(test)]
            gate: None,
        }),
        Ok(accepts) if !accepts.pdf() => Err(format!(
            "{queue} takes no PDF (it takes {:?})",
            accepts.formats
        )),
        Ok(_) => Err(format!("{queue} says it prints no colour")),
        Err(error) => Err(format!(
            "{queue} did not answer as a CUPS queue on this machine ({error})"
        )),
    }
}

/// Why a name that is no queue's address was not asked.
fn not_a_queue(queue: &str, refused: &SubmissionError) -> String {
    format!("{queue:?} is not a CUPS queue this program can ask: {refused}")
}

/// The CUPS queue `queue` on this machine, at `ipp://localhost:631/printers/<queue>`.
///
/// The name is written as RFC 3986 section 3.3 path segment: every byte outside section 2.3's
/// unreserved set is percent-encoded, so a queue named with a space or a non-ASCII letter is
/// still one segment naming that queue.
///
/// # Errors
///
/// [`SubmissionError::Address`] for an empty name, and whatever [`Printer::at`] refuses.
pub fn cups_queue(queue: &str) -> Result<Printer, SubmissionError> {
    queue_at(LOCAL_CUPS, queue)
}

/// The queue `queue` of the print system whose queues are at `queues` followed by a name: the
/// encoding [`cups_queue`] states, against any such address.
fn queue_at(queues: &str, queue: &str) -> Result<Printer, SubmissionError> {
    if queue.is_empty() {
        return Err(SubmissionError::Address(queue.to_owned()));
    }
    let mut address = String::from(queues);
    for byte in queue.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            address.push(char::from(byte));
        } else {
            // Writing into a `String` cannot fail.
            let _ = write!(address, "%{byte:02X}");
        }
    }
    Printer::at(&address)
}

/// The sheet a page of the press's route is drawn for: the page's own extent at the job's scale,
/// its corner at the sheet's, as [`crate::printing::sheet`] states it — the spool places every
/// page at its own size (ADR 3910), so §12.5.6.22's media is the page's own.
#[must_use]
pub fn own_size_sheet(size: pdf_render::Size, scale: f32) -> viewer_core::Sheet {
    viewer_core::Sheet {
        media: Some([0.0, 0.0, size.width.max(0.0), size.height.max(0.0)]),
        scale,
        page_scale: 1.0,
    }
}

/// How many drawn pages a job holds before the next is drawn: the one its thread is converting and
/// the one that is next (ADR 9678).
///
/// **A bound on memory, chosen rather than measured.** A US Letter page at 600 dots an inch is
/// 5100 by 6600 pixels, 135 MB of RGBA, and a page of text draws in a fraction of what its
/// conversion and compression cost, so without a bound a long document is held whole as pixels.
/// Two is the least that keeps both threads at work: a page waits ready when the spool wants it,
/// and nothing past that one makes the job end sooner.
const AHEAD: usize = 2;

/// The drawn pages a job holds, counted: handed over and not yet spooled.
#[derive(Debug, Default)]
struct Backlog {
    /// How many.
    held: Mutex<usize>,
    /// Told each time one is let go.
    left: Condvar,
}

impl Backlog {
    /// The count. A thread that panicked while it held the lock had changed the number whole or not
    /// at all, so a poisoned lock's number is still the number.
    fn count(&self) -> MutexGuard<'_, usize> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// One more page held, until the answer is dropped.
    fn hold(self: &Arc<Self>) -> Held {
        let mut held = self.count();
        *held = held.saturating_add(1);
        drop(held);
        Held(Arc::clone(self))
    }

    /// Waits at most `within` until fewer than [`AHEAD`] pages are held, answering whether they are.
    fn room_within(&self, within: Duration) -> bool {
        let (held, _) = self
            .left
            .wait_timeout_while(self.count(), within, |held| *held >= AHEAD)
            .unwrap_or_else(PoisonError::into_inner);
        *held < AHEAD
    }
}

/// One page's place in a [`Backlog`], which travels with the page.
///
/// **Given back by being dropped, not by the thread's saying so**: a job's thread that ends with
/// pages still in its queue, however it ends, drops them, and a window waiting for room is told.
struct Held(Arc<Backlog>);

impl Drop for Held {
    fn drop(&mut self) {
        let mut held = self.0.count();
        *held = held.saturating_sub(1);
        drop(held);
        self.0.left.notify_all();
    }
}

/// One message from the window to the job's thread.
enum Page {
    /// A page whose draw is over, with the press it names and its place in the backlog.
    Drawn(Box<PrintedSheet>, Option<PrintPress>, Held),
    /// A side of the paper with nothing on it, which holds no pixels and so no place.
    Blank,
}

/// What became of the job at the printer.
#[derive(Debug)]
pub enum Sent {
    /// The printer took it.
    Job(Taken),
    /// The printer took it while the reader was stopping it: the submission was under way when the
    /// stop came, so the job was there to be cancelled and was asked to be (ADR 9681).
    Overtaken {
        /// The `job-id` it gave, where it gave one.
        id: Option<i32>,
        /// What became of asking it to cancel the job.
        recall: Recall,
    },
    /// The reader stopped the job, so nothing was sent.
    Stopped,
    /// No page of the job drew, so nothing was sent.
    Empty,
    /// A page that drew could not be put in the spool, for this reason, so nothing was sent: a job
    /// that goes on without a page is the printout ADR 8269 refuses (ADR 9677).
    LeftOut(String),
    /// The printer did not take it.
    Failed(SubmissionError),
    /// The job's thread could not be started, so nothing was spooled or sent.
    NoThread(String),
}

/// What became of a job the printer had when the reader stopped it.
#[derive(Debug)]
pub enum Recall {
    /// The printer cancelled it.
    Cancelled,
    /// The printer was asked, and did not.
    Refused(SubmissionError),
    /// The printer gave the job no number to cancel it by.
    Unnumbered,
    /// The printer had already answered for it when the stop came, so it was not asked.
    TooLate,
}

/// A press job once it is over: what each page left, and what the printer did.
#[derive(Debug)]
pub struct PressOutcome {
    /// What the spool says of its pages, in the order they arose.
    pub notes: Vec<String>,
    /// Pages in the press's colourants.
    pub in_press: usize,
    /// Pages as the screen shows them.
    pub in_rgb: usize,
    /// What the printer did.
    pub sent: Sent,
}

impl PressOutcome {
    /// What a job came to whose thread ended with nothing said.
    fn unanswered() -> Self {
        Self {
            notes: Vec::new(),
            in_press: 0,
            in_rgb: 0,
            sent: Sent::NoThread("the thread spooling it ended without an answer".to_owned()),
        }
    }

    /// The sentence the job ends on, on `queue`.
    #[must_use]
    pub fn sentence(&self, queue: &str) -> String {
        let pages = |count: usize| {
            if count == 1 {
                "1 page".to_owned()
            } else {
                format!("{count} pages")
            }
        };
        let what = || match (self.in_press, self.in_rgb) {
            (press, 0) => format!("{} in the press's colourants", pages(press)),
            (0, rgb) => format!("{} as the screen shows them", pages(rgb)),
            (press, rgb) => format!(
                "{} in the press's colourants and {} as the screen shows them",
                pages(press),
                pages(rgb)
            ),
        };
        match &self.sent {
            Sent::Job(taken) => {
                let job = as_job(taken.id);
                let mut said = format!("sent to {queue} over IPP{job}: {}", what());
                if let Some(unmet) = taken.unmet_sentence() {
                    // Writing into a `String` cannot fail.
                    let _ = write!(said, "; {unmet}");
                }
                said
            }
            Sent::Overtaken { id, recall } => overtaken(queue, *id, recall),
            Sent::Stopped => format!("printing stopped; nothing was sent to {queue}"),
            Sent::Empty => format!("nothing was sent to {queue}: no page of the job drew"),
            Sent::Failed(error @ SubmissionError::Unanswered(_)) => format!(
                "it is not known whether {queue} took the job, so look at its queue before \
                 printing again: {error}"
            ),
            Sent::Failed(error) => format!("nothing printed on {queue}: {error}"),
            Sent::LeftOut(why) | Sent::NoThread(why) => {
                format!("nothing was sent to {queue}: {why}")
            }
        }
    }
}

/// `id` as a sentence names the job it numbers, or nothing where there is no number.
fn as_job(id: Option<i32>) -> String {
    id.map_or_else(String::new, |id| format!(" as job {id}"))
}

/// The last word on a job `queue` had when the reader stopped it: what is still to be expected of
/// the printer, with the number the job is known by there.
fn overtaken(queue: &str, id: Option<i32>, recall: &Recall) -> String {
    let taken = format!(
        "the stop came after {queue} had taken the job{}",
        as_job(id)
    );
    match recall {
        Recall::Cancelled => format!(
            "{taken}; it has cancelled it, though a sheet already printing may still come out"
        ),
        Recall::Refused(error) => {
            format!("{taken}, and it prints unless it is cancelled there: {error}")
        }
        Recall::Unnumbered => format!(
            "{taken}, and gave it no number to cancel it by; it prints unless it is cancelled \
             there"
        ),
        Recall::TooLate => format!("{taken}; it prints unless it is cancelled there"),
    }
}

/// A print on the press's route: drawn pages in, a spool on a thread of its own, the spool sent.
#[derive(Debug)]
pub struct PressJob {
    /// Where drawn pages go, until [`Self::send_off`] closes it.
    pages: Option<Sender<Page>>,
    /// The pages handed over and not yet spooled.
    backlog: Arc<Backlog>,
    /// Raised by [`Self::stop`] and by letting go of the job: the thread sends nothing more.
    stopped: Arc<AtomicBool>,
    /// Raised by [`Self::stop`] alone: a job the printer already has is taken back.
    recalled: Arc<AtomicBool>,
    /// The thread's one answer.
    answer: Receiver<PressOutcome>,
    /// The answer, once it has come.
    outcome: Option<PressOutcome>,
}

impl PressJob {
    /// Starts the job's thread for `route`, under `grant`, its pages drawn at `scale` pixels a
    /// point and converted under `rendering`, sent as `title` with `template`'s choices, each page
    /// at its own size. Where `template` settles no paper the job asks for its pages' own, and says
    /// so where it cannot (ADR 9680).
    #[must_use]
    pub fn start(
        route: PressRoute,
        grant: PrintGrant,
        scale: f32,
        rendering: Rendering,
        title: String,
        template: JobTemplate,
    ) -> Self {
        let (pages, arriving) = mpsc::channel::<Page>();
        let (answering, answer) = mpsc::channel();
        let stopped = Arc::new(AtomicBool::new(false));
        let stop = Arc::clone(&stopped);
        let recalled = Arc::new(AtomicBool::new(false));
        let recall = Arc::clone(&recalled);
        let spawned = std::thread::Builder::new()
            .name("print-spool".to_owned())
            .spawn(move || {
                let job = SpoolingJob::new(scale, route.accepts.press_cmyk(), rendering);
                let sending = Sending {
                    route,
                    grant,
                    title,
                    template,
                    stop,
                    recall,
                };
                // A window that has gone has nobody to tell.
                let _ = answering.send(sending.spooled(job, arriving));
            });
        let outcome = spawned.err().map(|error| PressOutcome {
            notes: Vec::new(),
            in_press: 0,
            in_rgb: 0,
            sent: Sent::NoThread(format!("no thread could be started to spool it: {error}")),
        });
        Self {
            pages: outcome.is_none().then_some(pages),
            backlog: Arc::default(),
            stopped,
            recalled,
            answer,
            outcome,
        }
    }

    /// A page whose draw is over, and the press its `Query::PrintPage` answer named.
    pub fn add(&self, sheet: PrintedSheet, press: Option<PrintPress>) {
        self.hand(Page::Drawn(Box::new(sheet), press, self.backlog.hold()));
    }

    /// A side left blank after the pages added so far ([`crate::spool::Spool::add_blank_page`]).
    pub fn add_blank(&self) {
        self.hand(Page::Blank);
    }

    /// How many drawn pages the job holds: handed over and not yet spooled.
    #[must_use]
    pub fn held(&self) -> usize {
        *self.backlog.count()
    }

    /// Waits at most `within` until the job holds few enough drawn pages for one more to be drawn,
    /// answering whether it does (`AHEAD`).
    #[must_use]
    pub fn room_within(&self, within: Duration) -> bool {
        self.backlog.room_within(within)
    }

    /// Whether the job is over before its last page was handed over: a page it could not spool, or
    /// a thread that is gone. Never waits; [`Self::outcome_within`] then answers at once.
    #[must_use]
    pub fn ended(&mut self) -> bool {
        if self.outcome.is_none() {
            self.outcome = match self.answer.try_recv() {
                Ok(outcome) => Some(outcome),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(PressOutcome::unanswered()),
            };
        }
        self.outcome.is_some()
    }

    /// Every page is in: the spool is finished and sent.
    pub fn send_off(&mut self) {
        self.pages = None;
    }

    /// The job is stopped: nothing more is spooled, and nothing is sent; a job the printer takes
    /// from a submission already under way is cancelled there ([`Sent::Overtaken`]).
    pub fn stop(&mut self) {
        self.recalled.store(true, Ordering::Relaxed);
        self.stopped.store(true, Ordering::Relaxed);
        self.pages = None;
    }

    /// Waits at most `within` for the job to be over, answering its outcome once it is.
    pub fn outcome_within(&mut self, within: Duration) -> Option<PressOutcome> {
        if let Some(outcome) = self.outcome.take() {
            return Some(outcome);
        }
        match self.answer.recv_timeout(within) {
            Ok(outcome) => Some(outcome),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => Some(PressOutcome::unanswered()),
        }
    }

    /// Hands `page` to the thread, which holds the receiving end until the job is sent off.
    fn hand(&self, page: Page) {
        if let Some(pages) = &self.pages {
            // A thread that has ended has already answered; `outcome_within` reads that answer.
            let _ = pages.send(page);
        }
    }
}

/// The job as its own thread holds it: where it goes, and as what.
struct Sending {
    /// The queue, and what it takes.
    route: PressRoute,
    /// The core's grant, which each exchange is made under.
    grant: PrintGrant,
    /// The job's name in the queue.
    title: String,
    /// What the dialogue chose.
    template: JobTemplate,
    /// Raised by [`PressJob::stop`] and by the window's letting go of the job.
    stop: Arc<AtomicBool>,
    /// Raised by [`PressJob::stop`] alone.
    recall: Arc<AtomicBool>,
}

impl Sending {
    /// Whether the job has been stopped.
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    /// Spools each page as it arrives into `job`, and once the last is in, sends the spool: what
    /// the job came to.
    fn spooled(self, mut job: SpoolingJob, arriving: Receiver<Page>) -> PressOutcome {
        for page in arriving {
            if self.stopped() {
                break;
            }
            let Page::Drawn(sheet, press, held) = page else {
                job.add_blank();
                continue;
            };
            #[cfg(test)]
            let _open = self
                .route
                .gate
                .as_ref()
                .map(|gate| gate.lock().unwrap_or_else(PoisonError::into_inner));
            job.add_sheet(*sheet, press.as_ref());
            // The page's pixels are gone, so the next may be drawn.
            drop(held);
            if job.left_out().is_some() {
                break;
            }
        }
        let withheld = if self.stopped() {
            Some(Sent::Stopped)
        } else if let Some(why) = job.left_out() {
            Some(Sent::LeftOut(why.to_owned()))
        } else if job.page_count() == 0 {
            Some(Sent::Empty)
        } else {
            None
        };
        let (paper, unpapered) = self.paper(job.sizes());
        job.lie_on(paper.as_ref().map_or(PaperLies::Upright, JobPaper::lies));
        let mut spooled = job.finish();
        let sent = if let Some(withheld) = withheld {
            withheld
        } else {
            spooled.notes.extend(unpapered);
            self.submitted(spooled.bytes, paper)
        };
        PressOutcome {
            notes: spooled.notes,
            in_press: spooled.in_press,
            in_rgb: spooled.in_rgb,
            sent,
        }
    }

    /// The paper the job asks for: what its window settled, or its pages' own, from the extents
    /// `sizes` they were spooled at; and what is to be said of how the pages then print.
    fn paper(&self, sizes: &[(f32, f32)]) -> (Option<JobPaper>, Option<String>) {
        if self.template.paper.is_some() {
            return (self.template.paper.clone(), self.route.scales_the_pages());
        }
        let own = self.route.paper_of(sizes.iter().copied());
        (own.paper, own.owed)
    }

    /// The finished `spool`, handed to the printer on `paper`, and what it answered.
    ///
    /// Every page is placed at its own size, whoever started the job, so the printer is told not
    /// to scale one, unless it said that it cannot be told (ADR 9865).
    fn submitted(&self, spool: Vec<u8>, paper: Option<JobPaper>) -> Sent {
        let template = JobTemplate {
            paper,
            own_size: self.route.accepts.paper.keeps_the_size(),
            ..self.template.clone()
        };
        match self.route.printer.submit_unless(
            self.grant,
            &self.route.accepts,
            spool,
            &self.title,
            &template,
            &self.recall,
        ) {
            // Asked again now that the printer has it: the submission of a long job takes long
            // enough to be stopped in.
            Ok(Taken { id, .. }) if self.recall.load(Ordering::Relaxed) => Sent::Overtaken {
                id,
                recall: match id.map(|id| self.route.printer.cancel(self.grant, id)) {
                    Some(Ok(())) => Recall::Cancelled,
                    Some(Err(error)) => Recall::Refused(error),
                    None => Recall::Unnumbered,
                },
            },
            Ok(taken) => Sent::Job(taken),
            // The printer did not get the job whole, and the reader no longer wants it.
            Err(SubmissionError::Exchange(_)) if self.recall.load(Ordering::Relaxed) => {
                Sent::Stopped
            }
            Err(error) => Sent::Failed(error),
        }
    }
}

/// A job a window let go of before it was over sends nothing more. One the printer is already
/// taking is left to print, because closing a document is not asking for its printout to be
/// cancelled, and there would be no window left to say that it had been (ADR 9681).
impl Drop for PressJob {
    fn drop(&mut self) {
        if self.outcome.is_none() {
            self.stopped.store(true, Ordering::Relaxed);
        }
    }
}

/// What a window does next for a print on the press's route ([`PressPrint::wait`]).
#[derive(Debug)]
pub enum Progress {
    /// Nothing new: ask again after `crate::printing::POLL`.
    Waiting,
    /// Page `index`, zero-based, is next: the window states its sheet ([`own_size_sheet`] of
    /// `Query::PrintSize`, at [`PressPrint::scale`]), asks `Query::PrintPage` and hands the answer
    /// to [`PressPrint::start`].
    Next(usize),
    /// The job is over: every sentence its pages left, and the sentence it ends on.
    Over {
        /// What the pages said, in order.
        notes: Vec<String>,
        /// The job's last word.
        ending: String,
    },
}

/// A print on the press's route as a window drives it: one page drawing at a time off the
/// toolkit's thread, each handed to the [`PressJob`] once drawn, the job sent once the last is in.
///
/// **A page that does not draw stops the job, and nothing is sent** — the rule the toolkit path
/// keeps for the same page (ADR 8269), so the two routes leave a person with the same paper or
/// none, never a job with a page missing that nobody said.
#[derive(Debug)]
pub struct PressPrint {
    /// The queue, for the sentences.
    queue: String,
    /// The scale every page is drawn at.
    scale: f32,
    /// The transform and compensation every page is converted into its press under.
    rendering: Rendering,
    /// What is still to go into the spool, in order: a page to draw, zero-based, or a blank one.
    pages: std::collections::VecDeque<Option<usize>>,
    /// How many pages the job prints.
    of: usize,
    /// The page drawing, and the press its answer named.
    drawing: Option<(crate::printing::PrintingPage, Option<PrintPress>)>,
    /// The job.
    job: PressJob,
    /// The page the window was told to start and has not yet.
    asked: Option<usize>,
    /// Whether every page has been handed over or the job stopped.
    closed: bool,
    /// What the pages said that the job will not carry, because it stopped before them.
    said: Vec<String>,
    /// Why the job stopped, where it did.
    stopped: Option<String>,
}

impl PressPrint {
    /// A print of `pages` on `route`, under `grant`, at the printer's `dpi` where it stated one:
    /// its pages drawn at [`PrintGrant::scale`] and sent as `title` with `template`.
    ///
    /// `pages` is the spool from its first page to its last, each a page of the document,
    /// zero-based, or nothing for a side left blank ([`crate::printing::spooled`]).
    #[must_use]
    pub fn start_job(
        route: PressRoute,
        grant: PrintGrant,
        dpi: Option<f32>,
        pages: Vec<Option<usize>>,
        title: String,
        template: JobTemplate,
    ) -> Self {
        let scale = grant.scale(dpi);
        let queue = route.queue.clone();
        let of = pages.iter().flatten().count();
        let rendering = Rendering::default();
        Self {
            queue,
            scale,
            rendering,
            pages: pages.into(),
            of,
            drawing: None,
            job: PressJob::start(route, grant, scale, rendering, title, template),
            asked: None,
            closed: false,
            said: Vec::new(),
            stopped: None,
        }
    }

    /// The pixels a point every page is drawn at.
    #[must_use]
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// The transform and compensation every page is converted into its press under: what a
    /// confined window hands `crate::printing::PrintingPage::crossed_onto` for a page it draws.
    #[must_use]
    pub fn rendering(&self) -> Rendering {
        self.rendering
    }

    /// How many pages the job draws; a side left blank is none.
    #[must_use]
    pub fn of(&self) -> usize {
        self.of
    }

    /// Page `index`'s `Query::PrintPage` answer: drawing starts on a thread of its own, or, where
    /// the core handed over none, the job stops on the reason. A job already over draws nothing.
    pub fn start(&mut self, index: usize, answer: Option<Box<viewer_core::PrintPage>>) {
        self.asked = None;
        if self.closed {
            return;
        }
        match answer {
            Some(printed) => {
                let press = printed.press.clone();
                self.drawing = Some((
                    crate::printing::PrintingPage::start_onto(printed, self.rendering),
                    press,
                ));
            }
            None => self.end_on(crate::printing::not_to_print(index)),
        }
    }

    /// Page `index`'s marks as they crossed from a confined worker, with the press its answer
    /// named: drawn on this side as `crate::printing::PrintingPage::crossed` draws them (ADR 5261),
    /// or, where the worker answered no print page, the job stopped on the reason — the rule
    /// [`Self::start`] keeps for the page the in-process viewer answers (ADR 9054). A page that
    /// crosses once the job is over is let go, which stops its draw.
    pub fn start_crossed(
        &mut self,
        index: usize,
        crossed: Option<(crate::printing::PrintingPage, Option<PrintPress>)>,
    ) {
        self.asked = None;
        if self.closed {
            return;
        }
        match crossed {
            Some(drawing) => self.drawing = Some(drawing),
            None => self.end_on(crate::printing::not_to_print(index)),
        }
    }

    /// Waits at most `within` for the page drawing, for the spool to have taken enough of the pages
    /// before it, or for the job, answering what the window does next.
    ///
    /// **The next page is asked for only once the job holds few enough drawn ones** (`AHEAD`,
    /// ADR 9678): drawing outruns the spool, and every page drawn ahead of it is held as pixels.
    pub fn wait(&mut self, within: Duration) -> Progress {
        if !self.closed && self.job.ended() {
            // No page still to come can be in it, so the one drawing is let go, which stops it.
            self.drawing = None;
            self.pages.clear();
            self.closed = true;
        }
        if let Some((drawing, _)) = self.drawing.as_mut() {
            if !drawing.wait_within(within) {
                return Progress::Waiting;
            }
            if let Some((drawing, press)) = self.drawing.take() {
                self.drawn(drawing.finish(), press);
            }
        }
        if !self.closed {
            while self.pages.front() == Some(&None) {
                self.pages.pop_front();
                self.job.add_blank();
            }
            if self.pages.is_empty() {
                self.closed = true;
                self.job.send_off();
            } else if !self.job.room_within(within) {
                return Progress::Waiting;
            } else if let Some(index) = self.pages.pop_front().flatten() {
                self.asked = Some(index);
                return Progress::Next(index);
            }
        }
        match self.job.outcome_within(within) {
            None => Progress::Waiting,
            Some(outcome) => {
                // What the printer has outranks why the job was stopped: a person told that
                // nothing was sent prints it again (ADR 9681).
                let ending = match (&self.stopped, &outcome.sent) {
                    (Some(why), Sent::Stopped | Sent::Empty) => {
                        format!("nothing was sent to {}: {why}", self.queue)
                    }
                    (Some(_), Sent::Job(taken)) => {
                        overtaken(&self.queue, taken.id, &Recall::TooLate)
                    }
                    _ => outcome.sentence(&self.queue),
                };
                let mut notes = outcome.notes;
                notes.append(&mut self.said);
                Progress::Over { notes, ending }
            }
        }
    }

    /// The reader stopped the job: the page drawing stops at its next command and nothing is sent,
    /// or, where the printer is taking the job already, it is cancelled there.
    pub fn stop(&mut self) {
        self.end_on("the reader stopped it".to_owned());
    }

    /// A page whose draw is over: handed to the job where it drew, the job stopped where it did
    /// not.
    fn drawn(&mut self, sheet: PrintedSheet, press: Option<PrintPress>) {
        let number = sheet.page.saturating_add(1);
        if sheet.stopped {
            self.end_on(format!("printing was stopped at page {number}"));
        } else if sheet.drew() {
            self.job.add(sheet, press);
        } else {
            let why = sheet.undrawn();
            self.said.extend(sheet.reports);
            self.end_on(why);
        }
    }

    /// The window's source of pages went away, for `why`: a confined worker gone. The job stops,
    /// unless it already has every page it prints, in which case it needs nothing more from there.
    pub fn stop_on(&mut self, why: String) {
        if !self.pages.is_empty() || self.asked.is_some() {
            self.end_on(why);
        }
    }

    /// Stops the job on `why`: the page drawing ends at its next command, no more are asked for, and
    /// nothing is sent. The first reason is the one kept.
    fn end_on(&mut self, why: String) {
        if let Some((drawing, _)) = &self.drawing {
            drawing.stop();
        }
        self.stopped.get_or_insert(why);
        self.pages.clear();
        self.closed = true;
        self.job.stop();
    }
}

pub mod panel;

#[cfg(test)]
mod tests;
