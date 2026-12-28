//! What the confined boundary costs a window, counted: the round trips, the bytes and the
//! instructions of each thing a person does, held to a band.
//!
//! `CLAUDE.md` principle 2 has a perf gate run at every merge, and principle 3 puts the document in a
//! confined worker. `tests/launch_path.rs` and `crates/render-raster/tests/turn_path.rs` hold the
//! window that reads its document in its own process; this holds the one that asks a worker, before
//! every window does (`doc/questions/A1128`, `Q2871`, ADRs 10426 to 10429).
//!
//! # What each number is
//!
//! Every figure is of one gesture of `tests/confined_sequence`, on one document, with nothing in it
//! that a machine's load can move.
//!
//! | figure | what it is | what is not in it |
//! |---|---|---|
//! | `<gesture>_round_trips` | how often the host waited for the worker ([`viewer_confined::Traffic`]) | — |
//! | `<gesture>_sent_kib`, `_received_kib`, `_kib` | the bytes of every frame, its header included, to the worker, from it, and both | the document's descriptor, which is no byte of a frame |
//! | `<gesture>_host_kinstructions` | what the host's process executed in this binary's own object, under callgrind, against the shipped worker, confined | the C library, the loader, the device's draw |
//! | `<gesture>_worker_kinstructions` | what the worker's serving thread executed in its own object, in `viewer-confined`'s example `confined_count` (ADR 10427) | the confinement, the C library, and the threads beside it, which are the next row |
//! | `beside_worker_kinstructions` | what every other thread of the worker executed from its start to the last turn: the document's preparation, a page read ahead, a page drawn while it is read | — |
//! | `frame_anon_mib`, `peak_anon_mib` | the high-water of the host and the shipped worker together, less the files they map, once page one is there and after the last turn | the graphics device, which this gate never brings up |
//!
//! | gesture | what is sent |
//! |---|---|
//! | `open` | the empty viewport, the reader's policy and the open, together (ADR 4301) |
//! | `frame` | **everything from the open on** until page one's marks are in the host: the open, page one's anticipation (ADR 4271), the first resize and what a window asks behind it — so that a row lies beside `launch-path.toml`'s `frame_kinstructions`, which is counted from the open too |
//! | `turn`, `back`, `ahead` | a turn onto a page nobody has read, back onto the one left, and onto one the worker read ahead |
//! | `pointer` | the pointer moved over the page |
//! | `key` | a letter typed into the first text field of page one, where it has one |
//! | `find` | one step of a search |
//! | `save` | what was typed, saved |
//!
//! **The worker is let finish before each gesture** ([`settle`]), so that what it does beside its
//! answers is done in the same order every time; a person's pauses do the same.
//!
//! # The clocks
//!
//! With [`CLOCK_FIGURES`] set, `examples/confined_against_in_process.rs` times the same documents in
//! both shapes on the graphics device after the counts, and prints them. They have no band and are
//! no verdict until a quiet machine has given them one (ADR 10429).

// The worker's counting program is started by a shell script and read through `/proc`.
// First, so that no expectation below is left over where the file compiles to nothing.
#![cfg(target_os = "linux")]
#![expect(
    clippy::print_stdout,
    reason = "a gate whose output is the numbers a person reads to see what moved"
)]
#![allow(
    clippy::arithmetic_side_effects,
    reason = "test code: counts of bytes, frames and instructions, far below their types' ends"
)]
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a gate that cannot set itself up must stop rather than print a number about nothing"
)]
// no sandbox worker: both workers this gate asks decode `DCTDecode`, `CCITTFaxDecode`, `JBIG2Decode`
// and `JPXDecode` images in their own process (`Isolation::InProcess`), and the host decodes none.

#[path = "../../../tools/conformance/test-support/absent_documents.rs"]
mod absent_documents;
#[path = "../../../tools/conformance/test-support/callgrind.rs"]
mod callgrind;
#[path = "confined_sequence/mod.rs"]
mod confined_sequence;
#[path = "launch_sequence/mod.rs"]
mod launch_sequence;
#[path = "../../../tools/conformance/test-support/not_judged.rs"]
mod not_judged;

use std::collections::BTreeMap;
use std::io::{Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};
use std::process::Command as Child;
use std::time::{Duration, Instant};

use viewer_confined::{Confined, Reply, Traffic};
use viewer_core::{Command, Edit, Event, Find, FindDirection, PageTarget, PointerAction, Query};

use confined_sequence::{Beside, exchange, no_viewport, open, pages_of, resize, restrict};

/// The bands.
const CHECK_FILE: &str = "doc/checks/confined-path.toml";

/// Names the phase a child of this binary runs; unset in the parent.
const PHASE: &str = "PDFVIEWER_CONFINED_PHASE";

/// Names the document a child opens.
const DOCUMENT_PATH: &str = "PDFVIEWER_CONFINED_DOCUMENT";

/// The width the panel a document opens on takes from its first window, in device pixels.
const PANEL: &str = "PDFVIEWER_CONFINED_PANEL";

/// Asks for the clocks after the counts.
const CLOCK_FIGURES: &str = "PDFVIEWER_CONFINED_CLOCKS";

