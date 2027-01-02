//! One document's print job, as a library: opened, set one setting at a time, its printer chosen
//! in the system's dialog where a person is there to choose, prepared, its one question put by
//! whoever has a person to ask, and delivered (RFC 0017 sections 4.1–4.3, ADR 4585).
//!
//! ```text
//!   PrintJob::open ──► set_printer, set_copies, … ──► choose_printer? ──► prepare
//!                                                                          │
//!                                     ┌────────────── Prepared::Asking ◄───┤
//!                                     ▼                                    ▼
//!                               answer(yes/no) ──────────────────► Prepared::Ready ──► deliver
//! ```
//!
//! **The steps are the executable's, unchanged, and the order is the argument.** Nothing reaches
//! Windows before every check this tree can make has passed or the reader's level has said to print
//! anyway: ADR 4340's check 1 on the print display list, ADR 4337's annotation losses, and check
//! 3's text half on the package as written (ADR 4481). The losses go through
//! `print_job::job::decide` once for the whole job (ADR 4512), and a Table 22 restriction the
//! viewer asked about joins the same question (ADR 4569).
//!
//! **What a step finds is returned typed, and said in the report as well**: every [`Loss`], every
//! [`Restriction`] with what was done about it, the [`Question`] as data rather than as a window,
//! the [`Status`] RFC 0017 section 4.2 numbers, and the [`Stage`] the job has reached, which a host
//! that runs the job on another thread polls. The report's lines are the executable's output, so
//! `quorra-print` is this module and a `main` that reads a command line.
//!
//! **This module reads a document**, through `viewer-core` under the print intent (ADR 4339), so
//! it forbids `unsafe` outright; the crate's `abi` module, the only place with the permission, is
//! handed the package's bytes, the ticket, and names, as before (ADR 4585 point 3).
#![forbid(unsafe_code)]

mod arrange;
pub(crate) mod carried;
mod report;
mod steps;

use std::num::{NonZeroU32, NonZeroU64};
use std::time::Duration;

pub use carried::drive;
use pdf_model::restriction::Operation;
pub use print_job::job::{Level, Loss};
pub use report::REPORT_SCHEMA;
pub(crate) use steps::not_spooled;
use viewer_core::Secret;

pub use print_job::capabilities::InputBin;
pub use print_job::sheet::{PagesPerSheet, Scaling};
pub use print_job::ticket::Tray;

use crate::confined::{Asked, ConfinedError, Sent, Turn};
use crate::system::{PrintSystem, ThisProcess};
use crate::{Duplex, Paper, Spooled};

/// How a job ended, or how far it has got without ending: RFC 0017 section 4.2's exit statuses,
/// and the two this tool adds (ADRs 4527 and 4543). Ordered so that the worst of several jobs is
/// their maximum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Status {
    /// 0: spooled, or prepared for a caller that takes the package, with no loss.
    Printed,
    /// 1: spooled with losses the reader's `warn` said, or that the reader's answer printed past.
    Warned,
    /// 2: usage: an option the job cannot take, a range no page is in, or a step out of order.
    Usage,
    /// 3: the document cannot be opened, or needs a password.
    Unopened,
    /// 4: refused by a restriction: Table 22's, or the losses' level `on` over a loss.
    Restricted,
    /// 5: refused for losses, each named, or, under [`PrintJob::set_no_fallback`], for the
    /// regions the oracle would have drawn as a raster, each named (RFC 0017 section 3.8).
    Refused,
    /// 6: the package passes the job's spool budget ([`PrintJob::set_max_spool`]), so it was not
    /// started; its figure and the budget are said (RFC 0017 section 3.8, ADR 4709).
    SpoolTooLarge,
    /// 7: the printer was not found, or refused the job, or the dry run's file was not written;
    /// under a wait, the job failed or was cancelled in the queue.
    Unsent,
    /// 8: the print dialog was cancelled, so nothing was printed.
    Cancelled,
    /// 9: an option RFC 0017 section 6 builds in a later phase, named.
    NotBuilt,
    /// 10: under a wait, the ceiling passed with the job still in the queue, its state named.
    StillQueued,
}

impl Status {
    /// The process's exit status, and the number `quorra_print_job_run` answers.
    #[must_use]
    pub const fn code(self) -> i32 {
        match self {
            Self::Printed => 0,
            Self::Warned => 1,
            Self::Usage => 2,
            Self::Unopened => 3,
            Self::Restricted => 4,
            Self::Refused => 5,
            Self::SpoolTooLarge => 6,
            Self::Unsent => 7,
            Self::Cancelled => 8,
            Self::NotBuilt => 9,
            Self::StillQueued => 10,
        }
    }

    /// The status whose [`Self::code`] is `code`, where one is: how a broker reads the status a
    /// confined worker reported (ADR 5077).
    #[must_use]
    pub const fn from_code(code: i32) -> Option<Self> {
        Some(match code {
            0 => Self::Printed,
            1 => Self::Warned,
            2 => Self::Usage,
            3 => Self::Unopened,
            4 => Self::Restricted,
            5 => Self::Refused,
            6 => Self::SpoolTooLarge,
            7 => Self::Unsent,
            8 => Self::Cancelled,
            9 => Self::NotBuilt,
            10 => Self::StillQueued,
            _ => return None,
        })
    }
}

/// Why a job stopped: its status, and the report's last line, which says why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stop {
    /// RFC 0017 section 4.2's status.
    pub status: Status,
    /// The sentence the report ends with.
    pub why: String,
}

/// How far a job has got: what [`PrintJob::stage`] answers, and what a host polls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum Stage {
    /// The document is open; nothing else has happened.
    Opened = 0,
    /// The system's dialog has answered, and the job takes its settings.
    Chosen = 1,
    /// Prepared, with the job's one question waiting for [`PrintJob::answer`].
    Asking = 2,
    /// Prepared: the package is written and checked, and the losses are decided.
    Ready = 3,
    /// Spooled, or, where the caller takes the package, handed over.
    Delivered = 4,
    /// Stopped, with [`PrintJob::status`] saying why; every later step answers the same stop.
    Stopped = 5,
}

