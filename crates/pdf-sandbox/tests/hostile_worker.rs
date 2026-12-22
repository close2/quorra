//! A decoder's worker that does what a taken-over one may: stops reading, closes its output and
//! goes on, or writes an escape sequence to its standard error. Each costs its parent a named
//! refusal within the allowance, and nothing of the parent's.
//!
//! The worker is a script in the worker's place that greets with the real worker's own bytes, so
//! that the parent takes it for one. Its path is an environment variable, so each check runs in a
//! child copy of this test binary with the variable set for that process alone (`reaping.rs`'s
//! arrangement), and the parent reads what it prints. The parent under test starts, kills and reaps
//! the script; nothing here signals a process it did not start.
//!
//! Linux only: the last test reads `/proc`, and the greeting is the platform's worker's.
#![cfg(target_os = "linux")]
#![expect(
    clippy::expect_used,
    reason = "a test that cannot set itself up has failed, and the message is its report"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::Duration;

#[path = "../../../tools/conformance/test-support/runnable.rs"]
mod runnable;

use pdf_sandbox::{
    CcittParameters, DctComponents, DctParameters, Decoded, JpegOutput, Request, Sandbox,
    SandboxError, WORKER_PATH_VARIABLE,
};

/// Tells the child copy of this binary it is the inner half, and the folder its worker is in.
const INNER: &str = "PDF_SANDBOX_HOSTILE_INNER";

