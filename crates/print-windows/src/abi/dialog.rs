//! `--choose`'s calls: the system's print dialog, `PrintDlgExW`, owned by one top-level window
//! that is never shown (RFC 0017 section 4.3, ADR 4541). What the dialog is given and what its
//! answer means is [`crate::dialog`]'s.

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::Graphics::Gdi::{DEVMODEA, DEVMODEW};
use windows::Win32::Graphics::Printing::PrintTicket::{
    PTCloseProvider, PTConvertPrintTicketToDevMode, PTOpenProvider, PTReleaseMemory, kPTJobScope,
    kUserDefaultDevmode,
};
use windows::Win32::Graphics::Printing::{
    ClosePrinter, DocumentPropertiesW, OpenPrinterW, PRINTER_HANDLE,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::Win32::System::StationsAndDesktops::{
    GetProcessWindowStation, GetUserObjectInformationW, UOI_FLAGS, USEROBJECTFLAGS,
};
use windows::Win32::UI::Controls::Dialogs::{
    PD_HIDEPRINTTOFILE, PD_NOCURRENTPAGE, PD_NOSELECTION, PD_PAGENUMS, PD_RESULT_PRINT,
    PD_USEDEVMODECOPIESANDCOLLATE, PRINTDLGEXW, PRINTPAGERANGE, PrintDlgExW, START_PAGE_GENERAL,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_OVERLAPPED, WSF_VISIBLE,
};
use windows::core::{HSTRING, w};

use super::{
    aligned, devmode_bytes, failed, last_error, mirror, printer_names, queue_devmode, refused,
    resolutions, stream_of, validate_devmode, write_mirror,
};
use crate::Error;
use crate::dialog::{Answer, Choice, MAX_RANGES, Request, devnames, devnames_entry};

/// [`dialog_in_apartment`]'s safe face. The dialog runs on a thread of its own, which enters a
/// single-threaded apartment as a window's thread must, so the caller's thread — the one a job is
/// spooled from in the multithreaded apartment — is never asked to change its own.
pub(crate) fn choose(request: &Request) -> Result<Answer, Error> {
    let request = request.clone();
    std::thread::spawn(move || {
        // SAFETY: `dialog_in_apartment` leaves the apartment only when its own `CoInitializeEx`
        // succeeded; it frees every global block and destroys the window it made on every path,
        // gives `PrintDlgExW` a structure of its own size whose range buffer outlives the call,
        // and reads the blocks the dialog returns only within the sizes `GlobalSize` reports.
        unsafe { dialog_in_apartment(&request) }
    })
    .join()
    .unwrap_or_else(|_| Err(refused("PrintDlgExW", "the dialog's thread stopped")))
}

/// `CoInitializeEx` for a single-threaded apartment, the dialog, then `CoUninitialize` — once the
/// process's window station is one a person can see.
unsafe fn dialog_in_apartment(request: &Request) -> Result<Answer, Error> {
    if !visible_station()? {
        return Err(refused(
            "PrintDlgExW",
            "this process's window station is not visible, so no one could answer the dialog: \
             --choose needs an interactive desktop",
        ));
    }
    CoInitializeEx(None, COINIT_APARTMENTTHREADED)
        .ok()
        .map_err(failed("CoInitializeEx"))?;
    let answer = seeded_dialog(request);
    CoUninitialize();
    answer
}

/// Whether the process's window station has `WSF_VISIBLE`, the flag for a station with display
/// surfaces a person can see, which a service's has not. A dialog opened on an invisible one waits for an
/// answer no one can give, so `--choose` refuses there instead (ADR 4541).
unsafe fn visible_station() -> Result<bool, Error> {
    let station = GetProcessWindowStation().map_err(failed("GetProcessWindowStation"))?;
    let mut flags = USEROBJECTFLAGS::default();
    GetUserObjectInformationW(
        HANDLE(station.0),
        UOI_FLAGS,
        Some((&raw mut flags).cast()),
        u32::try_from(size_of::<USEROBJECTFLAGS>()).unwrap_or(0),
        None,
    )
    .map_err(failed("GetUserObjectInformationW"))?;
    Ok(flags.dwFlags & u32::try_from(WSF_VISIBLE).unwrap_or(0) != 0)
}

/// The printer's own `DEVMODE` with the request's seed written over it and validated by its
/// driver, and its `DEVNAMES`, each in a movable global block as `PRINTDLGEXW` asks; then the
/// dialog over them.
unsafe fn seeded_dialog(request: &Request) -> Result<Answer, Error> {
    let name = HSTRING::from(request.printer.as_str());
    let mut handle = PRINTER_HANDLE::default();
    OpenPrinterW(&name, &raw mut handle, None).map_err(failed("OpenPrinterW"))?;
    let read = seeded_devmode(handle, &name, request).and_then(|devmode| {
        let (driver, port) = printer_names(handle)?;
        Ok((devmode, driver, port))
    });
    let closed = ClosePrinter(handle).map_err(failed("ClosePrinter"));
    let (devmode, driver, port) = read?;
    closed?;
    let names = devnames(&driver, &request.printer, &port)
        .ok_or_else(|| refused("PrintDlgExW", "the printer's names pass a DEVNAMES block"))?;
    let devmode_block = global_copy(devmode_bytes(&devmode))?;
    let names_bytes =
        std::slice::from_raw_parts(names.as_ptr().cast::<u8>(), names.len().saturating_mul(2));
    let names_block = match global_copy(names_bytes) {
        Ok(block) => block,
        Err(error) => {
            let _ = GlobalFree(Some(devmode_block));
            return Err(error);
        }
    };
    owned_dialog(request, devmode_block, names_block)
}

/// The printer's `DEVMODE` with the seed written over it, validated by the driver. Where the
/// request names a tray, the `DEVMODE` is the driver's own conversion of a ticket stating it
/// (ADR 4974), so the bin's number is the driver's and never this tree's.
unsafe fn seeded_devmode(
    handle: PRINTER_HANDLE,
    name: &HSTRING,
    request: &Request,
) -> Result<Vec<u64>, Error> {
    let mut buffer = match &request.tray_ticket {
        Some(markup) => ticket_devmode(handle, name, markup)?,
        None => queue_devmode(handle, name)?,
    };
    let devmode = &mut *buffer.as_mut_ptr().cast::<DEVMODEW>();
    let mut fields = mirror(devmode);
    fields.seed(&request.seed);
    write_mirror(devmode, fields);
    validate_devmode(handle, name, &mut buffer)?;
    Ok(buffer)
}

/// `PTConvertPrintTicketToDevMode` of `markup` at job scope over the user's default `DEVMODE` —
/// the one the dialog opens on where no tray is asked — in a buffer aligned for a `DEVMODEW` and at
/// least as large as the driver's own, which [`validate_devmode`] then writes into whole.
pub(super) unsafe fn ticket_devmode(
    handle: PRINTER_HANDLE,
    name: &HSTRING,
    markup: &str,
) -> Result<Vec<u64>, Error> {
    let size = DocumentPropertiesW(None, handle, name, None, None, 0);
    let Ok(size) = u32::try_from(size) else {
        return Err(last_error("DocumentPropertiesW"));
    };
    let ticket = stream_of(markup.as_bytes())?;
    let provider = PTOpenProvider(name, 1).map_err(failed("PTOpenProvider"))?;
    let mut length = 0_u32;
    let mut converted: *mut DEVMODEA = std::ptr::null_mut();
    // `prntvpt.dll` writes the wide `DEVMODE`; the metadata's narrow pointer type is its spelling
    // of the C header's `PDEVMODE`, as in the conversion the other way.
    let made = PTConvertPrintTicketToDevMode(
        provider,
        &ticket,
        kUserDefaultDevmode,
        kPTJobScope,
        &raw mut length,
        &raw mut converted,
        None,
    )
    .map_err(failed("PTConvertPrintTicketToDevMode"));
    let closed = PTCloseProvider(provider).map_err(failed("PTCloseProvider"));
    let bytes = usize::try_from(length).unwrap_or(0);
    let copied = made.and_then(|()| {
        if converted.is_null() || bytes < size_of::<DEVMODEW>() {
            return Err(refused(
                "PTConvertPrintTicketToDevMode",
                "the driver answered with no DEVMODE, or one shorter than a DEVMODEW",
            ));
        }
        let floor = u32::try_from(size_of::<DEVMODEW>()).unwrap_or(u32::MAX);
        let mut buffer = aligned(size.max(length).max(floor));
        std::ptr::copy_nonoverlapping(
            converted.cast::<u8>().cast_const(),
            buffer.as_mut_ptr().cast::<u8>(),
            bytes,
        );
        Ok(buffer)
    });
    if !converted.is_null() {
        let _ = PTReleaseMemory(converted.cast_const().cast());
    }
    closed?;
    copied
}

/// A movable global block holding `bytes`, which `PRINTDLGEXW`'s `hDevMode` and `hDevNames` must
/// be.
unsafe fn global_copy(bytes: &[u8]) -> Result<HGLOBAL, Error> {
    let block = GlobalAlloc(GMEM_MOVEABLE, bytes.len()).map_err(failed("GlobalAlloc"))?;
    let at = GlobalLock(block);
    if at.is_null() {
        let error = last_error("GlobalLock");
        let _ = GlobalFree(Some(block));
        return Err(error);
    }
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), at.cast::<u8>(), bytes.len());
    // `GlobalUnlock` reports the block's last unlock as an error with no error set; the block is
    // unlocked either way.
    let _ = GlobalUnlock(block);
    Ok(block)
}

