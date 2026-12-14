//! One hostile-shape harness: a test's body run alone in a child process under a processor-time,
//! a memory and a stack bound, and builders for the four shapes a hostile file keeps using
//! (review 2498's construction C8, ADR 4325).
//!
//! `CLAUDE.md` principle 3: "Memory safety is not enough. Explicit memory and time budgets guard
//! against decompression bombs, xref cycles, and pathological content — Rust does not prevent
//! resource exhaustion." The seven audits of reviews 2490 to 2497 found the bounds that are
//! missing, and every one of their tests needs the same three instruments, which a test binary
//! does not have on its own:
//!
//! - **A child process.** A stack overflow is an abort, and an abort ends the test binary with
//!   every test still in it. [`in_a_child`] re-runs the calling test alone in a fresh copy of its
//!   own binary, so a crash fails that one test, by name, with the child's last lines of standard
//!   error, and the counts below are that test's alone.
//! - **A processor-time bound**, read from the child's own `/proc/self/stat` around the body, and
//!   a wall-clock deadline beyond it at which the child is killed, so a body that never returns
//!   fails rather than holding the run.
//! - **A memory bound**, where the binary also includes `counting_allocator.rs` and hands its two
//!   functions to [`Bounds::counted_by`]: the child counts from zero before the body and refuses
//!   any allocation past the bound, so a request for a terabyte fails the test instead of the
//!   machine.
//!
//! And the four shapes, each the input of many findings and each a function of its size alone:
//! [`chain`] (one object naming the next, k long), [`wide_dag`] (k objects a level, each naming
//! every object of the next, so k^levels paths through k·levels objects), [`references`] (one
//! value named k times) and [`declared_without_data`] (a stream stating a count its data cannot
//! carry). [`file`] and [`stream`] wrap them into a file with an exact cross-reference table.
//!
//! # How the child finds the test
//!
//! libtest runs every test on a thread named after the test's path, under `cargo test` and under
//! `cargo nextest` alike, so [`in_a_child`] reads its own thread's name and runs the binary again
//! as `<name> --exact`, with [`CHILD`] in the environment saying "you are the child". The child
//! reaches the same call, sees the variable, runs the body and prints one [`REPORT`] line. A child
//! that prints none ran no test of that name, and the parent says so rather than passing.
//!
//! Included by `#[path]`; it names nothing outside `std`.

#![allow(
    dead_code,
    reason = "each including test uses the part it needs, and a #[path] module is compiled per crate"
)]
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a harness that cannot run its child has found no defect, and saying so \
              loudly is the only answer; `allow` rather than `expect` because the including \
              crates' lint sets differ"
)]

use std::fmt::Write as _;
use std::io::Write as _;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The variable that tells a run of the test binary it is [`in_a_child`]'s child, holding the
/// name of the test it is to run.
pub(crate) const CHILD: &str = "HOSTILE_SHAPES_CHILD";

/// The first word of the one line a child prints after its body.
pub(crate) const REPORT: &str = "hostile-shapes-report";

/// The stack a body runs on unless [`Bounds::with_stack`] says otherwise: the main thread's
/// default on Linux, and four times the two mebibytes a spawned thread gets.
pub(crate) const DEFAULT_STACK: usize = 8 << 20;

/// How often the parent looks at whether its child has ended.
const POLL: Duration = Duration::from_millis(10);

/// The most of the child's standard error a report carries, from its end.
const STDERR_TAIL: usize = 2000;

/// What a body may spend.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Bounds {
    /// Processor time, user and system, of the whole child, around the body.
    pub(crate) processor: Duration,
    /// Bytes live at once, where the binary counts them ([`Self::counted_by`]).
    pub(crate) memory: usize,
    /// The stack of the thread the body runs on.
    pub(crate) stack: usize,
    /// `counting_allocator.rs`'s two functions, where the binary includes it.
    counting: Option<Counting>,
}

/// The two functions a counting allocator lends the harness.
#[derive(Debug, Clone, Copy)]
struct Counting {
    /// Starts counting from zero under a ceiling.
    start: fn(usize),
    /// The high-water mark since the start.
    peak: fn() -> Option<usize>,
}

