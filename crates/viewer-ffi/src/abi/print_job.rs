//! `quorra_print_*`: one document's print job, driven from C (RFC 0017 section 4.1, ADR 4586).
//!
//! The pointer contract and the one `unsafe` position are stated in [`super`] (ADR 2272). The job
//! is `print_windows::job::PrintJob`, the library `quorra-print` is a shell over; every entry point
//! here turns pointers into its arguments and writes its answer back, and RFC 0017 section 4.2's
//! exit status comes back through `exit_status`, the number the command line would have exited
//! with. ADR 0247's shape holds: one function per setting, an owned job handle, the losses as an
//! owned batch, no callback, and progress read by polling.

use core::ffi::{c_char, c_int};
use core::num::{NonZeroU32, NonZeroU64};
use std::time::Duration;

use print_windows::job::{Output, PrintJob};

use super::layouts::{QUORRA_DUPLEX_INHERIT, QUORRA_RESTRICT_INHERIT};
use super::shared::{caller_array, copy_file_out, copy_out, owned_text};
use crate::printing::{PrintLosses, duplex, level, stage_code};
use crate::status::Status;

/// Writes a step's exit status through `exit_status`; the step's own `Result` is in the job, which
/// the status and the report read.
fn answered(job: &PrintJob, exit_status: &mut i32) -> c_int {
    *exit_status = job.status().code();
    Status::Ok.code()
}

/// Opens a document from bytes the caller owns as one print job, whose queue job is named `name`
/// (the file's name, say), with `password` where the reader gave one (§7.6.4.1).
///
/// The bytes are copied. A document that does not open is still a job, stopped with exit status
/// 3: `quorra_print_job_report` says why, as for every other job. Free the job with
/// `quorra_print_job_free`.
///
/// # Safety
///
/// See the module documentation. `bytes` is readable for `len`; `name` is NUL-terminated UTF-8;
/// `password` is null or NUL-terminated UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_open(
    bytes: *const u8,
    len: usize,
    name: *const c_char,
    password: *const c_char,
    job: *mut *mut PrintJob,
) -> c_int {
    let Some(job) = job.as_mut() else {
        return Status::NullArgument.code();
    };
    if name.is_null() {
        return Status::NullArgument.code();
    }
    let (Ok(Some(name)), Ok(password)) = (owned_text(name), owned_text(password)) else {
        return Status::NotUtf8.code();
    };
    let file = match caller_array(bytes, len) {
        Ok(file) => file,
        Err(status) => return status.code(),
    };
    let password = password.map(viewer_core::Secret::from);
    *job = Box::into_raw(Box::new(crate::printing::open_as_default(
        &name,
        file,
        password.as_ref(),
    )));
    Status::Ok.code()
}

/// `quorra_print_job_open` with the place the document is read named (ADR 5254): `worker`, a path
/// to `quorra-print-worker`, holds the job in that program, confined as `quorra-print` confines its
/// own; a null `worker` reads the document in this process, which
/// `quorra_print_job_confinement` then says.
///
/// # Safety
///
/// See the module documentation. As `quorra_print_job_open`; `worker` is null or NUL-terminated
/// UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_open_in(
    bytes: *const u8,
    len: usize,
    name: *const c_char,
    password: *const c_char,
    worker: *const c_char,
    job: *mut *mut PrintJob,
) -> c_int {
    let Some(job) = job.as_mut() else {
        return Status::NullArgument.code();
    };
    if name.is_null() {
        return Status::NullArgument.code();
    }
    let (Ok(Some(name)), Ok(password), Ok(worker)) =
        (owned_text(name), owned_text(password), owned_text(worker))
    else {
        return Status::NotUtf8.code();
    };
    let file = match caller_array(bytes, len) {
        Ok(file) => file,
        Err(status) => return status.code(),
    };
    let password = password.map(viewer_core::Secret::from);
    let opened = match worker {
        Some(worker) => PrintJob::open_confined(
            &name,
            file,
            password.as_ref(),
            Some(std::path::Path::new(&worker)),
        ),
        None => PrintJob::open(&name, file.to_vec(), password.as_ref()),
    };
    *job = Box::into_raw(Box::new(opened));
    Status::Ok.code()
}