/// The program that counts the worker, of `viewer-confined`'s examples.
const COUNTED_WORKER: &str = "confined_count";

/// The program that times both shapes, of this crate's examples.
const TIMING_PROGRAM: &str = "confined_against_in_process";

/// `quorra`'s default window, `tests/launch_path.rs`'s `WINDOW`, so that a first frame counted here is
/// of the page at the size counted there.
const WINDOW: (u32, u32) = (800, 1000);

/// What the find bar holds.
const NEEDLE: &str = "the";

/// How many children weigh each document's memory, the median of which is judged.
const WEIGHED: usize = 3;

/// How many documents are measured beside each other. A count does not move with its neighbours.
const TOGETHER: usize = 3;

/// The longest a child waits for the worker to come to rest: under callgrind on a crowded machine the
/// preparation of a thousand pages takes minutes, and a worker that never rests is a defect.
const COMES_TO_REST_WITHIN: Duration = Duration::from_mins(15);

/// The name of the row whose document this gate writes itself ([`write_the_large_form`]).
const LARGE_FORM: &str = "made/a-form-in-a-large-file.pdf";

/// How many bytes of nothing [`LARGE_FORM`] holds, in a stream no page names.
const LARGE_FORM_BYTES: u64 = 300 << 20;

/// This repository's root.
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("a crate lies two directories below the root")
        .to_owned()
}

// ----------------------------------------------------------------------------------------------
// The child: one document, one worker, every gesture once.
// ----------------------------------------------------------------------------------------------

/// Where callgrind ends one part of the host's profile and begins the next: before a gesture and
/// after it, so that every second part is one gesture.
///
/// **Never inlined and never empty**, because callgrind finds it by its name and the optimiser
/// removes a call to a function that does nothing.
#[inline(never)]
fn a_mark_is_made() {
    std::hint::black_box(());
}

