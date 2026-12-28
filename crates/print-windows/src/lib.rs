//! Windows' print system for a package `print-job` wrote: the queues, a queue's defaults, the
//! system's print dialog and its one question, and the Print Document Package API's print,
//! followed in the queue where asked (RFC 0017 sections 4.1–4.3, ADRs 4525, 4526 and 4541–4545).
//!
//! **Two responsibilities, kept on two sides of one line.** The [`job`] module is one document's
//! print job, as a library the executable and `viewer-ffi`'s `quorra_print_*` share (ADR 4585): it
//! reads the document through `viewer-core` under the print intent (ADR 4339), writes its display
//! list with `print-job` as native XPS with fonts rebuilt from outlines and images re-encoded from
//! samples (ADRs 4421, 4422, 4426), and checks it — and it forbids `unsafe`. The rest of the crate
//! hands finished bytes to Windows: what crosses into the `abi` module is a package's bytes, a print
//! ticket's markup, a printer's name and a job's name, never a byte of a PDF. So the parsers
//! Windows runs outside this tree's confinement — the XPS object model's, its font loader's, its
//! image decoders' — see only bytes this tree wrote.
//!
//! ```text
//!   quorra-print / quorra_print_* ──► job::PrintJob ──► viewer-core (PrintPage)
//!                                         │                    │
//!                                         │          print_job::xps::write ──► package bytes
//!                                         ▼                                         │
//!         printers / default_printer / queue_defaults / choose / ask               ▼
//!                                         └──────────────► spool(Job) ──► abi (unsafe, Windows)
//! ```
//!
//! **This crate holds `unsafe`, and only in its `abi` module, on Windows.** Every Windows call is
//! made through Microsoft's `windows` crate inside an `unsafe fn` of that one module, and the
//! crate root denies the permission everywhere else; `tests/unsafe_position.rs` counts every token
//! (ADR 4525). On every other target the module is not compiled and each call answers
//! [`Error::NotWindows`], so the workspace builds, lints and tests everywhere.
#![deny(unsafe_code)]

// The only place in this crate the permission is used, and `tests/unsafe_position.rs` is what
// keeps that true. It is compiled for Windows alone; the functions below are its safe face.
#[cfg(windows)]
#[expect(unsafe_code)]
mod abi;

pub mod confined;
pub mod devmode;
pub mod dialog;
pub mod job;
pub mod settings;
pub mod system;
pub mod wait;

// The documents the integration tests print, for the job's own tests (ADR 4569).
#[cfg(test)]
#[path = "../tests/support/fixtures.rs"]
#[expect(dead_code, reason = "the job's tests use one of the shared fixtures")]
mod fixtures;

pub use print_job::ticket::{Duplex, Orientation, Paper};

/// Why Windows' print system did not do what was asked.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    /// This build is not for Windows, so there is no print system to hand a job to.
    #[error(
        "this build has no Windows print system: a job spools on Windows only, and --dry-run \
         writes the package on any system"
    )]
    NotWindows,
    /// The printer named is not among the queues `EnumPrinters` lists.
    #[error("no printer queue is named {0:?}")]
    PrinterNotFound(String),
    /// No printer was named and the machine has no default printer.
    #[error("no printer was named and this machine has no default printer")]
    NoDefaultPrinter,
    /// A Windows call failed, with its `HRESULT` and the system's message for it.
    #[error("{call} failed: {message} (HRESULT {code:#010x})")]
    Call {
        /// The Windows function or method that failed.
        call: &'static str,
        /// Its `HRESULT`, as the bits Windows returns.
        code: u32,
        /// The system's message for it.
        message: String,
    },
    /// The queue's `PrintCapabilities` was read and is not a document this tree reads.
    #[error(transparent)]
    Capabilities(#[from] print_job::capabilities::CapabilitiesError),
    /// A call a confined worker put to its broker, answered with a failure this crate states in
    /// words, as the broker said it (ADR 5077); or the broker not answering at all.
    #[error("{0}")]
    Brokered(String),
    /// A GDI job's band stream does not read (ADR 5054).
    #[error("the band stream does not read: {0}")]
    Bands(String),
}