/// Where the job's document is read, as UTF-8 with a trailing NUL: the confined worker's line,
/// each layer that holds and each that does not, or the sentence for a document read in this
/// process (RFC 0017 section 4.4's stated loss).
///
/// # Safety
///
/// See the module documentation. `out` is writable for `cap` bytes, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_confinement(
    job: *const PrintJob,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(job) = job.as_ref() else {
        return Status::NullArgument.code();
    };
    copy_out(
        job.confinement()
            .unwrap_or(crate::printing::READ_IN_THIS_PROCESS),
        out,
        cap,
        needed,
    )
}

/// Releases a job. A null pointer is ignored.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_free(job: *mut PrintJob) {
    if !job.is_null() {
        drop(Box::from_raw(job));
    }
}

/// The queue, as Windows names it; null is the default printer.
///
/// # Safety
///
/// See the module documentation. `printer` is null or NUL-terminated UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_set_printer(
    job: *mut PrintJob,
    printer: *const c_char,
) -> c_int {
    let Some(job) = job.as_mut() else {
        return Status::NullArgument.code();
    };
    let Ok(printer) = owned_text(printer) else {
        return Status::NotUtf8.code();
    };
    job.set_printer(printer);
    Status::Ok.code()
}

/// The copies; 0 gives the setting back to the queue (or, under the dialog, to Table 147's
/// `/NumCopies`).
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_set_copies(job: *mut PrintJob, copies: u32) -> c_int {
    let Some(job) = job.as_mut() else {
        return Status::NullArgument.code();
    };
    job.set_copies(NonZeroU32::new(copies));
    Status::Ok.code()
}

/// The sides, a `QUORRA_DUPLEX_*`; [`QUORRA_DUPLEX_INHERIT`] gives the setting back to Table 147's
/// `/Duplex`, else the queue (0 is a side, `QUORRA_DUPLEX_SIMPLEX`, and gives nothing back; ADR
/// 10549). `QUORRA_OUT_OF_RANGE` for another number.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_set_duplex(job: *mut PrintJob, sides: u32) -> c_int {
    let Some(job) = job.as_mut() else {
        return Status::NullArgument.code();
    };
    let stated = if sides == QUORRA_DUPLEX_INHERIT {
        Ok(None)
    } else {
        duplex(sides).map(Some)
    };
    match stated {
        Ok(sides) => {
            job.set_duplex(sides);
            Status::Ok.code()
        }
        Err(status) => status.code(),
    }
}

/// The pages as `quorra-print --pages` reads them (`1-3,7`, one-based and inclusive); null gives
/// the setting back to Table 147's `/PrintPageRange`, else every page. `QUORRA_OUT_OF_RANGE` for
/// text that is not such a list.
///
/// # Safety
///
/// See the module documentation. `pages` is null or NUL-terminated UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_set_pages(
    job: *mut PrintJob,
    pages: *const c_char,
) -> c_int {
    let Some(job) = job.as_mut() else {
        return Status::NullArgument.code();
    };
    match owned_text(pages) {
        Err(()) => Status::NotUtf8.code(),
        Ok(None) => {
            job.set_pages(None);
            Status::Ok.code()
        }
        Ok(Some(text)) => match print_windows::job::page_ranges(&text) {
            Some(ranges) => {
                job.set_pages(Some(ranges));
                Status::Ok.code()
            }
            None => Status::OutOfRange.code(),
        },
    }
}

/// The paper by the name `quorra-print --paper` takes (`A4`, `Letter`, …, in any case), or `auto`
/// for each page on paper of its own size (`--paper=auto`, §12.2 Table 147's `/PickTrayByPDFSize`,
/// ADR 4870); null gives it back to the queue. A name and `auto` replace each other, as one option
/// does on the command line (ADR 4903). `QUORRA_OUT_OF_RANGE` for a name the job does not know.
///
/// # Safety
///
/// See the module documentation. `paper` is null or NUL-terminated UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_set_paper(
    job: *mut PrintJob,
    paper: *const c_char,
) -> c_int {
    let Some(job) = job.as_mut() else {
        return Status::NullArgument.code();
    };
    let (paper, by_page) = match owned_text(paper) {
        Err(()) => return Status::NotUtf8.code(),
        Ok(None) => (None, false),
        Ok(Some(name)) if name.eq_ignore_ascii_case("auto") => (None, true),
        Ok(Some(name)) => match print_windows::job::paper_named(&name) {
            Some(paper) => (Some(paper), false),
            None => return Status::OutOfRange.code(),
        },
    };
    job.set_paper(paper);
    job.set_paper_by_page(by_page);
    Status::Ok.code()
}

