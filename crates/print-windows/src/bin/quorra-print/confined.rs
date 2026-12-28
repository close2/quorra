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
    APP_CONTAINER, Asked, Confined, ConfinedError, DOCUMENT_LIMIT, MEMORY_CEILING, NOT_STARTED,
    Policy, ProcessorTime, Sent, Start, TokenAtStart, WORKER_PROGRAM, Win32kAtStart, stepped,
};
use print_windows::job::DEFAULT_MAX_SPOOL;

use crate::options::Options;
use crate::run::{Ran, not_run};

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
/// The confinement line as far as it is known and the report's last line, where the worker did not
/// start, was not held, ended without its report or gave one that is not what became of the job. A
/// job put to a queue is no error whatever became of its worker: what the print system answered is
/// what is reported ([`unreported`]).
pub(crate) fn run(
    path: &str,
    bytes: &[u8],
    options: &Options,
    password: Option<&viewer_core::Secret>,
) -> Result<Ran, (String, String)> {
    if u64::try_from(bytes.len()).map_or(true, |length| length > DOCUMENT_LIMIT) {
        return Err(not_started(&format!(
            "the file is {} bytes, past the {DOCUMENT_LIMIT} a confined worker is given",
            bytes.len()
        )));
    }
    let program = beside(WORKER_PROGRAM).map_err(|why| not_started(&why))?;
    granted(&program).map_err(|why| not_started(&why))?;
    let worker = Confined::start(
        &mut Command::new(program),
        MEMORY_CEILING,
        ProcessorTime::of(options.max_cpu_time),
        Win32kAtStart::Refused,
        TokenAtStart::Restricted,
        Some(APP_CONTAINER),
    )
    .map_err(|error| not_started(&error.to_string()))?;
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
    let mut policy = Policy::whole(asked(path, options), options.choose);
    let settled = worker
        .serve_with(
            &start,
            bytes,
            &mut print_windows::system::ThisProcess,
            &mut policy,
        )
        .and_then(|finished| {
            policy
                .settled(&finished)
                .map(|status| (policy.told(finished, &start), status))
        });
    let (mut finished, status) = match (settled, policy.sent()) {
        (Ok(settled), _) => settled,
        (Err(error), Some(sent)) => {
            return Ok(unreported(path, options, sent, &said(&error), &confinement));
        }
        (Err(error @ ConfinedError::Contradicted(_)), None) => {
            return Err((confinement, format!("nothing was printed: {error}")));
        }
        (Err(error), None) => return Err((confinement, not_read(&said(&error)))),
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
    Ok(Ran {
        lines: finished.lines,
        status,
        report: finished.report,
        package: finished.package,
    })
}

/// The report's last line where the document was not read.
fn not_read(why: &str) -> String {
    format!("the document was not read: {why}")
}

/// What [`run`] answers where no worker was started.
fn not_started(why: &str) -> (String, String) {
    (NOT_STARTED.to_owned(), not_read(why))
}

/// What the command line asked of the job, as the broker holds the worker to it.
fn asked(path: &str, options: &Options) -> Asked {
    Asked {
        name: crate::run::job_name(path),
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

/// A job put to a queue whose worker's own report is not there or not taken (ADRs 10613 and 10687):
/// what the print system answered is said, with what is not known, and one the queue took has no
/// status a script would print again on.
fn unreported(path: &str, options: &Options, sent: &Sent, why: &str, confinement: &str) -> Ran {
    let mut lines = vec![
        format!("document: {path}"),
        format!("confinement: {confinement}"),
    ];
    lines.extend(sent.lines(why));
    let stop = sent.stop();
    if let Some(stop) = &stop {
        lines.push(stop.why.clone());
    }
    let status = sent.status();
    let mut report = not_run(path, status, why, &lines, options, confinement);
    if let Some(object) = report.as_object_mut() {
        object.insert("printer".to_owned(), sent.printer.clone().into());
        object.insert(
            "stopped".to_owned(),
            stop.as_ref().map(|stop| stop.why.clone()).into(),
        );
        if stop.is_none() {
            object.insert("stage".to_owned(), "delivered".into());
        }
        // What was put to the print system, as the job's own report states it.
        let bytes = &mut object["bytes"];
        bytes["predicted"] = sent.bytes.into();
        if stop.is_none() {
            bytes["sent"] = sent.bytes.into();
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
    use print_windows::job::{Status, Stop};
    use print_windows::wait::Ended;
    use print_windows::{PackageTarget, Spooled, Transport};

    fn sent(waited: Option<Ended>) -> Sent {
        Sent {
            printer: "Office".to_owned(),
            bytes: 9,
            answered: Ok(Spooled {
                pages: 3,
                target: Transport::Package(PackageTarget::OpenXps),
                job: Some(41),
                waited,
            }),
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
                &sent(waited),
                "the worker ended",
                "a worker",
            )
        };
        let printed = report(None);
        assert_eq!(printed.status, Status::Warned);
        let text = printed.lines.join("\n");
        assert!(text.contains("spooled: 3 pages") && text.contains("to Office, job 41"));
        assert!(text.contains("the worker ended") && text.contains("prints it twice"));
        assert_eq!(printed.report["bytes"]["sent"], 9);
        assert!(!text.contains("was not read"), "{text}");
        assert_eq!(printed.report["stage"], "delivered");
        assert_eq!(printed.report["status"], 1);
        assert_eq!(printed.report["printer"], "Office");
        assert_eq!(printed.report["stopped"], serde_json::Value::Null);
        assert_eq!(printed.report["incomplete"], "the worker ended");

        // The queue's own word on a followed job stands.
        let failed = report(Some(Ended::Failed("the job was cancelled".to_owned())));
        assert_eq!(failed.status, Status::Unsent);
        assert_eq!(
            failed.report["stopped"],
            "not printed: the job was cancelled"
        );
        let text = failed.lines.join("\n");
        assert!(
            !text.contains("prints it twice"),
            "a job that failed there is to be printed again: {text}"
        );
        assert_eq!(failed.report["bytes"]["sent"], serde_json::Value::Null);
        let waiting = report(Some(Ended::StillQueued("after 5 s".to_owned())));
        assert_eq!(waiting.status, Status::StillQueued);
        assert!(waiting.lines.join("\n").contains("prints it twice"));
    }

    /// ADR 10687: a job the print system refused while its worker ended is said in the print
    /// system's words, with its status, and not as a document that was not read.
    #[test]
    fn a_job_the_print_system_refused_is_reported_in_its_words_though_the_worker_ended() {
        let why = "not spooled: Close failed: the job may still be in the queue";
        let refused = Sent {
            printer: "Office".to_owned(),
            bytes: 9,
            answered: Err(Stop {
                status: Status::Unsent,
                why: why.to_owned(),
            }),
        };
        let ran = unreported(
            "a.pdf",
            &Options::default(),
            &refused,
            "it ended",
            "a worker",
        );
        assert_eq!(ran.status, Status::Unsent);
        assert_eq!(ran.lines.last().map(String::as_str), Some(why));
        let text = ran.lines.join("\n");
        assert!(
            text.contains("it ended") && !text.contains("was not read"),
            "{text}"
        );
        assert!(!text.contains("was sent"), "{text}");
        assert_eq!(ran.report["stage"], "stopped");
        assert_eq!(ran.report["stopped"], why);
        assert_eq!(ran.report["status"], 7);
        assert_eq!(ran.report["incomplete"], "it ended");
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
