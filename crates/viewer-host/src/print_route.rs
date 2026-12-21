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
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use pdf_model::icc::Rendering;
use pdf_model::output_intent::PrintPress;

use crate::print_submission::{Accepts, JobTemplate, PrintGrant, Printer, SubmissionError};
use crate::printing::PrintedSheet;
use crate::spool::SpoolingJob;

/// Where this machine's CUPS answers IPP: RFC 3510 section 4's port on the loopback name, which is
/// where CUPS listens by default and the address its own clients use for a local queue.
const LOCAL_CUPS: &str = "ipp://localhost:631/printers/";

/// Where this machine's CUPS answers the operations about the whole print system, such as
/// CUPS-Get-Printers: the same port's root.
const LOCAL_CUPS_SERVER: &str = "ipp://localhost:631/";

/// The words a toolkit's print dialogue offers the press's route under, which both windows use.
pub const OFFER: &str = "Print in the document's output intent: send this printer a PDF in its \
                         press's colourants (ISO 32000-2 §14.11.5), each page at its own size";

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
    accepts: Accepts,
}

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
            accepts,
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

/// One message from the window to the job's thread: a page whose draw is over, with the press it
/// names.
struct Page(Box<PrintedSheet>, Option<PrintPress>);

/// What became of the job at the printer.
#[derive(Debug)]
pub enum Sent {
    /// The printer took it, under the `job-id` it gave where it gave one.
    Job(Option<i32>),
    /// The reader stopped the job, so nothing was sent.
    Stopped,
    /// No page of the job drew, so nothing was sent.
    Empty,
    /// The printer did not take it.
    Failed(SubmissionError),
    /// The job's thread could not be started, so nothing was spooled or sent.
    NoThread(String),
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
            Sent::Job(Some(id)) => format!("sent to {queue} over IPP as job {id}: {}", what()),
            Sent::Job(None) => format!("sent to {queue} over IPP: {}", what()),
            Sent::Stopped => format!("printing stopped; nothing was sent to {queue}"),
            Sent::Empty => format!("nothing was sent to {queue}: no page of the job drew"),
            Sent::Failed(error) => format!("nothing printed on {queue}: {error}"),
            Sent::NoThread(why) => format!("nothing was sent to {queue}: {why}"),
        }
    }
}

/// A print on the press's route: drawn pages in, a spool on a thread of its own, the spool sent.
#[derive(Debug)]
pub struct PressJob {
    /// Where drawn pages go, until [`Self::send_off`] closes it.
    pages: Option<Sender<Page>>,
    /// Raised by [`Self::stop`]: the thread sends nothing.
    stopped: Arc<AtomicBool>,
    /// The thread's one answer.
    answer: Receiver<PressOutcome>,
    /// The answer, once it has come.
    outcome: Option<PressOutcome>,
}

impl PressJob {
    /// Starts the job's thread for `route`, under `grant`, its pages drawn at `scale` pixels a
    /// point and converted under `rendering`, sent as `title` with `template`'s choices.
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
        let spawned = std::thread::Builder::new()
            .name("print-spool".to_owned())
            .spawn(move || {
                let mut job = SpoolingJob::new(scale, route.accepts.press_cmyk(), rendering);
                for page in arriving {
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let Page(sheet, press) = page;
                    job.add_sheet(*sheet, press.as_ref());
                }
                let empty = job.page_count() == 0;
                let spooled = job.finish();
                let sent = if stop.load(Ordering::Relaxed) {
                    Sent::Stopped
                } else if empty {
                    Sent::Empty
                } else {
                    match route.printer.submit_with(
                        grant,
                        &route.accepts,
                        spooled.bytes,
                        &title,
                        template,
                    ) {
                        Ok(id) => Sent::Job(id),
                        Err(error) => Sent::Failed(error),
                    }
                };
                // A window that has gone has nobody to tell.
                let _ = answering.send(PressOutcome {
                    notes: spooled.notes,
                    in_press: spooled.in_press,
                    in_rgb: spooled.in_rgb,
                    sent,
                });
            });
        let outcome = spawned.err().map(|error| PressOutcome {
            notes: Vec::new(),
            in_press: 0,
            in_rgb: 0,
            sent: Sent::NoThread(format!("no thread could be started to spool it: {error}")),
        });
        Self {
            pages: outcome.is_none().then_some(pages),
            stopped,
            answer,
            outcome,
        }
    }

    /// A page whose draw is over, and the press its `Query::PrintPage` answer named.
    pub fn add(&self, sheet: PrintedSheet, press: Option<PrintPress>) {
        self.hand(Page(Box::new(sheet), press));
    }

    /// Every page is in: the spool is finished and sent.
    pub fn send_off(&mut self) {
        self.pages = None;
    }

    /// The reader stopped the job: nothing more is spooled, and nothing is sent.
    pub fn stop(&mut self) {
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
            Err(RecvTimeoutError::Disconnected) => Some(PressOutcome {
                notes: Vec::new(),
                in_press: 0,
                in_rgb: 0,
                sent: Sent::NoThread("the thread spooling it ended without an answer".to_owned()),
            }),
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

/// A job a window let go of before it was over is stopped, so nothing is sent on its behalf.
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
    /// The pages still to draw, zero-based, in order.
    pages: std::collections::VecDeque<usize>,
    /// How many pages the job prints.
    of: usize,
    /// The page drawing, and the press its answer named.
    drawing: Option<(crate::printing::PrintingPage, Option<PrintPress>)>,
    /// The job.
    job: PressJob,
    /// Whether every page has been handed over or the job stopped.
    closed: bool,
    /// What the pages said that the job will not carry, because it stopped before them.
    said: Vec<String>,
    /// Why the job stopped, where it did.
    stopped: Option<String>,
}