/// How large each page is drawn on its sheet, by the word `quorra-print --scale` takes (`actual`,
/// `shrink` or `fit`, ADR 4869); null gives it back to Table 147's `/PrintScaling`.
/// `QUORRA_OUT_OF_RANGE` for another word.
///
/// # Safety
///
/// See the module documentation. `scale` is null or NUL-terminated UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_set_scale(
    job: *mut PrintJob,
    scale: *const c_char,
) -> c_int {
    let Some(job) = job.as_mut() else {
        return Status::NullArgument.code();
    };
    match owned_text(scale) {
        Err(()) => Status::NotUtf8.code(),
        Ok(None) => {
            job.set_scaling(None);
            Status::Ok.code()
        }
        Ok(Some(word)) => match print_windows::job::scaling_named(&word) {
            Some(scaling) => {
                job.set_scaling(Some(scaling));
                Status::Ok.code()
            }
            None => Status::OutOfRange.code(),
        },
    }
}

/// How many pages go on one sheet, `quorra-print --n-up`'s 1, 2 or 4 (ADR 4869); 0 gives it back
/// to one. `QUORRA_OUT_OF_RANGE` for another number.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_set_n_up(job: *mut PrintJob, pages: u32) -> c_int {
    let Some(job) = job.as_mut() else {
        return Status::NullArgument.code();
    };
    match print_windows::job::pages_per_sheet(pages.max(1)) {
        Some(per_sheet) => {
            job.set_pages_per_sheet(per_sheet);
            Status::Ok.code()
        }
        None => Status::OutOfRange.code(),
    }
}

/// Whether the copies are collated, `collated` or `uncollated` (`quorra-print --collate`, the
/// Print Schema's `JobCollateAllDocuments`, ADR 4870); null gives it back to the queue.
/// `QUORRA_OUT_OF_RANGE` for another word.
///
/// # Safety
///
/// See the module documentation. `collate` is null or NUL-terminated UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_set_collate(
    job: *mut PrintJob,
    collate: *const c_char,
) -> c_int {
    let Some(job) = job.as_mut() else {
        return Status::NullArgument.code();
    };
    let collate = match owned_text(collate) {
        Err(()) => return Status::NotUtf8.code(),
        Ok(None) => None,
        Ok(Some(word)) => match word.as_str() {
            "collated" => Some(true),
            "uncollated" => Some(false),
            _ => return Status::OutOfRange.code(),
        },
    };
    job.set_collate(collate);
    Status::Ok.code()
}

/// The input bin by the word `quorra-print --tray` takes (ADRs 4870, 4949 and 4973): `auto`,
/// `manual`, `cassette`, `tractor` or `sheet-feeder`, the Print Schema's five, or any other word as
/// a tray of the queue's own, by its label or its option's name as `quorra_print_job_trays` lists
/// them. Null gives the bin back to the queue. `auto` chooses each sheet's bin by its page's size,
/// so it sets each page's paper from the page as well.
///
/// A queue's own tray is looked up when the job is prepared, in the queue it goes to: a name the
/// queue does not offer stops the job with exit status 2, naming every bin it does, and a queue
/// whose capabilities cannot be read stops it with 7. `QUORRA_OUT_OF_RANGE` for a blank word, and
/// the setting is unchanged.
///
/// # Safety
///
/// See the module documentation. `tray` is null or NUL-terminated UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_set_tray(
    job: *mut PrintJob,
    tray: *const c_char,
) -> c_int {
    let Some(job) = job.as_mut() else {
        return Status::NullArgument.code();
    };
    match owned_text(tray) {
        Err(()) => Status::NotUtf8.code(),
        Ok(None) => {
            job.set_tray(None);
            Status::Ok.code()
        }
        Ok(Some(word)) => match print_windows::job::tray_asked(&word) {
            Some(asked) => {
                job.set_tray(Some(asked));
                Status::Ok.code()
            }
            None => Status::OutOfRange.code(),
        },
    }
}

