//! Every Windows call this crate makes, through Microsoft's `windows` crate (ADR 4525).
//!
//! **The position**, which `tests/unsafe_position.rs` counts token by token:
//!
//! - each Windows call is made inside an `unsafe fn` of this module, and nowhere else in the crate;
//! - `unsafe_op_in_unsafe_fn` is lifted here, as `viewer-ffi`'s `abi` lifts it, because each body
//!   is *entirely* the unsafe operation — a block around nearly every line of a function marks
//!   nothing out;
//! - each safe function this module and its children give the crate — [`printers`],
//!   [`default_printer`], [`queue_defaults`], [`spool`], [`dialog::choose`], [`ask::ask`],
//!   [`gdi::spool`], [`gdi::papers`] and [`gdi::takes_png`] — makes one `unsafe` block, and the status sink's one method makes one, each under a `SAFETY` comment
//!   stating what the `unsafe fn` it calls upholds; every other `unsafe fn` is called only from an
//!   `unsafe fn`, and those blocks are the crate's only way in.
//!
//! The lift below covers the child modules, which split the calls by what they serve: [`dialog`]
//! the print dialog (`--choose`), [`ask`] the question after it, [`status`] the job's progress
//! (`--wait`), [`gdi`] the GDI raster route (`--raster --route gdi`, ADR 5054), whose strips are
//! pixels this tree drew, and [`confine`] the confined worker's layers in this crate's error type,
//! whose calls are `windows-sandbox`'s (ADR 5285) and which makes none of its own.
//!
//! **What crosses**: a printer's name, a job's name, a print ticket's markup and a package's
//! bytes, all written by this tree — never a byte of a PDF (RFC 0017 section 4.1). The package is handed
//! to the XPS object model as a stream (`CreatePackageFromStream1`), and its pages go to the
//! Print Document Package API's package writer one by one (`AddPage`), which is RFC 0017 section 3.3's
//! route: "`print-job` writes the whole package as bytes, on any system, and `print-windows` loads
//! those bytes into the object model and hands its pages to the package writer."
//!
//! **COM**: [`spool`] and [`print_capabilities`] each enter the multithreaded apartment on a
//! scoped thread of their own and leave it after every object of the call is released, so an STA
//! caller (such as a GUI host loading `viewer-ffi`) is never refused with `RPC_E_CHANGED_MODE`.

// See the module documentation. The lift is deliberate, narrow to this file, and the position it
// gives up is replaced by a test that reads the sources back.
#![allow(unsafe_op_in_unsafe_fn)]

pub(crate) mod ask;
pub(crate) mod confine;
pub(crate) mod dialog;
pub(crate) mod gdi;
mod status;

use std::sync::{Arc, Mutex};

use windows::Win32::Foundation::HGLOBAL;
use windows::Win32::Graphics::Gdi::{DEVMODEA, DEVMODEW, DM_IN_BUFFER, DM_OUT_BUFFER};

const _: () = {
    assert!(size_of::<DEVMODEW>() == 220);
    assert!(std::mem::offset_of!(DEVMODEW, dmDeviceName) == 0);
    assert!(std::mem::offset_of!(DEVMODEW, dmFormName) == 102);
};
use windows::Win32::Graphics::Printing::PrintTicket::{
    PTCloseProvider, PTConvertDevModeToPrintTicket, PTGetPrintCapabilities, PTOpenProvider,
    kPTJobScope,
};
use windows::Win32::Graphics::Printing::{
    ClosePrinter, DRIVER_INFO_8W, DocumentPropertiesW, EnumPrintersW, GetDefaultPrinterW,
    GetPrinterDriverW, GetPrinterW, OpenPrinterW, PRINTER_DRIVER_XPS, PRINTER_ENUM_CONNECTIONS,
    PRINTER_ENUM_LOCAL, PRINTER_HANDLE, PRINTER_INFO_2W, PRINTER_INFO_4W,
};
use windows::Win32::Storage::Xps::Printing::{
    ID_DOCUMENTPACKAGETARGET_MSXPS, ID_DOCUMENTPACKAGETARGET_OPENXPS, IPrintDocumentPackageTarget,
    IPrintDocumentPackageTargetFactory, PrintDocumentPackageTargetFactory,
};
use windows::Win32::Storage::Xps::{
    DC_ENUMRESOLUTIONS, DeviceCapabilitiesW, IXpsDocumentPackageTarget, IXpsOMObjectFactory1,
    IXpsOMPrintTicketResource, XpsOMObjectFactory,
};
use windows::Win32::System::Com::StructuredStorage::CreateStreamOnHGlobal;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize, IStream, STREAM_SEEK_SET,
};
use windows::core::{GUID, HSTRING, PCWSTR, PWSTR};