impl PressPrint {
    /// A print of `pages`, zero-based, on `route`, under `grant`, at the printer's `dpi` where it
    /// stated one: its pages drawn at [`PrintGrant::scale`] and sent as `title` with `template`.
    #[must_use]
    pub fn start_job(
        route: PressRoute,
        grant: PrintGrant,
        dpi: Option<f32>,
        pages: Vec<usize>,
        title: String,
        template: JobTemplate,
    ) -> Self {
        let scale = grant.scale(dpi);
        let queue = route.queue.clone();
        let of = pages.len();
        let rendering = Rendering::default();
        Self {
            queue,
            scale,
            rendering,
            pages: pages.into(),
            of,
            drawing: None,
            job: PressJob::start(route, grant, scale, rendering, title, template),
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

    /// How many pages the job prints.
    #[must_use]
    pub fn of(&self) -> usize {
        self.of
    }

    /// Page `index`'s `Query::PrintPage` answer: drawing starts on a thread of its own, or, where
    /// the core handed over none, the job stops on the reason.
    pub fn start(&mut self, index: usize, answer: Option<Box<viewer_core::PrintPage>>) {
        match answer {
            Some(printed) => {
                let press = printed.press.clone();
                self.drawing = Some((
                    crate::printing::PrintingPage::start_onto(printed, self.rendering),
                    press,
                ));
            }
            None => self.stop_on(crate::printing::not_to_print(index)),
        }
    }

    /// Page `index`'s marks as they crossed from a confined worker, with the press its answer
    /// named: drawn on this side as `crate::printing::PrintingPage::crossed` draws them (ADR 5261),
    /// or, where the worker answered no print page, the job stopped on the reason — the rule
    /// [`Self::start`] keeps for the page the in-process viewer answers (ADR 9054).
    pub fn start_crossed(
        &mut self,
        index: usize,
        crossed: Option<(crate::printing::PrintingPage, Option<PrintPress>)>,
    ) {
        match crossed {
            Some(drawing) => self.drawing = Some(drawing),
            None => self.stop_on(crate::printing::not_to_print(index)),
        }
    }

    /// Waits at most `within` for the page drawing or the job, answering what the window does
    /// next.
    pub fn wait(&mut self, within: Duration) -> Progress {
        if let Some((drawing, _)) = self.drawing.as_mut() {
            if !drawing.wait_within(within) {
                return Progress::Waiting;
            }
            if let Some((drawing, press)) = self.drawing.take() {
                self.drawn(drawing.finish(), press);
            }
        }
        if !self.closed {
            if let Some(index) = self.pages.pop_front() {
                return Progress::Next(index);
            }
            self.closed = true;
            self.job.send_off();
        }
        match self.job.outcome_within(within) {
            None => Progress::Waiting,
            Some(outcome) => {
                let ending = match &self.stopped {
                    Some(why) => format!("nothing was sent to {}: {why}", self.queue),
                    None => outcome.sentence(&self.queue),
                };
                let mut notes = outcome.notes;
                notes.append(&mut self.said);
                Progress::Over { notes, ending }
            }
        }
    }

    /// The reader stopped the job: the page drawing stops at its next command and nothing is sent.
    pub fn stop(&mut self) {
        if let Some((drawing, _)) = &self.drawing {
            drawing.stop();
        }
        if self.stopped.is_none() {
            self.stop_on("the reader stopped it".to_owned());
        }
    }

    /// A page whose draw is over: handed to the job where it drew, the job stopped where it did
    /// not.
    fn drawn(&mut self, sheet: PrintedSheet, press: Option<PrintPress>) {
        let number = sheet.page.saturating_add(1);
        if sheet.stopped {
            self.stop_on(format!("printing was stopped at page {number}"));
        } else if sheet.raster.is_none() && sheet.inked.is_none() {
            // No raster and not stopped: the page's own reports say why, its refusal last.
            let why = sheet
                .reports
                .last()
                .cloned()
                .unwrap_or_else(|| format!("page {number} could not be drawn"));
            self.said.extend(sheet.reports);
            self.stop_on(why);
        } else {
            self.job.add(sheet, press);
        }
    }

    /// Stops the job on `why`: no more pages, and nothing sent. A window says why where its
    /// source of pages went away — a confined worker gone while a page was asked of it.
    pub fn stop_on(&mut self, why: String) {
        self.stopped.get_or_insert(why);
        self.pages.clear();
        self.closed = true;
        self.job.stop();
    }
}

pub mod panel;

#[cfg(test)]
mod tests;