/// The trays the job's queue offers — the queue `quorra_print_job_set_printer` names, else the
/// default — as UTF-8 with a trailing NUL, one a line: the tray's label (empty where the queue
/// states none), a tab, its option's name as the queue writes it, a tab, and the Print Schema
/// feature that offers it (ADR 4973). Either of the first two is a name
/// `quorra_print_job_set_tray` takes. The job is not changed.
///
/// `exit_status` is 0 with the list, or RFC 0017 section 4.2's 7 where the queue is not found or
/// its capabilities cannot be read — every system but Windows among them — and the text is then
/// the sentence saying why. It is written with the text, so a call answered
/// `QUORRA_BUFFER_TOO_SMALL` leaves it as it was.
///
/// # Safety
///
/// See the module documentation. `out` is writable for `cap` bytes, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_trays(
    job: *const PrintJob,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
    exit_status: *mut i32,
) -> c_int {
    let (Some(job), Some(exit_status)) = (job.as_ref(), exit_status.as_mut()) else {
        return Status::NullArgument.code();
    };
    let (status, text) = match job.trays() {
        Ok(bins) => (0, tray_lines(&bins)),
        Err(stopped) => (stopped.status.code(), stopped.why),
    };
    let copied = copy_out(&text, out, cap, needed);
    if copied == Status::Ok.code() {
        *exit_status = status;
    }
    copied
}

/// `quorra_print_job_trays`' lines: label, option, feature, tab-separated. A tab or a line break
/// inside a label is written as a space, so that each line keeps its three fields; an option's
/// name is a qualified name, which holds neither.
fn tray_lines(bins: &[print_windows::job::InputBin]) -> String {
    bins.iter()
        .map(|bin| {
            format!(
                "{}\t{}\t{}",
                bin.display_name
                    .as_deref()
                    .unwrap_or_default()
                    .replace(['\t', '\n', '\r'], " "),
                bin.written,
                bin.feature.keyword()
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The resolution fallback regions are drawn at, in dots per inch; 0 gives it back to the
/// printer's own, held to 150–600 (ADR 4545). `QUORRA_OUT_OF_RANGE` outside 36–2400.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_set_dpi(job: *mut PrintJob, dpi: f32) -> c_int {
    let Some(job) = job.as_mut() else {
        return Status::NullArgument.code();
    };
    let dpi = (dpi != 0.0).then_some(dpi);
    match job.set_dpi(dpi) {
        Ok(()) => Status::Ok.code(),
        Err(_) => Status::OutOfRange.code(),
    }
}

/// The reader's level for Table 22's bits 3 and 12 and for the job's losses, a `QUORRA_RESTRICT_*`;
/// `QUORRA_RESTRICT_INHERIT` is no level stated, under which a silent job refuses a loss and an
/// interactive one asks (ADR 4512). `QUORRA_OUT_OF_RANGE` for another number.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_set_restrictions(
    job: *mut PrintJob,
    restriction: u32,
) -> c_int {
    let Some(job) = job.as_mut() else {
        return Status::NullArgument.code();
    };
    match level(restriction, QUORRA_RESTRICT_INHERIT) {
        Ok(level) => {
            job.set_restrictions(level);
            Status::Ok.code()
        }
        Err(status) => status.code(),
    }
}

/// Follow the spooled job in the queue for up to `seconds` (ADR 4543); 0 returns once the spooler
/// holds it.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_set_wait(job: *mut PrintJob, seconds: u32) -> c_int {
    let Some(job) = job.as_mut() else {
        return Status::NullArgument.code();
    };
    job.set_wait((seconds != 0).then(|| Duration::from_secs(u64::from(seconds))));
    Status::Ok.code()
}

/// The spool budget in bytes (RFC 0017 section 3.8, ADR 4709): a package past it is not started,
/// and the job stops at `QUORRA_PRINT_SPOOL_TOO_LARGE` with its figure in the report; 0 gives it
/// back to the default, 512 MB.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_set_max_spool(job: *mut PrintJob, bytes: u64) -> c_int {
    let Some(job) = job.as_mut() else {
        return Status::NullArgument.code();
    };
    job.set_max_spool(NonZeroU64::new(bytes));
    Status::Ok.code()
}

