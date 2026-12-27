//! The print system a job asks: the queues, a queue's defaults and bins, the print dialog and its
//! one question, and the spooler — as one trait, so the job asks the same questions whether it runs
//! in the process that owns Windows' print system or in a confined worker that cannot reach it and
//! asks its broker instead (RFC 0017 section 4.4, ADR 5077).
//!
//! ```text
//!   job::PrintJob ──► &mut dyn PrintSystem ─┬─► ThisProcess ──► printers, spool, … (abi, unsafe)
//!                                           └─► confined::Brokered ──► the broker's ThisProcess
//! ```
//!
//! Every method is one of the crate's safe functions; [`ThisProcess`] calls them, and
//! [`crate::confined::Brokered`] puts each to the broker as a message and returns its answer.

use print_job::capabilities::InputBin;

use crate::{
    DevicePaper, Error, GdiJob, GdiSheet, Job, JobTicket, QueueDefaults, SheetPaper, Spooled,
    dialog,
};

/// A GDI job as its band stream: the stream `print_job::gdi::write` wrote, read only by the process
/// that draws it (ADR 5054), so a confined worker hands over bytes and the broker reads them.
#[derive(Debug, Clone, Copy)]
pub struct BandJob<'a> {
    /// The queue, as `EnumPrinters` names it.
    pub printer: &'a str,
    /// The job's name in the queue.
    pub name: &'a str,
    /// The ticket the job goes under.
    pub ticket: JobTicket<'a>,
    /// The band stream.
    pub stream: &'a [u8],
    /// Each sheet's size in points and the paper it asks for, in the stream's order.
    pub sheets: &'a [((f32, f32), Option<SheetPaper>)],
    /// Whether the strips go as `BI_PNG`.
    pub png: bool,
    /// The ceiling on following the job in the queue; `None` where it is not followed.
    pub wait: Option<std::time::Duration>,
}

/// What a print job asks of the system it prints on. Each method answers as the crate function of
/// the same name does.
pub trait PrintSystem: Send {
    /// The queues, as [`crate::printers`] lists them.
    ///
    /// # Errors
    ///
    /// As [`crate::printers`].
    fn printers(&mut self) -> Result<Vec<String>, Error>;

    /// The default queue, as [`crate::default_printer`] names it.
    ///
    /// # Errors
    ///
    /// As [`crate::default_printer`].
    fn default_printer(&mut self) -> Result<Option<String>, Error>;

    /// What `printer`'s own `DEVMODE` states, as [`crate::queue_defaults`] reads it.
    ///
    /// # Errors
    ///
    /// As [`crate::queue_defaults`].
    fn queue_defaults(&mut self, printer: &str) -> Result<QueueDefaults, Error>;

    /// The input bins `printer` offers, as [`crate::input_bins`] reads them.
    ///
    /// # Errors
    ///
    /// As [`crate::input_bins`].
    fn input_bins(&mut self, printer: &str) -> Result<Vec<InputBin>, Error>;

    /// Whether `printer`'s driver takes `sample` as `BI_PNG`, as [`crate::takes_png`] asks.
    ///
    /// # Errors
    ///
    /// As [`crate::takes_png`].
    fn takes_png(&mut self, printer: &str, sample: &[u8]) -> Result<bool, Error>;

    /// The paper `printer` answers each of `papers` with under `ticket`, as
    /// [`crate::device_papers`] reads it.
    ///
    /// # Errors
    ///
    /// As [`crate::device_papers`].
    fn device_papers(
        &mut self,
        printer: &str,
        ticket: JobTicket<'_>,
        papers: &[Option<SheetPaper>],
    ) -> Result<Vec<DevicePaper>, Error>;

    /// A page of `megapixels`, at the job's resolution, is about to be read. A print system in the
    /// job's own process has nothing to do with that; a confined worker's broker lengthens its
    /// budget of processor time by it (ADR 10610).
    ///
    /// # Errors
    ///
    /// Where the broker could not be told, or could not lengthen the budget.
    fn page_begun(&mut self, megapixels: f64) -> Result<(), Error> {
        let _ = megapixels;
        Ok(())
    }

    /// The print dialog, as [`crate::choose`] opens it.
    ///
    /// # Errors
    ///
    /// As [`crate::choose`].
    fn choose(&mut self, request: &dialog::Request) -> Result<dialog::Answer, Error>;

    /// The one question, as [`crate::ask`] puts it.
    ///
    /// # Errors
    ///
    /// As [`crate::ask`].
    fn ask(&mut self, title: &str, question: &str, detail: &str) -> Result<bool, Error>;

    /// A package to the queue, as [`crate::spool`] sends it.
    ///
    /// # Errors
    ///
    /// As [`crate::spool`].
    fn spool(&mut self, job: &Job<'_>) -> Result<Spooled, Error>;

    /// A band stream to the queue, read and sent as [`crate::spool_gdi`] sends it.
    ///
    /// # Errors
    ///
    /// [`Error::Bands`] where the stream does not read, else as [`crate::spool_gdi`].
    fn spool_bands(&mut self, job: &BandJob<'_>) -> Result<Spooled, Error>;
}

/// The print system of the process the job runs in: each method is the crate function itself.
#[derive(Debug, Clone, Copy, Default)]
pub struct ThisProcess;

impl PrintSystem for ThisProcess {
    fn printers(&mut self) -> Result<Vec<String>, Error> {
        crate::printers()
    }

    fn default_printer(&mut self) -> Result<Option<String>, Error> {
        crate::default_printer()
    }

    fn queue_defaults(&mut self, printer: &str) -> Result<QueueDefaults, Error> {
        crate::queue_defaults(printer)
    }

    fn input_bins(&mut self, printer: &str) -> Result<Vec<InputBin>, Error> {
        crate::input_bins(printer)
    }

    fn takes_png(&mut self, printer: &str, sample: &[u8]) -> Result<bool, Error> {
        crate::takes_png(printer, sample)
    }

    fn device_papers(
        &mut self,
        printer: &str,
        ticket: JobTicket<'_>,
        papers: &[Option<SheetPaper>],
    ) -> Result<Vec<DevicePaper>, Error> {
        crate::device_papers(printer, ticket, papers)
    }

    fn choose(&mut self, request: &dialog::Request) -> Result<dialog::Answer, Error> {
        crate::choose(request)
    }

    fn ask(&mut self, title: &str, question: &str, detail: &str) -> Result<bool, Error> {
        crate::ask(title, question, detail)
    }

    fn spool(&mut self, job: &Job<'_>) -> Result<Spooled, Error> {
        crate::spool(job)
    }

    fn spool_bands(&mut self, job: &BandJob<'_>) -> Result<Spooled, Error> {
        let stream =
            print_job::gdi::read(job.stream).map_err(|error| Error::Bands(error.to_string()))?;
        if stream.sheets.len() != job.sheets.len() {
            return Err(Error::Bands(format!(
                "the band stream holds {} sheets, and {} were stated",
                stream.sheets.len(),
                job.sheets.len()
            )));
        }
        let has_png = stream
            .sheets
            .iter()
            .flat_map(|sheet| &sheet.strips)
            .any(|strip| strip.format == print_job::gdi::StripFormat::Png);
        crate::spool_gdi(&GdiJob {
            printer: job.printer,
            name: job.name,
            ticket: job.ticket,
            dpi: stream.dpi,
            sheets: stream
                .sheets
                .into_iter()
                .zip(job.sheets)
                .map(|(sheet, &(points, paper))| GdiSheet {
                    points,
                    paper,
                    sheet,
                })
                .collect(),
            png: job.png || has_png,
            wait: job.wait,
        })
    }
}