/// Waits until every thread of the worker is asleep: it has answered, and what it does beside its
/// answers is done.
fn settle(confined: &Confined) {
    /// How many looks in a row find it asleep: a thread woken a moment ago reads as running.
    const LOOKS: u32 = 10;
    let pid = confined
        .canceller()
        .process_id()
        .expect("the worker is running");
    let began = Instant::now();
    let mut asleep = 0;
    while asleep < LOOKS {
        assert!(
            began.elapsed() < COMES_TO_REST_WITHIN,
            "the worker did not come to rest"
        );
        asleep = if sleeps(pid) { asleep + 1 } else { 0 };
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Whether every thread of `pid` is in an interruptible sleep: neither running, nor ready to, nor
/// waiting for the disk.
fn sleeps(pid: u32) -> bool {
    let tasks = std::fs::read_dir(format!("/proc/{pid}/task")).expect("the worker is running");
    tasks.filter_map(Result::ok).all(|task| {
        // A thread that ended since the directory was read is not running.
        let Ok(stat) = std::fs::read_to_string(task.path().join("stat")) else {
            return true;
        };
        // The state follows the name, which is in brackets and may hold any character.
        stat.rsplit_once(") ")
            .is_some_and(|(_, rest)| rest.starts_with('S'))
    })
}

/// The gestures of one child and what each is counted by.
struct Gestures {
    /// The host.
    confined: Confined,
    /// How many times [`a_mark_is_made`] was called.
    marks: usize,
}

impl Gestures {
    /// Runs `gesture` between two marks with the worker at rest before it, and prints which parts of
    /// the two profiles are its own and what crossed.
    fn count<T>(&mut self, name: &str, gesture: impl FnOnce(&mut Confined) -> T) -> T {
        settle(&self.confined);
        let before = self.confined.traffic();
        a_mark_is_made();
        let made = gesture(&mut self.confined);
        a_mark_is_made();
        self.marks += 2;
        let crossed = self.confined.traffic();
        let Traffic {
            round_trips,
            bytes_sent,
            bytes_received,
            ..
        } = crossed.since(&before);
        // The greeting ends the worker's first part, so its answer `n` ends part `n + 1`.
        println!(
            "\ngesture {name} host_part={} worker_from={} worker_to={} round_trips={round_trips} \
             sent={bytes_sent} received={bytes_received}",
            self.marks,
            before.answers + 2,
            crossed.answers + 1,
        );
        made
    }

    /// Asks the worker's process to end, and waits until it has.
    ///
    /// **Asked, where dropping the host kills it**: callgrind writes down what the threads beside the
    /// serving one executed only as the program it counts ends, and a killed one writes nothing.
    fn end(&self) {
        settle(&self.confined);
        let worker = self
            .confined
            .canceller()
            .process_id()
            .expect("the worker is running");
        let pid = i32::try_from(worker)
            .ok()
            .and_then(rustix::process::Pid::from_raw)
            .expect("a process has a number");
        rustix::process::kill_process(pid, rustix::process::Signal::TERM)
            .expect("the worker is this process's child");
        let began = Instant::now();
        // An ended child that nobody has waited for is a zombie, which maps nothing.
        while std::fs::read_to_string(format!("/proc/{worker}/maps")).is_ok_and(|m| !m.is_empty()) {
            assert!(
                began.elapsed() < COMES_TO_REST_WITHIN,
                "the worker did not end"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Prints the memory the host and the worker have asked for at their most, in kibibytes.
    fn weigh(&self, when: &str) {
        let worker = self
            .confined
            .canceller()
            .process_id()
            .expect("the worker is running")
            .to_string();
        println!(
            "\nweight {when} host={} worker={}",
            anonymous_peak_kib("self"),
            anonymous_peak_kib(&worker)
        );
    }
}

/// A process's resident high-water less the pages of files it maps, whose number is the page cache's
/// decision (ADR 0910).
fn anonymous_peak_kib(pid: &str) -> u64 {
    let field = |key| confined_sequence::status_kib(pid, key).expect("/proc says it");
    field("VmHWM:").saturating_sub(field("RssFile:") + field("RssShmem:"))
}

/// The child's body, a test of its own so that the counted host is this binary; nothing without
/// [`PHASE`], which is how `cargo test` meets it.
#[test]
fn confined_probe() {
    let Ok(phase) = std::env::var(PHASE) else {
        return;
    };
    let path = PathBuf::from(std::env::var(DOCUMENT_PATH).expect("the document is named"));
    let panel: u32 = std::env::var(PANEL)
        .ok()
        .and_then(|width| width.parse().ok())
        .expect("the panel's width is given");
    // One page is one page: a huge page is however many the kernel had to hand (ADR 1902). The
    // worker inherits it.
    rustix::thread::disable_transparent_huge_pages(true).expect("huge pages can be turned off");
    let confined = Confined::start().expect("a confined viewer starts");
    // The counting program is not confined and says so, and the shipped worker is: whichever this
    // phase was meant to talk to, it is not talking to the other.
    assert_eq!(
        confined.confinement().is_enforced(),
        phase != "worker",
        "the {phase} phase is answered by the wrong worker"
    );
    let mut gestures = Gestures { confined, marks: 0 };
    let window = (WINDOW.0.saturating_sub(panel).max(1), WINDOW.1);
    let pages = open_and_draw(&mut gestures, &path, window);
    gestures.weigh("frame");
    if pages > 2 {
        turn_the_pages(&mut gestures);
    }
    gestures.weigh("peak");
    if phase == "weigh" {
        point_type_and_find(&mut gestures, window);
    } else {
        // No instruction of what follows is judged.
        gestures.end();
    }
    println!("\nfinished pages={pages}");
}

/// The open and page one's marks.
fn open_and_draw(gestures: &mut Gestures, path: &Path, window: (u32, u32)) -> usize {
    let opened = gestures.count("open", |confined| {
        confined.handle_all(&[no_viewport(), restrict(), open(path)])
    });
    let pages = pages_of(&opened.expect("an open crosses"));
    gestures
        .count("anticipation", Confined::anticipate)
        .expect("an anticipation crosses");
    let (_, frames) = gestures
        .count("first-resize", |confined| {
            exchange(confined, &[resize(window)], Beside::default())
        })
        .expect("page one crosses");
    assert!(!frames.is_empty(), "page one crossed");
    pages
}

/// A turn forward, a turn back, and a turn onto a page read ahead.
fn turn_the_pages(gestures: &mut Gestures) {
    let turn = |confined: &mut Confined, to: PageTarget| {
        let (_, frames) =
            exchange(confined, &[Command::GoTo(to)], Beside::default()).expect("a turn crosses");
        assert!(!frames.is_empty(), "a turn's page crossed");
    };
    gestures.count("turn", |confined| turn(confined, PageTarget::Next));
    gestures.count("back", |confined| turn(confined, PageTarget::Previous));
    gestures.count("again", |confined| turn(confined, PageTarget::Next));
    gestures.count("rest", |confined| {
        confined_sequence::rest_until_read(confined, COMES_TO_REST_WITHIN, settle);
    });
    gestures.count("ahead", |confined| turn(confined, PageTarget::Next));
}

/// The pointer over the page, a letter in a field, a step of a search and a save.
fn point_type_and_find(gestures: &mut Gestures, (width, height): (u32, u32)) {
    #[expect(
        clippy::cast_precision_loss,
        reason = "half a window's side, below 2^24"
    )]
    let at = ((width / 2) as f32, (height / 2) as f32);
    let pointing = Beside {
        pointer: Some(at),
        ..Beside::default()
    };
    gestures
        .count("pointer", |confined| {
            let action = PointerAction::Moved;
            exchange(confined, &[Command::Pointer { at, action }], pointing)
        })
        .expect("a pointer's move crosses");
    let finding = Beside {
        needle: NEEDLE,
        ..Beside::default()
    };
    gestures
        .count("find", |confined| {
            let step = Command::Find(Find::Start {
                needle: NEEDLE.to_owned(),
                direction: FindDirection::Forward,
            });
            exchange(confined, &[step], finding)
        })
        .expect("a search's step crosses");
    let Some(field) = first_text_field(&mut gestures.confined) else {
        return;
    };
    let typing = Beside {
        unsaved: true,
        ..Beside::default()
    };
    gestures
        .count("key", |confined| {
            let letter = Command::Edit(Edit::SetField {
                field,
                value: pdf_model::view::Entered::Text("a".to_owned()),
            });
            exchange(confined, &[letter], typing)
        })
        .expect("a letter crosses");
    let saved = gestures
        .count("save", |confined| confined.handle(&Command::Save))
        .expect("a save crosses");
    assert!(
        saved
            .iter()
            .any(|event| matches!(event, Event::Appended { .. })),
        "what was typed was saved: {saved:?}"
    );
}

/// The name of the first text field shown that can be typed into.
fn first_text_field(confined: &mut Confined) -> Option<pdf_model::view::QualifiedName> {
    let Ok(Reply::Fields(fields)) = confined.query(Query::Fields) else {
        return None;
    };
    fields
        .into_iter()
        .find(|field| {
            !field.read_only && matches!(field.control, pdf_model::form::Control::Text(_))
        })
        .map(|field| field.name.qualified)
}

// ----------------------------------------------------------------------------------------------
// The parent: the bands, the children and the verdict.
// ----------------------------------------------------------------------------------------------

/// What a figure may be.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Band {
    /// The least.
    low: f64,
    /// The most.
    high: f64,
}

/// One document of the check file.
#[derive(Debug, Default, PartialEq)]
struct Row {
    /// Its path from the repository's root, or [`LARGE_FORM`].
    path: String,
    /// How many pages it has, which the child checks its worker found.
    pages: usize,
    /// A band for each figure, or `None` where the file says why there is none.
    bands: BTreeMap<String, Option<Band>>,
}

/// The check file's rows. Every line is a comment, `[[document]]`, or `<figure> = <value>`, where a
/// value is `<low> .. <high>`, one number that is both, or `none`.
fn parse(text: &str) -> Result<Vec<Row>, String> {
    let mut rows: Vec<Row> = Vec::new();
    for (at, line) in text.lines().enumerate() {
        let at = at + 1;
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line == "profile = \"release\"" {
            continue;
        }
        if line == "[[document]]" {
            rows.push(Row::default());
            continue;
        }
        let (key, value) = line
            .split_once(" = ")
            .ok_or_else(|| format!("{CHECK_FILE}:{at}: no figure in `{line}`"))?;
        let row = rows
            .last_mut()
            .ok_or_else(|| format!("{CHECK_FILE}:{at}: `{key}` belongs to no document"))?;
        let number = |text: &str| {
            text.trim()
                .parse::<f64>()
                .map_err(|_| format!("{CHECK_FILE}:{at}: `{text}` is no number"))
        };
        match key {
            "path" => value.trim_matches('"').clone_into(&mut row.path),
            "pages" => {
                row.pages = value
                    .parse()
                    .map_err(|_| format!("{CHECK_FILE}:{at}: `{value}` is no page count"))?;
            }
            _ => {
                let band = match value.split_once(" .. ") {
                    _ if value == "none" => None,
                    Some((low, high)) => Some(Band {
                        low: number(low)?,
                        high: number(high)?,
                    }),
                    None => Some(Band {
                        low: number(value)?,
                        high: number(value)?,
                    }),
                };
                if row.bands.insert(key.to_owned(), band).is_some() {
                    return Err(format!("{CHECK_FILE}:{at}: `{key}` is stated twice"));
                }
            }
        }
    }
    Ok(rows)
}

/// What is wrong with `figures` against `row`: each outside its band, each with no line in the row,
/// and each line whose figure was not taken — less the counts where `counted` is `false`.
fn complaints(row: &Row, figures: &BTreeMap<String, f64>, counted: bool) -> Vec<String> {
    let mut said = Vec::new();
    for (figure, value) in figures {
        match row.bands.get(figure) {
            Some(Some(band)) if *value < band.low || *value > band.high => said.push(format!(
                "{} {figure} = {value:.3} is outside {} .. {}",
                row.path, band.low, band.high
            )),
            Some(_) => {}
            None => said.push(format!(
                "{} {figure} = {value:.3} has no line in {CHECK_FILE}",
                row.path
            )),
        }
    }
    for figure in row.bands.keys() {
        if !figures.contains_key(figure) && (counted || !figure.ends_with("kinstructions")) {
            said.push(format!("{} {figure} was not taken", row.path));
        }
    }
    said
}

/// What a child said of one gesture.
#[derive(Debug, Clone, Copy, Default)]
struct Gesture {
    /// The part of the host's profile that is the gesture.
    host_part: u64,
    /// The first and the last part of the worker's.
    worker_parts: (u64, u64),
    /// What crossed: round trips, bytes to the worker and bytes from it.
    crossed: [u64; 3],
}

/// What a child said.
#[derive(Debug, Default)]
struct Said {
    /// Each gesture by its name.
    gestures: BTreeMap<String, Gesture>,
    /// The host's memory and the worker's together, by when it was read, in kibibytes.
    weights: BTreeMap<String, u64>,
    /// How many pages the worker found.
    pages: usize,
}

/// Reads a child's lines, or says what stopped it.
fn said(output: &std::process::Output) -> Result<Said, String> {
    let text = String::from_utf8_lossy(&output.stdout);
    let mut said = Said::default();
    let mut finished = false;
    for line in text.lines() {
        let mut words = line.split(' ');
        let kind = words.next().unwrap_or_default();
        if !matches!(kind, "gesture" | "weight" | "finished") {
            continue;
        }
        let name = if kind == "finished" {
            ""
        } else {
            words.next().unwrap_or_default()
        };
        let fields: BTreeMap<&str, u64> = words
            .filter_map(|word| word.split_once('='))
            .filter_map(|(key, value)| Some((key, value.parse().ok()?)))
            .collect();
        let field = |key: &str| {
            fields
                .get(key)
                .copied()
                .ok_or_else(|| format!("the child's line has no {key}: {line}"))
        };
        match kind {
            "gesture" => {
                let gesture = Gesture {
                    host_part: field("host_part")?,
                    worker_parts: (field("worker_from")?, field("worker_to")?),
                    crossed: [field("round_trips")?, field("sent")?, field("received")?],
                };
                said.gestures.insert(name.to_owned(), gesture);
            }
            "weight" => {
                let both = field("host")? + field("worker")?;
                said.weights.insert(name.to_owned(), both);
            }
            _ => {
                said.pages = usize::try_from(field("pages")?).unwrap_or(usize::MAX);
                finished = true;
            }
        }
    }
    if finished && output.status.success() {
        return Ok(said);
    }
    let errors = String::from_utf8_lossy(&output.stderr);
    let words: Vec<&str> = text.lines().chain(errors.lines()).collect();
    let last = words
        .get(words.len().saturating_sub(25)..)
        .unwrap_or_default();
    Err(format!(
        "a child did not finish ({}):\n{}",
        output.status,
        last.join("\n")
    ))
}

/// A document to measure, and where.
struct Measured<'a> {
    /// The row.
    row: &'a Row,
    /// The file.
    path: PathBuf,
    /// The panel's width it opens on.
    panel: u32,
    /// A directory of this document's own for the profiles.
    scratch: PathBuf,
}

impl Measured<'_> {
    /// The command that runs `phase`, in this binary, with an environment of nothing but what the
    /// phase reads: a process walks its environment at its start, so a count would move with how the
    /// gate was invoked.
    fn child(&self, phase: &str, under: &[String]) -> Child {
        let exe = std::env::current_exe().expect("this program has a path");
        let mut words: Vec<std::ffi::OsString> = under.iter().map(Into::into).collect();
        words.push(exe.into());
        let mut child = Child::new(words.remove(0));
        child
            .args(words)
            .args(["--exact", "confined_probe", "--nocapture", "--test-threads=1"])
            .env_clear()
            // A pool of one thread, as the launch gate's counted first frame has (ADR 2944).
            .env("RAYON_NUM_THREADS", "1")
            .env(PHASE, phase)
            .env(DOCUMENT_PATH, &self.path)
            .env(PANEL, self.panel.to_string());
        child
    }

    /// What the child running `phase` said.
    fn run(&self, phase: &str, child: &mut Child) -> Result<Said, String> {
        let output = child
            .output()
            .map_err(|error| format!("{phase}: a child did not start: {error}"))?;
        let said = said(&output).map_err(|error| format!("{phase}: {error}"))?;
        if said.pages != self.row.pages {
            return Err(format!(
                "{} pages are stated and the worker found {}",
                self.row.pages, said.pages
            ));
        }
        Ok(said)
    }

    /// Every figure of the document: what crossed and what was weighed, and what was executed where
    /// `counted`.
    fn figures(&self, counted: bool) -> Result<BTreeMap<String, f64>, String> {
        let weighed = (0..WEIGHED)
            .map(|_| self.run("weigh", &mut self.child("weigh", &[])))
            .collect::<Result<Vec<_>, _>>()?;
        let mut figures = BTreeMap::new();
        for when in ["frame", "peak"] {
            let mut each: Vec<u64> = weighed
                .iter()
                .filter_map(|said| said.weights.get(when).copied())
                .collect();
            each.sort_unstable();
            let middle = each.get(each.len() / 2).ok_or("no child was weighed")?;
            figures.insert(format!("{when}_anon_mib"), kibi(*middle));
        }
        let first = weighed.first().ok_or("no child was weighed")?;
        crossed(first, &mut figures);
        if counted {
            self.executed(&mut figures)?;
        }
        Ok(figures)
    }

    /// What the host and the worker executed, each in a run of its own under callgrind.
    fn executed(&self, figures: &mut BTreeMap<String, f64>) -> Result<(), String> {
        let host = self.scratch.join("host");
        let under = [
            "valgrind".to_owned(),
            "--tool=callgrind".to_owned(),
            "--dump-before=*a_mark_is_made*".to_owned(),
            format!("--callgrind-out-file={}", host.display()),
        ];
        let said = self.run("host", &mut self.child("host", &under))?;
        let exe = std::env::current_exe().expect("this program has a path");
        let mut parts = BTreeMap::new();
        for (name, gesture) in &said.gestures {
            let part = self.scratch.join(format!("host.{}", gesture.host_part));
            parts.insert(name.clone(), callgrind::instructions(&part, &exe)?.0 / 1e3);
        }
        summed(&parts, "host_kinstructions", figures);

        let program = example(COUNTED_WORKER)?;
        let worker = self.scratch.join("worker");
        let starter = self.start_the_worker_counted(&program, &worker)?;
        let mut child = self.child("worker", &[]);
        child.env(viewer_confined::WORKER_PATH_VARIABLE, starter);
        let said = self.run("worker", &mut child)?;
        let mut parts = BTreeMap::new();
        for (name, gesture) in &said.gestures {
            let (from, to) = gesture.worker_parts;
            let mut own = 0.0;
            for part in from..=to {
                let profile = self.scratch.join(format!("worker.{part}-01"));
                own += callgrind::instructions(&profile, &program)?.0;
            }
            parts.insert(name.clone(), own / 1e3);
        }
        summed(&parts, "worker_kinstructions", figures);
        figures.insert(
            "beside_worker_kinstructions".to_owned(),
            self.beside(&program)? / 1e3,
        );
        Ok(())
    }

    /// What the worker's threads beside the serving one executed, each of which has one profile,
    /// written as the worker ended.
    fn beside(&self, program: &Path) -> Result<f64, String> {
        let profiles = std::fs::read_dir(&self.scratch).map_err(|error| error.to_string())?;
        let mut own = 0.0;
        let mut threads = 0_usize;
        for profile in profiles.filter_map(Result::ok) {
            let name = profile.file_name().to_string_lossy().into_owned();
            let beside = name
                .strip_prefix("worker")
                .and_then(|rest| rest.split_once('-'))
                .is_some_and(|(_, thread)| thread != "01");
            if beside {
                threads += 1;
                own += callgrind::instructions(&profile.path(), program)?.0;
            }
        }
        if threads == 0 {
            return Err("the worker ended without a profile of its other threads".to_owned());
        }
        Ok(own)
    }

    /// A program a host can name as its worker, which takes no arguments: the counting one, under
    /// callgrind.
    fn start_the_worker_counted(&self, program: &Path, profile: &Path) -> Result<PathBuf, String> {
        use std::os::unix::fs::PermissionsExt as _;
        let starter = self.scratch.join("start-the-worker");
        let script = format!(
            "#!/bin/sh\nexec valgrind -q --tool=callgrind --separate-threads=yes \
             --dump-before='*an_answer_is_written*' '--callgrind-out-file={}' '{}'\n",
            profile.display(),
            program.display()
        );
        std::fs::write(&starter, script)
            .and_then(|()| {
                std::fs::set_permissions(&starter, std::fs::Permissions::from_mode(0o755))
            })
            .map_err(|error| format!("{} cannot be written: {error}", starter.display()))?;
        Ok(starter)
    }
}