use crate::devmode::Devmode;
use crate::{Error, Job, JobTicket, PackageTarget, QueueDefaults, Spooled};

/// `DocumentProperties`' `IDOK`: the `DEVMODE` was written.
const IDOK: i32 = 1;

/// The crate's error for a failed call, with the call's name.
fn failed(call: &'static str) -> impl FnOnce(windows::core::Error) -> Error {
    move |error| Error::Call {
        call,
        code: error.code().0.cast_unsigned(),
        message: error.message(),
    }
}

/// The error the calling thread's last-error value names, for a call that reports failure by a
/// `BOOL` or a status rather than an `HRESULT`.
fn last_error(call: &'static str) -> Error {
    failed(call)(windows::core::Error::from_thread())
}

/// An error this module states itself, for a call that succeeded with an answer it cannot use.
fn refused(call: &'static str, message: impl Into<String>) -> Error {
    Error::Call {
        call,
        code: 0,
        message: message.into(),
    }
}

/// A buffer of `bytes` bytes aligned for the pointer-holding records `winspool` writes into one.
fn aligned(bytes: u32) -> Vec<u64> {
    vec![0; usize::try_from(bytes.div_ceil(8)).unwrap_or(usize::MAX)]
}

/// [`enumerate_printers`]' safe face.
pub(crate) fn printers() -> Result<Vec<String>, Error> {
    // SAFETY: `enumerate_printers` gives `EnumPrintersW` a buffer at least as large as the size
    // its first call reported, aligned for `PRINTER_INFO_4W`, and reads back only the records the
    // second call counted, whose strings live in that same buffer.
    unsafe { enumerate_printers() }
}

/// `EnumPrintersW` at level 4, over local queues and connections.
unsafe fn enumerate_printers() -> Result<Vec<String>, Error> {
    let flags = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
    let mut needed = 0_u32;
    let mut returned = 0_u32;
    // The first call asks the size, and fails with `ERROR_INSUFFICIENT_BUFFER` by design.
    let _ = EnumPrintersW(
        flags,
        PCWSTR::null(),
        4,
        None,
        &raw mut needed,
        &raw mut returned,
    );
    if needed == 0 {
        return Ok(Vec::new());
    }
    let mut buffer = aligned(needed);
    let bytes = std::slice::from_raw_parts_mut(
        buffer.as_mut_ptr().cast::<u8>(),
        usize::try_from(needed).unwrap_or(0),
    );
    EnumPrintersW(
        flags,
        PCWSTR::null(),
        4,
        Some(bytes),
        &raw mut needed,
        &raw mut returned,
    )
    .map_err(failed("EnumPrintersW"))?;
    let records = std::slice::from_raw_parts(
        buffer.as_ptr().cast::<PRINTER_INFO_4W>(),
        usize::try_from(returned).unwrap_or(0),
    );
    records
        .iter()
        .map(|record| text(record.pPrinterName, "EnumPrintersW"))
        .collect()
}

/// A string Windows wrote, read up to its terminator.
unsafe fn text(wide: PWSTR, call: &'static str) -> Result<String, Error> {
    if wide.is_null() {
        return Ok(String::new());
    }
    // `FromUtf16Error` holds nothing the sentence does not say.
    wide.to_string()
        .map_err(|_| refused(call, "a name that is not UTF-16"))
}

/// [`default_printer_name`]'s safe face.
pub(crate) fn default_printer() -> Result<Option<String>, Error> {
    // SAFETY: `default_printer_name` gives `GetDefaultPrinterW` a buffer of the length in
    // characters its first call asked for, and the call writes a terminated name into it.
    unsafe { default_printer_name() }
}