/// Where the package goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Output {
    /// To the named or the default printer's queue.
    #[default]
    Queue,
    /// To the caller, through [`PrintJob::package`]: no queue is read and nothing is spooled —
    /// `quorra-print --dry-run`, and a host that sends the bytes itself.
    Package,
}

/// What was done about a Table 22 restriction the viewer asked at the reader's level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Treatment {
    /// The level is `warn`: printed, and said.
    Warned,
    /// The level is `ask` and a person is there: held for the job's one question (ADR 4569).
    Asked,
    /// The level is `on`, or `ask` with nobody to ask: the job is refused (status 4).
    Refused,
}

/// One restriction the document asserts over printing (Table 22's bit 3 or bit 12), and what the
/// reader's level did with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Restriction {
    /// The viewer's sentence for it, naming the bit.
    pub note: String,
    /// What was done about it.
    pub treatment: Treatment,
}

/// The job's one question (ADRs 4542 and 4569), as data: every restriction held for it and every
/// loss, which a yes prints past. The executable puts it as the system's `TaskDialog`; a host with
/// a window of its own puts it there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// Each restriction's sentence, in the order the viewer asked.
    pub restrictions: Vec<String>,
    /// Each loss.
    pub losses: Vec<Loss>,
}

impl Question {
    /// The question's one line: what a yes prints past.
    #[must_use]
    pub fn headline(&self) -> &'static str {
        match (self.restrictions.is_empty(), self.losses.is_empty()) {
            (false, true) => "Print past the document's restrictions?",
            (false, false) => {
                "Print past the document's restrictions, and with these losses? Each loss is a \
                 mark the printed page would not carry."
            }
            (true, _) => {
                "Print with these losses? Each is a mark the printed page would not carry."
            }
        }
    }

    /// Its detail: each restriction, then each loss, one to a line.
    #[must_use]
    pub fn detail(&self) -> String {
        self.restrictions
            .iter()
            .map(|note| format!("Restriction: {note}"))
            .chain(self.losses.iter().map(|loss| loss.sentence.clone()))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// What [`PrintJob::prepare`] ended with, where it did not stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prepared {
    /// Ready to deliver; [`PrintJob::status`] is 0, or 1 where losses were printed with at `warn`.
    Ready,
    /// The job's one question waits: [`PrintJob::question`] holds it, and [`PrintJob::answer`]
    /// takes the reader's word.
    Asking,
}

/// What [`PrintJob::deliver`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Delivered {
    /// Handed to the queue, and, under a wait, followed there.
    Spooled(Spooled),
    /// Nothing was sent: the caller takes [`PrintJob::package`] ([`Output::Package`]).
    Package,
}

/// A resolution [`PrintJob::set_dpi`] does not take.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
#[error("a resolution of {0} dpi is outside 36 to 2400")]
pub struct DpiOutOfRange(pub f32);

/// The resolutions a job draws fallback regions at: below 36 a region is coarser than a fax, and
/// past 2400 one A4 page's raster passes half a gigabyte.
pub const DPI_RANGE: std::ops::RangeInclusive<f32> = 36.0..=2400.0;

/// The spool budget a job has where none was set: RFC 0017 section 3.8's 512 MB (A1762 item 1),
/// in decimal megabytes as [`spool_size`] reads `MB`.
pub const DEFAULT_MAX_SPOOL: NonZeroU64 = match NonZeroU64::new(512_000_000) {
    Some(budget) => budget,
    // A literal 512 000 000 is not zero; the arm is written because the workspace forbids an
    // `unwrap` outside a test even where the compiler can see through it.
    None => NonZeroU64::MIN,
};

/// One optional content group a person switched, for [`PrintJob::set_layers`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayerAsked {
    /// The number and the generation of the group's object.
    pub group: (u32, u16),
    /// Whether it is on.
    pub on: bool,
}

/// One annotation an action hid or showed in the window, for [`PrintJob::set_hidden`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnnotationAsked {
    /// The number and the generation of the annotation's object.
    pub annotation: (u32, u16),
    /// Whether it is hidden.
    pub hidden: bool,
}

/// What the job was told, one setter each (RFC 0017 section 4.1's `quorra_print_job_set_*`).
#[derive(Debug, Clone, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one setter's yes or no, as RFC 0017 section 4.2 states the option it mirrors"
)]
pub(crate) struct Settings {
    printer: Option<String>,
    copies: Option<u32>,
    duplex: Option<Duplex>,
    pages: Option<Vec<(usize, usize)>>,
    paper: Option<Paper>,
    dpi: Option<f32>,
    jpeg_passthrough: bool,
    native_colour: bool,
    context_colour_in_runs: bool,
    tiled_brush_in_runs: bool,
    tiled_paths_as_brushes: bool,
    operations: Vec<(Operation, Level)>,
    losses: Option<Level>,
    wait: Option<Duration>,
    output: Output,
    interactive: bool,
    max_spool: Option<NonZeroU64>,
    no_fallback: bool,
    raster: bool,
    route: Route,
    scaling: Option<Scaling>,
    per_sheet: PagesPerSheet,
    collate: Option<bool>,
    tray: Option<TrayAsked>,
    paper_by_page: bool,
    layers: Vec<LayerAsked>,
    hidden: Vec<AnnotationAsked>,
}

impl Settings {
    /// The spool budget: the setter's, else [`DEFAULT_MAX_SPOOL`].
    fn max_spool(&self) -> NonZeroU64 {
        self.max_spool.unwrap_or(DEFAULT_MAX_SPOOL)
    }
}