/// The figures `launch-path.toml` has a like of are counted from the open on.
const FROM_THE_OPEN_ON: [&str; 3] = ["open", "anticipation", "first-resize"];

/// The gestures a turn or an open is, whose two directions are figures of their own.
const PAGES: [&str; 4] = ["open", "turn", "back", "ahead"];

/// The gestures that bring no new page, whose bytes are one figure.
const ON_A_PAGE: [&str; 4] = ["pointer", "find", "key", "save"];

/// What crossed for each gesture, as figures.
fn crossed(said: &Said, figures: &mut BTreeMap<String, f64>) {
    let mut page = |name: &str, [round_trips, sent, received]: [u64; 3]| {
        figures.insert(format!("{name}_round_trips"), whole(round_trips));
        figures.insert(format!("{name}_sent_kib"), kibi(sent));
        figures.insert(format!("{name}_received_kib"), kibi(received));
    };
    for name in PAGES {
        if let Some(gesture) = said.gestures.get(name) {
            page(name, gesture.crossed);
        }
    }
    let mut frame = [0; 3];
    for name in FROM_THE_OPEN_ON {
        if let Some(gesture) = said.gestures.get(name) {
            for (sum, crossed) in frame.iter_mut().zip(gesture.crossed) {
                *sum += crossed;
            }
        }
    }
    page("frame", frame);
    for name in ON_A_PAGE {
        if let Some(gesture) = said.gestures.get(name) {
            let [round_trips, sent, received] = gesture.crossed;
            figures.insert(format!("{name}_round_trips"), whole(round_trips));
            figures.insert(format!("{name}_kib"), kibi(sent + received));
        }
    }
}