/// Whether a JPEG the document holds is passed to the printer as itself (ADR 4493); nonzero is yes.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_set_jpeg_passthrough(
    job: *mut PrintJob,
    passthrough: bool,
) -> c_int {
    let Some(job) = job.as_mut() else {
        return Status::NullArgument.code();
    };
    job.set_jpeg_passthrough(passthrough);
    Status::Ok.code()
}

/// Whether a solid `ICCBased` colour is sent to the printer as its own components under the
/// document's own profile (ADRs 4618 and 4619); nonzero is yes, and the default is the screen's
/// sRGB.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_set_native_colour(
    job: *mut PrintJob,
    native: bool,
) -> c_int {
    let Some(job) = job.as_mut() else {
        return Status::NullArgument.code();
    };
    job.set_native_colour(native);
    Status::Ok.code()
}

/// Nonzero: a region XPS cannot hold stops the job at `QUORRA_PRINT_REFUSED`, each region named,
/// rather than going as the oracle's raster of it — `quorra-print --no-fallback` (RFC 0017 section
/// 3.8, ADR 4710). Zero, the default, sends the raster and names it.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_set_no_fallback(
    job: *mut PrintJob,
    refuse: bool,
) -> c_int {
    let Some(job) = job.as_mut() else {
        return Status::NullArgument.code();
    };
    job.set_no_fallback(refuse);
    Status::Ok.code()
}

/// Nonzero: every page goes as one raster of the oracle's drawing of it — `quorra-print --raster`
/// (RFC 0017 section 4.2, ADR 4975). It and `quorra_print_job_set_no_fallback` contradict each
/// other, and a job set to both stops at `QUORRA_PRINT_USAGE` when it is prepared, as the
/// executable refuses the two options together (ADR 4997).
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_set_raster(job: *mut PrintJob, raster: bool) -> c_int {
    let Some(job) = job.as_mut() else {
        return Status::NullArgument.code();
    };
    job.set_raster(raster);
    Status::Ok.code()
}

/// The transport, `quorra-print --route`'s word (RFC 0017 section 3.8, ADR 5053): `auto` or `xps`
/// for a native XPS package, `gdi` for the oracle's raster in strips through GDI, which is asked
/// together with `quorra_print_job_set_raster` — a job set to `gdi` alone stops at
/// `QUORRA_PRINT_USAGE` when it is prepared, as the executable refuses `--route gdi` alone. Null
/// gives it back to `auto`. `QUORRA_OUT_OF_RANGE` for another word, `ipp` and `raw` among them:
/// RFC 0017 section 6 builds those in a later phase, and a setter that took them would print by
/// another route than the one asked for (ADR 5082).
///
/// # Safety
///
/// See the module documentation. `route` is null or NUL-terminated UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_set_route(
    job: *mut PrintJob,
    route: *const c_char,
) -> c_int {
    let Some(job) = job.as_mut() else {
        return Status::NullArgument.code();
    };
    match owned_text(route) {
        Err(()) => Status::NotUtf8.code(),
        Ok(None) => {
            job.set_route(print_windows::job::Route::default());
            Status::Ok.code()
        }
        Ok(Some(word)) => match print_windows::job::route_named(&word) {
            Some(route) => {
                job.set_route(route);
                Status::Ok.code()
            }
            None => Status::OutOfRange.code(),
        },
    }
}

/// Nonzero: the caller takes the package (`quorra_print_job_package`) and nothing is spooled —
/// `quorra-print --dry-run`, on every system. Zero, the default, sends it to the queue.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_set_package_only(
    job: *mut PrintJob,
    package_only: bool,
) -> c_int {
    let Some(job) = job.as_mut() else {
        return Status::NullArgument.code();
    };
    job.set_output(if package_only {
        Output::Package
    } else {
        Output::Queue
    });
    Status::Ok.code()
}

/// Nonzero: the caller has a person to put the job's one question to, so `quorra_print_job_prepare`
/// may stop at `QUORRA_PRINT_STAGE_ASKING` rather than refuse (ADRs 4542, 4569).
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_set_interactive(
    job: *mut PrintJob,
    interactive: bool,
) -> c_int {
    let Some(job) = job.as_mut() else {
        return Status::NullArgument.code();
    };
    job.set_interactive(interactive);
    Status::Ok.code()
}