/// One document's print job. See the module documentation for the order of its steps.
pub struct PrintJob {
    /// The job's name in the queue.
    name: String,
    settings: Settings,
    /// The document, from [`Self::open`] until [`Self::prepare`] has read its pages.
    document: Option<steps::Opened>,
    /// The dialog's settings, after [`Self::choose_printer`].
    plan: Option<steps::Plan>,
    /// The package and its ticket, once prepared.
    ready: Option<steps::Ready>,
    question: Option<Question>,
    record: steps::Record,
    stage: Stage,
    stop: Option<Stop>,
    spooled: Option<Spooled>,
    /// What the job asks of Windows' print system: this process's own, or a confined worker's
    /// broker (ADR 5077). Guarded by a mutex so `&self` queries such as [`Self::trays`] consult
    /// the job's configured print system rather than bypassing it.
    system: std::sync::Mutex<Box<dyn PrintSystem>>,
    /// Where the job is held in a confined worker and driven a step at a time (ADR 5254): the
    /// worker, and what it sent back that this process's job would otherwise hold itself.
    carried: Option<carried::Carried>,
    /// What confines the document's reading where it is not this process that reads it, kept when
    /// the worker is gone.
    confinement: Option<String>,
}

impl std::fmt::Debug for PrintJob {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PrintJob")
            .field("name", &self.name)
            .field("stage", &self.stage)
            .field("status", &self.record.status)
            .finish_non_exhaustive()
    }
}

impl PrintJob {
    /// Opens `bytes` as the document whose job goes to the queue as `name`, with `password`
    /// where the reader gave one (ADR 4544).
    ///
    /// A document that does not open is a job stopped with status 3 rather than an error: the
    /// reason is the report's line, read the way every other job's report is read.
    #[must_use]
    pub fn open(name: &str, bytes: Vec<u8>, password: Option<&Secret>) -> Self {
        Self::open_with(name, bytes, password, Box::new(ThisProcess))
    }

    /// [`Self::open`], the job's Windows calls made through `system` from the start: a confined
    /// worker's [`crate::confined::Brokered`], so that the worker's program never names this
    /// process's own print system and is linked without `user32.dll` or `gdi32.dll` (ADR 5157).
    #[must_use]
    pub fn open_with(
        name: &str,
        bytes: Vec<u8>,
        password: Option<&Secret>,
        system: Box<dyn PrintSystem>,
    ) -> Self {
        let mut job = Self {
            name: name.to_owned(),
            settings: Settings::default(),
            document: None,
            plan: None,
            ready: None,
            question: None,
            record: steps::Record::new(),
            stage: Stage::Opened,
            stop: None,
            spooled: None,
            system: std::sync::Mutex::new(system),
            carried: None,
            confinement: None,
        };
        match steps::open(bytes, password) {
            Ok(opened) => job.document = Some(opened),
            Err(stop) => {
                job.stopped(stop);
            }
        }
        job
    }

    /// [`Self::open`], the document opened, read and written as a package in a confined worker
    /// rather than in this process (RFC 0017 section 4.4, ADR 5254): `worker`'s program, or
    /// [`crate::confined::WORKER_PROGRAM`] beside this process's own where `None`, started as
    /// `quorra-print` starts its own (ADRs 5157, 5159, 5197, 5221) and holding the whole job. Every
    /// setter and reader is this job's as before; each step is taken in the worker under this job's
    /// settings, and every call into the print system — the dialog and the question among them —
    /// is answered by this process's, as the step's own would be.
    ///
    /// A worker that cannot be started, or that ends, stops the job with status 3, the reason
    /// the report's last line, as a document that does not open does.
    #[must_use]
    pub fn open_confined(
        name: &str,
        bytes: &[u8],
        password: Option<&Secret>,
        worker: Option<&std::path::Path>,
    ) -> Self {
        let mut job = Self {
            name: name.to_owned(),
            settings: Settings::default(),
            document: None,
            plan: None,
            ready: None,
            question: None,
            record: steps::Record::new(),
            stage: Stage::Opened,
            stop: None,
            spooled: None,
            system: std::sync::Mutex::new(Box::new(ThisProcess)),
            carried: None,
            confinement: None,
        };
        let worker = match worker {
            Some(worker) => Ok(worker.to_path_buf()),
            None => crate::confined::stepped::beside_this_module(crate::confined::WORKER_PROGRAM),
        };
        let started = worker.and_then(|worker| {
            crate::confined::stepped::Stepped::start(
                &worker,
                name,
                bytes,
                password.map(Secret::reveal),
            )
        });
        match started {
            Ok(worker) => {
                job.confinement = Some(worker.confinement().to_owned());
                job.carried = Some(carried::Carried {
                    worker,
                    package: None,
                    report: serde_json::Value::Null,
                });
                // The document is opened in the worker: whether it opened is its first state.
                drop(job.stepped(carried::Step::State));
            }
            Err(why) => {
                job.confinement = Some(crate::confined::NOT_STARTED.to_owned());
                job.stopped(Stop {
                    status: Status::Unopened,
                    why: format!("the document was not read: {why}"),
                });
            }
        }
        job
    }

    /// The report's confinement line of a job [`Self::open_confined`] made, and `None` where the
    /// document is read in this process. It is what the worker that read the document was held by
    /// ([`crate::confined::Installed::sentence`]), whether or not that worker still lives, or
    /// [`crate::confined::NOT_STARTED`].
    #[must_use]
    pub fn confinement(&self) -> Option<&str> {
        self.confinement.as_deref()
    }