/// The figures of `parts`, a count of each gesture: the page gestures' own, and `frame`'s sum.
fn summed(parts: &BTreeMap<String, f64>, what: &str, figures: &mut BTreeMap<String, f64>) {
    for name in PAGES {
        if let Some(own) = parts.get(name) {
            figures.insert(format!("{name}_{what}"), *own);
        }
    }
    let frame = FROM_THE_OPEN_ON
        .iter()
        .filter_map(|name| parts.get(*name))
        .sum();
    figures.insert(format!("frame_{what}"), frame);
}

/// A count as a figure.
#[expect(clippy::cast_precision_loss, reason = "a count far below 2^52")]
fn whole(count: u64) -> f64 {
    count as f64
}

/// Bytes in kibibytes, or kibibytes in mebibytes.
fn kibi(count: u64) -> f64 {
    whole(count) / 1024.0
}

/// A program of the examples built beside this binary.
fn example(name: &str) -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let program = pdf_sandbox::beside::cargo_profile_directory(&exe)
        .map_err(|error| error.to_string())?
        .join("examples")
        .join(name);
    program.is_file().then_some(program).ok_or_else(|| {
        format!(
            "no {name} beside this binary; build it with `cargo build --release -p \
             viewer-confined --bins --example {COUNTED_WORKER}`"
        )
    })
}