/// `GetDefaultPrinterW`; `None` where the first call reports no length, which is no default.
unsafe fn default_printer_name() -> Result<Option<String>, Error> {
    let mut needed = 0_u32;
    // The first call asks the length; with no default printer set it reports none.
    let _ = GetDefaultPrinterW(None, &raw mut needed);
    if needed == 0 {
        return Ok(None);
    }
    let mut buffer = vec![0_u16; usize::try_from(needed).unwrap_or(0)];
    if !GetDefaultPrinterW(Some(PWSTR(buffer.as_mut_ptr())), &raw mut needed).as_bool() {
        return Err(last_error("GetDefaultPrinterW"));
    }
    text(PWSTR(buffer.as_mut_ptr()), "GetDefaultPrinterW").map(Some)
}

/// [`read_queue`]'s safe face.
pub(crate) fn queue_defaults(printer: &str) -> Result<QueueDefaults, Error> {
    // SAFETY: `read_queue` closes the handle it opened on every path after the open succeeded,
    // gives `DocumentPropertiesW`, `GetPrinterW`, `GetPrinterDriverW` and `DeviceCapabilitiesW`
    // buffers of the sizes their first calls reported, aligned for the records written into them,
    // and reads those records only after the second call reports success.
    unsafe { read_queue(printer) }
}

/// `OpenPrinterW`, then the queue's `DEVMODE`, its port's resolutions and its driver's
/// attributes, then `ClosePrinter`.
unsafe fn read_queue(printer: &str) -> Result<QueueDefaults, Error> {
    let name = HSTRING::from(printer);
    let mut handle = PRINTER_HANDLE::default();
    OpenPrinterW(&name, &raw mut handle, None).map_err(failed("OpenPrinterW"))?;
    let read = queue_devmode(handle, &name).map(|buffer| {
        let devmode = buffer.as_ptr().cast::<DEVMODEW>();
        let resolutions = match printer_names(handle) {
            Ok((_, port)) => resolutions(&name, &port, devmode),
            Err(_) => Vec::new(),
        };
        QueueDefaults {
            devmode: mirror(&*devmode),
            resolutions,
            xps_driver: xps_driver(handle),
        }
    });
    // A queue already read is not unread by a handle that will not close, so the close is
    // reported only where nothing else was.
    let closed = ClosePrinter(handle).map_err(failed("ClosePrinter"));
    let defaults = read?;
    closed?;
    Ok(defaults)
}

/// The queue's own `DEVMODE`, whole, by `DocumentPropertiesW`'s two calls: a buffer aligned for a
/// `DEVMODEW` and at least as large as one.
unsafe fn queue_devmode(handle: PRINTER_HANDLE, name: &HSTRING) -> Result<Vec<u64>, Error> {
    let size = DocumentPropertiesW(None, handle, name, None, None, 0);
    let Ok(size) = u32::try_from(size) else {
        return Err(last_error("DocumentPropertiesW"));
    };
    let floor = u32::try_from(size_of::<DEVMODEW>()).unwrap_or(u32::MAX);
    let mut buffer = aligned(size.max(floor));
    let devmode = buffer.as_mut_ptr().cast::<DEVMODEW>();
    if DocumentPropertiesW(None, handle, name, Some(devmode), None, DM_OUT_BUFFER.0) != IDOK {
        return Err(last_error("DocumentPropertiesW"));
    }
    Ok(buffer)
}

/// A `DEVMODEW`'s members [`Devmode`] mirrors.
unsafe fn mirror(devmode: &DEVMODEW) -> Devmode {
    let printer = devmode.Anonymous1.Anonymous1;
    Devmode {
        fields: devmode.dmFields.0,
        orientation: printer.dmOrientation,
        paper: printer.dmPaperSize,
        copies: printer.dmCopies,
        print_quality: printer.dmPrintQuality,
        y_resolution: devmode.dmYResolution,
        duplex: devmode.dmDuplex.0,
        collate: devmode.dmCollate.0,
    }
}

/// [`Devmode`]'s members written back into a `DEVMODEW`, every other member left as it was.
unsafe fn write_mirror(devmode: &mut DEVMODEW, from: Devmode) {
    devmode.dmFields.0 = from.fields;
    devmode.Anonymous1.Anonymous1.dmOrientation = from.orientation;
    devmode.Anonymous1.Anonymous1.dmPaperSize = from.paper;
    devmode.Anonymous1.Anonymous1.dmCopies = from.copies;
    devmode.Anonymous1.Anonymous1.dmPrintQuality = from.print_quality;
    devmode.dmYResolution = from.y_resolution;
    devmode.dmDuplex.0 = from.duplex;
    devmode.dmCollate.0 = from.collate;
}