/// The system's print dialog, opened on the job's printer and offered its settings (ADR 4541);
/// its answer is the job's. `exit_status` is 8 where it was cancelled, 7 where it did not open —
/// on every system but Windows — and otherwise the job's status so far.
///
/// # Safety
///
/// See the module documentation. `exit_status` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_choose_printer(
    job: *mut PrintJob,
    exit_status: *mut i32,
) -> c_int {
    let (Some(job), Some(exit_status)) = (job.as_mut(), exit_status.as_mut()) else {
        return Status::NullArgument.code();
    };
    drop(job.choose_printer());
    answered(job, exit_status)
}

/// Prepares the job: the pages read under the print intent, the package written and read back,
/// and the one decision on its losses. `quorra_print_job_progress` then says whether it is ready
/// or asking; `exit_status` is the job's status so far, or its stop's.
///
/// # Safety
///
/// See the module documentation. `exit_status` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_prepare(
    job: *mut PrintJob,
    exit_status: *mut i32,
) -> c_int {
    let (Some(job), Some(exit_status)) = (job.as_mut(), exit_status.as_mut()) else {
        return Status::NullArgument.code();
    };
    drop(job.prepare());
    answered(job, exit_status)
}

/// The reader's answer to the job's question; nonzero is yes. `exit_status` is 1 after a yes, 4
/// or 5 after a no, 2 where no question waits.
///
/// # Safety
///
/// See the module documentation. `exit_status` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_answer(
    job: *mut PrintJob,
    yes: bool,
    exit_status: *mut i32,
) -> c_int {
    let (Some(job), Some(exit_status)) = (job.as_mut(), exit_status.as_mut()) else {
        return Status::NullArgument.code();
    };
    drop(job.answer(yes));
    answered(job, exit_status)
}

/// Sends a ready job to its queue, and follows it there under a wait; a package-only job is
/// handed over without sending anything.
///
/// # Safety
///
/// See the module documentation. `exit_status` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_deliver(
    job: *mut PrintJob,
    exit_status: *mut i32,
) -> c_int {
    let (Some(job), Some(exit_status)) = (job.as_mut(), exit_status.as_mut()) else {
        return Status::NullArgument.code();
    };
    drop(job.deliver());
    answered(job, exit_status)
}

/// Every step not yet taken — prepared, a waiting question put as the system's own `TaskDialog`
/// where the host's manifest names Common-Controls 6 and as a `MessageBoxW` where it does not
/// (ADRs 4542, 4641), delivered — and the exit status `quorra-print` would have exited with.
///
/// # Safety
///
/// See the module documentation. `exit_status` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_run(job: *mut PrintJob, exit_status: *mut i32) -> c_int {
    let (Some(job), Some(exit_status)) = (job.as_mut(), exit_status.as_mut()) else {
        return Status::NullArgument.code();
    };
    *exit_status = job.run().code();
    Status::Ok.code()
}

/// How far the job has got, a `QUORRA_PRINT_STAGE_*`.
///
/// # Safety
///
/// See the module documentation. `stage` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_progress(job: *const PrintJob, stage: *mut u32) -> c_int {
    let (Some(job), Some(stage)) = (job.as_ref(), stage.as_mut()) else {
        return Status::NullArgument.code();
    };
    *stage = stage_code(job.stage());
    Status::Ok.code()
}

/// The job's report, one line per `\n`, as UTF-8 with a trailing NUL: what `quorra-print` prints.
///
/// # Safety
///
/// See the module documentation. `out` is writable for `cap` bytes, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_report(
    job: *const PrintJob,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(job) = job.as_ref() else {
        return Status::NullArgument.code();
    };
    copy_out(&job.report().join("\n"), out, cap, needed)
}

/// The waiting question's one line, as UTF-8 with a trailing NUL; `QUORRA_NO_ANSWER` where the job
/// has put none.
///
/// # Safety
///
/// See the module documentation. `out` is writable for `cap` bytes, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_question(
    job: *const PrintJob,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(job) = job.as_ref() else {
        return Status::NullArgument.code();
    };
    match job.question() {
        Some(question) => copy_out(question.headline(), out, cap, needed),
        None => Status::NoAnswer.code(),
    }
}

