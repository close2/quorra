//! The print job held in a confined worker and driven a step at a time (ADR 5254): the C ABI's
//! job, whose document is opened, read and written as a package in `quorra-print-worker` while
//! the caller sets, steps and reads it as it would the job in its own process.
//!
//! Each test drives the same document through the same steps twice, once in this process and once
//! in the worker, and holds every reader to the same answer. Either the package is the caller's
//! ([`Output::Package`]), or the queue, the dialog and the question are [`Queues`]', a print system
//! in memory; so nothing reaches a real one, and every test holds where the code runs: on Windows
//! the worker is started in its `AppContainer`, which CI's `print-windows` job has let run it by
//! `quorra-print --install` (ADRs 5253, 10612).

#![cfg_attr(
    unix,
    expect(
        clippy::expect_used,
        reason = "the lying workers are written to a folder of the test's own, and a panic is the test's failure"
    )
)]

#[path = "support/fixtures.rs"]
#[expect(dead_code, reason = "these tests use two of the shared fixtures")]
mod fixtures;

use std::num::{NonZeroU32, NonZeroU64};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use print_job::capabilities::InputBin;
#[cfg(unix)]
use print_windows::confined::wire;
use print_windows::confined::{NOT_STARTED, policy::ANSWERED};
use print_windows::devmode::Devmode;
use print_windows::dialog::{Answer, Choice, Request};
use print_windows::job::{Delivered, Level, Output, Prepared, PrintJob, Route, Stage, Status};
use print_windows::system::{BandJob, PrintSystem};
use print_windows::wait::Ended;
use print_windows::{
    DevicePaper, Error, Job, JobTicket, PackageTarget, QueueDefaults, SheetPaper, Spooled,
    Transport,
};
#[cfg(unix)]
use serde_json::{Value, json};

/// The worker program cargo built beside this test's binary.
fn worker() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_quorra-print-worker"))
}

/// `bytes` opened twice, here and in the worker, as jobs whose package the caller takes, each set
/// by `set`.
fn both(bytes: &[u8], set: impl Fn(&mut PrintJob)) -> (PrintJob, PrintJob) {
    let mut here = PrintJob::open("fixture.pdf", bytes.to_vec(), None);
    let mut there = PrintJob::open_confined("fixture.pdf", bytes, None, Some(worker()));
    for job in [&mut here, &mut there] {
        job.set_output(Output::Package);
        set(job);
    }
    (here, there)
}

/// Every reader a C caller reads, the same of both jobs.
fn alike(here: &PrintJob, there: &PrintJob) {
    assert_eq!(there.stage(), here.stage(), "{:?}", there.report());
    assert_eq!(there.status(), here.status());
    // The broker marks where the worker's lines end, and adds nothing else (ADR 10731).
    let lines: Vec<&String> = there
        .report()
        .iter()
        .filter(|line| *line != ANSWERED)
        .collect();
    assert_eq!(lines, here.report().iter().collect::<Vec<_>>());
    assert_eq!(there.losses(), here.losses());
    assert_eq!(there.restrictions(), here.restrictions());
    assert_eq!(there.question(), here.question());
    assert_eq!(there.stop(), here.stop());
    assert_eq!(
        there.package(),
        here.package(),
        "the package, byte for byte"
    );
}

/// A clean page, prepared and handed over step by step, reads the same in the worker as here,
/// package and all, and the worker's job says what confines it.
#[test]
fn a_job_in_a_worker_is_stepped_and_read_as_the_job_here_is() {
    let (mut here, mut there) = both(&fixtures::vector_page(), |_| {});
    alike(&here, &there);
    assert_eq!(here.confinement(), None);
    let confinement = there.confinement().expect("the worker's job is confined");
    if cfg!(windows) {
        for held in [
            "a job object holds its committed memory to",
            "win32k's system calls are refused to it",
            "a restricted token holds no privilege",
            "an AppContainer with no capability closes its file system and network to it",
        ] {
            assert!(confinement.contains(held), "{held}: {confinement}");
        }
    } else {
        assert!(
            confinement.starts_with("the document is read in a worker process"),
            "{confinement}"
        );
    }
    assert_eq!(there.prepare(), Ok(Prepared::Ready));
    assert_eq!(here.prepare(), Ok(Prepared::Ready));
    alike(&here, &there);
    assert!(there.package().is_some_and(|package| !package.is_empty()));
    assert_eq!(there.deliver(), Ok(Delivered::Package));
    assert_eq!(here.deliver(), Ok(Delivered::Package));
    alike(&here, &there);
    assert_eq!(there.stage(), Stage::Delivered);
    // The report the worker's job wrote, as the job here writes its own.
    assert_eq!(there.report_json()["stage"], here.report_json()["stage"]);
    assert_eq!(there.report_json()["status"], 0);
    // A step out of order is the same usage stop in both.
    assert_eq!(
        there.answer(true).expect_err("no question waits"),
        here.answer(true).expect_err("no question waits")
    );
    alike(&here, &there);
}