/// A layer of the confined worker refused, in this crate's words: the call, its code and its
/// message, as every other Windows call this crate makes is reported (ADR 5285).
impl From<windows_sandbox::CallError> for Error {
    fn from(error: windows_sandbox::CallError) -> Self {
        let windows_sandbox::CallError {
            call,
            code,
            message,
        } = error;
        Self::Call {
            call,
            code,
            message,
        }
    }
}

/// What a queue's own `DEVMODE` states (RFC 0017 section 4.3: the last of a silent job's three
/// sources), the resolutions its driver lists, and whether its driver takes XPS (ADR 4428 point 2:
/// the run says which path it exercised).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QueueDefaults {
    /// The `DEVMODE`'s members this crate reads; [`devmode::Devmode::settings`] says which
    /// settings it states.
    pub devmode: devmode::Devmode,
    /// `DeviceCapabilities`' `DC_ENUMRESOLUTIONS`, `(x, y)` in dots per inch; empty where the
    /// driver lists none or the call failed.
    pub resolutions: Vec<(i32, i32)>,
    /// Whether `GetPrinterDriver`'s level 8 sets `PRINTER_DRIVER_XPS`; `None` where the driver's
    /// information could not be read.
    pub xps_driver: Option<bool>,
}

/// The two package formats a Print Document Package target can take, by its target ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageTarget {
    /// `ID_DOCUMENTPACKAGETARGET_OPENXPS`: ECMA-388, the format `print-job` writes.
    OpenXps,
    /// `ID_DOCUMENTPACKAGETARGET_MSXPS`: Microsoft's XPS 1.0, which the XPS object model writes
    /// from the same pages where a queue offers no `OpenXPS` target.
    MsXps,
}

/// What a job was handed to the spooler as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    /// A package, through the Print Document Package API, in the format the queue took.
    Package(PackageTarget),
    /// `--route gdi`'s bands, one `StretchDIBits` a strip (ADR 5054).
    GdiBands {
        /// Whether the strips went as `BI_PNG`.
        png: bool,
    },
}

/// One sheet of a [`GdiJob`]: its paper where the sheet asks for its own (ADR 4870), and its
/// strips.
#[derive(Debug, Clone)]
pub struct GdiSheet<'a> {
    /// The sheet's size in points, which its strips are placed on.
    pub points: (f32, f32),
    /// The paper to reset the device context to before the sheet, where it asks for its own.
    pub paper: Option<SheetPaper>,
    /// The sheet as the band stream holds it: its pixels and its strips.
    pub sheet: print_job::gdi::SheetRead<'a>,
}

/// A sheet's own paper, as a `DEVMODE` states it: its portrait size, and `dmOrientation`, which
/// turns it. The two go together because the job's own `DEVMODE` states an orientation, which a
/// size alone would be turned by (ADR 9670).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SheetPaper {
    /// Its size, in portrait.
    pub size: SheetSize,
    /// How it lies.
    pub orientation: Orientation,
}

/// A sheet's paper size, as a `DEVMODE` states it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SheetSize {
    /// `dmPaperSize`, one of the `DMPAPER_` numbers.
    Number(i16),
    /// `dmPaperWidth` and `dmPaperLength`, in tenths of a millimetre.
    Tenths {
        /// Across.
        width: i16,
        /// Down.
        length: i16,
    },
}

/// A printer device context's grid, as `GetDeviceCaps` states it: `LOGPIXELSX` and `LOGPIXELSY`,
/// and `PHYSICALOFFSETX` and `PHYSICALOFFSETY`, the printable area's corner on the paper — where
/// the context's origin is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceGrid {
    /// Device units an inch, across and down.
    pub dpi: (i32, i32),
    /// The printable area's corner from the paper's, in device units.
    pub offset: (i32, i32),
}