/// The bytes a `DEVMODEW` in `buffer` occupies: `dmSize` and `dmDriverExtra`, held to the buffer.
unsafe fn devmode_bytes(buffer: &[u64]) -> &[u8] {
    let devmode = &*buffer.as_ptr().cast::<DEVMODEW>();
    let whole = usize::from(devmode.dmSize).saturating_add(usize::from(devmode.dmDriverExtra));
    let held = buffer.len().saturating_mul(8);
    std::slice::from_raw_parts(buffer.as_ptr().cast::<u8>(), whole.min(held))
}

/// A `DEVMODE` handed to this module as bytes, for `call`: one whole one ([`crate::devmode::whole`])
/// in a buffer aligned for the record, since the calls that take it are told no length.
unsafe fn received_devmode(bytes: &[u8], call: &'static str) -> Result<Vec<u64>, Error> {
    crate::devmode::whole(bytes).map_err(|error| refused(call, error.to_string()))?;
    let length = u32::try_from(bytes.len()).map_err(|_| refused(call, "a DEVMODE past 4 GiB"))?;
    let mut buffer = aligned(length);
    std::ptr::copy_nonoverlapping(
        bytes.as_ptr(),
        buffer.as_mut_ptr().cast::<u8>(),
        bytes.len(),
    );
    Ok(buffer)
}

/// The queue's driver and port names (`GetPrinterW`, level 2).
unsafe fn printer_names(handle: PRINTER_HANDLE) -> Result<(String, String), Error> {
    let mut needed = 0_u32;
    // The first call asks the size, and fails by design.
    let _ = GetPrinterW(handle, 2, None, &raw mut needed);
    if needed == 0 {
        return Err(last_error("GetPrinterW"));
    }
    let mut buffer = aligned(needed);
    let bytes = std::slice::from_raw_parts_mut(
        buffer.as_mut_ptr().cast::<u8>(),
        usize::try_from(needed).unwrap_or(0),
    );
    GetPrinterW(handle, 2, Some(bytes), &raw mut needed).map_err(failed("GetPrinterW"))?;
    let info = &*buffer.as_ptr().cast::<PRINTER_INFO_2W>();
    Ok((
        text(info.pDriverName, "GetPrinterW")?,
        text(info.pPortName, "GetPrinterW")?,
    ))
}

/// `DeviceCapabilitiesW`' `DC_ENUMRESOLUTIONS` under `devmode`: each resolution the driver lists,
/// `(x, y)` in dots per inch; empty where it lists none or the call fails.
unsafe fn resolutions(printer: &HSTRING, port: &str, devmode: *const DEVMODEW) -> Vec<(i32, i32)> {
    let port = HSTRING::from(port);
    let count = DeviceCapabilitiesW(printer, &port, DC_ENUMRESOLUTIONS, None, Some(devmode));
    let Ok(count) = usize::try_from(count) else {
        return Vec::new();
    };
    if count == 0 {
        return Vec::new();
    }
    // Two `LONG`s for each resolution.
    let mut pairs = vec![0_i32; count.saturating_mul(2)];
    let written = DeviceCapabilitiesW(
        printer,
        &port,
        DC_ENUMRESOLUTIONS,
        Some(PWSTR(pairs.as_mut_ptr().cast())),
        Some(devmode),
    );
    let Ok(written) = usize::try_from(written) else {
        return Vec::new();
    };
    pairs
        .as_chunks::<2>()
        .0
        .iter()
        .take(written.min(count))
        .map(|&[x, y]| (x, y))
        .collect()
}