impl Bounds {
    /// At most `processor` of processor time and `memory` bytes live at once, on a stack of
    /// [`DEFAULT_STACK`].
    pub(crate) const fn new(processor: Duration, memory: usize) -> Self {
        Self {
            processor,
            memory,
            stack: DEFAULT_STACK,
            counting: None,
        }
    }

    /// The same bounds, with the body on a stack of `bytes`.
    #[must_use]
    pub(crate) const fn with_stack(self, bytes: usize) -> Self {
        Self {
            stack: bytes,
            ..self
        }
    }

    /// The same bounds, with memory counted by `start` and `peak` —
    /// `counting_allocator::count_from_here` and `counting_allocator::peak`. Without this the
    /// memory bound is not measured, and [`Outcome::peak`] is `None`.
    #[must_use]
    pub(crate) const fn counted_by(self, start: fn(usize), peak: fn() -> Option<usize>) -> Self {
        Self {
            counting: Some(Counting { start, peak }),
            ..self
        }
    }

    /// When the parent stops waiting and kills the child: four times the processor bound and
    /// thirty seconds more, so a loaded machine's wall clock does not fail a body the processor
    /// bound passes.
    fn deadline(&self) -> Duration {
        self.processor
            .saturating_mul(4)
            .saturating_add(Duration::from_secs(30))
    }
}

/// How a child's body ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Ended {
    /// It returned.
    Returned,
    /// It panicked, with this message.
    Panicked(String),
    /// The child died without a report: a stack overflow, an allocation refused, an abort. The
    /// child's exit status, as the platform prints it.
    Died(String),
    /// The child was still running at the deadline and was killed.
    Killed,
}

/// What a body did in its child.
#[derive(Debug, Clone)]
pub(crate) struct Outcome {
    /// How it ended.
    pub(crate) ended: Ended,
    /// The most bytes it held live at once, where they were counted.
    pub(crate) peak: Option<usize>,
    /// The processor time it took, where the platform says.
    pub(crate) processor: Option<Duration>,
    /// The end of the child's standard error.
    pub(crate) stderr: String,
    /// The bounds it ran under.
    pub(crate) bounds: Bounds,
}

impl Outcome {
    /// Whether the body returned within every bound that was measured, and if not, why not.
    ///
    /// # Errors
    ///
    /// A sentence naming the bound passed or the way the child ended, with its standard error's
    /// tail.
    pub(crate) fn within_bounds(&self) -> Result<(), String> {
        let mut faults = String::new();
        if self.ended != Ended::Returned {
            let _ = write!(faults, "the body ended {:?}; ", self.ended);
        }
        if let Some(processor) = self.processor
            && processor > self.bounds.processor
        {
            let _ = write!(
                faults,
                "it took {processor:?} of processor time, past {:?}; ",
                self.bounds.processor
            );
        }
        if let Some(peak) = self.peak
            && peak > self.bounds.memory
        {
            let _ = write!(
                faults,
                "it held {peak} bytes at once, past {}; ",
                self.bounds.memory
            );
        }
        if faults.is_empty() {
            Ok(())
        } else {
            Err(format!("{faults}its standard error ends:\n{}", self.stderr))
        }
    }

    /// Panics, with [`Self::within_bounds`]'s sentence, unless the body returned within bounds.
    pub(crate) fn assert_within_bounds(&self) {
        if let Err(why) = self.within_bounds() {
            panic!("{why}");
        }
    }
}

/// Runs `body` alone in a child copy of this test binary, under `bounds`, and says how it ended.
///
/// Called from a test; in the child, the same call runs `body` on a thread of `bounds.stack` and
/// ends the process, so nothing after it in the test runs there.
///
/// # Panics
///
/// Where the child cannot be started, or ran no test of this thread's name — a harness fault,
/// never the body's.
pub(crate) fn in_a_child<F>(bounds: Bounds, body: F) -> Outcome
where
    F: FnOnce() + Send + 'static,
{
    let name = std::thread::current()
        .name()
        .filter(|name| *name != "main")
        .map(str::to_owned)
        .expect("libtest runs a test on a thread named after it");
    if std::env::var(CHILD).is_ok_and(|asked| asked == name) {
        run_as_the_child(bounds, body);
    }
    run_the_child(&name, bounds)
}