/// The paper a printer's device context stands on, as `GetDeviceCaps` states it: its resolution, and
/// `PHYSICALWIDTH` and `PHYSICALHEIGHT`, "the width of the physical page, in device units" and its
/// height (<https://learn.microsoft.com/en-us/windows/win32/api/wingdi/nf-wingdi-getdevicecaps>),
/// as the paper lies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DevicePaper {
    /// Device units an inch, across and down.
    pub dpi: (i32, i32),
    /// The paper's width and height, in device units.
    pub physical: (i32, i32),
}

/// How far, in points, a sheet may pass the paper's edge and still be that paper: half a point, by
/// which `print_job::ticket::SheetMedia::of_sheet` names a paper too, since a page written as 595 by
/// 842 is A4 and a driver rounds its paper to its own dots.
const SAME_PAPER: f64 = 0.5;

impl DevicePaper {
    /// Its width and height in points; `None` where the device states no resolution or no paper.
    #[must_use]
    pub fn points(self) -> Option<(f64, f64)> {
        let side = |units: i32, dpi: i32| {
            (units > 0 && dpi > 0).then(|| f64::from(units) * 72.0 / f64::from(dpi))
        };
        Some((
            side(self.physical.0, self.dpi.0)?,
            side(self.physical.1, self.dpi.1)?,
        ))
    }

    /// Whether a sheet `width` by `height` points, laid from the paper's top left corner as
    /// [`strip_destination`] lays it, lies on this paper whole. GDI draws nothing past the device's
    /// edge and answers no error for it, so what does not lie on the paper is cut (ADR 9671).
    #[must_use]
    pub fn holds(self, (width, height): (f32, f32)) -> bool {
        self.points().is_some_and(|paper| {
            f64::from(width) <= paper.0 + SAME_PAPER && f64::from(height) <= paper.1 + SAME_PAPER
        })
    }
}

/// Where a strip of the sheet goes on the paper in `grid`'s units, as `StretchDIBits`' `xDest`,
/// `yDest`, `DestWidth` and `DestHeight`: the strip's rows `top..top + rows` and its `width`
/// pixels, drawn at `dpi`, scaled to the device's resolution from the paper's corner, so that the
/// sheet's row `r` lands at the same place on paper whichever strip holds it and one strip's last
/// row abuts the next one's first (ADR 5054).
#[must_use]
pub fn strip_destination(grid: DeviceGrid, dpi: f32, top: u32, rows: u32, width: u32) -> [i32; 4] {
    let to_device = |pixels: u32, device: i32| -> i32 {
        let at = (f64::from(pixels) * f64::from(device) / f64::from(dpi)).round();
        // Clamped to an i32's range first, so the conversion is exact.
        #[expect(
            clippy::cast_possible_truncation,
            reason = "clamped to the range of i32 just above"
        )]
        let at = at.clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32;
        at
    };
    let y0 = to_device(top, grid.dpi.1);
    let y1 = to_device(top.saturating_add(rows), grid.dpi.1);
    [
        grid.offset.0.saturating_neg(),
        y0.saturating_sub(grid.offset.1),
        to_device(width, grid.dpi.0),
        y1.saturating_sub(y0),
    ]
}

/// One job for [`spool_gdi`]: a band stream's sheets and how they go (RFC 0017 section 3.8, ADR
/// 5054). What crosses is pixels and settings, as for [`Job`].
#[derive(Debug, Clone)]
pub struct GdiJob<'a> {
    /// The queue, as `EnumPrinters` names it.
    pub printer: &'a str,
    /// The job's name in the queue.
    pub name: &'a str,
    /// The settings, converted to the device context's `DEVMODE`.
    pub ticket: JobTicket<'a>,
    /// The resolution the strips were drawn at.
    pub dpi: f32,
    /// The sheets, in order.
    pub sheets: Vec<GdiSheet<'a>>,
    /// Whether the strips are PNG, which [`takes_png`] said the queue takes.
    pub png: bool,
    /// `--wait`'s ceiling, as for [`Job::wait`].
    pub wait: Option<std::time::Duration>,
}