/// Whether the queue's driver is XPS-based (`GetPrinterDriverW` level 8's
/// `PRINTER_DRIVER_XPS`); `None` where its information cannot be read.
unsafe fn xps_driver(handle: PRINTER_HANDLE) -> Option<bool> {
    let mut needed = 0_u32;
    // The first call asks the size, and fails by design.
    let _ = GetPrinterDriverW(handle, PCWSTR::null(), 8, None, &raw mut needed);
    if needed == 0 {
        return None;
    }
    let mut buffer = aligned(needed);
    let bytes = std::slice::from_raw_parts_mut(
        buffer.as_mut_ptr().cast::<u8>(),
        usize::try_from(needed).unwrap_or(0),
    );
    if !GetPrinterDriverW(handle, PCWSTR::null(), 8, Some(bytes), &raw mut needed).as_bool() {
        return None;
    }
    let driver = &*buffer.as_ptr().cast::<DRIVER_INFO_8W>();
    Some(driver.dwPrinterDriverAttributes & PRINTER_DRIVER_XPS != 0)
}

/// `work` on a thread of its own, joined: it enters the apartment it needs there, so that a caller's
/// thread is never asked to change its own, nor refused with `RPC_E_CHANGED_MODE` for being in
/// another. A thread the system does not give, and one that panicked, are `call`'s typed error: the
/// host's process is not this library's to end.
pub(super) fn on_own_thread<T: Send>(
    call: &'static str,
    work: impl FnOnce() -> Result<T, Error> + Send,
) -> Result<T, Error> {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .spawn_scoped(scope, work)
            .map_err(|error| refused(call, format!("no thread for it: {error}")))?
            .join()
            .unwrap_or_else(|_| Err(refused(call, "its thread panicked")))
    })
}

/// [`spool_in_apartment`]'s safe face.
pub(crate) fn spool(job: &Job<'_>) -> Result<Spooled, Error> {
    on_own_thread("StartXpsPrintJob1", || {
        // SAFETY: `spool_in_apartment` leaves the apartment only when its own `CoInitializeEx`
        // succeeded, and only after `spool_package` has returned, so every COM object of the job —
        // the status sink's connection included — is released inside the apartment it was made in;
        // the streams it hands Windows are filled from slices that outlive the calls that read
        // them, and a `DEVMODE` is copied into a buffer aligned for one before it is converted.
        unsafe { spool_in_apartment(job) }
    })
}

/// The queue's `PrintCapabilities` document, as the print ticket provider writes it for the
/// queue's default ticket (ADR 4949).
pub(crate) fn print_capabilities(printer: &str) -> Result<String, Error> {
    on_own_thread("PTGetPrintCapabilities", || {
        // SAFETY: `capabilities_in_apartment` leaves the apartment only when its own
        // `CoInitializeEx` succeeded and after the provider is closed and the stream read, so the
        // stream is released inside the apartment it was made in; the provider handle is closed on
        // every path that opened it, and the stream is read into a buffer whose length is the
        // count `Read` is given.
        unsafe { capabilities_in_apartment(printer) }
    })
}

/// `CoInitializeEx` for the multithreaded apartment, the capabilities, then `CoUninitialize`.
unsafe fn capabilities_in_apartment(printer: &str) -> Result<String, Error> {
    CoInitializeEx(None, COINIT_MULTITHREADED)
        .ok()
        .map_err(failed("CoInitializeEx"))?;
    let read = read_capabilities(printer);
    CoUninitialize();
    read
}

/// `PTGetPrintCapabilities` with no ticket of the job's — the provider then answers for the
/// queue's own default ticket — into a memory stream, read back whole.
unsafe fn read_capabilities(printer: &str) -> Result<String, Error> {
    let stream =
        CreateStreamOnHGlobal(HGLOBAL::default(), true).map_err(failed("CreateStreamOnHGlobal"))?;
    let provider = PTOpenProvider(&HSTRING::from(printer), 1).map_err(failed("PTOpenProvider"))?;
    let written = PTGetPrintCapabilities(provider, None::<&IStream>, &stream, None)
        .map_err(failed("PTGetPrintCapabilities"));
    let closed = PTCloseProvider(provider).map_err(failed("PTCloseProvider"));
    written?;
    closed?;
    stream
        .Seek(0, STREAM_SEEK_SET, None)
        .map_err(failed("IStream::Seek"))?;
    let mut bytes = Vec::new();
    let mut piece = vec![0_u8; 1 << 16];
    loop {
        let mut read = 0_u32;
        let length = u32::try_from(piece.len()).unwrap_or(u32::MAX);
        stream
            .Read(piece.as_mut_ptr().cast(), length, Some(&raw mut read))
            .ok()
            .map_err(failed("IStream::Read"))?;
        let read = usize::try_from(read).unwrap_or(usize::MAX).min(piece.len());
        if read == 0 {
            break;
        }
        bytes.extend_from_slice(piece.get(..read).unwrap_or_default());
    }
    String::from_utf8(bytes).map_err(|error| {
        refused(
            "PTGetPrintCapabilities",
            format!("a document that is not UTF-8: {}", error.utf8_error()),
        )
    })
}