/// The bytes the real worker greets with: what it writes before it is asked anything, which is all
/// it writes where nothing asks.
fn greeting() -> Vec<u8> {
    let mut worker = Command::new(env!("CARGO_BIN_EXE_pdf-sandbox-worker"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("the worker starts");
    // Nothing is asked: its input ends.
    drop(worker.stdin.take());
    let said = worker.wait_with_output().expect("the worker ends").stdout;
    assert!(!said.is_empty(), "the worker greets before it is asked");
    said
}

/// A worker that greets and then runs `script`, in a directory of its own, the first time it is
/// started, and is the real worker every time after.
fn worker_that(script: &str, folder: &Path) -> PathBuf {
    let bytes = folder.join("greeting");
    std::fs::write(&bytes, greeting()).expect("the temporary directory takes a file");
    let program = folder.join("worker.sh");
    runnable::write_runnable(
        &program,
        format!(
            "#!/bin/sh\nmkdir '{}' 2>/dev/null || exec '{}' \"$@\"\ncat '{}'\n{script}\n",
            folder.join("started").display(),
            env!("CARGO_BIN_EXE_pdf-sandbox-worker"),
            bytes.display()
        ),
    )
    .expect("the temporary directory takes a runnable script");
    program
}

/// Runs `test`'s inner half with `script`'s worker in the worker's place.
///
/// Under `timeout`, so that a parent that waits for good fails this test and does not hang it.
fn inner_run(test: &str, script: &str) -> Output {
    let folder = tempfile::tempdir().expect("a temporary directory");
    let output = Command::new("timeout")
        .args(["--signal=KILL", "60"])
        .arg(std::env::current_exe().expect("this test binary has a path"))
        .env(WORKER_PATH_VARIABLE, worker_that(script, folder.path()))
        .env(INNER, folder.path())
        .args(["--exact", test, "--nocapture"])
        .output()
        .expect("this test binary runs its own inner half");
    assert!(
        output.status.success(),
        "the inner run did not end within a minute, or failed ({}):\n{}{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

/// The refusal an inner half printed.
fn printed_refusal(output: &Output) -> String {
    let said = String::from_utf8_lossy(&output.stdout);
    said.lines()
        .find_map(|line| line.split_once("refusal=").map(|(_, refusal)| refusal))
        .expect("the inner run prints its refusal")
        .to_owned()
}

/// What a CCITT decode of `bytes` of data is refused with, given a tenth of a second of processor
/// time: a second of wall clock for a worker that spends none.
fn decode(bytes: usize) -> SandboxError {
    refused(&Sandbox::with_timeout(Duration::from_millis(100)), bytes)
}

/// As [`decode`], of `sandbox`.
fn refused(sandbox: &Sandbox, bytes: usize) -> SandboxError {
    let data = vec![0u8; bytes];
    sandbox
        .decode(&Request::Ccitt {
            data: &data,
            parameters: CcittParameters::default(),
        })
        .expect_err("this worker answers nothing")
}

/// A worker that stops reading holds the request's write, which the socket cannot take whole, to
/// the request's allowance.
#[test]
fn a_worker_that_does_not_read_its_request_is_given_up() {
    if std::env::var_os(INNER).is_some() {
        let refusal = decode(4 << 20);
        assert!(
            matches!(refusal, SandboxError::Stalled { .. }),
            "{refusal:?}"
        );
        return;
    }
    inner_run(
        "a_worker_that_does_not_read_its_request_is_given_up",
        "exec sleep 600",
    );
}

/// A worker that closes its output and goes on is ended, and not waited for as one on its way out.
#[test]
fn a_worker_that_closes_its_output_and_goes_on_is_ended() {
    if std::env::var_os(INNER).is_some() {
        let refusal = decode(16);
        assert!(
            matches!(refusal, SandboxError::WorkerDied { .. }),
            "{refusal:?}"
        );
        return;
    }
    // A byte of the request is read first, so that the output closes on an open question.
    inner_run(
        "a_worker_that_closes_its_output_and_goes_on_is_ended",
        "dd bs=1 count=1 of=/dev/null 2>/dev/null\nexec sleep 600 >&-",
    );
}

/// What a worker writes to its standard error reaches this process's own escaped, and the refusal
/// that reports the worker's end carries it.
#[test]
fn a_worker_s_words_are_escaped_and_kept_for_its_refusal() {
    if std::env::var_os(INNER).is_some() {
        println!("refusal={}", decode(16));
        return;
    }
    let output = inner_run(
        "a_worker_s_words_are_escaped_and_kept_for_its_refusal",
        r"dd bs=1 count=1 of=/dev/null 2>/dev/null
printf '\033]52;c;aGk=\007' >&2
exit 7",
    );
    let shown = r"\u{1b}]52;c;aGk=\u{7}";
    for (name, stream) in [("output", &output.stdout), ("error", &output.stderr)] {
        assert!(
            !stream.contains(&0x1b),
            "an escape reached the standard {name}: {}",
            String::from_utf8_lossy(stream).escape_debug()
        );
    }
    assert!(String::from_utf8_lossy(&output.stderr).contains(shown));
    let refusal = printed_refusal(&output);
    assert!(refusal.contains("exited with status 7"), "{refusal}");
    assert!(refusal.contains(shown), "{refusal}");
}

/// A worker that dies while its request is still being written is reported by how it ended and what
/// it said, as one that dies before it answers is, and not as a pipe that closed.
#[test]
fn a_worker_that_dies_while_it_is_written_to_says_how() {
    if std::env::var_os(INNER).is_some() {
        println!("refusal={}", decode(4 << 20));
        return;
    }
    let output = inner_run(
        "a_worker_that_dies_while_it_is_written_to_says_how",
        "dd bs=1 count=1 of=/dev/null 2>/dev/null\necho enough >&2\nexit 7",
    );
    let refusal = printed_refusal(&output);
    assert!(refusal.contains("exited with status 7"), "{refusal}");
    assert!(refusal.contains("saying: enough"), "{refusal}");
}

/// A worker that closes its input and goes on is ended, and its parent is told by an error: the
/// send that hands a frame's region over raises no `SIGPIPE`, which would end a host with a C
/// `main`, where the standard library has not had it ignored.
#[test]
fn a_worker_that_closes_its_input_ends_no_parent() {
    if let Some(folder) = std::env::var_os(INNER) {
        // SAFETY: the default action is what a C program starts with, and no handler is installed.
        unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) };
        let sandbox = Sandbox::with_timeout(Duration::from_millis(100));
        sandbox.confinement().expect("the script greets");
        let closed = Path::new(&folder).join("closed");
        while !closed.exists() {
            std::thread::sleep(Duration::from_millis(5));
        }
        // A start of image and a baseline frame header: eight by eight, one component.
        let frame = [
            0xFF, 0xD8, 0xFF, 0xC0, 0, 11, 8, 0, 8, 0, 8, 1, 1, 0x11, 0, 0xFF, 0xD9,
        ];
        let refusal = sandbox.decode(&Request::Jpeg {
            data: &frame,
            colour_transform: None,
            output: JpegOutput::Raster,
            alone: true,
        });
        assert!(
            matches!(refusal, Err(SandboxError::WorkerDied { .. })),
            "{refusal:?}"
        );
        return;
    }
    inner_run(
        "a_worker_that_closes_its_input_ends_no_parent",
        "exec <&-\n: > \"${0%/*}/closed\"\nexec sleep 600",
    );
}

/// A worker given up at its deadline is gone with its half-written request, and the next request is
/// a new worker's, which answers it and the one after.
#[test]
fn the_request_after_a_given_up_worker_is_answered_by_another() {
    if std::env::var_os(INNER).is_some() {
        let sandbox = Sandbox::with_timeout(Duration::from_millis(500));
        let refusal = refused(&sandbox, 4 << 20);
        assert!(
            matches!(refusal, SandboxError::Stalled { .. }),
            "{refusal:?}"
        );
        for _ in 0..2 {
            let answer = sandbox.decode(&Request::Dct {
                samples: &[128; 64],
                parameters: DctParameters {
                    width: 8,
                    height: 8,
                    components: DctComponents::Gray,
                    quality: 80,
                },
            });
            assert!(matches!(answer, Ok(Decoded::Dct(_))), "{answer:?}");
        }
        return;
    }
    inner_run(
        "the_request_after_a_given_up_worker_is_answered_by_another",
        "exec sleep 600",
    );
}

/// The real worker's standard error is a pipe, whatever this process's own is: a terminal it could
/// read what is typed from, or a file its first word would end it for.
#[test]
fn the_worker_s_standard_error_is_a_pipe_of_its_own() {
    let sandbox = Sandbox::shared();
    sandbox.confinement().expect("the worker starts");
    let me = std::process::id().to_string();
    let workers: Vec<PathBuf> = std::fs::read_dir("/proc")
        .expect("Linux has a /proc")
        .flatten()
        .map(|entry| entry.path())
        .filter(|process| {
            std::fs::read_to_string(process.join("stat")).is_ok_and(|stat| {
                // `pid (comm) state ppid …`, the command name possibly holding parentheses.
                stat.rsplit_once(')')
                    .and_then(|(_, rest)| rest.split_whitespace().nth(1).map(|ppid| ppid == me))
                    == Some(true)
                    && stat.contains("(pdf-sandbox-wor")
            })
        })
        .collect();
    assert!(!workers.is_empty(), "the shared sandbox keeps its worker");
    let own = std::fs::read_link("/proc/self/fd/2").expect("this process has a standard error");
    for worker in workers {
        let theirs = std::fs::read_link(worker.join("fd/2")).expect("the worker's is readable");
        assert!(
            theirs.to_string_lossy().starts_with("pipe:"),
            "{}",
            theirs.display()
        );
        assert_ne!(theirs, own);
    }
}