/// The settings a job is spooled under.
#[derive(Debug, Clone, Copy)]
pub enum JobTicket<'a> {
    /// A job-level Print Schema ticket this tree wrote (`print_job::ticket::Ticket::markup`): a
    /// delta over the queue's defaults (ADR 4526).
    Markup(&'a str),
    /// The whole `DEVMODE` the print dialog returned, its driver's private part included,
    /// converted to the job's ticket by the print ticket provider (ADR 4541): the dialog's choice,
    /// all of it.
    Devmode(&'a [u8]),
}

/// One job for [`spool`]: finished bytes, the names they go under, and whether to follow it.
#[derive(Debug, Clone, Copy)]
pub struct Job<'a> {
    /// The queue, as `EnumPrinters` names it.
    pub printer: &'a str,
    /// The job's name in the queue; Windows cuts it to 63 characters.
    pub name: &'a str,
    /// The settings.
    pub ticket: JobTicket<'a>,
    /// The XPS package `print_job::xps::write` wrote.
    pub package: &'a [u8],
    /// `--wait`'s ceiling: follow the job until it leaves the queue, fails, or this long has
    /// passed (ADR 4543); `None` returns once the spooler holds it.
    pub wait: Option<std::time::Duration>,
}

/// What [`spool`] handed to the spooler, and, under a wait, how the job ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spooled {
    /// The fixed pages added to the job.
    pub pages: u32,
    /// What the queue was given.
    pub target: Transport,
    /// The job's number in the queue, where the print system reported one (only a followed job
    /// listens for it).
    pub job: Option<u32>,
    /// How a followed job ended; `None` where it was not followed.
    pub waited: Option<wait::Ended>,
}

/// The names of this machine's printer queues, local and connected (`EnumPrinters`, level 4).
///
/// # Errors
///
/// [`Error::NotWindows`] off Windows; [`Error::Call`] where `EnumPrinters` fails.
pub fn printers() -> Result<Vec<String>, Error> {
    #[cfg(windows)]
    {
        abi::printers()
    }
    #[cfg(not(windows))]
    {
        Err(Error::NotWindows)
    }
}

/// The default printer's name (`GetDefaultPrinter`), or `None` where none is set.
///
/// # Errors
///
/// [`Error::NotWindows`] off Windows; [`Error::Call`] where the call fails for another reason.
pub fn default_printer() -> Result<Option<String>, Error> {
    #[cfg(windows)]
    {
        abi::default_printer()
    }
    #[cfg(not(windows))]
    {
        Err(Error::NotWindows)
    }
}

/// The queue's own `DEVMODE` and whether its driver takes XPS (`OpenPrinter`,
/// `DocumentProperties`, `GetPrinterDriver`).
///
/// # Errors
///
/// [`Error::NotWindows`] off Windows; [`Error::Call`] where the queue cannot be opened or read.
pub fn queue_defaults(printer: &str) -> Result<QueueDefaults, Error> {
    #[cfg(windows)]
    {
        abi::queue_defaults(printer)
    }
    #[cfg(not(windows))]
    {
        let _ = printer;
        Err(Error::NotWindows)
    }
}

/// The input bins the queue's `PrintCapabilities` offers (`PTGetPrintCapabilities`, ADR 4949),
/// each a choice of the Print Schema's `JobInputBin`, `DocumentInputBin` or `PageInputBin`.
///
/// # Errors
///
/// [`Error::NotWindows`] off Windows; [`Error::Call`] where the provider cannot be opened or
/// answers nothing; [`Error::Capabilities`] where its answer is not a capabilities document.
pub fn input_bins(printer: &str) -> Result<Vec<print_job::capabilities::InputBin>, Error> {
    #[cfg(windows)]
    {
        let document = abi::print_capabilities(printer)?;
        Ok(print_job::capabilities::input_bins(&document)?)
    }
    #[cfg(not(windows))]
    {
        let _ = printer;
        Err(Error::NotWindows)
    }
}

