//! `--confined` (RFC 0017 section 4.4's phase 4, ADR 5077): each document read in a worker,
//! `quorra-print-worker` beside this program ([`WORKER_PROGRAM`], ADR 5157) — the broker's half
//! and the worker's half of one job, so the job the worker runs is [`crate::run::run`], the one
//! this program runs in-process.
//!
//! The broker reads the file and the password, starts the worker suspended with win32k refused,
//! holds it in a job object before it runs, and answers its calls into Windows' print system with
//! its own; the worker reads the document from its standard input and reports on its standard
//! output. The dry run's file is written by the broker, from the package the worker sent: the
//! worker opens no file.

use std::process::Command;

use std::path::{Path, PathBuf};

use print_windows::confined::{
    APP_CONTAINER, Confined, DOCUMENT_LIMIT, MEMORY_CEILING, Policy, Start, TokenAtStart,
    WORKER_PROGRAM, Win32kAtStart, stepped,
};
use print_windows::job::{DEFAULT_MAX_SPOOL, Status};

use crate::options::Options;
use crate::run::Ran;

/// The confinement line where no worker was started to be confined.
const NOT_STARTED: &str = "no worker was started, so nothing confines the document's reading";

/// A program beside this one, by its name.
fn beside(name: &str) -> Result<PathBuf, String> {
    stepped::beside_this_program(name)
}

/// ADR 5197's check, before anything is created, with this program's other way on.
fn granted(worker: &Path) -> Result<(), String> {
    stepped::granted(worker)
        .map_err(|why| format!("{why}, or --unconfined reads the document in this process"))
}

/// The broker's half: the worker started and held, the job served, its report read.
///
/// # Errors
///
/// The confinement line as far as it is known and why the document was not read, where the worker
/// did not start, was not held, or ended without its report.
pub(crate) fn run(
    path: &str,
    bytes: &[u8],
    options: &Options,
    password: Option<&viewer_core::Secret>,
) -> Result<Ran, (String, String)> {
    if u64::try_from(bytes.len()).map_or(true, |length| length > DOCUMENT_LIMIT) {
        return Err((
            NOT_STARTED.to_owned(),
            format!(
                "the file is {} bytes, past the {DOCUMENT_LIMIT} a confined worker is given",
                bytes.len()
            ),
        ));
    }
    let program = beside(WORKER_PROGRAM).map_err(|why| (NOT_STARTED.to_owned(), why))?;
    granted(&program).map_err(|why| (NOT_STARTED.to_owned(), why))?;
    let worker = Confined::start(
        &mut Command::new(program),
        MEMORY_CEILING,
        Win32kAtStart::Refused,
        TokenAtStart::Restricted,
        Some(APP_CONTAINER),
    )
    .map_err(|error| (NOT_STARTED.to_owned(), error.to_string()))?;
    let confinement = worker.installed().sentence();
    let start = Start {
        path: path.to_owned(),
        name: crate::run::job_name(path),
        // The command line as given, but for the switch that made this process the broker: the
        // worker reads its options with the same parser, and opens none of the files it names.
        arguments: std::env::args()
            .skip(1)
            .filter(|argument| argument != "--confined" && argument != "--unconfined")
            .collect(),
        password: password.map(|password| password.reveal().to_owned()),
        confinement: confinement.clone(),
        steps: false,
    };
    let times = worker.start_times();
    let served = std::time::Instant::now();
    let mut policy = Policy::new(
        (!options.choose).then(|| options.printer.clone()).flatten(),
        options.choose,
        options.choose,
        options.dry_run.is_none(),
        options.max_spool.unwrap_or(DEFAULT_MAX_SPOOL).get(),
    );
    let mut finished = worker
        .serve_with(
            &start,
            bytes,
            &mut print_windows::system::ThisProcess,
            &mut policy,
        )
        .map_err(|error| (confinement.clone(), error.to_string()))?;
    // ADR 5198's measurement, in the report a caller reads with `--report json`.
    let mut worker_times = times.to_json();
    if let Some(object) = worker_times.as_object_mut() {
        object.insert(
            "served_us".to_owned(),
            u64::try_from(served.elapsed().as_micros())
                .unwrap_or(u64::MAX)
                .into(),
        );
    }
    if let Some(object) = finished.report.as_object_mut() {
        object.insert("worker".to_owned(), worker_times);
    }
    let Some(status) = Status::from_code(finished.status) else {
        return Err((
            confinement,
            format!(
                "the worker reported status {}, which is none of RFC 0017's",
                finished.status
            ),
        ));
    };
    Ok(Ran {
        lines: finished.lines,
        status,
        report: finished.report,
        package: finished.package,
    })
}