/// The width of the panel `path` opens on, as `tests/launch_path.rs`'s counted first frame takes it
/// off the window: Table 29's `/PageMode`, asked of a viewer in this process and in no count.
fn panel_of(path: &Path) -> u32 {
    let (viewer, _) = launch_sequence::open_document(path, None);
    let mut panel = viewer_ui::chrome::Sidebar::default();
    if let viewer_core::Answer::Opening(opening) = viewer.query(Query::Opening)
        && let Some(tab) = viewer_ui::chrome::Tab::of_page_mode(opening.mode)
    {
        panel.show(tab);
    }
    panel.inset(1.0)
}

/// Writes [`LARGE_FORM`]: one page with one text field, and [`LARGE_FORM_BYTES`] of a stream no page
/// names, so that whatever carries the file or reads it whole shows as its size. The bytes are a hole
/// in the file and take no room on the disk.
fn write_the_large_form(path: &Path) -> std::io::Result<()> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] /DA (/F 12 Tf 0 g) \
         /DR << /Font << /F 6 0 R >> >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Annots [4 0 R] /Contents 5 0 R \
         /Resources << /Font << /F 6 0 R >> >> >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /P 3 0 R /F 4 \
         /Rect [72 600 372 624] /DA (/F 12 Tf 0 g) >>"
            .to_owned(),
        "<< /Length 41 >>\nstream\nBT /F 12 Tf 72 640 Td (the name: ) Tj ET \nendstream".to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    let mut file = std::fs::File::create(path)?;
    let mut offsets = Vec::new();
    file.write_all(b"%PDF-1.7\n")?;
    for (at, object) in objects.iter().enumerate() {
        offsets.push(file.stream_position()?);
        write!(file, "{} 0 obj\n{object}\nendobj\n", at + 1)?;
    }
    offsets.push(file.stream_position()?);
    let number = offsets.len();
    write!(
        file,
        "{number} 0 obj\n<< /Length {LARGE_FORM_BYTES} >>\nstream\n"
    )?;
    let past = i64::try_from(LARGE_FORM_BYTES).map_err(std::io::Error::other)?;
    file.seek(SeekFrom::Current(past))?;
    file.write_all(b"\nendstream\nendobj\n")?;
    let table = file.stream_position()?;
    let size = number + 1;
    write!(file, "xref\n0 {size}\n0000000000 65535 f \n")?;
    for offset in offsets {
        writeln!(file, "{offset:010} 00000 n ")?;
    }
    write!(
        file,
        "trailer\n<< /Size {size} /Root 1 0 R /ID [<00> <00>] >>\nstartxref\n{table}\n%%EOF\n"
    )
}

