//! A worker whose input has closed is a worker that died, and its host is told so whenever its
//! exit status arrives (ADR 10114).
//!
//! A killed worker's socket closes before its status can be read. No test can hold a real death
//! between the two, so the worker here is a script that closes its input and stays: whatever the
//! scheduler does, the host's write fails while there is no status, which is that moment made to
//! last. The host starts, kills and reaps the script; nothing here signals a process.
#![cfg(unix)]
#![expect(
    clippy::expect_used,
    reason = "a test that cannot set itself up has failed, and the message is its report"
)]

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use confined_transport::{Canceller, Host, TransportError, greeting};
use pdf_sandbox::lockdown::{Confinement, LandlockLevel, SystemCalls};

#[path = "../../../tools/conformance/test-support/runnable.rs"]
mod runnable;

const IDENTITY: greeting::Identity = greeting::Identity::new(b"CLOSEDIN", "00000000000000c1");

/// How long the worker stays after it has closed its input: past [`SOON`] by far, so that a host
/// that waited for it to leave of itself fails.
const STAYS: u32 = 600;

/// How long an answer may take before the test calls the host held: a bound on a hang, and no
/// margin the property depends on.
const SOON: Duration = Duration::from_secs(60);

/// A worker that greets, runs `script`, closes its input, says so by making `closed`, and stays.
fn worker_that_closes_its_input(folder: &Path, script: &str) -> PathBuf {
    let unconfined = Confinement {
        landlock: LandlockLevel::Unavailable,
        address_space_limit: 0,
        system_calls: SystemCalls::Unfiltered,
    };
    let said = folder.join("greeting");
    std::fs::write(&said, greeting::encode(&IDENTITY, unconfined)).expect("the greeting");
    let program = folder.join("worker.sh");
    runnable::write_runnable(
        &program,
        format!(
            "#!/bin/sh\ncat '{}'\n{script}\nexec 0<&-\n: > '{}'\nexec sleep {STAYS}\n",
            said.display(),
            folder.join("closed").display(),
        ),
    )
    .expect("the script, runnable");
    program
}

/// What `asked` comes to on a thread of its own, or a failure where it does not come.
fn soon(
    mut host: Host,
    asked: impl FnOnce(&mut Host) -> Result<(), TransportError> + Send + 'static,
) -> TransportError {
    let (answered, answer) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = answered.send(asked(&mut host));
    });
    answer
        .recv_timeout(SOON)
        .expect("the host is answered, and not held by a worker that stays")
        .expect_err("nobody reads what is written")
}

/// A message to a worker whose input is closed and whose status is not there finds it dead, so
/// that the host's caller starts another; and it is told soon, though the worker would stay.
#[test]
fn a_worker_whose_input_closed_before_its_status_is_there_has_died() {
    let folder = tempfile::tempdir().expect("a temporary directory");
    let program = worker_that_closes_its_input(folder.path(), "");
    let host = Host::start(&program, &IDENTITY, &Canceller::new()).expect("it greets");
    let since = Instant::now();
    while !folder.path().join("closed").exists() {
        assert!(since.elapsed() < SOON, "the worker never closed its input");
        std::thread::sleep(Duration::from_millis(2));
    }
    let error = soon(host, |host| host.send(1, b"a question", None));
    assert!(
        matches!(&error, TransportError::WorkerDied { detail } if detail == "killed by signal 9"),
        "{error:?}"
    );
}

/// The same where the input closes on a message half read, which the socket may report as a reset
/// connection rather than as a closed pipe.
#[test]
fn a_worker_whose_input_closed_on_a_message_half_read_has_died() {
    let folder = tempfile::tempdir().expect("a temporary directory");
    let program =
        worker_that_closes_its_input(folder.path(), "dd bs=1 count=1 of=/dev/null 2>/dev/null");
    let host = Host::start(&program, &IDENTITY, &Canceller::new()).expect("it greets");
    // Past what the socket holds, so the write is still under way when the input closes.
    let error = soon(host, |host| host.send(1, &vec![0; 16 << 20], None));
    assert!(
        matches!(error, TransportError::WorkerDied { .. }),
        "{error:?}"
    );
}