    /// `step` taken by the job's worker, where it has one; `None` where the job is this process's.
    /// A worker that does not answer, or whose answer is not what became of the job, is a stop, and
    /// the job has no worker after it — but what the print system answered is said as it answered
    /// it, so that nobody prints a job again that the queue holds (ADRs 10613 and 10687).
    ///
    /// A step the job's stage does not take is not put to the worker: `None` sends the caller to its
    /// own first line, which refuses the step here as it does in the process. So a job that is
    /// delivered or stopped stays what it is, whatever its worker would say of it afterwards.
    fn stepped(&mut self, step: carried::Step) -> Option<Result<carried::Outcome, Stop>> {
        if !step.follows(self.stage) {
            return None;
        }
        let carried = self.carried.as_mut()?;
        let turn = match step {
            carried::Step::State => Turn::State,
            carried::Step::Choose => Turn::Choose,
            carried::Step::Prepare => Turn::Prepare,
            carried::Step::Answer(yes) => Turn::Answer(yes),
            carried::Step::Deliver => Turn::Deliver,
            carried::Step::Run => Turn::Run,
        };
        let asked = Asked {
            name: self.name.clone(),
            printer: self.settings.printer.clone(),
            to_queue: self.settings.output == Output::Queue,
            person: self.settings.interactive,
            max_spool: self.settings.max_spool().get(),
            wait: self.settings.wait,
        };
        let mut system = self
            .system
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let answered = carried::step_to(step, &self.settings)
            .map_err(ConfinedError::from)
            .and_then(|header| carried.worker.step(&header, turn, asked, system.as_mut()));
        drop(system);
        let sent = carried.worker.sent().cloned();
        let outcome = answered.and_then(|frame| {
            carried::take_state(self, step, &frame.header["state"], frame.payload)
        });
        Some(match outcome {
            Ok(outcome) => outcome,
            Err(error) => {
                self.carried = None;
                let why = match &error {
                    ConfinedError::Contradicted(_) => {
                        format!("the confined worker that held the job was ended: {error}")
                    }
                    _ => format!("the confined worker that held the job did not answer: {error}"),
                };
                match sent {
                    Some(sent) => self.sent_unreported(step, &sent, &why),
                    None => Err(self.stopped(Stop {
                        status: Status::Unopened,
                        why,
                    })),
                }
            }
        })
    }

    /// The job as the print system answered it, its worker gone before it reported `step`:
    /// delivered, with what is not known said, or stopped where the job was refused, failed in the
    /// queue or still waits there.
    fn sent_unreported(
        &mut self,
        step: carried::Step,
        sent: &Sent,
        why: &str,
    ) -> Result<carried::Outcome, Stop> {
        self.record.printer = Some(sent.printer.clone());
        self.record.package_bytes = Some(sent.bytes);
        self.record.lines.extend(sent.lines(why));
        self.record.incomplete = Some(why.to_owned());
        let spooled = match &sent.answered {
            Ok(spooled) => spooled.clone(),
            Err(refused) => return Err(self.stopped(refused.clone())),
        };
        self.spooled = Some(spooled.clone());
        if let Some(stop) = sent.stop() {
            return Err(self.stopped(stop));
        }
        self.stage = Stage::Delivered;
        self.record.status = sent.status();
        Ok(match step {
            carried::Step::Deliver => carried::Outcome::Delivered(Delivered::Spooled(spooled)),
            // Only these two steps send anything (`confined::policy`'s table).
            _ => carried::Outcome::Ran(self.record.status),
        })
    }

    /// The queue, as `EnumPrinters` names it; the default printer where `None`.
    pub fn set_printer(&mut self, printer: Option<String>) {
        self.settings.printer = printer;
    }

    /// The copies; the queue's, or under the dialog Table 147's `/NumCopies`, where `None`.
    pub fn set_copies(&mut self, copies: Option<NonZeroU32>) {
        self.settings.copies = copies.map(NonZeroU32::get);
    }

    /// The sides; Table 147's `/Duplex`, else the queue's, where `None`.
    pub fn set_duplex(&mut self, duplex: Option<Duplex>) {
        self.settings.duplex = duplex;
    }

    /// The pages, one-based and inclusive as Table 147's `/PrintPageRange` is ([`page_ranges`]
    /// reads `1-3,7`); Table 147's ranges, else every page, where `None`.
    pub fn set_pages(&mut self, ranges: Option<Vec<(usize, usize)>>) {
        self.settings.pages = ranges;
    }

    /// The paper; the queue's where `None`.
    pub fn set_paper(&mut self, paper: Option<Paper>) {
        self.settings.paper = paper;
    }

    /// Each page on paper of its own size, which its sheet asks for in its own `PrintTicket`
    /// (RFC 0017 section 4.2's `--paper=auto`; §12.2 Table 147's `/PickTrayByPDFSize`, ADR 4870).
    /// Where `false`, the document's `/PickTrayByPDFSize` true still asks it of a silent job that
    /// names no paper and no tray.
    pub fn set_paper_by_page(&mut self, by_page: bool) {
        self.settings.paper_by_page = by_page;
    }

    /// How large each page is drawn on its sheet (`--scale`, ADR 4869); Table 147's
    /// `/PrintScaling` where `None` — `None` is actual size, `AppDefault` shrink to fit.
    pub fn set_scaling(&mut self, scaling: Option<Scaling>) {
        self.settings.scaling = scaling;
    }

    /// How many pages go on one sheet (`--n-up`, ADR 4869).
    pub fn set_pages_per_sheet(&mut self, per_sheet: PagesPerSheet) {
        self.settings.per_sheet = per_sheet;
    }

    /// Whether the copies are collated (`--collate`, ADR 4870); the queue's where `None`.
    pub fn set_collate(&mut self, collate: Option<bool>) {
        self.settings.collate = collate;
    }

    /// The input bin (`--tray`, ADRs 4870 and 4949); the queue's where `None`. [`Tray::Auto`]
    /// chooses each sheet's bin by its page's size, so it sets each page's paper from the page as
    /// well. A [`TrayAsked::Queue`] name is looked up in the queue's `PrintCapabilities` when the
    /// job is prepared, and a name the queue does not offer stops the job with
    /// [`Status::Usage`], naming the bins it does.
    pub fn set_tray(&mut self, tray: Option<TrayAsked>) {
        self.settings.tray = tray;
    }