/// The bytes of a global block the dialog returned, copied out; empty for a null block.
unsafe fn global_bytes(block: HGLOBAL) -> Vec<u8> {
    if block.is_invalid() {
        return Vec::new();
    }
    let size = GlobalSize(block);
    let at = GlobalLock(block);
    if at.is_null() {
        return Vec::new();
    }
    let bytes = std::slice::from_raw_parts(at.cast::<u8>(), size).to_vec();
    let _ = GlobalUnlock(block);
    bytes
}

/// The window that owns the dialog — "This member must be a valid window handle; it cannot be
/// NULL" — made, never shown, and destroyed after the dialog whatever it answered; then the two
/// blocks freed.
unsafe fn owned_dialog(
    request: &Request,
    devmode: HGLOBAL,
    names: HGLOBAL,
) -> Result<Answer, Error> {
    let window = CreateWindowExW(
        WINDOW_EX_STYLE(0),
        w!("STATIC"),
        w!("quorra-print"),
        WS_OVERLAPPED,
        0,
        0,
        0,
        0,
        None,
        None,
        None,
        None,
    );
    let (answer, devmode, names) = match window {
        Ok(window) => {
            let shown = run_dialog(request, window, devmode, names);
            let _ = DestroyWindow(window);
            shown
        }
        Err(error) => (Err(failed("CreateWindowExW")(error)), devmode, names),
    };
    for block in [devmode, names] {
        if !block.is_invalid() {
            let _ = GlobalFree(Some(block));
        }
    }
    answer
}