/// The waiting question's detail — each restriction, then each loss, one to a line — as UTF-8 with
/// a trailing NUL; `QUORRA_NO_ANSWER` where the job has put none.
///
/// # Safety
///
/// See the module documentation. `out` is writable for `cap` bytes, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_question_detail(
    job: *const PrintJob,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(job) = job.as_ref() else {
        return Status::NullArgument.code();
    };
    match job.question() {
        Some(question) => copy_out(&question.detail(), out, cap, needed),
        None => Status::NoAnswer.code(),
    }
}

/// The prepared package's bytes, the XPS document the queue is (or would be) given — a byte
/// buffer and not a string, in the two-call idiom; `needed` is the exact length.
/// `QUORRA_NO_ANSWER` before the job is prepared, or once it has stopped.
///
/// # Safety
///
/// See the module documentation. `out` is writable for `cap` bytes, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_job_package(
    job: *const PrintJob,
    out: *mut u8,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(job) = job.as_ref() else {
        return Status::NullArgument.code();
    };
    let Some(bytes) = job.package().filter(|_| job.stop().is_none()) else {
        return Status::NoAnswer.code();
    };
    copy_file_out(bytes, out, cap, needed)
}

/// The job's losses and restrictions so far, as an owned batch the caller frees with
/// `quorra_print_losses_free`; it outlives the job.
///
/// # Safety
///
/// See the module documentation. `losses` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_losses(
    job: *const PrintJob,
    losses: *mut *mut PrintLosses,
) -> c_int {
    let (Some(job), Some(losses)) = (job.as_ref(), losses.as_mut()) else {
        return Status::NullArgument.code();
    };
    *losses = Box::into_raw(Box::new(PrintLosses::of(job)));
    Status::Ok.code()
}

/// Releases a batch of losses. A null pointer is ignored.
///
/// # Safety
///
/// See the module documentation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_losses_free(losses: *mut PrintLosses) {
    if !losses.is_null() {
        drop(Box::from_raw(losses));
    }
}

/// How many entries the batch holds.
///
/// # Safety
///
/// See the module documentation. `count` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_losses_count(
    losses: *const PrintLosses,
    count: *mut usize,
) -> c_int {
    let (Some(losses), Some(count)) = (losses.as_ref(), count.as_mut()) else {
        return Status::NullArgument.code();
    };
    *count = losses.count();
    Status::Ok.code()
}

/// An entry's kind, a `QUORRA_PRINT_FINDING_*`.
///
/// # Safety
///
/// See the module documentation. `kind` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_losses_kind(
    losses: *const PrintLosses,
    index: usize,
    kind: *mut u32,
) -> c_int {
    let (Some(losses), Some(kind)) = (losses.as_ref(), kind.as_mut()) else {
        return Status::NullArgument.code();
    };
    match losses.kind(index) {
        Ok(found) => {
            *kind = found as u32;
            Status::Ok.code()
        }
        Err(status) => status.code(),
    }
}

/// A loss's page, zero-based; `QUORRA_WRONG_KIND` for a restriction, which is on no page.
///
/// # Safety
///
/// See the module documentation. `page` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_losses_page(
    losses: *const PrintLosses,
    index: usize,
    page: *mut usize,
) -> c_int {
    let (Some(losses), Some(page)) = (losses.as_ref(), page.as_mut()) else {
        return Status::NullArgument.code();
    };
    match losses.page(index) {
        Ok(found) => {
            *page = found;
            Status::Ok.code()
        }
        Err(status) => status.code(),
    }
}

/// An entry's sentence — the loss with its page and object, or the restriction with its bit — as
/// UTF-8 with a trailing NUL.
///
/// # Safety
///
/// See the module documentation. `out` is writable for `cap` bytes, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quorra_print_losses_sentence(
    losses: *const PrintLosses,
    index: usize,
    out: *mut c_char,
    cap: usize,
    needed: *mut usize,
) -> c_int {
    let Some(losses) = losses.as_ref() else {
        return Status::NullArgument.code();
    };
    match losses.sentence(index) {
        Ok(sentence) => copy_out(sentence, out, cap, needed),
        Err(status) => status.code(),
    }
}
