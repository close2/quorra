//! The window's conversion in the worker: run in a child, stopped by a kill, one at a time, and run
//! in this process only on a yes (ADRs 4441 to 4443).
//!
//! The conversions in the real worker run on every platform, Windows' under the interpreter's
//! layers (ADR 5389); the tests whose stand-in workers are shell scripts, or that read a process's
//! state under `/proc`, are Unix's.

use std::time::Instant;

use super::*;

/// The conversion every test asks for, which a one-page document reaches.
fn asked() -> Archiving {
    super::super::chosen("2b:at-least-a-scan").expect("a shipped profile")
}

fn document() -> pdf_syntax::FileBytes {
    super::super::tests::test_document().into()
}

/// Everything the converter says until the conversion ends, finished or stopped.
fn until_done(converter: &mut Converter) -> Vec<Arrived> {
    let began = Instant::now();
    let mut all = Vec::new();
    while began.elapsed() < Duration::from_secs(300) {
        let arrived = converter.collect();
        let done = arrived
            .iter()
            .any(|one| matches!(one, Arrived::Finished { .. } | Arrived::Stopped(_)));
        all.extend(arrived);
        if done {
            return all;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("the conversion did not end in 300 s: {all:#?}");
}

#[cfg(unix)]
/// A program that never greets: started as the worker, it is a conversion that is still running
/// whenever the test looks, which is what a stop is tested against.
fn a_worker_that_never_answers(test: &str) -> PathBuf {
    let directory =
        std::env::temp_dir().join(format!("viewer-host-runner-{}-{test}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a directory");
    let program = directory.join("quorra-transform-worker");
    crate::runnable::write_runnable(&program, "#!/bin/sh\nexec sleep 600\n").expect("the program");
    program
}

#[cfg(unix)]
/// The worker's process, once it has been spawned.
fn spawned(converter: &Converter) -> u32 {
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(30) {
        if let Some(process) = converter.process_id() {
            return process;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("no worker was spawned in 30 s");
}

#[cfg(unix)]
/// Whether `process` is still running: gone, or a zombie nobody has reaped yet, is not.
fn still_running(process: u32) -> bool {
    std::fs::read_to_string(format!("/proc/{process}/stat")).is_ok_and(|stat| {
        stat.rsplit_once(')')
            .is_some_and(|(_, rest)| !rest.trim_start().starts_with('Z'))
    })
}

/// A1751: a window's conversion runs in `quorra-transform-worker`, a process that is not the
/// window's, and its file comes back across the broker.
#[test]
fn a_conversion_runs_in_the_worker_and_its_file_comes_back() {
    crate::worker_programs::require(&crate::worker_programs::TRANSFORM);
    let mut converter = Converter::new();
    let said = converter
        .start(
            DocumentId(1),
            PathBuf::from("drive.pdf"),
            document(),
            asked(),
            None,
            None,
        )
        .expect("started");
    assert!(said.contains(WORKER_PROGRAM), "{said}");
    let arrived = until_done(&mut converter);
    let process = arrived
        .iter()
        .find_map(|one| match one {
            Arrived::Started(process) => Some(*process),
            _ => None,
        })
        .expect("the worker's process was said");
    assert_ne!(process, std::process::id());
    let Some(Arrived::Finished { converted, path }) = arrived.last() else {
        panic!("{arrived:#?}");
    };
    assert_eq!(path, &PathBuf::from("drive.pdf"));
    let written = converted.written.as_deref().expect("a file was written");
    assert!(written.starts_with(b"%PDF-"), "{:#?}", converted.lines);
    assert!(
        converted
            .lines
            .iter()
            .any(|line| line.contains("under the profile \"at-least-a-scan\"")),
        "{:#?}",
        converted.lines
    );
    assert!(!converter.is_running());
    assert_eq!(converter.interval(), None);
}

/// A stop kills the worker, says so, and nothing is written.
#[test]
#[cfg(unix)]
fn a_stop_ends_the_worker_and_writes_nothing() {
    let mut converter = Converter::with_worker(a_worker_that_never_answers("stop"));
    converter
        .start(
            DocumentId(1),
            PathBuf::from("drive.pdf"),
            document(),
            asked(),
            None,
            None,
        )
        .expect("started");
    let process = spawned(&converter);
    assert!(still_running(process));
    let said = converter.stop().expect("one was running");
    assert!(said.contains("nothing is written"), "{said}");
    let arrived = until_done(&mut converter);
    assert!(
        matches!(arrived.last(), Some(Arrived::Stopped(_))),
        "{arrived:#?}"
    );
    assert!(
        !arrived
            .iter()
            .any(|one| matches!(one, Arrived::Finished { .. })),
        "{arrived:#?}"
    );
    assert!(
        !still_running(process),
        "the worker {process} outlived its stop"
    );
    assert_eq!(converter.stop(), None, "nothing is left to stop");
}

/// **A conversion that finished in the moment before its stop is thrown away** (ADR 5485): the
/// worker's result is on the channel when the stop is asked for, the stop has said that nothing is
/// written, and what the window collects next is a stop, not a file.
#[cfg(unix)]
#[test]
fn a_result_that_arrives_before_the_stop_is_taken_is_thrown_away() {
    let mut converter =
        Converter::with_worker(a_worker_that_never_answers("finished-then-stopped"));
    converter
        .start(
            DocumentId(1),
            PathBuf::from("drive.pdf"),
            document(),
            asked(),
            None,
            None,
        )
        .expect("started");
    spawned(&converter);
    // What the conversion's thread sends when the worker ends before the stop reaches it.
    converter
        .sender
        .send(Arrived::Finished {
            path: PathBuf::from("drive.pdf"),
            converted: Converted {
                document: DocumentId(1),
                asked: asked(),
                written: Some(b"%PDF-2.0\n".to_vec()),
                lines: Vec::new(),
                json: None,
            },
        })
        .expect("the converter holds its receiver");
    let said = converter.stop().expect("one was running");
    assert!(said.contains("nothing is written"), "{said}");
    let arrived = converter.collect();
    assert!(
        !arrived
            .iter()
            .any(|one| matches!(one, Arrived::Finished { .. })),
        "{arrived:#?}"
    );
    assert!(
        matches!(arrived.last(), Some(Arrived::Stopped(line)) if line.starts_with("stopped:")),
        "{arrived:#?}"
    );
    assert!(!converter.is_running());
}

/// A second conversion while one runs is refused, and the sentence names the one running and the
/// key that stops it.
#[test]
#[cfg(unix)]
fn a_second_conversion_while_one_runs_is_refused_and_said() {
    let mut converter = Converter::with_worker(a_worker_that_never_answers("second"));
    let start = |converter: &mut Converter| {
        converter.start(
            DocumentId(1),
            PathBuf::from("drive.pdf"),
            document(),
            asked(),
            None,
            None,
        )
    };
    start(&mut converter).expect("the first starts");
    match start(&mut converter) {
        Err(NotStarted::Busy(said)) => {
            assert!(said.contains("one document at a time"), "{said}");
            assert!(said.contains(STOP_KEY), "{said}");
        }
        other => panic!("{other:?}"),
    }
    converter.stop();
    until_done(&mut converter);
    start(&mut converter).expect("the window is free again once it has stopped");
    converter.stop();
    until_done(&mut converter);
}

/// A missing worker asks; a no runs nothing and says so.
#[test]
fn a_missing_worker_asks_and_a_no_runs_nothing() {
    let mut converter =
        Converter::with_worker(PathBuf::from("/nonexistent/quorra-transform-worker"));
    let question = match converter.start(
        DocumentId(1),
        PathBuf::from("drive.pdf"),
        document(),
        asked(),
        None,
        None,
    ) {
        Err(NotStarted::WorkerMissing(question)) => question,
        other => panic!("{other:?}"),
    };
    assert!(
        question.reasons.contains("unconfined"),
        "{}",
        question.reasons
    );
    assert!(!converter.is_running());
    let said = converter.answer_unconfined(false, None);
    assert!(said.starts_with("nothing was converted"), "{said}");
    assert!(!converter.is_running());
    assert!(converter.collect().is_empty());
    assert_eq!(converter.interval(), None);
}

/// A missing worker asks; a yes converts in this process, and says that it did.
#[test]
fn a_missing_worker_asks_and_a_yes_converts_here() {
    let mut converter =
        Converter::with_worker(PathBuf::from("/nonexistent/quorra-transform-worker"));
    let started = converter.start(
        DocumentId(1),
        PathBuf::from("drive.pdf"),
        document(),
        asked(),
        None,
        None,
    );
    assert!(matches!(started, Err(NotStarted::WorkerMissing(_))));
    let said = converter.answer_unconfined(true, None);
    assert!(said.contains("in this process, unconfined"), "{said}");
    let arrived = until_done(&mut converter);
    let Some(Arrived::Finished { converted, .. }) = arrived.last() else {
        panic!("{arrived:#?}");
    };
    assert!(converted.written.is_some(), "{:#?}", converted.lines);
}

/// The sinks' commit and take-back (ADRs 3812, 4375), on this side: a pass's outputs reach the window only at its commit, and an
/// output taken back is not among them.
#[test]
fn a_pass_reaches_the_window_only_at_its_commit() {
    let committed = Arc::new(Mutex::new(Vec::new()));
    let staged = Staged::holding(MOST_HELD, Arc::clone(&committed));
    staged
        .open("archive.pdf")
        .expect("open")
        .write_all(b"%PDF-")
        .expect("write");
    staged
        .open("taken-back.pdf")
        .expect("open")
        .write_all(b"part")
        .expect("write");
    assert!(
        committed.lock().expect("lock").is_empty(),
        "nothing before the commit"
    );
    staged.discard("taken-back.pdf").expect("taken back");
    staged.commit().expect("commit");
    assert_eq!(
        *committed.lock().expect("lock"),
        vec![("archive.pdf".to_owned(), b"%PDF-".to_vec())]
    );
    let dropped = Staged::holding(MOST_HELD, Arc::new(Mutex::new(Vec::new())));
    dropped
        .open("archive.pdf")
        .expect("open")
        .write_all(b"%PDF-")
        .expect("write");
    let kept = Arc::clone(&dropped.committed);
    drop(dropped);
    assert!(
        kept.lock().expect("lock").is_empty(),
        "a pass never committed leaves nothing"
    );
}

#[cfg(unix)]
/// The worker as the command line finds it, behind a script that leaves a mark before it becomes
/// the worker: the mark is the proof that the conversion started the program, and the `exec`
/// keeps the transport's descriptors, so what runs after it is the worker itself.
fn a_worker_that_leaves_a_mark(test: &str) -> (PathBuf, PathBuf) {
    let worker = crate::worker_programs::require(&crate::worker_programs::TRANSFORM);
    let directory =
        std::env::temp_dir().join(format!("viewer-host-runner-{}-{test}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a directory");
    let mark = directory.join("started");
    let _ = std::fs::remove_file(&mark);
    let program = directory.join("quorra-transform-worker");
    crate::runnable::write_runnable(
        &program,
        format!(
            "#!/bin/sh\necho $$ > '{}'\nexec '{}' \"$@\"\n",
            mark.display(),
            worker.display()
        ),
    )
    .expect("the program");
    (program, mark)
}

/// ADR 4553: the C library's session call converts in the worker too, waited for on the calling
/// thread, and hands back the file, the report's lines and the JSON with its `profile` field.
#[test]
#[cfg(unix)]
fn a_waited_conversion_runs_in_the_worker_and_hands_back_the_file_lines_and_json() {
    let (program, mark) = a_worker_that_leaves_a_mark("waited");
    let worker = Converter::with_worker(program);
    let converted = worker.convert_and_wait(DocumentId(1), document(), asked(), None);
    let process: u32 = std::fs::read_to_string(&mark)
        .expect("the worker was started")
        .trim()
        .parse()
        .expect("a process number");
    assert_ne!(process, std::process::id());
    let written = converted.written.as_deref().expect("a file was written");
    assert!(written.starts_with(b"%PDF-"), "{:#?}", converted.lines);
    assert!(
        converted.lines[0].contains("under the profile \"at-least-a-scan\""),
        "{:#?}",
        converted.lines
    );
    let json = converted.json.as_deref().expect("the JSON report");
    assert!(json.contains("\"profile\": \"at-least-a-scan\""), "{json}");
    assert!(
        converted.lines.len() > 1
            && !converted
                .lines
                .iter()
                .any(|line| line.contains("\"profile\":")),
        "the human report beside the JSON, not the JSON again: {:#?}",
        converted.lines
    );
}

/// ADR 4553: a missing worker is said and nothing is converted — a library has a caller rather
/// than a person to accept the unconfined route, so it never takes it.
#[test]
fn a_waited_conversion_with_no_worker_converts_nothing_and_says_why() {
    let missing = Converter::with_worker(PathBuf::from("/nonexistent/quorra-transform-worker"));
    let converted = missing.convert_and_wait(DocumentId(1), document(), asked(), None);
    assert!(converted.written.is_none());
    assert!(converted.json.is_none());
    let last = converted.lines.last().expect("a line");
    assert!(
        last.contains(WORKER_PROGRAM) && last.contains("not found"),
        "{:#?}",
        converted.lines
    );
}

/// ADR 4554: a document behind §7.6.4.1's user password converts in the worker with the password
/// it was opened with, which crosses on the descriptor the worker is told of and nowhere else —
/// and without it the worker's open is refused, as the in-process open is.
#[test]
fn an_encrypted_document_converts_in_the_worker_under_its_password() {
    const PASSWORD: &str = "kestrel-4554";
    crate::worker_programs::require(&crate::worker_programs::TRANSFORM);
    let bytes = super::super::tests::encrypted(&super::super::tests::test_document(), PASSWORD);
    let converter = Converter::new();
    let refused = converter.convert_and_wait(DocumentId(1), bytes.clone().into(), asked(), None);
    assert!(refused.written.is_none(), "{:#?}", refused.lines);
    let opened = converter.convert_and_wait(
        DocumentId(1),
        bytes.into(),
        asked(),
        Some(Secret::from(PASSWORD.to_owned())),
    );
    // Past the open: ISO 19005-2 section 6.1.3's site is judged only of a file that was decrypted.
    assert!(
        opened
            .lines
            .iter()
            .any(|line| line.contains("file-structure/no-encryption")),
        "{:#?}",
        opened.lines
    );
    assert!(
        !opened.lines.iter().any(|line| line.contains(PASSWORD))
            && !opened.json.as_deref().unwrap_or("").contains(PASSWORD),
        "the password is said nowhere: {:#?}",
        opened.lines
    );
}

/// The workers `tools/conformance/test-support/worker_programs.rs` looks for are the ones the
/// packages that build them name, so a renamed program is a failure here and never a test that
/// waits for a program that no longer exists (ADR 4750).
#[test]
fn the_workers_a_test_requires_are_the_ones_their_packages_name() {
    use crate::worker_programs::{MEDIA, TRANSFORM};
    assert_eq!(
        (MEDIA.program, MEDIA.variable),
        (
            pdf_media_worker::WORKER_PROGRAM,
            pdf_media_worker::WORKER_PATH_VARIABLE
        )
    );
    assert_eq!(
        (TRANSFORM.program, TRANSFORM.variable),
        (WORKER_PROGRAM, WORKER_PATH_VARIABLE)
    );
}

/// Review 3208's B14: what a window keeps of a worker's words is bounded by the window: a line is
/// a sentence long however long the worker makes it, and past a stated count the lines are counted
/// rather than kept.
#[test]
fn a_worker_s_words_are_kept_to_the_window_s_bound() {
    let (sender, arrived) = channel();
    let mut said = Said {
        sender,
        partial: String::new(),
        cut: false,
        lines: Vec::new(),
        left_out: 0,
        wake: None,
    };
    for _ in 0..1000 {
        said.text(&"é".repeat(1000));
        assert!(said.partial.len() <= crate::untrusted::SENTENCE_BYTES + 2);
    }
    said.text("\nshort\r\n");
    assert_eq!(said.lines.len(), 2);
    assert!(said.lines[0].len() <= crate::untrusted::SENTENCE_BYTES);
    assert!(said.lines[0].ends_with('…'));
    assert_eq!(said.lines[1], "short");
    for _ in 0..MOST_LINES {
        said.text("again\n");
    }
    said.flush();
    assert_eq!(said.lines.len(), MOST_LINES + 1);
    assert_eq!(said.lines[MOST_LINES], "2 more lines are left out");
    assert_eq!(arrived.try_iter().count(), MOST_LINES + 1);
}

/// Review 3208's B14: the outputs a pass holds in a window's memory have a ceiling together, and
/// one taken back gives its bytes back.
#[test]
fn a_pass_holds_no_more_than_the_window_s_bound() {
    let staged = Staged::holding(8, Arc::new(Mutex::new(Vec::new())));
    let mut first = staged.open("first.pdf").expect("open");
    first.write_all(b"12345").expect("within the bound");
    let mut second = staged.open("second.pdf").expect("open");
    let refused = second.write_all(b"6789").expect_err("past the bound");
    assert_eq!(refused.kind(), std::io::ErrorKind::QuotaExceeded);
    staged.discard("first.pdf").expect("taken back");
    second.write_all(b"6789").expect("there is room again");
}