/// `PrintDlgExW` itself. Returns the answer with the blocks the structure holds afterwards, which
/// are the ones to free whatever the answer: the dialog may replace those it was given.
unsafe fn run_dialog(
    request: &Request,
    window: HWND,
    devmode: HGLOBAL,
    names: HGLOBAL,
) -> (Result<Answer, Error>, HGLOBAL, HGLOBAL) {
    let mut ranges = [PRINTPAGERANGE::default(); MAX_RANGES];
    for (slot, &(first, last)) in ranges.iter_mut().zip(&request.ranges) {
        *slot = PRINTPAGERANGE {
            nFromPage: first,
            nToPage: last,
        };
    }
    let offered = request.ranges.len().min(MAX_RANGES);
    let mut flags =
        PD_USEDEVMODECOPIESANDCOLLATE | PD_NOSELECTION | PD_NOCURRENTPAGE | PD_HIDEPRINTTOFILE;
    if offered > 0 {
        flags |= PD_PAGENUMS;
    }
    let mut dialog = PRINTDLGEXW {
        lStructSize: u32::try_from(size_of::<PRINTDLGEXW>()).unwrap_or(u32::MAX),
        hwndOwner: window,
        hDevMode: devmode,
        hDevNames: names,
        Flags: flags,
        nPageRanges: u32::try_from(offered).unwrap_or(0),
        nMaxPageRanges: u32::try_from(MAX_RANGES).unwrap_or(0),
        lpPageRanges: ranges.as_mut_ptr(),
        nMinPage: 1,
        nMaxPage: request.pages.max(1),
        nCopies: 1,
        nStartPage: START_PAGE_GENERAL,
        ..PRINTDLGEXW::default()
    };
    let shown = PrintDlgExW(&raw mut dialog).map_err(failed("PrintDlgExW"));
    let answer = shown.and_then(|()| {
        if dialog.dwResultAction == PD_RESULT_PRINT {
            read_answer(&dialog, &ranges).map(Answer::Print)
        } else {
            Ok(Answer::Cancelled)
        }
    });
    (answer, dialog.hDevMode, dialog.hDevNames)
}

/// The reader's choice under Print: the printer `DEVNAMES` names, the whole `DEVMODE`, the ranges
/// where Pages was chosen, and the driver's resolutions under that `DEVMODE`.
unsafe fn read_answer(dialog: &PRINTDLGEXW, ranges: &[PRINTPAGERANGE]) -> Result<Choice, Error> {
    let chosen = global_bytes(dialog.hDevMode);
    let names = global_bytes(dialog.hDevNames);
    let units: Vec<u16> = names
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();
    let printer = devnames_entry(&units, 1)
        .ok_or_else(|| refused("PrintDlgExW", "the DEVNAMES it returned names no printer"))?;
    let port = devnames_entry(&units, 2).unwrap_or_default();
    if chosen.len() < size_of::<DEVMODEW>() {
        return Err(refused(
            "PrintDlgExW",
            "the DEVMODE it returned is shorter than a DEVMODEW",
        ));
    }
    // An aligned copy to read the record from, and to ask the driver's resolutions under.
    let mut aligned = aligned(u32::try_from(chosen.len()).unwrap_or(u32::MAX));
    std::ptr::copy_nonoverlapping(
        chosen.as_ptr(),
        aligned.as_mut_ptr().cast::<u8>(),
        chosen.len(),
    );
    let record = aligned.as_ptr().cast::<DEVMODEW>();
    let fields = mirror(&*record);
    let whole = devmode_bytes(&aligned).to_vec();
    crate::devmode::whole(&whole).map_err(|error| refused("PrintDlgExW", error.to_string()))?;
    let picked = dialog.Flags.contains(PD_PAGENUMS).then(|| {
        let count = usize::try_from(dialog.nPageRanges)
            .unwrap_or(0)
            .min(MAX_RANGES);
        ranges
            .iter()
            .take(count)
            .map(|range| (range.nFromPage, range.nToPage))
            .collect::<Vec<_>>()
    });
    let listed = resolutions(&HSTRING::from(printer.as_str()), &port, record);
    Ok(Choice {
        printer,
        devmode: whole,
        fields,
        ranges: picked,
        resolutions: listed,
    })
}