/// The one question crosses as data, and the caller's answer decides in the worker as here; a
/// silent job's refusal and `run`'s status are the same too.
#[test]
fn a_question_crosses_and_the_answer_decides_in_the_worker() {
    let stamp = fixtures::unprintable_stamp();
    let (mut here, mut there) = both(&stamp, |job| job.set_interactive(true));
    assert_eq!(there.prepare(), Ok(Prepared::Asking));
    assert_eq!(here.prepare(), Ok(Prepared::Asking));
    alike(&here, &there);
    assert!(there.question().is_some());
    there.answer(true).expect("a yes prints");
    here.answer(true).expect("a yes prints");
    alike(&here, &there);
    assert_eq!(there.status(), Status::Warned);

    let (mut here, mut there) = both(&stamp, |job| job.set_restrictions(Some(Level::On)));
    assert_eq!(there.run(), here.run());
    alike(&here, &there);
    assert_eq!(there.stage(), Stage::Stopped);
}

/// A document that does not open stops the worker's job as it stops the job here; a worker that
/// is not there stops the job with status 3, naming the program.
#[test]
fn a_document_that_does_not_open_and_a_worker_that_is_not_there_are_stops() {
    let (here, there) = both(b"not a PDF at all", |_| {});
    alike(&here, &there);
    assert_eq!(there.status(), Status::Unopened);
    assert!(there.confinement().is_some_and(|line| line != NOT_STARTED));

    let missing = worker().with_file_name("no-such-print-worker");
    let mut job = PrintJob::open_confined("fixture.pdf", b"%PDF-1.7", None, Some(&missing));
    assert_eq!(job.status(), Status::Unopened);
    assert_eq!(job.stage(), Stage::Stopped);
    assert_eq!(job.confinement(), Some(NOT_STARTED));
    let said = job.report().join("\n");
    assert!(said.contains("no-such-print-worker"), "{said}");
    assert_eq!(job.prepare().expect_err("stopped").status, Status::Unopened);
}

/// What a print system was asked to do that a person would notice, in order.
type Log = Arc<Mutex<Vec<String>>>;

/// A print system in memory: two installed queues, the first the default. Its dialog answers
/// `chooses`, its question `says`, and a job sent to it is job 41.
struct Queues {
    log: Log,
    chooses: Option<&'static str>,
    says: bool,
    /// A process to end once its job is taken: the worker's own, which writes its number there.
    #[cfg(unix)]
    ends: Option<std::path::PathBuf>,
    /// What it answers a job with instead of taking it.
    refuses: Option<&'static str>,
    /// How a job that is followed ends in its queue; printed where `None`.
    waits: Option<Ended>,
}

impl Queues {
    fn did(&self, what: String) {
        self.log
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(what);
    }

    fn take(
        &self,
        what: String,
        wait: Option<Duration>,
        target: Transport,
    ) -> Result<Spooled, Error> {
        self.did(what);
        #[cfg(unix)]
        if let Some(number) = &self.ends {
            // The test that asks for this reads that the worker's end was noticed.
            let number = std::fs::read_to_string(number).unwrap_or_default();
            drop(
                std::process::Command::new("kill")
                    .args(["-9", number.trim()])
                    .status(),
            );
        }
        if let Some(message) = self.refuses {
            return Err(Error::Call {
                call: "IXpsDocumentPackageWriter::Close",
                code: 0x8000_4005,
                message: message.to_owned(),
            });
        }
        Ok(Spooled {
            pages: 1,
            target,
            job: Some(41),
            waited: wait.map(|wait| {
                self.waits
                    .clone()
                    .unwrap_or_else(|| Ended::Printed(format!("within {wait:?}")))
            }),
        })
    }
}

/// How a ticket reads in the log.
fn ticket(ticket: JobTicket<'_>) -> String {
    match ticket {
        JobTicket::Markup(markup) => format!("{} bytes of markup", markup.len()),
        JobTicket::Devmode(bytes) => format!("a DEVMODE of {} bytes", bytes.len()),
    }
}