    /// The input bins [`Self::set_tray`] can name in the queue this job goes to — the one
    /// [`Self::set_printer`] names, else the default, which is where a package the caller takes is
    /// meant for — each once, in the order the queue's `PrintCapabilities` states them (ADR 4973).
    /// The job is not changed: this is a question about its queue, asked at any stage.
    ///
    /// # Errors
    ///
    /// A [`Stop`] with [`Status::Unsent`] where the queue is not found or its capabilities cannot
    /// be read, every system but Windows among them.
    pub fn trays(&self) -> Result<Vec<InputBin>, Stop> {
        let mut system = self
            .system
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        steps::trays(&self.settings, system.as_mut())
    }

    /// The resolution fallback regions are drawn at; the printer's, held to 150–600, where `None`
    /// (ADR 4545).
    ///
    /// # Errors
    ///
    /// [`DpiOutOfRange`] outside [`DPI_RANGE`], and the setting is unchanged.
    pub fn set_dpi(&mut self, dpi: Option<f32>) -> Result<(), DpiOutOfRange> {
        if let Some(dpi) = dpi.filter(|dpi| !DPI_RANGE.contains(dpi)) {
            return Err(DpiOutOfRange(dpi));
        }
        self.settings.dpi = dpi;
        Ok(())
    }

    /// Whether a JPEG the document holds is passed through as itself (ADR 4493).
    pub fn set_jpeg_passthrough(&mut self, passthrough: bool) {
        self.settings.jpeg_passthrough = passthrough;
    }

    /// Whether a solid `ICCBased` colour is sent as its own components under the document's own
    /// profile rather than as the screen's sRGB (ADRs 4618 and 4619): off unless a person asks.
    pub fn set_native_colour(&mut self, native: bool) {
        self.settings.native_colour = native;
    }

    /// Under native colour, whether a glyph run's colour goes under its profile as a path's does,
    /// rather than as the oracle's sRGB ADR 4725 keeps it in
    /// ([`print_job::xps::Options::context_colour_in_runs`]). No option of `quorra-print` and no
    /// setter of the C ABI reaches it: it is the `glyph_run_probe` example's, which prints such a
    /// run so that the printed PDF says where its colour is lost (ADR 4745).
    pub fn set_context_colour_in_runs(&mut self, keep: bool) {
        self.settings.context_colour_in_runs = keep;
    }

    /// Whether a glyph filled with a tiling pattern is a run of its own whose `Fill` is the tiling's
    /// brush, with no path and no trace run beside it
    /// ([`print_job::xps::Options::tiled_brush_in_runs`]). No option of `quorra-print` and no
    /// setter of the C ABI reaches it: it is the `tiled_run_probe` example's, which prints such a
    /// run so that the printed PDF says whether the consumer painted the brush and kept the text
    /// (ADR 5030).
    pub fn set_tiled_brush_in_runs(&mut self, probe: bool) {
        self.settings.tiled_brush_in_runs = probe;
    }

    /// Whether a path, not a glyph, filled or stroked with a tiling pattern is its outline under
    /// the tiling's brush rather than the oracle's tiles
    /// ([`print_job::xps::Options::tiled_paths_as_brushes`]). No option of `quorra-print` and no
    /// setter of the C ABI reaches it: it is the `tiled_path_probe` example's, which prints such
    /// paths at a whole and a fractional step so that the printed PDF says where the consumer put
    /// the brush's tiles (ADR 5093).
    pub fn set_tiled_paths_as_brushes(&mut self, probe: bool) {
        self.settings.tiled_paths_as_brushes = probe;
    }

    /// One level for every restriction a document asserts and for ADR 4337's losses: a bare level
    /// of `--restrictions`, the grammar's meaning (ADR 6637). `None` states none, which a silent
    /// job refuses a loss under (ADR 4512) and which leaves each operation at the viewer's default.
    pub fn set_restrictions(&mut self, level: Option<Level>) {
        self.settings.operations = level.map_or_else(Vec::new, |level| {
            Operation::ALL.map(|operation| (operation, level)).to_vec()
        });
        self.settings.losses = level;
    }

    /// The reader's level per operation, in the order given — a later pair over an earlier one —
    /// set on the window before the print job starts, which asks Table 22's bits 3 and 12
    /// (`print`, `print-quality`); and the level for ADR 4337's losses apart from them, `None`
    /// where the reader stated none, which a silent job refuses a loss under (ADR 4512).
    ///
    /// A loss is not one of Table 22's subjects: it is the reader's guard against a page printed
    /// without a mark, so no operation's level lifts it (ADR 7045).
    pub fn set_restriction_list(
        &mut self,
        operations: &[(Operation, Level)],
        losses: Option<Level>,
    ) {
        self.settings.operations = operations.to_vec();
        self.settings.losses = losses;
    }

    /// The states the document's optional content groups (§8.11) have in the window that prints,
    /// which its file does not hold: each is set before the print job starts, whose `Print` event
    /// (§8.11.4.5) then falls on them as it does in the window (ADR 11758). None by default, which
    /// prints the document's own configuration.
    ///
    /// A group the document locks is set at the reader's level for
    /// `Operation::SwitchLockedLayer`, as a person's own press is.
    pub fn set_layers(&mut self, layers: Vec<LayerAsked>) {
        self.settings.layers = layers;
    }

    /// The annotations that an action or a script has hidden or shown where the document is open
    /// (ISO 32000-2 §12.6.4.11), which its file does not say: none prints the file's own.
    pub fn set_hidden(&mut self, hidden: Vec<AnnotationAsked>) {
        self.settings.hidden = hidden;
    }

    /// Follow the spooled job until it leaves the queue, fails, or `ceiling` passes (ADR 4543);
    /// `None` returns once the spooler holds it.
    pub fn set_wait(&mut self, ceiling: Option<Duration>) {
        self.settings.wait = ceiling;
    }

    /// The spool budget in bytes (RFC 0017 section 3.8): a package past it is not started, and
    /// the job stops with status 6, its figure and the budget said (ADR 4709). [`DEFAULT_MAX_SPOOL`]
    /// where `None`. A package the caller takes is held to it as well, so that a dry run is the
    /// queue's job rehearsed.
    pub fn set_max_spool(&mut self, budget: Option<NonZeroU64>) {
        self.settings.max_spool = budget;
    }

