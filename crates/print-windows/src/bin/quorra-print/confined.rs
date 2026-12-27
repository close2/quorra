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
    APP_CONTAINER, Asked, Confined, ConfinedError, DOCUMENT_LIMIT, MEMORY_CEILING, Policy,
    ProcessorTime, Queued, Start, TokenAtStart, WORKER_PROGRAM, Win32kAtStart, stepped,
};
use print_windows::job::{DEFAULT_MAX_SPOOL, Status};

use crate::options::Options;
use crate::run::{Ran, not_run};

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
/// did not start, was not held, or ended without its report. A job the queue took is no error
/// whatever became of its worker ([`unreported`]).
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
        ProcessorTime::of(options.max_cpu_time),
        Win32kAtStart::Refused,
        TokenAtStart::Restricted,
        Some(APP_CONTAINER),
    )
    .map_err(|error| (NOT_STARTED.to_owned(), error.to_string()))?;
    let confinement = worker.installed().sentence();
    let start = Start {
        path: path.to_owned(),
        name: crate::run::job_name(path),
        arguments: options.worker_arguments(path),
        password: password.map(|password| password.reveal().to_owned()),
        confinement: confinement.clone(),
        steps: false,
    };
    let times = worker.start_times();
    let served = std::time::Instant::now();
    let mut policy = Policy::whole(asked(options), options.choose);
    let served_whole = worker.serve_with(
        &start,
        bytes,
        &mut print_windows::system::ThisProcess,
        &mut policy,
    );
    let mut finished = match (served_whole, policy.queued()) {
        (Ok(finished), _) => finished,
        (Err(error), Some(queued)) => {
            return Ok(unreported(
                path,
                options,
                queued,
                &said(&error),
                &confinement,
            ));
        }
        (Err(error), None) => return Err((confinement, said(&error))),
    };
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
        let why = format!(
            "the worker reported status {}, which is none of RFC 0017's",
            finished.status
        );
        return match policy.queued() {
            Some(queued) => Ok(unreported(path, options, queued, &why, &confinement)),
            None => Err((confinement, why)),
        };
    };
    Ok(Ran {
        lines: finished.lines,
        status,
        report: finished.report,
        package: finished.package,
    })
}

/// What the command line asked of the job, as the broker holds the worker to it.
fn asked(options: &Options) -> Asked {
    Asked {
        printer: options.printer.clone(),
        to_queue: options.dry_run.is_none(),
        // Under `--choose` a person is at the dialog; a silent job has nobody to ask.
        person: false,
        max_spool: options.max_spool.unwrap_or(DEFAULT_MAX_SPOOL).get(),
        wait: options.wait,
    }
}

/// The worker's end as this program says it, with the option that moves a limit it met.
fn said(error: &ConfinedError) -> String {
    match error {
        ConfinedError::OutOfTime { .. } => {
            format!("{error}; --max-cpu-time=SECONDS gives it more")
        }
        _ => error.to_string(),
    }
}

/// A job the queue took whose worker did not report it (ADR 10613): it is said to be there, with
/// what is not known, and its status is not one a script would print again on.
fn unreported(path: &str, options: &Options, queued: &Queued, why: &str, confinement: &str) -> Ran {
    let mut lines = vec![
        format!("document: {path}"),
        format!("confinement: {confinement}"),
    ];
    lines.extend(queued.lines(why));
    let stop = queued.stop();
    if let Some(stop) = &stop {
        lines.push(stop.why.clone());
    }
    let status = queued.status();
    let mut report = not_run(path, status, why, &lines, options, confinement);
    if let Some(object) = report.as_object_mut() {
        object.insert("printer".to_owned(), queued.printer.clone().into());
        object.insert(
            "stopped".to_owned(),
            stop.as_ref().map(|stop| stop.why.clone()).into(),
        );
        if stop.is_none() {
            object.insert("stage".to_owned(), "delivered".into());
        }
        // Why the empty lists above are not "none": this job's worker did not live to fill them.
        object.insert("incomplete".to_owned(), why.into());
    }
    Ran {
        lines,
        status,
        report,
        package: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use print_windows::wait::Ended;
    use print_windows::{PackageTarget, Spooled, Transport};

    fn queued(waited: Option<Ended>) -> Queued {
        Queued {
            printer: "Office".to_owned(),
            spooled: Spooled {
                pages: 3,
                target: Transport::Package(PackageTarget::OpenXps),
                job: Some(41),
                waited,
            },
        }
    }

    /// ADR 10613: what a person reads and what a script reads of a job whose worker died after its
    /// spool was answered. Neither says it was not printed.
    #[test]
    fn a_job_in_the_queue_is_reported_as_sent_with_what_is_not_known() {
        let report = |waited| {
            unreported(
                "a.pdf",
                &Options::default(),
                &queued(waited),
                "the worker ended",
                "a worker",
            )
        };
        let sent = report(None);
        assert_eq!(sent.status, Status::Warned);
        let text = sent.lines.join("\n");
        assert!(text.contains("spooled: 3 pages") && text.contains("to Office, job 41"));
        assert!(text.contains("the worker ended") && text.contains("prints it twice"));
        assert!(!text.contains("was not read"), "{text}");
        assert_eq!(sent.report["stage"], "delivered");
        assert_eq!(sent.report["status"], 1);
        assert_eq!(sent.report["printer"], "Office");
        assert_eq!(sent.report["stopped"], serde_json::Value::Null);
        assert_eq!(sent.report["incomplete"], "the worker ended");

        // The queue's own word on a followed job stands.
        let failed = report(Some(Ended::Failed("the job was cancelled".to_owned())));
        assert_eq!(failed.status, Status::Unsent);
        assert_eq!(
            failed.report["stopped"],
            "not printed: the job was cancelled"
        );
        let waiting = report(Some(Ended::StillQueued("after 5 s".to_owned())));
        assert_eq!(waiting.status, Status::StillQueued);
    }

    /// ADR 10610: a worker ended for its processor time is said to be, and not as memory.
    #[test]
    fn a_worker_out_of_time_is_said_with_the_option_that_gives_more() {
        let line = said(&ConfinedError::OutOfTime {
            allowed: std::time::Duration::from_secs(630),
            said: String::new(),
        });
        assert!(line.contains("all the processor time it was given, 630 s"));
        assert!(line.contains("--max-cpu-time=SECONDS"));
        assert!(!line.contains("memory"), "{line}");
    }
}
