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

#[path = "support/fixtures.rs"]
#[expect(dead_code, reason = "these tests use two of the shared fixtures")]
mod fixtures;

use std::num::{NonZeroU32, NonZeroU64};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use print_job::capabilities::InputBin;
use print_windows::devmode::Devmode;
use print_windows::dialog::{Answer, Choice, Request};
use print_windows::job::{Delivered, Level, Output, Prepared, PrintJob, Route, Stage, Status};
use print_windows::system::{BandJob, PrintSystem};
use print_windows::wait::Ended;
use print_windows::{
    DevicePaper, Error, Job, JobTicket, PackageTarget, QueueDefaults, SheetPaper, Spooled,
    Transport,
};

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
    assert_eq!(there.report(), here.report());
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

    let missing = worker().with_file_name("no-such-print-worker");
    let mut job = PrintJob::open_confined("fixture.pdf", b"%PDF-1.7", None, Some(&missing));
    assert_eq!(job.status(), Status::Unopened);
    assert_eq!(job.stage(), Stage::Stopped);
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
}

impl Queues {
    fn did(&self, what: String) {
        self.log
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(what);
    }

    fn take(&self, what: String, wait: Option<Duration>, target: Transport) -> Spooled {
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
        Spooled {
            pages: 1,
            target,
            job: Some(41),
            waited: wait.map(|wait| Ended::Printed(format!("within {wait:?}"))),
        }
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
        Ok(self.take(what, job.wait, Transport::Package(PackageTarget::OpenXps)))
    }
    fn spool_bands(&mut self, job: &BandJob<'_>) -> Result<Spooled, Error> {
        let what = format!(
            "bands of {} to {} under {}",
            job.name,
            job.printer,
            ticket(job.ticket)
        );
        Ok(self.take(what, job.wait, Transport::GdiBands { png: job.png }))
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
    let mut done = Vec::new();
    let mut jobs = [
        PrintJob::open("fixture.pdf", bytes.to_vec(), None),
        PrintJob::open_confined("fixture.pdf", bytes, None, Some(worker())),
    ];
    for job in &mut jobs {
        let log = Log::default();
        job.set_system(Box::new(Queues {
            log: Arc::clone(&log),
            chooses,
            says,
            #[cfg(unix)]
            ends: None,
        }));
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

/// ADR 10613: the queue takes the job and the worker is ended before it can say so. The job is
/// reported as sent, with what is not known, and no later step sends it again.
#[cfg(unix)]
#[test]
fn a_job_in_the_queue_is_delivered_though_its_worker_dies() {
    let directory = std::env::temp_dir().join(format!("quorra-died-{}", std::process::id()));
    drop(std::fs::remove_dir_all(&directory));
    std::fs::create_dir_all(&directory).expect("a folder of this test's");
    let number = directory.join("number");
    let program = directory.join("worker");
    // Written by a process of its own, so that no other test's child holds it open for writing
    // while it is run.
    let written = std::process::Command::new("sh")
        .args(["-c", r#"printf '%s\n' "$1" > "$0" && chmod +x "$0""#])
        .arg(&program)
        .arg(format!(
            "#!/bin/sh\necho $$ > '{}'\nexec '{}' \"$@\"",
            number.display(),
            worker().display()
        ))
        .status()
        .expect("sh runs");
    assert!(written.success());
    for whole in [false, true] {
        let log = Log::default();
        let mut job = PrintJob::open_confined(
            "fixture.pdf",
            &fixtures::vector_page(),
            None,
            Some(&program),
        );
        job.set_system(Box::new(Queues {
            log: Arc::clone(&log),
            chooses: None,
            says: true,
            ends: Some(number.clone()),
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