    /// Whether a region XPS cannot hold refuses the job (status 5, each region named) rather than
    /// going as the oracle's raster of it (RFC 0017 section 3.8, ADR 4710); off unless a person
    /// asks.
    pub fn set_no_fallback(&mut self, refuse: bool) {
        self.settings.no_fallback = refuse;
    }

    /// Whether every page goes as one raster of the oracle's drawing of it, at the resolution
    /// fallback regions are drawn at (RFC 0017 sections 3.8 and 4.2's `--raster`, ADR 4975); off
    /// unless a person asks. It and [`Self::set_no_fallback`] contradict each other, and a job
    /// asked for both stops when it is prepared, with [`Status::Usage`] and
    /// [`RASTER_REFUSES_NOTHING`].
    pub fn set_raster(&mut self, raster: bool) {
        self.settings.raster = raster;
    }

    /// The transport (RFC 0017 section 4.2's `--route`): native XPS unless a person asks for GDI,
    /// which sends the oracle's raster alone and is therefore asked together with
    /// [`Self::set_raster`]; a job asked for GDI without it stops when it is prepared, with
    /// [`Status::Usage`] and [`GDI_IS_A_RASTER`] (ADR 5053).
    pub fn set_route(&mut self, route: Route) {
        self.settings.route = route;
    }

    /// Where the package goes.
    pub fn set_output(&mut self, output: Output) {
        self.settings.output = output;
    }

    /// Whether the caller has a person to put the job's one question to. A job whose printer was
    /// chosen in the system's dialog has one; a silent job has nobody, and its `ask` refuses
    /// (ADR 4337 point 5).
    pub fn set_interactive(&mut self, interactive: bool) {
        self.settings.interactive = interactive;
    }

    /// The print system the job asks — the queues, the dialog, the question and the spooler:
    /// this process's own by default, or a confined worker's broker (ADR 5077).
    pub fn set_system(&mut self, system: Box<dyn PrintSystem>) {
        self.system = std::sync::Mutex::new(system);
    }

    /// The system's print dialog, opened on the named or the default printer and offered the
    /// job's settings — the setters', else Table 147's (ADR 4541) — whose answer the job then takes
    /// whole. Called after the setters and before [`Self::prepare`].
    ///
    /// # Errors
    ///
    /// The [`Stop`]: status 8 where the dialog was cancelled, 7 where it or the queue could not be
    /// opened (every system but Windows), 2 out of order or for a job whose package the caller
    /// takes.
    pub fn choose_printer(&mut self) -> Result<(), Stop> {
        if let Some(outcome) = self.stepped(carried::Step::Choose) {
            return outcome.map(drop);
        }
        self.in_stage(
            Stage::Opened,
            "the printer is chosen once, before the job is prepared",
        )?;
        if self.settings.output == Output::Package {
            return Err(self.stopped(Stop {
                status: Status::Usage,
                why: "a job whose package the caller takes spools nothing, so it has no printer \
                      to choose"
                    .to_owned(),
            }));
        }
        let Some(document) = &self.document else {
            return Err(self.out_of_order("the document is not open"));
        };
        let chosen = {
            let mut system = self
                .system
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            steps::choose(&self.settings, document, system.as_mut(), &mut self.record)
        };
        match chosen {
            Ok(plan) => {
                self.plan = Some(plan);
                self.stage = Stage::Chosen;
                Ok(())
            }
            Err(stop) => Err(self.stopped(stop)),
        }
    }

    /// Everything before the package leaves this tree: the queue and what it states, the pages
    /// read under the print intent, the package written and read back, and the job's one decision
    /// on its losses and restrictions.
    ///
    /// # Errors
    ///
    /// The [`Stop`], with RFC 0017 section 4.2's status: 4 for a restriction, 5 for losses, 7
    /// where the queue cannot be read, 2 for a range no page is in.
    pub fn prepare(&mut self) -> Result<Prepared, Stop> {
        if let Some(outcome) = self.stepped(carried::Step::Prepare) {
            return match outcome? {
                carried::Outcome::Prepared(prepared) => Ok(prepared),
                _ => Err(self.out_of_order("the worker answered another step")),
            };
        }
        if self.stage != Stage::Chosen {
            self.in_stage(Stage::Opened, "the job is prepared once")?;
        }
        let Some(document) = self.document.take() else {
            return Err(self.out_of_order("the document is not open"));
        };
        let plan = self.plan.take();
        let prepared = {
            let mut system = self
                .system
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            steps::prepare(
                &self.settings,
                document,
                plan,
                system.as_mut(),
                &mut self.record,
            )
        };
        match prepared {
            Ok((ready, None)) => {
                self.ready = Some(ready);
                self.stage = Stage::Ready;
                Ok(Prepared::Ready)
            }
            Ok((ready, Some(question))) => {
                self.ready = Some(ready);
                self.question = Some(question);
                self.stage = Stage::Asking;
                Ok(Prepared::Asking)
            }
            Err(stop) => Err(self.stopped(stop)),
        }
    }

    /// The reader's answer to [`Self::question`]: yes prints past everything it named (status 1),
    /// no spools nothing.
    ///
    /// # Errors
    ///
    /// The [`Stop`] a no is: status 4 where the question named a restriction, 5 where it named
    /// only losses; 2 where no question waits.
    pub fn answer(&mut self, yes: bool) -> Result<(), Stop> {
        if let Some(outcome) = self.stepped(carried::Step::Answer(yes)) {
            return outcome.map(drop);
        }
        self.concluded(Ok(yes))
    }

