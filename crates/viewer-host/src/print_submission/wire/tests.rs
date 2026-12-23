//! What ends the sending of a request, by a clock and a socket that only these tests move.

use std::cell::Cell;
use std::io::{self, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use ureq::unversioned::transport::{NextTimeout, time};
use ureq::{Error, Timeout};

use super::{Clock, LONGEST, Watch, send};

/// A clock that moves only as far as it is waited on.
struct Waited {
    /// Where it began.
    began: Instant,
    /// How long it has been waited on.
    passed: Cell<Duration>,
}

impl Waited {
    /// A clock nobody has waited on.
    fn new() -> Self {
        Self {
            began: Instant::now(),
            passed: Cell::new(Duration::ZERO),
        }
    }
}

impl Clock for Waited {
    fn now(&self) -> Instant {
        self.began
            .checked_add(self.passed.get())
            .expect("an hour from now")
    }

    fn pause(&self, wait: Duration) {
        self.passed.set(self.passed.get().saturating_add(wait));
    }
}

/// A socket whose other end takes `taken` bytes once every `every`, by the clock of the sending.
struct Reader<'c> {
    /// The clock.
    clock: &'c Waited,
    /// How long it takes nothing for after each time it did.
    every: Duration,
    /// How much it takes then.
    taken: usize,
    /// When it last took some.
    last: Duration,
    /// Everything it took.
    has: Vec<u8>,
    /// Raised once it has something, where a test asks for that.
    recall: Option<Arc<AtomicBool>>,
}

impl<'c> Reader<'c> {
    /// One that has taken nothing yet.
    fn new(clock: &'c Waited, every: Duration, taken: usize) -> Self {
        Self {
            clock,
            every,
            taken,
            last: Duration::ZERO,
            has: Vec::new(),
            recall: None,
        }
    }
}

impl Write for Reader<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let now = self.clock.passed.get();
        if now.saturating_sub(self.last) < self.every {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        self.last = now;
        let taken = self.taken.min(bytes.len());
        self.has.extend_from_slice(&bytes[..taken]);
        if let Some(recall) = &self.recall {
            recall.store(true, Ordering::Relaxed);
        }
        Ok(taken)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The upload's own limit, `seconds` from now.
fn within(seconds: u64) -> NextTimeout {
    NextTimeout {
        after: time::Duration::from_secs(seconds),
        reason: Timeout::SendBody,
    }
}

/// Five minutes, the most the watch below lets a printer take nothing.
const STALL: Duration = Duration::from_secs(300);

/// A watch over a request nobody has recalled.
fn watch() -> Watch {
    Watch::new(Arc::default(), STALL)
}

/// A printer that takes a little every four minutes has the whole request after forty, where one
/// that stops is given up after five minutes and not after the hours the size would allow; and
/// between the two stands the limit of the upload.
#[test]
fn a_slow_printer_is_waited_for_and_one_that_has_stopped_is_not() {
    let four_minutes = Duration::from_secs(240);
    let request: Vec<u8> = (0..100).collect();

    let clock = Waited::new();
    let mut slow = Reader::new(&clock, four_minutes, 10);
    let slow_watch = watch();
    send(&mut slow, &request, within(36_000), &slow_watch, &clock).expect("it has it all");
    assert_eq!(slow.has, request);
    let took = clock.passed.get();
    assert!(took >= four_minutes * 10 && took < four_minutes * 10 + LONGEST * 10);

    let clock = Waited::new();
    let mut stopped = Reader::new(&clock, Duration::MAX, 0);
    let stopped_watch = watch();
    stopped_watch.read_out();
    let error = send(
        &mut stopped,
        &request,
        within(36_000),
        &stopped_watch,
        &clock,
    )
    .expect_err("it takes nothing");
    assert_eq!(
        error.to_string(),
        "io: the printer has taken nothing for 300 seconds"
    );
    assert!(clock.passed.get() < STALL + LONGEST);
    // The last of it was read and not sent, so the printer has no job.
    assert!(!stopped_watch.may_be_whole());

    let clock = Waited::new();
    let mut slow = Reader::new(&clock, four_minutes, 10);
    let error = send(&mut slow, &request, within(600), &watch(), &clock)
        .expect_err("it is slower than the upload is waited for");
    assert!(
        matches!(error, Error::Timeout(Timeout::SendBody)),
        "{error}"
    );
    assert_eq!(slow.has.len(), 20);
}

/// A recall ends the sending at the next look, which is at most a twentieth of a second off, and
/// the bytes that are left are not sent. Once an answer is waited for it ends nothing: the printer
/// has the request, and what TLS then sends of its own must reach it.
#[test]
fn a_recall_ends_the_sending_and_not_the_answer() {
    let recall = Arc::new(AtomicBool::new(false));
    let recalled = Watch::new(Arc::clone(&recall), STALL);
    let clock = Waited::new();
    let second = Duration::from_secs(1);
    let mut printer = Reader {
        recall: Some(recall),
        ..Reader::new(&clock, second, 10)
    };
    recalled.read_out();
    let error = send(&mut printer, &[7; 100], within(600), &recalled, &clock)
        .expect_err("the job is not wanted");
    assert_eq!(error.to_string(), "io: the job was stopped as it was sent");
    assert_eq!(printer.has.len(), 10);
    assert!(clock.passed.get() < second + LONGEST);
    assert!(!recalled.may_be_whole());

    let answered = Watch::new(Arc::new(AtomicBool::new(true)), STALL);
    answered.read_out();
    answered.answering.store(true, Ordering::Relaxed);
    let mut printer = Reader::new(&clock, Duration::ZERO, 10);
    send(&mut printer, &[7; 100], within(600), &answered, &clock).expect("it is sent");
    assert_eq!(printer.has.len(), 100);
    assert!(answered.may_be_whole());
}