/// The child's half: the body, its report, and the end of the process.
fn run_as_the_child<F>(bounds: Bounds, body: F) -> !
where
    F: FnOnce() + Send + 'static,
{
    if let Some(counting) = bounds.counting {
        (counting.start)(bounds.memory);
    }
    let before = processor_time();
    let ran = std::thread::Builder::new()
        .name("hostile-shapes-body".to_owned())
        .stack_size(bounds.stack)
        .spawn(body)
        .expect("the body's thread starts")
        .join();
    let after = processor_time();
    let peak = bounds.counting.and_then(|counting| (counting.peak)());
    let mut line = format!("{REPORT} peak=");
    match peak {
        Some(peak) => {
            let _ = write!(line, "{peak}");
        }
        None => line.push('-'),
    }
    line.push_str(" processor_us=");
    match before.zip(after) {
        Some((before, after)) => {
            let _ = write!(line, "{}", after.saturating_sub(before).as_micros());
        }
        None => line.push('-'),
    }
    if let Err(payload) = ran {
        let message = payload
            .downcast_ref::<&str>()
            .map(|text| (*text).to_owned())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_default();
        let message: String = message
            .chars()
            .take(500)
            .map(|c| if c == '\n' { ' ' } else { c })
            .collect();
        let _ = write!(line, " panicked={message}");
    }
    let mut stdout = std::io::stdout().lock();
    let _ = writeln!(stdout, "\n{line}");
    let _ = stdout.flush();
    std::process::exit(0);
}

/// The parent's half: the child started, waited for until its deadline, and read.
fn run_the_child(name: &str, bounds: Bounds) -> Outcome {
    let binary = std::env::current_exe().expect("a test binary knows its own path");
    let mut child = Command::new(binary)
        .args([name, "--exact", "--nocapture", "--test-threads=1"])
        .env(CHILD, name)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the test binary runs again as a child");
    let stdout = drain(child.stdout.take());
    let stderr = drain(child.stderr.take());
    let started = Instant::now();
    let deadline = bounds.deadline();
    let status = loop {
        if let Some(status) = child.try_wait().expect("the child can be waited for") {
            break Some(status);
        }
        if started.elapsed() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(POLL);
    };
    let stdout = stdout.join().unwrap_or_default();
    let stderr = stderr.join().unwrap_or_default();
    let stderr = tail(&stderr);
    let report = stdout
        .lines()
        .find_map(|line| line.strip_prefix(REPORT))
        .map(str::to_owned);
    let Some(status) = status else {
        return Outcome {
            ended: Ended::Killed,
            peak: None,
            processor: None,
            stderr,
            bounds,
        };
    };
    let Some(report) = report else {
        assert!(
            !status.success(),
            "the child ran no test named {name}; libtest's thread name is not the test's path"
        );
        return Outcome {
            ended: Ended::Died(status.to_string()),
            peak: None,
            processor: None,
            stderr,
            bounds,
        };
    };
    let field = |key: &str| {
        report
            .split_whitespace()
            .find_map(|word| word.strip_prefix(key))
            .and_then(|value| value.parse::<u64>().ok())
    };
    let ended = report
        .split_once(" panicked=")
        .map_or(Ended::Returned, |(_, message)| {
            Ended::Panicked(message.to_owned())
        });
    Outcome {
        ended,
        peak: field("peak=").and_then(|peak| usize::try_from(peak).ok()),
        processor: field("processor_us=").map(Duration::from_micros),
        stderr,
        bounds,
    }
}

/// Reads all of `pipe` on a thread of its own, so a child that fills one pipe while the parent
/// waits on the other cannot stop both.
fn drain<R: std::io::Read + Send + 'static>(pipe: Option<R>) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut bytes);
        }
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

/// The last [`STDERR_TAIL`] characters of `text`.
fn tail(text: &str) -> String {
    let skip = text.chars().count().saturating_sub(STDERR_TAIL);
    text.chars().skip(skip).collect()
}