    /// The package to the queue, followed there under a wait; or, where the caller takes it,
    /// nothing sent.
    ///
    /// # Errors
    ///
    /// The [`Stop`]: 7 where the queue refused it or, under a wait, the job failed; 10 where the
    /// wait's ceiling passed; 2 before the job is ready.
    pub fn deliver(&mut self) -> Result<Delivered, Stop> {
        if let Some(outcome) = self.stepped(carried::Step::Deliver) {
            return match outcome? {
                carried::Outcome::Delivered(delivered) => Ok(delivered),
                _ => Err(self.out_of_order("the worker answered another step")),
            };
        }
        self.in_stage(Stage::Ready, "the job is delivered once it is ready")?;
        let Some(ready) = &self.ready else {
            return Err(self.out_of_order("the job is not prepared"));
        };
        if self.settings.output == Output::Package {
            self.stage = Stage::Delivered;
            return Ok(Delivered::Package);
        }
        let delivered = {
            let mut system = self
                .system
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            steps::deliver(
                &self.name,
                &self.settings,
                ready,
                system.as_mut(),
                &mut self.record,
            )
        };
        match delivered {
            Ok(spooled) => {
                self.spooled = Some(spooled.clone());
                self.stage = Stage::Delivered;
                Ok(Delivered::Spooled(spooled))
            }
            Err(stop) => Err(self.stopped(stop)),
        }
    }

    /// Every step not yet taken: prepared, the question put as the system's own `TaskDialog` —
    /// a `MessageBoxW` in a process whose manifest does not name Common-Controls 6 — where one
    /// waits (ADRs 4542, 4641), and delivered. The executable's whole job after its options,
    /// and `quorra_print_job_run`'s.
    pub fn run(&mut self) -> Status {
        if let Some(outcome) = self.stepped(carried::Step::Run) {
            // The job's status is the state's; a stop is recorded in the job either way.
            drop(outcome);
            return self.status();
        }
        if matches!(self.stage, Stage::Opened | Stage::Chosen) {
            // A stop is recorded in the job, which the status below reads.
            drop(self.prepare());
        }
        if self.stage == Stage::Asking
            && let Some(question) = &self.question
        {
            let asked = {
                let mut system = self
                    .system
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                system
                    .ask("quorra-print", question.headline(), &question.detail())
                    .map_err(|error| error.to_string())
            };
            drop(self.concluded(asked));
        }
        if self.stage == Stage::Ready {
            drop(self.deliver());
        }
        self.status()
    }

    /// The status so far: 0 or 1 while the job goes on, its stop's once it has stopped.
    #[must_use]
    pub fn status(&self) -> Status {
        self.record.status
    }

    /// How far the job has got.
    #[must_use]
    pub fn stage(&self) -> Stage {
        self.stage
    }

    /// The job's report, a line at a time: what the executable prints.
    #[must_use]
    pub fn report(&self) -> &[String] {
        &self.record.lines
    }

    /// Every loss the job's decision weighed (ADR 4512), printed with, asked about or refused.
    #[must_use]
    pub fn losses(&self) -> &[Loss] {
        &self.record.losses
    }

    /// Every Table 22 restriction the viewer asked at the reader's level, with what was done.
    #[must_use]
    pub fn restrictions(&self) -> &[Restriction] {
        &self.record.restrictions
    }

    /// The question that waits, or the one answered.
    #[must_use]
    pub fn question(&self) -> Option<&Question> {
        self.question.as_ref()
    }

    /// The package, once prepared.
    #[must_use]
    pub fn package(&self) -> Option<&[u8]> {
        if let Some(carried) = &self.carried {
            return carried.package.as_deref();
        }
        self.ready.as_ref().map(|ready| ready.package.as_slice())
    }

    /// What the queue was given, once spooled.
    #[must_use]
    pub fn spooled(&self) -> Option<&Spooled> {
        self.spooled.as_ref()
    }

    /// The stop, once stopped.
    #[must_use]
    pub fn stop(&self) -> Option<&Stop> {
        self.stop.as_ref()
    }

    /// The question's answer — the reader's, or the system question's failure to be put — said,
    /// and the job ready or stopped by it.
    fn concluded(&mut self, answer: Result<bool, String>) -> Result<(), Stop> {
        self.in_stage(
            Stage::Asking,
            "an answer is taken while the job's question waits",
        )?;
        let Some(question) = &self.question else {
            return Err(self.out_of_order("no question waits"));
        };
        match steps::conclude(question, answer, &mut self.record) {
            Ok(()) => {
                self.stage = Stage::Ready;
                Ok(())
            }
            Err(stop) => Err(self.stopped(stop)),
        }
    }

    /// `Ok` in `stage`; the stop already made where the job has stopped; else a step out of order,
    /// refused with status 2 and `why`.
    fn in_stage(&mut self, stage: Stage, why: &str) -> Result<(), Stop> {
        if self.stage == stage {
            return Ok(());
        }
        if let Some(stop) = &self.stop {
            return Err(stop.clone());
        }
        Err(self.out_of_order(why))
    }

    /// A step taken out of order: status 2, said, and the job stopped by it — but for one that is
    /// delivered. That one is on its way to paper, so the step is refused and the job keeps its
    /// stage, its status and its report, by which nobody prints it again (ADR 10733).
    fn out_of_order(&mut self, why: &str) -> Stop {
        let stop = Stop {
            status: Status::Usage,
            why: format!("a step out of order: {why}"),
        };
        if self.stage == Stage::Delivered {
            return stop;
        }
        self.stopped(stop)
    }

    /// Records `stop` as the report's last line and the job's status, and answers it.
    fn stopped(&mut self, stop: Stop) -> Stop {
        self.record.lines.push(stop.why.clone());
        self.record.status = stop.status;
        self.stage = Stage::Stopped;
        self.stop = Some(stop.clone());
        stop
    }
}

/// `1-3,7` as one-based inclusive pairs; `None` for anything else, a zero or a range that runs
/// backwards among it. The executable's `--pages` and `quorra_print_job_set_pages` both read it.
#[must_use]
pub fn page_ranges(text: &str) -> Option<Vec<(usize, usize)>> {
    text.split(',')
        .map(|part| {
            let (first, last) = part.split_once('-').unwrap_or((part, part));
            let first: usize = first.trim().parse().ok()?;
            let last: usize = last.trim().parse().ok()?;
            (first >= 1 && first <= last).then_some((first, last))
        })
        .collect()
}

