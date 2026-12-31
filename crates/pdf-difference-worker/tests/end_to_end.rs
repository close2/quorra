//! The comparison through its worker: what it finds, and what it says where the worker does not come
//! back.
//!
//! The documents are `pdf-difference`'s own, whose findings that crate's tests derive; here they are
//! only held to be the same behind the lock.
#![expect(clippy::unwrap_used, reason = "a test's document is made by the test")]

#[path = "../../pdf-difference/tests/support/changed_documents.rs"]
#[expect(
    dead_code,
    reason = "the documents are another crate's test support, and this test takes a few of them"
)]
mod changed_documents;

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use changed_documents::{Sample, beyond_the_trial, changed};
use pdf_difference::{Baselines, Budget, CannotSay, Report, Survey};
use pdf_difference_worker::{Asked, Comparison};
use pdf_syntax::{Document, FileBytes};

/// The worker program Cargo built beside this test.
const WORKER: &str = env!("CARGO_BIN_EXE_pdf-difference-worker");

/// Past anything these documents take on a busy machine.
const LONG: Duration = Duration::from_mins(3);

fn sample(name: &str) -> Sample {
    changed()
        .into_iter()
        .chain(beyond_the_trial())
        .find(|sample| sample.name.starts_with(name))
        .unwrap()
}

fn asked(sample: &Sample) -> Asked {
    Asked {
        program: Some(PathBuf::from(WORKER)),
        ..Asked::of(FileBytes::from(sample.bytes.clone()), None)
    }
}

fn started(asked: Asked) -> (Comparison, Receiver<()>) {
    let (sender, woken) = channel();
    let comparison = Comparison::start(asked, move || {
        let _ = sender.send(());
    });
    (comparison, woken)
}

/// Collects until `enough` is so of the report.
fn collected(
    (comparison, woken): &mut (Comparison, Receiver<()>),
    enough: impl Fn(&Report) -> bool,
) {
    while !enough(comparison.report()) {
        assert!(
            woken.recv_timeout(LONG).is_ok(),
            "it is over: {:?}",
            comparison.why_ended()
        );
        comparison.collect();
    }
}

fn is_over(report: &Report) -> bool {
    !report.is_coming()
}

/// Behind the lock the same is found as before it: words, a font's, a scan's digit, a picture stored
/// with loss, and a page that was put in, for the picture decoders are in the worker (ADR 11435).
#[test]
fn what_is_found_behind_the_lock_is_what_is_found_before_it() {
    for name in ["22-", "36-", "fine-scan-with-loss-and-one-digit", "30-"] {
        let sample = sample(name);
        let mut running = started(asked(&sample));
        collected(&mut running, is_over);
        let (comparison, _) = running;
        assert_eq!(comparison.why_ended(), None, "{name}");

        let plenty = Budget::default();
        let document = Document::open(sample.bytes.as_slice()).unwrap();
        let baselines = Baselines::of(&document, &plenty);
        let mut here = Report::default();
        here.surveyed(Survey::of(&baselines));
        for page in baselines.pages_to_look_at() {
            here.seen(page, baselines.look(&document, page, &plenty));
        }
        assert_eq!(comparison.report().changes(), here.changes(), "{name}");
        assert_eq!(
            comparison.report().cannot_say(),
            CannotSay::Nothing,
            "{name}"
        );
        assert!(!here.changes().is_empty(), "{name}");
    }
}

/// A file on disk crosses as its open file where the platform has such a crossing.
#[test]
fn a_file_on_disk_is_compared_without_being_read_whole_by_the_window() {
    let sample = sample("21-");
    let path = std::env::temp_dir().join(format!("quorra-difference-{}.pdf", std::process::id()));
    std::fs::write(&path, &sample.bytes).unwrap();
    let bytes = FileBytes::on_disk(&path);
    std::fs::remove_file(&path).unwrap();
    let mut running = started(Asked {
        bytes: bytes.unwrap(),
        ..asked(&sample)
    });
    collected(&mut running, is_over);
    assert!(!running.0.report().at_least());
}

/// No worker, a program that is none, and a document that does not open: it cannot be said, once, and
/// the reason is there for a log.
#[test]
fn without_a_worker_nothing_is_said_to_be_unchanged() {
    let sample = sample("20-");
    let nowhere = Asked {
        program: Some(PathBuf::from("/nonexistent/worker")),
        ..asked(&sample)
    };
    let no_document = Asked {
        bytes: FileBytes::from(b"no document".to_vec()),
        ..asked(&sample)
    };
    let no_time = Asked {
        bounds: pdf_difference_worker::Bounds {
            an_answer: Duration::ZERO,
            ..pdf_difference_worker::Bounds::default()
        },
        ..asked(&sample)
    };
    for asked in [nowhere, no_document, no_time] {
        let mut running = started(asked);
        collected(&mut running, is_over);
        let report = running.0.report();
        assert_eq!(report.cannot_say(), CannotSay::TheDocument);
        assert!(!report.is_unchanged() && report.at_least());
        assert!(running.0.why_ended().is_some());
    }
}

/// A worker that is lost on a page leaves that page unsaid and what was found before it standing.
#[cfg(unix)]
#[test]
fn a_page_that_ends_its_worker_is_one_of_which_it_cannot_be_said() {
    let mut running = started(asked(&sample("every-square-moved")));
    collected(&mut running, |report| report.survey().is_some());
    let worker = running.0.process_id().unwrap();
    let killed = std::process::Command::new("kill")
        .args(["-KILL", &worker.to_string()])
        .status()
        .unwrap();
    assert!(killed.success());
    collected(&mut running, is_over);
    assert_eq!(running.0.report().cannot_say(), CannotSay::Pages(vec![0]));
    assert!(!running.0.report().is_unchanged());
}

/// A window that lets go of a comparison leaves no worker behind.
#[cfg(target_os = "linux")]
#[test]
fn letting_go_ends_the_worker() {
    let mut running = started(asked(&sample("every-square-moved")));
    collected(&mut running, |report| report.survey().is_some());
    let worker = running.0.process_id().unwrap();
    let (comparison, woken) = running;
    drop(comparison);
    // The thread goes with its worker, and the channel's end with the thread.
    while woken.recv_timeout(LONG).is_ok() {}
    assert!(!std::path::Path::new(&format!("/proc/{worker}")).exists());
}