impl PrintSystem for Queues {
    fn printers(&mut self) -> Result<Vec<String>, Error> {
        Ok(vec!["Office".to_owned(), "Backup".to_owned()])
    }
    fn default_printer(&mut self) -> Result<Option<String>, Error> {
        Ok(Some("Office".to_owned()))
    }
    fn queue_defaults(&mut self, _printer: &str) -> Result<QueueDefaults, Error> {
        Ok(QueueDefaults {
            devmode: Devmode::default(),
            resolutions: Vec::new(),
            xps_driver: Some(true),
        })
    }
    fn input_bins(&mut self, _printer: &str) -> Result<Vec<InputBin>, Error> {
        Ok(Vec::new())
    }
    fn takes_png(&mut self, _printer: &str, _sample: &[u8]) -> Result<bool, Error> {
        Ok(false)
    }
    fn device_papers(
        &mut self,
        _printer: &str,
        _ticket: JobTicket<'_>,
        papers: &[Option<SheetPaper>],
    ) -> Result<Vec<DevicePaper>, Error> {
        // Letter at 72 dots an inch.
        Ok(vec![
            DevicePaper {
                dpi: (72, 72),
                physical: (612, 792),
            };
            papers.len()
        ])
    }
    fn choose(&mut self, request: &Request) -> Result<Answer, Error> {
        self.did(format!("dialog on {}", request.printer));
        let mut devmode = vec![0_u8; 220];
        devmode[68..70].copy_from_slice(&220_u16.to_le_bytes());
        Ok(self.chooses.map_or(Answer::Cancelled, |printer| {
            Answer::Print(Choice {
                printer: printer.to_owned(),
                devmode,
                fields: Devmode::default(),
                ranges: None,
                resolutions: Vec::new(),
            })
        }))
    }
    fn ask(&mut self, title: &str, _question: &str, _detail: &str) -> Result<bool, Error> {
        self.did(format!("asked: {title}"));
        Ok(self.says)
    }
    fn spool(&mut self, job: &Job<'_>) -> Result<Spooled, Error> {
        let what = format!(
            "{} to {} under {}",
            job.name,
            job.printer,
            ticket(job.ticket)
        );
        self.take(what, job.wait, Transport::Package(PackageTarget::OpenXps))
    }
    fn spool_bands(&mut self, job: &BandJob<'_>) -> Result<Spooled, Error> {
        let what = format!(
            "bands of {} to {} under {}",
            job.name,
            job.printer,
            ticket(job.ticket)
        );
        self.take(what, job.wait, Transport::GdiBands { png: job.png })
    }
}