/// Refuses a build whose counts are of a program nobody runs (ADR 9455), and answers the directory it
/// was built into.
fn the_release_directory() -> PathBuf {
    let exe = std::env::current_exe().expect("this program has a path");
    let directory =
        pdf_sandbox::beside::cargo_profile_directory(&exe).expect("Cargo's layout is known");
    assert!(
        directory.ends_with("release"),
        "confined path: REFUSED — this binary was built into {}, and every band in {CHECK_FILE} is \
         a claim about `release`; run it as `cargo test --release -p viewer-ui --test \
         confined_path -- --ignored --nocapture` (ADR 9455)",
        directory.display()
    );
    directory.to_owned()
}

/// The gate: every document of [`CHECK_FILE`], every figure in its band.
///
/// ```text
/// cargo build --release -p viewer-confined --bins --example confined_count
/// cargo test --release -p viewer-ui --test confined_path -- --ignored --nocapture
/// ```
#[test]
#[ignore = "a gate: it runs a dozen children under callgrind, on the release build"]
fn the_confined_path_stays_inside_its_bands() {
    let began = Instant::now();
    let directory = the_release_directory().join("confined-path");
    let text = std::fs::read_to_string(root().join(CHECK_FILE)).expect("the check file is read");
    let rows = parse(&text).unwrap_or_else(|error| panic!("confined path: {error}"));
    let counted = callgrind::is_here();
    let mut documents = absent_documents::Documents::new();
    let mut measured = Vec::new();
    for (at, row) in rows.iter().enumerate() {
        let scratch = directory.join(at.to_string());
        // The parts of an earlier run would be read as this one's (trap 10).
        drop(std::fs::remove_dir_all(&scratch));
        std::fs::create_dir_all(&scratch).expect("the profiles' directory is made");
        let path = if row.path == LARGE_FORM {
            let path = scratch.join("a-form-in-a-large-file.pdf");
            write_the_large_form(&path).expect("the large file is written");
            path
        } else {
            let path = root().join(&row.path);
            documents.insert(row.path.clone(), path.is_file());
            if !path.is_file() {
                println!("  {} — absent, skipped", row.path);
                continue;
            }
            path
        };
        let panel = panel_of(&path);
        measured.push(Measured {
            row,
            path,
            panel,
            scratch,
        });
    }
    let mut failures = Vec::new();
    for some in measured.chunks(TOGETHER) {
        let taken: Vec<Result<BTreeMap<String, f64>, String>> = std::thread::scope(|scope| {
            let running: Vec<_> = some
                .iter()
                .map(|one| scope.spawn(move || one.figures(counted)))
                .collect();
            running
                .into_iter()
                .map(|one| {
                    one.join()
                        .unwrap_or_else(|_| Err("a thread panicked".to_owned()))
                })
                .collect()
        });
        for (one, figures) in some.iter().zip(taken) {
            match figures {
                Ok(figures) => {
                    print(one.row, &figures);
                    failures.extend(complaints(one.row, &figures, counted));
                }
                Err(error) => failures.push(format!("{}: {error}", one.row.path)),
            }
        }
    }
    failures.extend(absent_documents::complaint(
        &documents,
        absent_documents::are_accepted(),
    ));
    println!(
        "confined path: {} documents measured in {:.0} s, {} failures",
        measured.len(),
        began.elapsed().as_secs_f64(),
        failures.len()
    );
    if std::env::var_os(CLOCK_FIGURES).is_some() {
        print_the_clocks(&measured);
    }
    drop(std::fs::remove_dir_all(&directory));
    for failure in &failures {
        println!("confined path: FAILED — {failure}");
    }
    assert!(
        failures.is_empty(),
        "confined path:\n{}",
        failures.join("\n")
    );
    if !counted {
        not_judged::fail(
            "confined path",
            "no instruction was counted: valgrind is not on this machine",
        );
    }
}