/// This process's processor time, user and system, where `/proc/self/stat` gives it.
///
/// Fields 14 and 15 of `proc(5)`'s `stat`, in clock ticks of `USER_HZ`, which the kernel reports
/// at 100 a second whatever its own tick is; the fields are counted after the closing parenthesis
/// of the command name, which may itself hold spaces.
///
/// Crate-visible so that a body meant to pass its processor bound can spin on the clock the bound
/// is measured with, rather than on the wall clock a loaded machine schedules it less than.
pub(crate) fn processor_time() -> Option<Duration> {
    let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
    let (_, after_name) = stat.rsplit_once(')')?;
    let mut fields = after_name.split_whitespace();
    // `after_name` begins at field 3, so field 14 is its twelfth.
    let user: u64 = fields.nth(11)?.parse().ok()?;
    let system: u64 = fields.next()?.parse().ok()?;
    Some(Duration::from_millis(
        user.saturating_add(system).saturating_mul(10),
    ))
}

/// Shape one, a chain: objects `first` to `first + length - 1`, the body of each written by
/// `link(number, next)`, where `next` is the object after it and `None` for the last.
pub(crate) fn chain(
    first: u32,
    length: u32,
    link: impl Fn(u32, Option<u32>) -> Vec<u8>,
) -> Vec<Vec<u8>> {
    let last = first.saturating_add(length.saturating_sub(1));
    (first..first.saturating_add(length))
        .map(|number| link(number, (number < last).then(|| number.saturating_add(1))))
        .collect()
}

/// Shape two, a k-wide directed acyclic graph: `levels` levels of `width` objects from `first`,
/// level by level, the body of each written by `node(number, next_level)`, where `next_level` is
/// every object of the level below and empty for the last. A walk that does not remember what it
/// visited takes `width^levels` paths through `width × levels` objects.
pub(crate) fn wide_dag(
    first: u32,
    levels: u32,
    width: u32,
    node: impl Fn(u32, &[u32]) -> Vec<u8>,
) -> Vec<Vec<u8>> {
    let mut objects = Vec::new();
    for level in 0..levels {
        let start = first.saturating_add(level.saturating_mul(width));
        let next: Vec<u32> = if level.saturating_add(1) < levels {
            (start.saturating_add(width)..start.saturating_add(width.saturating_mul(2))).collect()
        } else {
            Vec::new()
        };
        for number in start..start.saturating_add(width) {
            objects.push(node(number, &next));
        }
    }
    objects
}

/// Shape three, one value named k times: `target 0 R`, `count` times, separated by spaces —
/// the inside of an array, or of a `/Kids`, that names one object over and over.
pub(crate) fn references(target: u32, count: usize) -> String {
    let mut text = String::with_capacity(count.saturating_mul(8));
    for at in 0..count {
        if at > 0 {
            text.push(' ');
        }
        let _ = write!(text, "{target} 0 R");
    }
    text
}

/// Shape four, a declared count with no data behind it: a stream whose dictionary holds
/// `entries` and `/key count`, carrying `data` and nothing more.
pub(crate) fn declared_without_data(entries: &str, key: &str, count: u64, data: &[u8]) -> Vec<u8> {
    stream(&format!("{entries} /{key} {count}"), data)
}

/// A stream object's body: `<< entries /Length n >>`, then `data` between the keywords.
pub(crate) fn stream(entries: &str, data: &[u8]) -> Vec<u8> {
    let mut bytes = format!("<< {entries} /Length {} >>\nstream\n", data.len()).into_bytes();
    bytes.extend_from_slice(data);
    bytes.extend_from_slice(b"\nendstream");
    bytes
}

/// A file of `objects`, numbered from 1 in order, with an exact cross-reference table and a
/// trailer whose `/Root` is object `root` and which holds `trailer` besides.
pub(crate) fn file(objects: &[Vec<u8>], root: u32, trailer: &str) -> Vec<u8> {
    let mut pdf = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (number, object) in (1_usize..).zip(objects) {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        pdf.extend_from_slice(object);
        pdf.extend_from_slice(b"\nendobj\n");
    }
    let xref_at = pdf.len();
    let size = offsets.len().saturating_add(1);
    let mut tail = format!("xref\n0 {size}\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(tail, "{offset:010} 00000 n ");
    }
    let _ = write!(
        tail,
        "trailer\n<< /Size {size} /Root {root} 0 R {trailer} >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    pdf.extend_from_slice(tail.as_bytes());
    pdf
}