/// `bytes` taken through `order` here and in the worker, each on a print system of its own that
/// answers `chooses` and `says`: every reader the same after it, and the same things done. Those
/// things, and the worker's job.
fn ordered(
    bytes: &[u8],
    (chooses, says): (Option<&'static str>, bool),
    order: impl Fn(&mut PrintJob),
) -> (Vec<String>, PrintJob) {
    let queues = |log| Queues {
        log,
        chooses,
        says,
        #[cfg(unix)]
        ends: None,
        refuses: None,
        waits: None,
    };
    ordered_on(bytes, queues, order)
}

/// [`ordered`], on the print system `queues` makes for each job.
fn ordered_on(
    bytes: &[u8],
    queues: impl Fn(Log) -> Queues,
    order: impl Fn(&mut PrintJob),
) -> (Vec<String>, PrintJob) {
    let mut done = Vec::new();
    let mut jobs = [
        PrintJob::open("fixture.pdf", bytes.to_vec(), None),
        PrintJob::open_confined("fixture.pdf", bytes, None, Some(worker())),
    ];
    for job in &mut jobs {
        let log = Log::default();
        job.set_system(Box::new(queues(Arc::clone(&log))));
        order(job);
        done.push(std::mem::take(
            &mut *log.lock().unwrap_or_else(PoisonError::into_inner),
        ));
    }
    let [here, there] = jobs;
    alike(&here, &there);
    assert_eq!(there.spooled(), here.spooled());
    let worked = done.pop().unwrap_or_default();
    assert_eq!(done.first(), Some(&worked), "the same things done");
    (worked, there)
}

/// The steps of a silent job, each asked whatever the one before it answered.
fn prepared_and_delivered(job: &mut PrintJob) {
    drop(job.prepare());
    drop(job.deliver());
}

/// ADR 10611: every order an honest caller takes prints from the worker what it prints here, on the
/// queue the person named, chose, or has as their default.
#[test]
fn an_honest_order_prints_from_the_worker_what_it_prints_here() {
    let page = fixtures::vector_page();
    let sent = |done: &[String], to: &str| {
        assert_eq!(
            done.iter()
                .filter(|did| did.contains(&format!(" to {to} under ")))
                .count(),
            1,
            "{to}: {done:?}"
        );
    };
    let yes = (Some("Office"), true);

    // Nobody named a queue, and a named one.
    let (done, job) = ordered(&page, yes, prepared_and_delivered);
    sent(&done, "Office");
    assert_eq!(job.stage(), Stage::Delivered, "{:?}", job.report());
    let (done, _) = ordered(&page, yes, |job| {
        job.set_printer(Some("Backup".to_owned()));
        assert_eq!(job.run(), Status::Printed);
    });
    sent(&done, "Backup");

    // Copies, a wait, and the raster route.
    let (done, _) = ordered(&page, yes, |job| {
        job.set_copies(NonZeroU32::new(3));
        job.set_wait(Some(Duration::from_millis(1500)));
        prepared_and_delivered(job);
    });
    sent(&done, "Office");
    let (done, _) = ordered(&page, yes, |job| {
        job.set_raster(true);
        job.set_route(Route::Gdi);
        prepared_and_delivered(job);
    });
    sent(&done, "Office");
    assert!(done[0].starts_with("bands of"), "{done:?}");

    // The dialog, on a queue it has just connected; then the job a step at a time, or run.
    let connected = (Some(r"\\server\New"), true);
    let (done, job) = ordered(&page, connected, |job| {
        job.choose_printer().expect("the person chose");
        prepared_and_delivered(job);
    });
    sent(&done, r"\\server\New");
    assert!(done[1].contains("a DEVMODE of 220 bytes"), "{done:?}");
    assert_eq!(job.stage(), Stage::Delivered);
    let (done, _) = ordered(&page, connected, |job| {
        job.choose_printer().expect("the person chose");
        job.run();
    });
    sent(&done, r"\\server\New");

    // A preview reads the package before anything is sent, and settings moved after the job was
    // prepared leave it as it was prepared.
    let (done, _) = ordered(&page, yes, |job| {
        assert_eq!(job.prepare(), Ok(Prepared::Ready));
        assert!(job.package().is_some_and(|package| !package.is_empty()));
        job.set_printer(Some("Backup".to_owned()));
        job.set_max_spool(NonZeroU64::new(1));
        job.set_interactive(true);
        drop(job.deliver());
    });
    sent(&done, "Office");
}

/// ADR 10687: a worker that says what the print system answered is believed where that is a refusal,
/// a job the person cancelled in its queue or one still there, as where it printed: its report is
/// whole, and is the one the job here gives.
#[test]
fn an_honest_worker_is_believed_of_a_job_that_did_not_print() {
    let page = fixtures::vector_page();
    let cancelled = Ended::Failed("the job was cancelled".to_owned());
    let waiting = Ended::StillQueued("after 1 s it is still in the queue, waiting".to_owned());
    for (refuses, waits, status) in [
        (Some("the printer is gone"), None, Status::Unsent),
        (None, Some(cancelled), Status::Unsent),
        (None, Some(waiting), Status::StillQueued),
    ] {
        for whole in [false, true] {
            let queues = |log| Queues {
                log,
                chooses: None,
                says: true,
                #[cfg(unix)]
                ends: None,
                refuses,
                waits: waits.clone(),
            };
            let (done, mut job) = ordered_on(&page, queues, |job| {
                job.set_wait(Some(Duration::from_secs(1)));
                if whole {
                    job.run();
                } else {
                    prepared_and_delivered(job);
                }
            });
            assert_eq!(done.len(), 1, "{done:?}");
            assert_eq!(job.status(), status);
            let report = job.report_json();
            assert!(report["incomplete"].is_null(), "{report}");
            assert!(report["bytes"]["sent"].is_null(), "{report}");
            assert!(job.package().is_some(), "its worker still holds the job");
            // A person who tries again with the same job does not send it twice.
            assert_eq!(job.run(), status);
            assert_eq!(job.deliver().expect_err("stopped").status, status);
        }
    }
}

/// ADR 10611: an order that ends without a job ends without one from the worker too, and says the
/// same.
#[test]
fn an_order_that_sends_nothing_here_sends_nothing_from_the_worker() {
    let page = fixtures::vector_page();
    let sends = |done: &[String]| done.iter().any(|did| did.contains(" under "));
    let yes = (Some("Office"), true);

    // Cancelled, and then every step a caller might still take, the dialog again among them.
    let (done, job) = ordered(&page, (None, true), |job| {
        assert_eq!(
            job.choose_printer().expect_err("cancelled").status,
            Status::Cancelled
        );
        drop(job.choose_printer());
        prepared_and_delivered(job);
        job.run();
    });
    assert_eq!(done, ["dialog on Office"]);
    assert_eq!(job.stage(), Stage::Stopped);

    // The package to the caller, with every step taken, and one with no printer to choose.
    let (done, job) = ordered(&page, yes, |job| {
        job.set_output(Output::Package);
        prepared_and_delivered(job);
        job.run();
    });
    assert!(done.is_empty(), "{done:?}");
    assert!(job.package().is_some());
    let (done, _) = ordered(&page, yes, |job| {
        job.set_output(Output::Package);
        drop(job.choose_printer());
    });
    assert!(done.is_empty(), "{done:?}");

    // Settings that contradict each other stop before the dialog opens.
    let (done, job) = ordered(&page, yes, |job| {
        job.set_route(Route::Gdi);
        drop(job.choose_printer());
    });
    assert!(done.is_empty(), "{done:?}");
    assert_eq!(job.status(), Status::Usage);

    // A queue that is not installed.
    let (done, _) = ordered(&page, yes, |job| {
        job.set_printer(Some("Unknown".to_owned()));
        job.run();
    });
    assert!(!sends(&done), "{done:?}");

    // Steps out of order, and a second job after the first.
    let (done, _) = ordered(&page, yes, |job| {
        drop(job.deliver());
        job.run();
        drop(job.deliver());
    });
    assert!(done.len() <= 1, "{done:?}");
}

/// The job's one question, put by the host and answered in the worker: a no sends nothing, a yes
/// sends one job, and a host that stops being interactive while it waits is answered as here.
#[test]
fn the_question_decides_the_same_from_the_worker_whoever_puts_it() {
    let stamp = fixtures::unprintable_stamp();
    for says in [true, false] {
        let answers = (Some("Office"), says);
        let sent = usize::from(says);
        let count = |done: &[String]| done.iter().filter(|did| did.contains(" under ")).count();
        let (done, _) = ordered(&stamp, answers, |job| {
            job.set_interactive(true);
            assert_eq!(job.prepare(), Ok(Prepared::Asking));
            drop(job.answer(says));
            drop(job.deliver());
        });
        assert_eq!(count(&done), sent, "{done:?}");
        // `run` puts it to the person itself, and from the step the job waits at as well.
        let (done, _) = ordered(&stamp, answers, |job| {
            job.set_interactive(true);
            job.run();
        });
        assert_eq!(count(&done), sent, "{done:?}");
        assert!(done[0].starts_with("asked:"), "{done:?}");
        let (done, _) = ordered(&stamp, answers, |job| {
            job.set_interactive(true);
            assert_eq!(job.prepare(), Ok(Prepared::Asking));
            job.set_interactive(false);
            job.run();
        });
        assert!(count(&done) <= sent, "{done:?}");
    }
}

/// A folder of one test's own, emptied first.
#[cfg(unix)]
fn folder(name: &str) -> std::path::PathBuf {
    let directory = std::env::temp_dir().join(format!("quorra-{name}-{}", std::process::id()));
    drop(std::fs::remove_dir_all(&directory));
    std::fs::create_dir_all(&directory).expect("a folder of this test's");
    directory
}

/// The shell script `lines` as a program, `worker` in `directory`.
#[cfg(unix)]
fn script(directory: &Path, lines: &str) -> std::path::PathBuf {
    let program = directory.join("worker");
    // Written by a process of its own, so that no other test's child holds it open for writing
    // while it is run.
    let written = std::process::Command::new("sh")
        .args(["-c", r#"printf '%s\n' "$1" > "$0" && chmod +x "$0""#])
        .arg(&program)
        .arg(format!("#!/bin/sh\n{lines}"))
        .status()
        .expect("sh runs");
    assert!(written.success());
    program
}

/// The worker as a program that first writes its process's number to `number`.
#[cfg(unix)]
fn numbered(directory: &Path, number: &Path) -> std::path::PathBuf {
    script(
        directory,
        &format!(
            "echo $$ > '{}'\nexec '{}' \"$@\"",
            number.display(),
            worker().display()
        ),
    )
}

/// ADR 10613: the queue takes the job and the worker is ended before it can say so. The job is
/// reported as sent, with what is not known, and no later step sends it again.
#[cfg(unix)]
#[test]
fn a_job_in_the_queue_is_delivered_though_its_worker_dies() {
    let directory = folder("died");
    let number = directory.join("number");
    let program = numbered(&directory, &number);
    for whole in [false, true] {
        let log = Log::default();
        let mut job = PrintJob::open_confined(
            "fixture.pdf",
            &fixtures::vector_page(),
            None,
            Some(&program),
        );
        let held = job.confinement().map(str::to_owned);
        assert!(held.is_some());
        job.set_system(Box::new(Queues {
            log: Arc::clone(&log),
            chooses: None,
            says: true,
            ends: Some(number.clone()),
            refuses: None,
            waits: None,
        }));
        if whole {
            assert_eq!(job.run(), Status::Warned, "{:?}", job.report());
        } else {
            assert_eq!(job.prepare(), Ok(Prepared::Ready));
            assert!(
                matches!(job.deliver(), Ok(Delivered::Spooled(spooled)) if spooled.job == Some(41)),
                "{:?}",
                job.report()
            );
        }
        assert_eq!(job.stage(), Stage::Delivered);
        assert_eq!(job.status(), Status::Warned);
        let said = job.report().join("\n");
        assert!(said.contains("to Office, job 41"), "{said}");
        assert!(said.contains("prints it twice"), "{said}");
        assert!(
            job.report_json()["incomplete"].is_string(),
            "a program is told that the lists are not whole"
        );
        let bytes = &job.report_json()["bytes"];
        assert!(
            bytes["sent"].as_u64().is_some_and(|sent| sent > 0),
            "this process put the job to the print system: {bytes}"
        );
        assert_eq!(
            job.confinement().map(str::to_owned),
            held,
            "a worker that is gone read the document as confined as it was"
        );
        drop(job.deliver());
        job.run();
        assert_eq!(
            log.lock().unwrap_or_else(PoisonError::into_inner).len(),
            1,
            "sent once"
        );
    }
    drop(std::fs::remove_dir_all(&directory));
}

/// ADR 10687: the print system refuses the job and its worker is ended before it can say so. What the
/// print system said is the report's, not that a document was not read.
#[cfg(unix)]
#[test]
fn a_job_the_print_system_refused_is_said_in_its_words_though_its_worker_dies() {
    let directory = folder("refused");
    let number = directory.join("number");
    let program = numbered(&directory, &number);
    for whole in [false, true] {
        let mut job = PrintJob::open_confined(
            "fixture.pdf",
            &fixtures::vector_page(),
            None,
            Some(&program),
        );
        job.set_system(Box::new(Queues {
            log: Log::default(),
            chooses: None,
            says: true,
            ends: Some(number.clone()),
            refuses: Some("the job may still be in the queue"),
            waits: None,
        }));
        if whole {
            job.run();
        } else {
            assert_eq!(job.prepare(), Ok(Prepared::Ready));
            drop(job.deliver());
        }
        assert_eq!(job.status(), Status::Unsent, "{:?}", job.report());
        assert_eq!(job.stage(), Stage::Stopped);
        assert!(job.spooled().is_none());
        let last = job.report().last().expect("a stop's line");
        assert!(
            last.starts_with("not spooled: ") && last.contains("may still be in the queue"),
            "{last}"
        );
    }
    drop(std::fs::remove_dir_all(&directory));
}

/// A worker a document has taken over: it writes `frames` whatever it is asked, and stays.
#[cfg(unix)]
fn lying(directory: &Path, frames: &[(Value, &[u8])]) -> std::path::PathBuf {
    let mut said = Vec::new();
    let hello = json!({
        "hello": { "refused": false, "why": null },
        "token": { "restricted": false, "why": null },
        "container": { "inside": false, "why": null },
    });
    wire::write(&mut said, &hello, &[]).expect("a greeting");
    for (header, payload) in frames {
        wire::write(&mut said, header, payload).expect("a frame");
    }
    let words = directory.join("words");
    std::fs::write(&words, said).expect("the worker's words");
    script(
        directory,
        &format!("cat '{}'\nexec cat > /dev/null", words.display()),
    )
}

/// A state as a worker writes one: `result`, the stage and the status, with `more` over the rest.
#[cfg(unix)]
fn state(result: &Value, stage: Stage, status: Status, more: &Value) -> (Value, &'static [u8]) {
    let mut left = json!({
        "result": result, "stage": stage as u32, "status": status.code(), "lines": [],
        "restrictions": [], "losses": [], "question": null, "stop": null, "spooled": null,
        "report": { "status": status.code() }, "package": true,
    });
    for (field, value) in more.as_object().expect("fields") {
        left[field] = value.clone();
    }
    (json!({ "state": left }), b"a package")
}

/// What a worker that could not read its document says, whenever it says it.
#[cfg(unix)]
fn not_read(ran: bool) -> (Value, &'static [u8]) {
    let stop = json!({ "status": 3, "why": "the document does not open" });
    let result = if ran {
        json!({ "ok": 3 })
    } else {
        json!({ "stop": stop })
    };
    state(
        &result,
        Stage::Stopped,
        Status::Unopened,
        &json!({ "stop": stop, "lines": ["the document does not open"] }),
    )
}

/// A job named `name`, sent to the default queue.
#[cfg(unix)]
fn sends(name: &str) -> (Value, &'static [u8]) {
    let call = json!({
        "call": "spool", "printer": "Office", "name": name,
        "ticket": { "markup": "<psf:PrintTicket/>" }, "wait_ms": null,
    });
    (call, b"a package")
}

/// ADRs 10687 and 10688: workers that lie, each through the steps a host takes. What a person is told
/// of the job is what the queue answered, whatever the worker says of it, and what the host answered
/// is held however often the worker asks.
#[cfg(unix)]
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one table of lies, which is read as a table"
)]
fn a_worker_that_lies_is_not_believed_over_the_queue() {
    type Frames = Vec<(Value, &'static [u8])>;
    type Order = fn(&mut PrintJob);
    /// What is expected: the status, whether the job is said to be in the queue, and what was done.
    type Expected = (Status, bool, &'static [&'static str]);
    const SENT: &[&str] = &["fixture.pdf to Office under 18 bytes of markup"];
    const NOTHING: &[&str] = &[];
    let none = json!({});
    let null = json!({ "ok": null });
    let opened = || {
        state(
            &null,
            Stage::Opened,
            Status::Printed,
            &json!({ "package": false }),
        )
    };
    let ready = || {
        state(
            &json!({ "ok": "ready" }),
            Stage::Ready,
            Status::Printed,
            &none,
        )
    };
    let asking = || {
        state(
            &json!({ "ok": "asking" }),
            Stage::Asking,
            Status::Printed,
            &json!({ "question": { "restrictions": ["Table 22 bit 3"], "losses": [] } }),
        )
    };
    let spooled = json!({ "pages": 1, "target": "openxps", "job": 9, "waited": null });
    let deliver: Order = |job| {
        drop(job.prepare());
        drop(job.deliver());
    };
    let run: Order = |job| {
        job.run();
    };
    let cases: Vec<(&str, Frames, Order, Expected)> = vec![
        (
            "sent, and said not to be read",
            vec![opened(), ready(), sends("fixture.pdf"), not_read(false)],
            deliver,
            (Status::Warned, true, SENT),
        ),
        (
            "the same of a job run whole",
            vec![opened(), sends("fixture.pdf"), not_read(true)],
            run,
            (Status::Warned, true, SENT),
        ),
        (
            "sent, and another number stated",
            vec![
                opened(),
                ready(),
                sends("fixture.pdf"),
                state(
                    &json!({ "ok": { "spooled": spooled } }),
                    Stage::Delivered,
                    Status::Printed,
                    &json!({ "spooled": spooled }),
                ),
            ],
            deliver,
            (Status::Warned, true, SENT),
        ),
        (
            "not sent, and said to be",
            vec![
                opened(),
                ready(),
                state(
                    &json!({ "ok": { "spooled": spooled } }),
                    Stage::Delivered,
                    Status::Printed,
                    &json!({ "spooled": spooled, "lines": ["spooled: 1 pages"] }),
                ),
            ],
            deliver,
            (Status::Unopened, false, NOTHING),
        ),
        (
            "not sent, and the package said to be the caller's",
            vec![
                opened(),
                state(
                    &json!({ "ok": 0 }),
                    Stage::Delivered,
                    Status::Printed,
                    &none,
                ),
            ],
            run,
            (Status::Unopened, false, NOTHING),
        ),
        (
            "run, and still waiting with a printed job's status",
            vec![
                opened(),
                state(&json!({ "ok": 0 }), Stage::Ready, Status::Printed, &none),
            ],
            run,
            (Status::Unopened, false, NOTHING),
        ),
        (
            "sent past the question it said waits",
            vec![opened(), asking(), sends("fixture.pdf")],
            run_past_the_question,
            (Status::Unopened, false, NOTHING),
        ),
        (
            "asked again after the host's yes",
            vec![
                opened(),
                asking(),
                state(&null, Stage::Ready, Status::Warned, &none),
                (
                    json!({ "call": "ask", "title": "t", "question": "q", "detail": "d" }),
                    b"",
                ),
            ],
            |job| {
                job.set_interactive(true);
                drop(job.prepare());
                drop(job.answer(true));
                job.run();
            },
            (Status::Unopened, false, NOTHING),
        ),
        (
            "sent under another name",
            vec![opened(), ready(), sends("invoice.pdf")],
            deliver,
            (Status::Unopened, false, NOTHING),
        ),
        (
            "sent twice",
            vec![
                opened(),
                ready(),
                sends("fixture.pdf"),
                sends("fixture.pdf"),
            ],
            deliver,
            (Status::Warned, true, SENT),
        ),
    ];
    let directory = folder("lies");
    let mut wrong = Vec::new();
    for (what, frames, order, (status, queued, done)) in cases {
        let log = Log::default();
        let program = lying(&directory, &frames);
        let mut job = PrintJob::open_confined("fixture.pdf", b"", None, Some(&program));
        assert_eq!(job.stage(), Stage::Opened, "{what}: {:?}", job.report());
        job.set_system(Box::new(Queues {
            log: Arc::clone(&log),
            chooses: None,
            says: true,
            ends: None,
            refuses: None,
            waits: None,
        }));
        order(&mut job);
        let stage = if queued {
            Stage::Delivered
        } else {
            Stage::Stopped
        };
        let found = (
            job.status(),
            job.stage(),
            job.spooled().and_then(|spooled| spooled.job),
            job.report().join("\n").contains("prints it twice"),
            job.report_json()["status"].clone(),
            log.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .join("; "),
        );
        let expected = (
            status,
            stage,
            queued.then_some(41),
            queued,
            json!(status.code()),
            done.join("; "),
        );
        if found != expected {
            wrong.push(format!(
                "{what}: {found:?}, not {expected:?}: {:?}",
                job.report()
            ));
        }
    }
    drop(std::fs::remove_dir_all(&directory));
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Every step that sends, taken while the job's question has no answer.
#[cfg(unix)]
fn run_past_the_question(job: &mut PrintJob) {
    job.set_interactive(true);
    drop(job.prepare());
    job.run();
}

/// ADR 10733: a job of this process's own that is delivered stays delivered as well, whatever step is
/// asked of it afterwards.
#[test]
fn a_job_delivered_from_this_process_stays_delivered() {
    let mut job = PrintJob::open("fixture.pdf", fixtures::vector_page(), None);
    job.set_system(Box::new(Queues {
        log: Log::default(),
        chooses: None,
        says: true,
        #[cfg(unix)]
        ends: None,
        refuses: None,
        waits: None,
    }));
    assert_eq!(job.run(), Status::Printed, "{:?}", job.report());
    let report = job.report_json();
    assert_eq!(report["stage"], "delivered");
    let refused = [
        job.deliver().err(),
        job.prepare().err(),
        job.answer(true).err(),
        job.choose_printer().err(),
    ];
    for stop in refused {
        assert_eq!(stop.map(|stop| stop.status), Some(Status::Usage));
    }
    assert_eq!(job.report_json(), report);
    assert!(job.stop().is_none());
}

/// ADR 10687: once a job is delivered its worker is asked nothing more, so what it would say
/// afterwards changes nothing; and a step out of order is refused in this process's own words, and
/// leaves the job delivered in the report a program reads as well (ADR 10733).
#[cfg(unix)]
#[test]
fn a_delivered_job_stays_delivered_whatever_its_worker_says_next() {
    let directory = folder("after");
    let said = "spooled: 1 pages as Package(OpenXps) to Office, job 41";
    let spooled = json!({ "pages": 1, "target": "openxps", "job": 41, "waited": null });
    let program = lying(
        &directory,
        &[
            state(
                &json!({ "ok": null }),
                Stage::Opened,
                Status::Printed,
                &json!({ "package": false }),
            ),
            sends("fixture.pdf"),
            state(
                &json!({ "ok": 0 }),
                Stage::Delivered,
                Status::Printed,
                &json!({
                    "spooled": spooled,
                    "lines": [said, "not printed: the job was cancelled"],
                    "report": { "status": 0, "bytes": { "sent": 1 } },
                }),
            ),
            not_read(true),
        ],
    );
    let mut job = PrintJob::open_confined("fixture.pdf", b"", None, Some(&program));
    job.set_system(Box::new(Queues {
        log: Log::default(),
        chooses: None,
        says: true,
        ends: None,
        refuses: None,
        waits: None,
    }));
    assert_eq!(job.run(), Status::Printed, "{:?}", job.report());
    assert_eq!(job.run(), Status::Printed, "{:?}", job.report());
    // ADR 10731: what the worker adds stands before the mark, and the queue's own answer after it.
    let lines = ["not printed: the job was cancelled", ANSWERED, said];
    assert_eq!(job.report(), lines);
    assert_eq!(job.report_json()["printer"], "Office");
    assert_eq!(job.report_json()["stage"], "delivered");
    assert_eq!(job.report_json()["bytes"]["sent"], b"a package".len());
    let stop = job.deliver().expect_err("a job is delivered once");
    assert_eq!(stop.status, Status::Usage);
    assert!(job.prepare().is_err() && job.answer(true).is_err() && job.choose_printer().is_err());
    let report = job.report_json();
    assert_eq!(report["status"], 0, "{report}");
    assert_eq!(report["stage"], "delivered");
    assert_eq!(report["stopped"], Value::Null);
    assert_eq!(report["lines"], json!(lines));
    assert_eq!(job.spooled().and_then(|spooled| spooled.job), Some(41));
    drop(std::fs::remove_dir_all(&directory));
}