/// `CoInitializeEx` for the multithreaded apartment, the job, then `CoUninitialize`.
unsafe fn spool_in_apartment(job: &Job<'_>) -> Result<Spooled, Error> {
    CoInitializeEx(None, COINIT_MULTITHREADED)
        .ok()
        .map_err(failed("CoInitializeEx"))?;
    let spooled = spool_package(job);
    CoUninitialize();
    spooled
}

/// The job itself: the package into the object model, a print job's package writer, every page,
/// and, under `--wait`, the job followed until it ends or the ceiling passes.
unsafe fn spool_package(job: &Job<'_>) -> Result<Spooled, Error> {
    let objects: IXpsOMObjectFactory1 =
        CoCreateInstance(&XpsOMObjectFactory, None, CLSCTX_INPROC_SERVER)
            .map_err(failed("CoCreateInstance(XpsOMObjectFactory)"))?;
    let package = objects
        .CreatePackageFromStream1(&stream_of(job.package)?, false)
        .map_err(failed("IXpsOMObjectFactory1::CreatePackageFromStream1"))?;
    let targets: IPrintDocumentPackageTargetFactory = CoCreateInstance(
        &PrintDocumentPackageTargetFactory,
        None,
        CLSCTX_INPROC_SERVER,
    )
    .map_err(failed(
        "CoCreateInstance(PrintDocumentPackageTargetFactory)",
    ))?;
    let target = targets
        .CreateDocumentPackageTargetForPrintJob(
            &HSTRING::from(job.printer),
            &HSTRING::from(job.name),
            None::<&IStream>,
            &ticket_stream(job)?,
        )
        .map_err(failed(
            "IPrintDocumentPackageTargetFactory::CreateDocumentPackageTargetForPrintJob",
        ))?;
    // The sink is connected before the first page so that the job's number, which the first
    // status report carries, is not missed.
    let seen = Arc::new(Mutex::new(status::Seen::default()));
    // The target is already a job on the queue, so one that cannot be watched is cancelled too.
    let watch = match job.wait.map(|_| status::connect(&target, &seen)) {
        Some(Err(error)) => return Err(cancelled(&target, error)),
        Some(Ok(connection)) => Some(connection),
        None => None,
    };
    let written = write_pages(&package, &target);
    let waited = match (written.is_ok(), job.wait) {
        (true, Some(ceiling)) => Some(status::follow(job.printer, &seen, ceiling)),
        _ => None,
    };
    if let Some(connection) = watch {
        status::disconnect(&connection);
    }
    let (pages, kind) = match written {
        Ok(written) => written,
        Err(error) => return Err(cancelled(&target, error)),
    };
    Ok(Spooled {
        pages,
        target: crate::Transport::Package(kind),
        job: status::job_number(&seen),
        waited,
    })
}

/// The job on `target` cancelled after `error` stopped it part way, so that the job and any pages
/// already added do not stand in the queue; where that fails too, the sentence says the job may
/// still be there.
unsafe fn cancelled(target: &IPrintDocumentPackageTarget, error: Error) -> Error {
    match (
        target
            .Cancel()
            .map_err(failed("IPrintDocumentPackageTarget::Cancel")),
        error,
    ) {
        (
            Err(kept),
            Error::Call {
                call,
                code,
                message,
            },
        ) => Error::Call {
            call,
            code,
            message: format!("{message}; the job may still be in the queue, as {kept}"),
        },
        (_, error) => error,
    }
}