/// The printer a job goes to: the one named, if it is among `known`, else the default.
///
/// # Errors
///
/// [`Error::PrinterNotFound`] for a name no queue has, [`Error::NoDefaultPrinter`] where none
/// was named and none is set.
pub fn choose_printer(
    named: Option<&str>,
    known: &[String],
    default: Option<String>,
) -> Result<String, Error> {
    match named {
        Some(name) => known
            .iter()
            .find(|queue| queue.as_str() == name)
            .cloned()
            .ok_or_else(|| Error::PrinterNotFound(name.to_owned())),
        None => default.ok_or(Error::NoDefaultPrinter),
    }
}

/// Hands `job` to the Print Document Package API: the package is loaded into the XPS object model
/// (`CreatePackageFromStream`) and its fixed pages are added, in order, to the package writer of a
/// print job on `job.printer` that carries `job.ticket` (ADR 4526). Returns once the writer is
/// closed, which is when the spooler holds the whole job — or, where `job.wait` is set, once the
/// job has left the queue, failed, or outlasted the ceiling (ADR 4543).
///
/// # Errors
///
/// [`Error::NotWindows`] off Windows; [`Error::Call`] naming the first call that failed.
pub fn spool(job: &Job<'_>) -> Result<Spooled, Error> {
    #[cfg(windows)]
    {
        abi::spool(job)
    }
    #[cfg(not(windows))]
    {
        let _ = job;
        Err(Error::NotWindows)
    }
}

/// Prints a band stream through GDI (ADR 5054): a device context on `job.printer` under the
/// job's settings, each sheet a page, each strip one `StretchDIBits` onto the paper at the place
/// its rows hold on the sheet. Where the strips are PNG, every one is put to the driver's
/// `CHECKPNGFORMAT` before the document is started, so a strip the driver refuses stops the job
/// with nothing sent. Under `job.wait`, the job is followed by the number `StartDoc` returned.
///
/// # Errors
///
/// [`Error::NotWindows`] off Windows; [`Error::Call`] naming the first call that failed.
pub fn spool_gdi(job: &GdiJob<'_>) -> Result<Spooled, Error> {
    #[cfg(windows)]
    {
        abi::gdi::spool(job)
    }
    #[cfg(not(windows))]
    {
        let _ = job;
        Err(Error::NotWindows)
    }
}

/// Whether `printer`'s driver takes `sample` — a PNG of the kind every strip of the job is — under
/// `StretchDIBits`' `BI_PNG`: `QUERYESCSUPPORT` for `CHECKPNGFORMAT`, then `CHECKPNGFORMAT` itself
/// (<https://learn.microsoft.com/en-us/windows/win32/api/wingdi/nf-wingdi-stretchdibits>).
///
/// # Errors
///
/// [`Error::NotWindows`] off Windows; [`Error::Call`] where no device context could be made.
pub fn takes_png(printer: &str, sample: &[u8]) -> Result<bool, Error> {
    #[cfg(windows)]
    {
        abi::gdi::takes_png(printer, sample)
    }
    #[cfg(not(windows))]
    {
        let _ = (printer, sample);
        Err(Error::NotWindows)
    }
}

/// The paper `printer`'s driver answers each of `papers` with, in their order, under the settings
/// `ticket` states: a device context made as [`spool_gdi`] makes the job's, reset to each paper
/// asked for as each sheet resets it — `None` leaves the job's own — and asked its physical page.
/// Nothing is sent. A driver answers a paper it does not hold with one it does, so what a sheet
/// lands on is read here rather than taken from what was asked (ADR 9671).
///
/// # Errors
///
/// [`Error::NotWindows`] off Windows; [`Error::Call`] naming the first call that failed.
pub fn device_papers(
    printer: &str,
    ticket: JobTicket<'_>,
    papers: &[Option<SheetPaper>],
) -> Result<Vec<DevicePaper>, Error> {
    #[cfg(windows)]
    {
        abi::gdi::papers(printer, ticket, papers)
    }
    #[cfg(not(windows))]
    {
        let _ = (printer, ticket, papers);
        Err(Error::NotWindows)
    }
}