/// Every figure of a row beside its band.
fn print(row: &Row, figures: &BTreeMap<String, f64>) {
    println!("{}", row.path);
    for (figure, value) in figures {
        let band = match row.bands.get(figure) {
            Some(Some(band)) if band.low <= *value && *value <= band.high => "inside",
            Some(Some(_)) => "OUTSIDE",
            Some(None) => "no band",
            None => "NO LINE",
        };
        println!("  {figure} {value:.3}: {band}");
    }
}

/// Times both shapes on the graphics device and prints what the program says, which no band holds.
fn print_the_clocks(measured: &[Measured<'_>]) {
    let program = example(TIMING_PROGRAM).unwrap_or_else(|error| panic!("confined path: {error}"));
    println!("confined path: the clocks, which have no band (ADR 10429)");
    let status = Child::new(program)
        .args(["--runs", "3"])
        .args(measured.iter().map(|one| &one.path))
        .status()
        .expect("the timing program starts");
    assert!(status.success(), "the timing program ended with {status}");
}

/// A band holds a figure on its edges, and a figure outside, a figure nobody gave a line and a line
/// nobody took are each said.
#[test]
fn a_figure_outside_its_band_and_a_figure_without_one_are_named() {
    let text = "# a comment\n[[document]]\npath = \"a.pdf\"\npages = 3\nturn_round_trips = 8\n\
                turn_kib = 1.5 .. 2\nback_kib = none\nopen_host_kinstructions = 1 .. 2\n";
    let rows = parse(text).expect("the text is a check file");
    let [row] = rows.as_slice() else {
        panic!("one document: {rows:?}");
    };
    let mut figures: BTreeMap<String, f64> = [
        ("turn_round_trips", 8.0),
        ("turn_kib", 2.0),
        ("back_kib", 99.0),
        ("open_host_kinstructions", 1.0),
    ]
    .map(|(figure, value)| (figure.to_owned(), value))
    .into();
    assert_eq!(complaints(row, &figures, true), Vec::<String>::new());

    figures.insert("turn_round_trips".to_owned(), 9.0);
    figures.insert("again_kib".to_owned(), 1.0);
    figures.remove("turn_kib");
    figures.remove("open_host_kinstructions");
    let complained = complaints(row, &figures, true);
    assert_eq!(complained.len(), 4, "{complained:?}");
    // A machine that counts nothing is not told that every count is missing; the run says it once.
    assert_eq!(complaints(row, &figures, false).len(), 3);
}

/// A line that is no figure, a number that is none and a figure stated twice are refused by their
/// line.
#[test]
fn a_check_file_that_cannot_be_read_is_refused_by_its_line() {
    for (text, line) in [
        ("turn_kib = 1", ":1:"),
        ("[[document]]\nturn_kib", ":2:"),
        ("[[document]]\nturn_kib = 1 .. x", ":2:"),
        ("[[document]]\nturn_kib = 1\nturn_kib = 2", ":3:"),
    ] {
        let error = parse(text).expect_err("this is no check file");
        assert!(error.contains(line), "{error}");
    }
}