/// The ticket a part of the package relates, where it states a setting
/// ([`print_job::xps::ticket_states_a_setting`]); `None` where the part relates none, which the
/// object model answers with "a NULL pointer" and success, or the empty one, which changes
/// nothing: a package writer that interleaves its parts makes a blank one for a page given none.
unsafe fn stated_ticket(
    related: windows::core::Result<IXpsOMPrintTicketResource>,
    call: &'static str,
) -> Result<Option<IXpsOMPrintTicketResource>, Error> {
    let ticket = match related {
        Ok(ticket) => ticket,
        // `windows` answers a null interface as an error whose code is a success.
        Err(error) if error.code().is_ok() => return Ok(None),
        Err(error) => return Err(failed(call)(error)),
    };
    let name = ticket
        .GetPartName()
        .and_then(|part| part.GetPath())
        .map_err(failed("IXpsOMPrintTicketResource::GetPartName"))?;
    Ok(print_job::xps::ticket_states_a_setting(&name.to_string()).then_some(ticket))
}

/// Every fixed page of `package` added to a package writer on `target`, each with the ticket it
/// states — its own paper, the profile it was converted for — then the writer closed. The writer
/// copies pages, not the package, so a ticket not passed here is one the queue never sees (ADR
/// 9670).
unsafe fn write_pages(
    package: &windows::Win32::Storage::Xps::IXpsOMPackage1,
    target: &IPrintDocumentPackageTarget,
) -> Result<(u32, PackageTarget), Error> {
    let kind = target_kind(target)?;
    let identifier = match kind {
        PackageTarget::OpenXps => ID_DOCUMENTPACKAGETARGET_OPENXPS,
        PackageTarget::MsXps => ID_DOCUMENTPACKAGETARGET_MSXPS,
    };
    let xps: IXpsDocumentPackageTarget = target
        .GetPackageTarget(&raw const identifier)
        .map_err(failed("IPrintDocumentPackageTarget::GetPackageTarget"))?;
    let sequence = package
        .GetDocumentSequence()
        .map_err(failed("IXpsOMPackage::GetDocumentSequence"))?;
    let writer = xps
        .GetXpsOMPackageWriter(
            &sequence
                .GetPartName()
                .map_err(failed("IXpsOMDocumentSequence::GetPartName"))?,
            None,
        )
        .map_err(failed("IXpsDocumentPackageTarget::GetXpsOMPackageWriter"))?;
    let documents = sequence
        .GetDocuments()
        .map_err(failed("IXpsOMDocumentSequence::GetDocuments"))?;
    let mut pages = 0_u32;
    for at in 0..documents
        .GetCount()
        .map_err(failed("IXpsOMDocumentCollection::GetCount"))?
    {
        let document = documents
            .GetAt(at)
            .map_err(failed("IXpsOMDocumentCollection::GetAt"))?;
        writer
            .StartNewDocument(
                &document
                    .GetPartName()
                    .map_err(failed("IXpsOMDocument::GetPartName"))?,
                stated_ticket(
                    document.GetPrintTicketResource(),
                    "IXpsOMDocument::GetPrintTicketResource",
                )?
                .as_ref(),
                None,
                None,
                None,
            )
            .map_err(failed("IXpsOMPackageWriter::StartNewDocument"))?;
        let references = document
            .GetPageReferences()
            .map_err(failed("IXpsOMDocument::GetPageReferences"))?;
        for index in 0..references
            .GetCount()
            .map_err(failed("IXpsOMPageReferenceCollection::GetCount"))?
        {
            let reference = references
                .GetAt(index)
                .map_err(failed("IXpsOMPageReferenceCollection::GetAt"))?;
            let ticket = stated_ticket(
                reference.GetPrintTicketResource(),
                "IXpsOMPageReference::GetPrintTicketResource",
            )?;
            let page = reference
                .GetPage()
                .map_err(failed("IXpsOMPageReference::GetPage"))?;
            let size = page
                .GetPageDimensions()
                .map_err(failed("IXpsOMPage::GetPageDimensions"))?;
            writer
                .AddPage(&page, &raw const size, None, None, ticket.as_ref(), None)
                .map_err(failed("IXpsOMPackageWriter::AddPage"))?;
            pages = pages.saturating_add(1);
        }
    }
    writer
        .Close()
        .map_err(failed("IXpsOMPackageWriter::Close"))?;
    Ok((pages, kind))
}