/// Whether this process may open a device context on `printer`: `CreateDCW`, looked up in
/// `gdi32.dll` at run time rather than imported, so that a confined worker asking it needs no
/// `gdi32.dll` to start — the confinement probe's question (ADR 5157), which under win32k's refusal
/// is answered with the refusal, named.
///
/// # Errors
///
/// [`Error::NotWindows`] off Windows; [`Error::Call`] naming the load or the call refused.
pub fn opens_device_context(printer: &str) -> Result<(), Error> {
    #[cfg(windows)]
    {
        abi::confine::opens_device_context(printer)
    }
    #[cfg(not(windows))]
    {
        let _ = printer;
        Err(Error::NotWindows)
    }
}

/// `winnt.h`'s `SE_INC_WORKING_SET_PRIVILEGE`, which every user holds and the one privilege besides
/// the traverse check's that an `AppContainer`'s token keeps: the privilege the confinement probe
/// asks to enable (ADR 5221).
pub const INCREASE_WORKING_SET_PRIVILEGE: u32 = 33;

/// Whether this process may enable the privilege whose `winnt.h` value is `privilege` on its own
/// token (`AdjustTokenPrivileges`) — the confinement probe's question of the restricted token (ADR
/// 5221), which a token that does not hold it answers with the refusal, named.
///
/// # Errors
///
/// [`Error::NotWindows`] off Windows; [`Error::Call`] naming the call, or the privilege not held.
pub fn enables_privilege(privilege: u32) -> Result<(), Error> {
    #[cfg(windows)]
    {
        abi::confine::enables_privilege(privilege)
    }
    #[cfg(not(windows))]
    {
        let _ = privilege;
        Err(Error::NotWindows)
    }
}

/// The processor time this process has used in user mode over all its threads (`GetProcessTimes`):
/// what a print worker's budget is held against (ADR 10610), asked by the confinement probe's
/// worker of itself, so that it uses a known amount whatever else the machine is doing.
///
/// # Errors
///
/// [`Error::NotWindows`] off Windows; [`Error::Call`] where the call fails.
pub fn own_processor_time() -> Result<std::time::Duration, Error> {
    #[cfg(windows)]
    {
        abi::confine::own_processor_time()
    }
    #[cfg(not(windows))]
    {
        Err(Error::NotWindows)
    }
}

/// Opens the system's print dialog seeded with `request`, owned by a window that is never shown,
/// and returns the reader's answer (RFC 0017 section 4.3, ADR 4541).
///
/// # Errors
///
/// [`Error::NotWindows`] off Windows; [`Error::Call`] naming the first call that failed.
pub fn choose(request: &dialog::Request) -> Result<dialog::Answer, Error> {
    #[cfg(windows)]
    {
        abi::dialog::choose(request)
    }
    #[cfg(not(windows))]
    {
        let _ = request;
        Err(Error::NotWindows)
    }
}