/// A spool budget as RFC 0017 section 4.2's `--max-spool SIZE` takes it: a whole number of bytes,
/// or one followed by `kB`, `MB` or `GB` (powers of 1000, the units section 3.8's "512 MB" is
/// written in) or by `KiB`, `MiB` or `GiB` (powers of 1024), in any case; `None` for zero, for a
/// size past `u64`, and for anything else (ADR 4709).
#[must_use]
pub fn spool_size(text: &str) -> Option<NonZeroU64> {
    let digits = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(digits);
    let scale: u64 = match unit.to_ascii_lowercase().as_str() {
        "" | "b" => 1,
        "kb" => 1_000,
        "mb" => 1_000_000,
        "gb" => 1_000_000_000,
        "kib" => 1 << 10,
        "mib" => 1 << 20,
        "gib" => 1 << 30,
        _ => return None,
    };
    let number: u64 = number.parse().ok()?;
    NonZeroU64::new(number.checked_mul(scale)?)
}

/// A paper by the name RFC 0017 section 4.2's `--paper` takes, in any case.
#[must_use]
pub fn paper_named(name: &str) -> Option<Paper> {
    Some(match name.to_ascii_lowercase().as_str() {
        "a3" => Paper::A3,
        "a4" => Paper::A4,
        "a5" => Paper::A5,
        "letter" => Paper::Letter,
        "legal" => Paper::Legal,
        "tabloid" => Paper::Tabloid,
        _ => return None,
    })
}

/// A scale by the word RFC 0017 section 4.2's `--scale` takes: `actual`, `shrink` or `fit`. The
/// executable and `quorra_print_job_set_scale` both read it (ADR 4903).
#[must_use]
pub fn scaling_named(word: &str) -> Option<Scaling> {
    Some(match word {
        "actual" => Scaling::ActualSize,
        "shrink" => Scaling::ShrinkToFit,
        "fit" => Scaling::FitToPage,
        _ => return None,
    })
}

/// The transports RFC 0017 section 3.8 builds; `--route ipp` and `--route raw` are a later
/// phase's, and the executable answers them with status 9 (ADR 4527).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Route {
    /// `--route xps` and `auto`: a native XPS package through the Print Document Package API.
    #[default]
    Xps,
    /// `--route gdi`: the oracle's raster in bands through GDI's `StretchDIBits`, PNG where the
    /// driver takes it, uncompressed and held to `--max-spool` where it does not (ADRs 5053 and
    /// 5054).
    Gdi,
}

impl Route {
    /// Its word on the command line and in the report.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Xps => "xps",
            Self::Gdi => "gdi",
        }
    }
}

/// The route `--route` names, `auto` being native XPS; `None` for a word the command line does
/// not take, and for `ipp` and `raw`, which the executable answers before it asks.
#[must_use]
pub fn route_named(word: &str) -> Option<Route> {
    match word {
        "auto" | "xps" => Some(Route::Xps),
        "gdi" => Some(Route::Gdi),
        _ => None,
    }
}

/// Why a job asked for the GDI route without `--raster` is not a job (ADR 5053).
pub const GDI_IS_A_RASTER: &str = "--route gdi sends every page as the oracle's raster and \
    nothing else, so it is asked together with --raster";

/// Why a job asked for `--raster` and `--no-fallback` together is not a job (ADR 4975).
pub const RASTER_REFUSES_NOTHING: &str = "--raster sends every page as the oracle's raster, which \
     --no-fallback refuses, so the two together print nothing";

/// An input bin by the word RFC 0017 section 4.2's `--tray` takes: `auto`, `manual`, `cassette`,
/// `tractor` or `sheet-feeder`. The executable and `quorra_print_job_set_tray` both read it (ADR
/// 4903).
#[must_use]
pub fn tray_named(word: &str) -> Option<Tray> {
    Some(match word {
        "auto" => Tray::Auto,
        "manual" => Tray::Manual,
        "cassette" => Tray::Cassette,
        "tractor" => Tray::Tractor,
        "sheet-feeder" => Tray::SheetFeeder,
        _ => return None,
    })
}

/// The input bin a person names (RFC 0017 section 4.2's `--tray NAME`, ADRs 4870 and 4949).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayAsked {
    /// One of the Print Schema's five by the word [`tray_named`] reads. A silent job checks it
    /// against the queue's `PrintCapabilities` where it can read them, and states it under the
    /// feature the queue offers it under.
    Keyword(Tray),
    /// A bin of the queue's own, by its display name or its option's name, looked up in the
    /// queue's `PrintCapabilities` when the job is prepared.
    Queue(String),
}

impl TrayAsked {
    /// Whether it is `auto`: each sheet's bin by its page's size (ADR 4870).
    #[must_use]
    pub fn is_auto(&self) -> bool {
        *self == Self::Keyword(Tray::Auto)
    }
}

/// The bin `--tray` names: one of [`tray_named`]'s words, else, where it is not blank, a bin of the
/// queue's own by that name (ADR 4949).
#[must_use]
pub fn tray_asked(word: &str) -> Option<TrayAsked> {
    match tray_named(word) {
        Some(tray) => Some(TrayAsked::Keyword(tray)),
        None if word.trim().is_empty() => None,
        None => Some(TrayAsked::Queue(word.trim().to_owned())),
    }
}

/// Pages a sheet by the count RFC 0017 section 4.2's `--n-up` takes: 1, 2 or 4. The executable
/// and `quorra_print_job_set_n_up` both read it (ADR 4903).
#[must_use]
pub const fn pages_per_sheet(count: u32) -> Option<PagesPerSheet> {
    Some(match count {
        1 => PagesPerSheet::One,
        2 => PagesPerSheet::Two,
        4 => PagesPerSheet::Four,
        _ => return None,
    })
}