/// The job's ticket as the stream `CreateDocumentPackageTargetForPrintJob` takes: the markup as
/// written, or a dialog's whole `DEVMODE` converted by the print ticket provider at job scope,
/// which takes in the job's, the document's and the page's settings (ADR 4541).
unsafe fn ticket_stream(job: &Job<'_>) -> Result<IStream, Error> {
    match job.ticket {
        JobTicket::Markup(markup) => stream_of(markup.as_bytes()),
        JobTicket::Devmode(bytes) => {
            let buffer = received_devmode(bytes, "PTConvertDevModeToPrintTicket")?;
            // Read whole just above, where a length past 32 bits is refused.
            let length = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
            let stream = CreateStreamOnHGlobal(HGLOBAL::default(), true)
                .map_err(failed("CreateStreamOnHGlobal"))?;
            let provider =
                PTOpenProvider(&HSTRING::from(job.printer), 1).map_err(failed("PTOpenProvider"))?;
            // `prntvpt.dll` has one entry point, and it reads the wide `DEVMODE` every other
            // call in this module writes; the metadata's narrow pointer type is its spelling of
            // the C header's `PDEVMODE`, not a second layout.
            let converted = PTConvertDevModeToPrintTicket(
                provider,
                length,
                buffer.as_ptr().cast::<DEVMODEA>(),
                kPTJobScope,
                &stream,
            )
            .map_err(failed("PTConvertDevModeToPrintTicket"));
            let closed = PTCloseProvider(provider).map_err(failed("PTCloseProvider"));
            converted?;
            closed?;
            stream
                .Seek(0, STREAM_SEEK_SET, None)
                .map_err(failed("IStream::Seek"))?;
            Ok(stream)
        }
    }
}

/// The package format the queue takes: `OpenXPS` where it is offered, which is what `print-job`
/// writes, else Microsoft's XPS, which every Print Document Package target offers.
unsafe fn target_kind(target: &IPrintDocumentPackageTarget) -> Result<PackageTarget, Error> {
    let mut count = 0_u32;
    let mut types: *mut GUID = std::ptr::null_mut();
    target
        .GetPackageTargetTypes(&raw mut count, &raw mut types)
        .map_err(failed("IPrintDocumentPackageTarget::GetPackageTargetTypes"))?;
    let offered = if types.is_null() {
        false
    } else {
        let all = std::slice::from_raw_parts(types, usize::try_from(count).unwrap_or(0));
        let open = all.contains(&ID_DOCUMENTPACKAGETARGET_OPENXPS);
        CoTaskMemFree(Some(types.cast_const().cast()));
        open
    };
    Ok(if offered {
        PackageTarget::OpenXps
    } else {
        PackageTarget::MsXps
    })
}

/// A memory stream holding `bytes`, its seek pointer at the start, as the Print Document Package
/// API asks of a stream it is handed.
unsafe fn stream_of(bytes: &[u8]) -> Result<IStream, Error> {
    let stream =
        CreateStreamOnHGlobal(HGLOBAL::default(), true).map_err(failed("CreateStreamOnHGlobal"))?;
    // `Write` takes a 32-bit count, so a package past four gigabytes goes in pieces.
    for piece in bytes.chunks(1 << 30) {
        let length = u32::try_from(piece.len()).unwrap_or(u32::MAX);
        let mut written = 0_u32;
        stream
            .Write(piece.as_ptr().cast(), length, Some(&raw mut written))
            .ok()
            .map_err(failed("IStream::Write"))?;
        if written != length {
            return Err(refused(
                "IStream::Write",
                format!("{written} of {length} bytes written"),
            ));
        }
    }
    stream
        .Seek(0, STREAM_SEEK_SET, None)
        .map_err(failed("IStream::Seek"))?;
    Ok(stream)
}

/// The driver's own validation of a `DEVMODE` this module changed: `DocumentPropertiesW` with
/// `DM_IN_BUFFER | DM_OUT_BUFFER` over the same buffer, which merges what was asked with what the
/// driver supports.
unsafe fn validate_devmode(
    handle: PRINTER_HANDLE,
    name: &HSTRING,
    buffer: &mut [u64],
) -> Result<(), Error> {
    let devmode = buffer.as_mut_ptr().cast::<DEVMODEW>();
    if DocumentPropertiesW(
        None,
        handle,
        name,
        Some(devmode),
        Some(devmode.cast_const()),
        (DM_IN_BUFFER | DM_OUT_BUFFER).0,
    ) != IDOK
    {
        return Err(last_error("DocumentPropertiesW"));
    }
    Ok(())
}