/// Puts a yes-or-no question to the reader in a system dialog (ADR 4542): `true` for yes.
///
/// # Errors
///
/// [`Error::NotWindows`] off Windows; [`Error::Call`] where the dialog could not be shown.
pub fn ask(title: &str, question: &str, detail: &str) -> Result<bool, Error> {
    #[cfg(windows)]
    {
        abi::ask::ask(title, question, detail)
    }
    #[cfg(not(windows))]
    {
        let _ = (title, question, detail);
        Err(Error::NotWindows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_strip_lands_where_its_rows_are_on_the_paper_and_abuts_the_next() {
        // 300 dpi strips on a 600 dpi device whose printable area starts 50 and 60 units in.
        let grid = DeviceGrid {
            dpi: (600, 600),
            offset: (50, 60),
        };
        assert_eq!(
            strip_destination(grid, 300.0, 0, 64, 2550),
            [-50, -60, 5100, 128]
        );
        assert_eq!(
            strip_destination(grid, 300.0, 64, 64, 2550),
            [-50, 68, 5100, 128]
        );
        // At a ratio that is not whole, each strip ends on the row the next one starts on.
        let odd = DeviceGrid {
            dpi: (360, 360),
            offset: (0, 0),
        };
        let first = strip_destination(odd, 150.0, 0, 64, 100);
        let second = strip_destination(odd, 150.0, 64, 64, 100);
        assert_eq!(first[1] + first[3], second[1]);
        assert_eq!(second, [0, 154, 240, 153]);
    }

    /// Letter at 600 dpi is 5100 by 6600 units, `GetDeviceCaps`' own example. A Letter sheet lies on
    /// it, A3 (841.9 by 1190.6 points) does not, a turned Letter sheet passes its right edge, and
    /// neither does a sheet lie on a paper the device does not state. A4 at 600 dpi is 4960 by 7015
    /// units rounded down, and a page written as 595.32 by 842 is that paper.
    #[test]
    fn a_sheet_past_the_devices_paper_is_not_held_by_it() {
        let paper = |physical| DevicePaper {
            dpi: (600, 600),
            physical,
        };
        let letter = paper((5100, 6600));
        assert_eq!(letter.points(), Some((612.0, 792.0)));
        assert!(letter.holds((612.0, 792.0)));
        assert!(letter.holds((420.0, 595.0)));
        assert!(!letter.holds((841.9, 1190.6)));
        assert!(!letter.holds((792.0, 612.0)));
        assert!(paper((6600, 5100)).holds((792.0, 612.0)));
        assert!(paper((4960, 7015)).holds((595.32, 842.0)));
        assert!(!paper((0, 0)).holds((612.0, 792.0)));
    }

    #[test]
    fn a_named_printer_must_be_a_queue_and_none_named_is_the_default() {
        let known = vec!["Microsoft Print to PDF".to_owned(), "Office".to_owned()];
        assert_eq!(
            choose_printer(Some("Office"), &known, None),
            Ok("Office".to_owned())
        );
        assert_eq!(
            choose_printer(Some("office"), &known, Some("Office".to_owned())),
            Err(Error::PrinterNotFound("office".to_owned()))
        );
        assert_eq!(
            choose_printer(None, &known, Some("Office".to_owned())),
            Ok("Office".to_owned())
        );
        assert_eq!(
            choose_printer(None, &known, None),
            Err(Error::NoDefaultPrinter)
        );
    }

    #[cfg(not(windows))]
    #[test]
    fn off_windows_every_call_says_there_is_no_print_system() {
        assert_eq!(printers(), Err(Error::NotWindows));
        assert_eq!(default_printer(), Err(Error::NotWindows));
        assert_eq!(queue_defaults("x"), Err(Error::NotWindows));
        let job = Job {
            printer: "x",
            name: "x",
            ticket: JobTicket::Markup(""),
            package: &[],
            wait: None,
        };
        assert_eq!(spool(&job), Err(Error::NotWindows));
        let request = dialog::Request {
            printer: "x".to_owned(),
            seed: devmode::Seed::default(),
            tray_ticket: None,
            pages: 1,
            ranges: Vec::new(),
        };
        assert_eq!(choose(&request), Err(Error::NotWindows));
        let gdi = GdiJob {
            printer: "x",
            name: "x",
            ticket: JobTicket::Markup(""),
            dpi: 300.0,
            sheets: Vec::new(),
            png: false,
            wait: None,
        };
        assert_eq!(spool_gdi(&gdi), Err(Error::NotWindows));
        assert_eq!(takes_png("x", &[]), Err(Error::NotWindows));
        assert_eq!(
            device_papers("x", JobTicket::Markup(""), &[None]),
            Err(Error::NotWindows)
        );
        assert_eq!(ask("t", "q", "d"), Err(Error::NotWindows));
    }
}
