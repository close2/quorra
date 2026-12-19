//! What the confined boundary costs a window, figure by figure: the confined host against the
//! in-process window, on the same documents, the same device and the same viewport.
//!
//! ```sh
//! cargo build --release -p viewer-confined --bins
//! cargo run --release -p viewer-ui --example confined_against_in_process -- [--runs N] file.pdf…
//! ```
//!
//! The owner's A1128 chose the confined host as every window's default *after* its launch and turn
//! figures were measured against the in-process window's on the device. `tests/launch_path.rs`
//! measures the in-process window only, in the shape `quorra.rs` runs it; this is the same sequence
//! with the one difference A1128 asks about — a [`Confined`] worker in place of the [`Viewer`] — so
//! that the difference between the two arms is the boundary and nothing else (ADR 4256).
//!
//! # What each figure is, in both arms
//!
//! Every reading is one fresh process, spawned by this one, on a copy of the document whose page
//! cache was dropped just before (`dd oflag=nocache`, `tests/launch_path.rs`'s way). The two arms
//! alternate, and which goes first alternates by run, which is ADR 1969's A/B in one sitting.
//!
//! | figure | in process | confined |
//! |---|---|---|
//! | `cold_open_ms` | `FileBytes::on_disk`, `Viewer::new`, `Restrict`, `Open` | what the open waited for the worker past the device's bring-up, then the empty viewport and the same commands across it, sent together and answered in one wait (ADR 4301) — the document crossing as its descriptor (ADR 0812) |
//! | `first_page_ms` | `cold_open_ms`, then `Resize`, page one interpreted and drawn on the device | the same, the page's marks crossing as a display list and drawn by the host |
//! | `turn_ms` | the quickest of up to five turns forward, key to frame | the same, each turn a command, a frame query and the host's draw |
//! | `turn_ahead_ms` | the quickest turn onto a page read ahead while the host rested | the worker told the host rests (`Confined::read_ahead`, ADR 4244) and asked until the read is taken in |
//! | `turn_back_ms` | the quickest turn back onto the page just left | the same |
//! | `peak_kib` | the process's `VmHWM` | the host's `VmHWM` plus the worker's, read before it is ended |
//! | `worker_anon_kib` | — | the worker's `RssAnon` at its last frame: the anonymous memory the boundary adds, the launch gate's memory band's kind |
//! | `worker_start_ms` | — | the worker's spawn, confinement and greeting, on the thread that started it beside the device's bring-up |
//! | `worker_wait_ms` | — | what of that start was left once the device was up: the part of it on the open's clock |
//! | `open_settle_ms` | `Viewer::new` and `Restrict` | — (sent with the open, inside `open_command_ms`) |
//! | `open_file_ms` | `FileBytes::on_disk` | the same |
//! | `open_command_ms` | `Open` | the empty viewport, `Restrict` and `Open` sent together and answered in one wait (`Confined::handle_all`): the descriptor, the worker's open, its events back |
//! | `round_trip_ms` | — | one exchange that does nothing, after the open: what any crossing costs |
//!
//! `cold_open_ms` is the sum of the four `open_` figures and `worker_wait_ms` (ADR 4301).
//!
//! **The device is brought up before the clock, in both arms**, so that neither first page carries
//! the driver's bring-up: `tests/launch_path.rs` overlaps the two and judges bring-up on its own,
//! and the boundary is in neither. **The worker starts beside that bring-up**, as `quorra-confined`
//! starts it from `main` beside its instance thread (`Host::anticipate`), so the open's clock carries
//! only what of its start the bring-up did not cover, `worker_wait_ms` (ADR 4270). The device is held through the code's own lock — the section
//! hook `tools/conformance/test-support/gpu_lock_hook.rs` installs — from bring-up to drop (ADRs
//! 2664, 2675), and never by the shell.
//!
//! **The confined arm gives the device up across each wait that draws nothing**: the 200 ms waits
//! for the worker's preparation to be taken in, the second worker's spawn and confinement, and
//! `rest_until_read`'s polls for each read ahead. After each it brings a second device up and warms
//! it with one untimed draw of the page showing ([`across_a_wait`]), so that the timed draw after
//! the wait carries no pipeline build and the card is held only while the child draws — the
//! owner's rule, use the device and hold it briefly (`doc/questions/A2558`, ADR 8888).
//!
//! A page that crosses as pixels (ADR 0607's other arm) is not drawn again on the host: the host's
//! frame is the upload the window makes, which this does not time; such a turn is counted and said.

#![expect(
    clippy::print_stdout,
    reason = "an example whose entire output is a measurement"
)]
#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "an instrument that cannot set itself up must fail loudly rather than measure nothing"
)]

#[path = "../../../tools/conformance/test-support/gpu_lock.rs"]
mod gpu_lock;
#[path = "../../../tools/conformance/test-support/gpu_lock_hook.rs"]
mod gpu_lock_hook;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command as Child;
use std::time::{Duration, Instant};

use pdf_render::Rasterizer as _;
use pdf_syntax::FileBytes;
use render_raster::QuorraRasterizer;
use viewer_confined::{Ahead, Confined, Payload, Reply};
use viewer_core::{
    Command, DocumentId, Event, PageTarget, Query, Rendered, RestrictionLevel, RestrictionPolicy,
    RestrictionScope, Viewer,
};

/// `tests/launch_path.rs`'s viewport, in device pixels at scale 1.0.
const VIEWPORT: (u32, u32) = (1600, 1000);

/// `tests/launch_path.rs`'s turn count: as many turns as the document has pages to turn to, up to
/// this.
const TURNS: usize = 5;

/// What a child's line of figures begins with.
const MARKER: &str = "figures ";

/// The two arms.
const ARMS: [&str; 2] = ["in-process", "confined"];

/// The figures, in the order the table prints them.
const FIGURES: [&str; 21] = [
    "cold_open_ms",
    "first_page_ms",
    "turn_ms",
    "turn_handle_ms",
    "turn_frame_ms",
    "turn_draw_ms",
    "turn_encode_ms",
    "turn_decode_ms",
    "turn_list_kib",
    "turn_outlines",
    "turn_outlines_held",
    "turn_ahead_ms",
    "turn_back_ms",
    "peak_kib",
    "worker_anon_kib",
    "worker_start_ms",
    "worker_wait_ms",
    "open_settle_ms",
    "open_file_ms",
    "open_command_ms",
    "round_trip_ms",
];

/// The document every child opens.
const DOCUMENT: DocumentId = DocumentId(0);

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.first().map(String::as_str) == Some("--child") {
        let [_, arm, path] = arguments.as_slice() else {
            panic!("--child takes an arm and a path");
        };
        gpu_lock_hook::install();
        match arm.as_str() {
            "in-process" => child_in_process(Path::new(path)),
            "confined" => child_confined(Path::new(path)),
            other => panic!("no arm {other}"),
        }
        return;
    }
    let (runs, documents) = runs_and_documents(&arguments);
    let copies = copies_directory();
    for document in &documents {
        let copy = copies.join(document.file_name().expect("a document has a file name"));
        std::fs::copy(document, &copy).expect("the document copies beside the build");
        let mut readings: BTreeMap<(&str, &str), Vec<f64>> = BTreeMap::new();
        for run in 0..runs {
            // Which arm goes first alternates by run, so neither always meets the other's leavings.
            let order = if run % 2 == 0 {
                [ARMS[0], ARMS[1]]
            } else {
                [ARMS[1], ARMS[0]]
            };
            for arm in order {
                drop_the_page_cache(&copy);
                for (figure, value) in one_child(arm, &copy) {
                    if let Some(name) = FIGURES.iter().find(|name| **name == figure) {
                        readings.entry((name, arm)).or_default().push(value);
                    }
                }
            }
        }
        print_document(document, &readings);
        drop(std::fs::remove_file(&copy));
    }
}

/// `--runs N` and the documents.
fn runs_and_documents(arguments: &[String]) -> (usize, Vec<PathBuf>) {
    let mut runs = 6;
    let mut documents = Vec::new();
    let mut rest = arguments.iter();
    while let Some(argument) = rest.next() {
        if argument == "--runs" {
            runs = rest
                .next()
                .and_then(|value| value.parse().ok())
                .expect("--runs takes a whole number");
        } else {
            documents.push(PathBuf::from(argument));
        }
    }
    assert!(!documents.is_empty(), "name at least one document");
    (runs, documents)
}

/// One table per document: every reading of every figure, per arm, and the medians' difference.
fn print_document(document: &Path, readings: &BTreeMap<(&str, &str), Vec<f64>>) {
    println!("{}", document.display());
    for figure in FIGURES {
        let mut medians = [None, None];
        for (at, arm) in ARMS.iter().enumerate() {
            let values = readings.get(&(figure, *arm)).cloned().unwrap_or_default();
            medians[at] = median(&values);
            let shown: Vec<String> = values.iter().map(|value| format!("{value:.3}")).collect();
            println!("  {figure:<14} {arm:<10} [{}]", shown.join(", "));
        }
        if let [Some(in_process), Some(confined)] = medians {
            println!(
                "  {figure:<14} median {in_process:.3} → {confined:.3}, the boundary {:+.3}",
                confined - in_process
            );
        }
    }
}

/// The median of `values`, or `None` for none.
fn median(values: &[f64]) -> Option<f64> {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let middle = sorted.len() / 2;
    match sorted.len() {
        0 => None,
        n if n % 2 == 1 => sorted.get(middle).copied(),
        _ => Some((sorted.get(middle.checked_sub(1)?)? + sorted.get(middle)?) / 2.0),
    }
}

/// Runs one arm in a fresh process and reads its figures.
fn one_child(arm: &str, path: &Path) -> Vec<(String, f64)> {
    let output = Child::new(std::env::current_exe().expect("this program has a path"))
        .args(["--child", arm])
        .arg(path)
        .output()
        .expect("a child runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let figures: Vec<(String, f64)> = stdout
        .lines()
        .filter_map(|line| line.strip_prefix(MARKER))
        .flat_map(str::split_whitespace)
        .filter_map(|pair| {
            let (key, value) = pair.split_once('=')?;
            Some((key.to_owned(), value.parse().ok()?))
        })
        .collect();
    if figures.is_empty() {
        println!(
            "  {arm}: no figures ({}): {}{}",
            output.status,
            stdout.trim(),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    figures
}

/// A directory beside the build for the copies whose cache is dropped: never the repository's own
/// file, and never `/tmp`, which here is a `tmpfs` whose pages cannot be dropped
/// (`tests/launch_path.rs`'s `cache_directory`).
fn copies_directory() -> PathBuf {
    let exe = std::env::current_exe().expect("this program has a path");
    let directory = exe
        .parent()
        .expect("an executable has a directory")
        .join("confined-against-in-process");
    std::fs::create_dir_all(&directory).expect("the copies' directory is made");
    directory
}

/// `tests/launch_path.rs`'s `drop_the_page_cache`.
fn drop_the_page_cache(path: &Path) {
    let status = Child::new("dd")
        .arg("if=/dev/null")
        .arg(format!("of={}", path.display()))
        .args(["oflag=nocache", "conv=notrunc,fdatasync", "count=0"])
        .output()
        .expect("dd runs")
        .status;
    assert!(status.success(), "dd refused to drop the page cache");
}

/// Milliseconds since `began`.
fn ms(began: Instant) -> f64 {
    began.elapsed().as_secs_f64() * 1e3
}

/// The quickest of `figures`.
fn quickest(figures: &[f64]) -> f64 {
    figures.iter().copied().fold(f64::INFINITY, f64::min)
}

/// A `/proc/<pid>/status` field in kibibytes.
fn status_kib(pid: &str, key: &str) -> Option<u64> {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    status
        .lines()
        .find_map(|line| line.strip_prefix(key))?
        .trim()
        .trim_end_matches("kB")
        .trim()
        .parse()
        .ok()
}

/// A `/proc/<pid>/status` field summed over every process this one started that is still running,
/// in kibibytes: the confined worker, read before it is ended (`/proc/<pid>/task/<tid>/children`).
fn children_kib(key: &str) -> u64 {
    let Ok(tasks) = std::fs::read_dir("/proc/self/task") else {
        return 0;
    };
    tasks
        .filter_map(Result::ok)
        .filter_map(|task| std::fs::read_to_string(task.path().join("children")).ok())
        .flat_map(|children| {
            children
                .split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .filter_map(|child| status_kib(&child, key))
        .sum()
}

fn device() -> QuorraRasterizer {
    QuorraRasterizer::new_headless().expect("a graphics device comes up")
}

fn restrict() -> Command {
    Command::Restrict(RestrictionScope::Window(RestrictionPolicy::uniform(
        RestrictionLevel::On,
    )))
}

fn resize() -> Command {
    Command::Resize {
        width: VIEWPORT.0,
        height: VIEWPORT.1,
        scale: 1.0,
    }
}

fn open(path: &Path) -> Command {
    Command::Open {
        id: DOCUMENT,
        bytes: FileBytes::on_disk(path).expect("the document opens"),
        password: None,
        fragment: None,
    }
}

fn pages_of(events: &[Event]) -> usize {
    events
        .iter()
        .find_map(|event| match event {
            Event::Opened { pages, .. } => Some(*pages),
            _ => None,
        })
        .unwrap_or(0)
}

fn print_figures(fields: &[(&str, f64)]) {
    let shown: Vec<String> = fields
        .iter()
        .map(|(key, value)| format!("{key}={value:.3}"))
        .collect();
    println!("{MARKER}{}", shown.join(" "));
}

/// The in-process window: `tests/launch_path.rs`'s sequence, one process.
/// The in-process open, its parts timed and printed: `Viewer::new` and `Restrict`, the file, the
/// `Open`.
fn open_in_process(path: &Path) -> (Viewer, Vec<Event>) {
    let began = Instant::now();
    let mut viewer = Viewer::new(0, 0, 1.0);
    viewer.handle(restrict()).for_each(drop);
    let settle = ms(began);
    let filing = Instant::now();
    let command = open(path);
    let file = ms(filing);
    let commanding = Instant::now();
    let opened: Vec<Event> = viewer.handle(command).collect();
    let command = ms(commanding);
    print_figures(&[
        ("open_settle_ms", settle),
        ("open_file_ms", file),
        ("open_command_ms", command),
    ]);
    (viewer, opened)
}

fn child_in_process(path: &Path) {
    let mut backend = device();
    let began = Instant::now();
    let (mut viewer, opened) = open_in_process(path);
    let cold_open = ms(began);
    let pages = pages_of(&opened);
    assert!(
        draw_in_process(&mut viewer, &mut backend, resize()),
        "page one was drawn"
    );
    let first_page = ms(began);
    if let Some(preparation) = viewer.preparation() {
        viewer.prepared(preparation.run()).for_each(drop);
    }
    let wanted = TURNS.min(pages.saturating_sub(1));
    let mut turns = Vec::new();
    let mut before = Vec::new();
    for _ in 0..wanted {
        let began = Instant::now();
        let request = viewer
            .handle(Command::GoTo(PageTarget::Next))
            .find_map(|event| match event {
                Event::NeedsRender(request) => Some(request),
                _ => None,
            })
            .expect("a turn asks for a render");
        let handled = ms(began);
        let drawing = Instant::now();
        assert!(
            backend.rasterize(&request.list, request.target).is_ok(),
            "a turn drew"
        );
        let drawn = ms(drawing);
        viewer
            .handle(Command::RenderReady {
                token: request.token,
                rendered: Rendered::Presented,
            })
            .for_each(drop);
        let total = ms(began);
        turns.push(
            Split::timed(total, handled, 0.0, drawn, &request.list)
                .sharing(&mut before, &request.list),
        );
    }
    // The two other gestures on a viewer of their own, as the gate takes them, the first dropped
    // as the confined arm ends its first worker.
    drop(viewer);
    let mut viewer = Viewer::new(0, 0, 1.0);
    viewer.handle(restrict()).for_each(drop);
    viewer.handle(open(path)).for_each(drop);
    assert!(draw_in_process(&mut viewer, &mut backend, resize()));
    if let Some(preparation) = viewer.preparation() {
        viewer.prepared(preparation.run()).for_each(drop);
    }
    let mut ahead = Vec::new();
    for _ in 0..wanted {
        if let Some(read_ahead) = viewer.read_ahead() {
            let read = std::thread::scope(|scope| {
                scope
                    .spawn(|| read_ahead.read())
                    .join()
                    .expect("the read ahead's thread ends")
            });
            viewer.read_ahead_done(read);
        }
        let began = Instant::now();
        assert!(draw_in_process(
            &mut viewer,
            &mut backend,
            Command::GoTo(PageTarget::Next)
        ));
        ahead.push(ms(began));
    }
    let mut back = Vec::new();
    for _ in 0..wanted {
        let began = Instant::now();
        assert!(draw_in_process(
            &mut viewer,
            &mut backend,
            Command::GoTo(PageTarget::Previous)
        ));
        back.push(ms(began));
        assert!(draw_in_process(
            &mut viewer,
            &mut backend,
            Command::GoTo(PageTarget::Next)
        ));
    }
    let peak = status_kib("self", "VmHWM:").unwrap_or(0);
    print_turns(cold_open, first_page, &turns, &ahead, &back, peak);
}

fn print_turns(
    cold_open: f64,
    first_page: f64,
    turns: &[Split],
    ahead: &[f64],
    back: &[f64],
    peak: u64,
) {
    let mut fields = vec![("cold_open_ms", cold_open), ("first_page_ms", first_page)];
    if !turns.is_empty() {
        // The quickest turn's parts, so that they sum to the `turn_ms` beside them.
        let quickest_turn = turns
            .iter()
            .min_by(|one, other| one.total.total_cmp(&other.total))
            .expect("turns is not empty");
        fields.push(("turn_ms", quickest_turn.total));
        fields.push(("turn_handle_ms", quickest_turn.handle));
        fields.push(("turn_frame_ms", quickest_turn.frame));
        fields.push(("turn_draw_ms", quickest_turn.draw));
        fields.push(("turn_encode_ms", quickest_turn.encode));
        fields.push(("turn_decode_ms", quickest_turn.decode));
        fields.push(("turn_list_kib", quickest_turn.list_kib));
        fields.push(("turn_outlines", quickest_turn.outlines));
        fields.push(("turn_outlines_held", quickest_turn.outlines_held));
        fields.push(("turn_ahead_ms", quickest(ahead)));
        fields.push(("turn_back_ms", quickest(back)));
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "a kibibyte count below 2^52, printed"
    )]
    fields.push(("peak_kib", peak as f64));
    print_figures(&fields);
}

/// One forward turn, in its parts (ADR 4289): what the turn cost key to frame, and where.
///
/// `handle` is the turn's command — in process the page's interpretation, confined its crossing —
/// `frame` the confined frame's query (the worker's interpretation and encode, the crossing, the
/// host's decode; nothing in process), `draw` the device's rasterisation of the list. `encode` and
/// `decode` are this boundary's codec run again on the same list *after* the turn's clock, so that
/// either arm's page says what its crossing's codec costs without the clock carrying it twice.
struct Split {
    total: f64,
    handle: f64,
    frame: f64,
    draw: f64,
    encode: f64,
    decode: f64,
    list_kib: f64,
    /// The distinct outlines the turn's page names.
    outlines: f64,
    /// Of those, the ones that are the same `Arc` as an outline of the page drawn before it:
    /// what the device's outline cache, keyed by that address, finds already uploaded.
    outlines_held: f64,
}

impl Split {
    fn timed(
        total: f64,
        handle: f64,
        frame: f64,
        draw: f64,
        list: &pdf_render::DisplayList,
    ) -> Self {
        let encoding = Instant::now();
        let bytes = viewer_confined::wire::encode_display_list(list).expect("a drawn list encodes");
        let encode = ms(encoding);
        let decoding = Instant::now();
        drop(viewer_confined::wire::display_list(&bytes).expect("an encoded list decodes"));
        let decode = ms(decoding);
        #[expect(
            clippy::cast_precision_loss,
            reason = "a byte count below 2^52, printed"
        )]
        let list_kib = bytes.len() as f64 / 1024.0;
        Self {
            total,
            handle,
            frame,
            draw,
            encode,
            decode,
            list_kib,
            outlines: 0.0,
            outlines_held: 0.0,
        }
    }

    /// Counts the outlines `list` names and those `before` — the addresses of the outlines the
    /// page drawn before it named — already holds, then leaves `list`'s in `before`.
    fn sharing(mut self, before: &mut Vec<usize>, list: &pdf_render::DisplayList) -> Self {
        let mut outlines = Vec::new();
        outlines_of(list.commands(), &mut outlines);
        outlines.sort_unstable();
        outlines.dedup();
        let held = outlines
            .iter()
            .filter(|address| before.binary_search(address).is_ok())
            .count();
        #[expect(
            clippy::cast_precision_loss,
            reason = "an outline count below 2^52, printed"
        )]
        {
            self.outlines = outlines.len() as f64;
            self.outlines_held = held as f64;
        }
        *before = outlines;
        self
    }
}

/// The addresses of the outlines `commands` fill and stroke, groups and shaped marks included.
fn outlines_of(commands: &[pdf_render::Command], into: &mut Vec<usize>) {
    for command in commands {
        match command {
            pdf_render::Command::Fill { path, .. } | pdf_render::Command::Stroke { path, .. } => {
                into.push(std::sync::Arc::as_ptr(path) as usize);
            }
            pdf_render::Command::Group { commands, .. } => outlines_of(commands, into),
            pdf_render::Command::Shaped { object, shape } => {
                outlines_of(std::slice::from_ref(object.as_ref()), into);
                outlines_of(std::slice::from_ref(shape.as_ref()), into);
            }
            _ => {}
        }
    }
}

/// Hands `command` to the viewer and draws the page it asks for on the device, as
/// `tests/launch_path.rs`'s `draw_one` does. Whether a page was drawn.
fn draw_in_process(viewer: &mut Viewer, backend: &mut QuorraRasterizer, command: Command) -> bool {
    let request = viewer.handle(command).find_map(|event| match event {
        Event::NeedsRender(request) => Some(request),
        _ => None,
    });
    let Some(request) = request else {
        return false;
    };
    if backend.rasterize(&request.list, request.target).is_err() {
        return false;
    }
    viewer
        .handle(Command::RenderReady {
            token: request.token,
            rendered: Rendered::Presented,
        })
        .for_each(drop);
    true
}

/// The confined open once the worker is up, its parts timed and printed, and `cold_open_ms` from
/// `began`; then one exchange that changes nothing, off that clock.
fn open_confined(confined: &mut Confined, path: &Path, began: Instant) -> (Vec<Event>, f64) {
    let filing = Instant::now();
    let command = open(path);
    let file = ms(filing);
    // The empty viewport, the reader's policy and the open sent together and answered in one wait,
    // as `quorra-confined` sends them (ADR 4301), so the settling is inside `open_command_ms`.
    let commanding = Instant::now();
    let opened = confined
        .handle_all(&[no_viewport(), restrict(), command])
        .expect("an open crosses");
    let command = ms(commanding);
    let cold_open = ms(began);
    // The empty viewport again, which the worker already has.
    let crossing = Instant::now();
    no_viewport_yet(confined);
    let round_trip = ms(crossing);
    print_figures(&[
        ("open_file_ms", file),
        ("open_command_ms", command),
        ("round_trip_ms", round_trip),
    ]);
    (opened, cold_open)
}

/// The confined host: `quorra-confined`'s sequence, one process and its worker.
fn child_confined(path: &Path) {
    let starting = std::thread::spawn(|| {
        let began = Instant::now();
        let confined = Confined::start().expect("a confined viewer starts");
        (confined, ms(began))
    });
    let mut backend = device();
    let began = Instant::now();
    let (mut confined, worker_start) = starting.join().expect("the worker's start ends");
    let worker_wait = ms(began);
    let (opened, cold_open) = open_confined(&mut confined, path, began);
    let pages = pages_of(&opened);
    // Page one's interpretation, as `quorra-confined` asks for it after its open (ADR 4271): in
    // `first_page_ms`, where the in-process arm's interpretation of it is too.
    confined.anticipate().expect("an anticipation crosses");
    confined.handle(&resize()).expect("a resize crosses");
    assert!(draw_confined(&mut confined, &mut backend), "page one drew");
    let first_page = ms(began);
    // The worker prepares on a thread of its own and takes the result in at its next frame; a
    // reader's first key comes later than this.
    let mut backend = across_a_wait(backend, &mut confined, |_| {
        std::thread::sleep(Duration::from_millis(200));
    });
    let wanted = TURNS.min(pages.saturating_sub(1));
    let mut turns = Vec::new();
    let mut before = Vec::new();
    for _ in 0..wanted {
        let began = Instant::now();
        confined
            .handle(&Command::GoTo(PageTarget::Next))
            .expect("a turn crosses");
        let handled = ms(began);
        let asking = Instant::now();
        let Ok(Reply::Frame(frames)) = confined.query(Query::Frame) else {
            panic!("a turn's frame crosses");
        };
        let asked = ms(asking);
        let [shown] = frames.as_slice() else {
            panic!("a turn's frame is one page");
        };
        let Payload::List { list, target } = &shown.payload else {
            panic!("a turn's page crosses as marks");
        };
        let drawing = Instant::now();
        assert!(backend.rasterize(list, *target).is_ok(), "a turn drew");
        let drawn = ms(drawing);
        let total = ms(began);
        turns.push(Split::timed(total, handled, asked, drawn, list).sharing(&mut before, list));
    }
    let mut peak = children_kib("VmHWM:");
    drop(confined);
    // The two other gestures on a worker of their own, as the in-process arm takes them. The
    // device is given up while the worker starts and brought up again for its first page, which is
    // untimed and so is the new device's warm-up.
    drop(backend);
    let mut confined = second_worker(path);
    let mut backend = device();
    assert!(draw_confined(&mut confined, &mut backend));
    backend = across_a_wait(backend, &mut confined, |_| {
        std::thread::sleep(Duration::from_millis(200));
    });
    let mut ahead = Vec::new();
    for _ in 0..wanted {
        backend = across_a_wait(backend, &mut confined, rest_until_read);
        let began = Instant::now();
        confined
            .handle(&Command::GoTo(PageTarget::Next))
            .expect("a turn crosses");
        assert!(draw_confined(&mut confined, &mut backend));
        ahead.push(ms(began));
    }
    let mut back = Vec::new();
    for _ in 0..wanted {
        let began = Instant::now();
        confined
            .handle(&Command::GoTo(PageTarget::Previous))
            .expect("a turn crosses");
        assert!(draw_confined(&mut confined, &mut backend));
        back.push(ms(began));
        confined
            .handle(&Command::GoTo(PageTarget::Next))
            .expect("a turn crosses");
        assert!(draw_confined(&mut confined, &mut backend));
    }
    peak = peak.max(children_kib("VmHWM:"));
    let worker_anon = children_kib("RssAnon:");
    drop(confined);
    let host = status_kib("self", "VmHWM:").unwrap_or(0);
    print_turns(
        cold_open,
        first_page,
        &turns,
        &ahead,
        &back,
        host.saturating_add(peak),
    );
    // The worker's anonymous memory at its last frame, beside the figures rather than among them:
    // the launch gate's memory band is anonymous memory, where `peak_kib` counts mapped pages too.
    #[expect(
        clippy::cast_precision_loss,
        reason = "a kibibyte count below 2^52, printed"
    )]
    print_figures(&[
        ("worker_anon_kib", worker_anon as f64),
        ("worker_start_ms", worker_start),
        ("worker_wait_ms", worker_wait),
    ]);
}

/// A viewport of nothing before the open, as `quorra-confined` sends it: the worker's own starting
/// size would have page one interpreted inside `Command::Open`, at a size nobody asked for, where
/// the in-process window's `Viewer::new(0, 0, 1.0)` interprets nothing until its first `Resize`.
fn no_viewport_yet(confined: &mut Confined) {
    confined.handle(&no_viewport()).expect("a resize crosses");
}

/// The command [`no_viewport_yet`] sends.
fn no_viewport() -> Command {
    Command::Resize {
        width: 0,
        height: 0,
        scale: 1.0,
    }
}

/// Tells the worker the host rests, as `quorra-confined` does, until the read it started has been
/// taken in: [`Ahead::Nothing`] once the next page is read and kept, or there is none.
fn rest_until_read(confined: &mut Confined) {
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(30) {
        match confined.read_ahead().expect("the read ahead crosses") {
            Ahead::Nothing => return,
            Ahead::Started | Ahead::Reading => std::thread::sleep(Duration::from_millis(2)),
        }
    }
    panic!("the worker's read ahead did not end in thirty seconds");
}

/// Starts the worker the read-ahead and read-back turns are taken on, opened at `path` and sized,
/// with no device held while it starts.
fn second_worker(path: &Path) -> Confined {
    let mut confined = Confined::start().expect("a second confined viewer starts");
    no_viewport_yet(&mut confined);
    confined.handle(&restrict()).expect("a restriction crosses");
    confined.handle(&open(path)).expect("an open crosses");
    confined.handle(&resize()).expect("a resize crosses");
    confined
}

/// Gives the device up for `wait`, which draws nothing, and brings a second one up after it, warmed
/// by one untimed draw of the page showing so that the next timed draw carries no pipeline build.
///
/// The card is held only while the child draws (`doc/questions/A2558`, ADR 8888); what it costs is
/// one bring-up and one draw per wait, outside every figure.
fn across_a_wait(
    backend: QuorraRasterizer,
    confined: &mut Confined,
    wait: impl FnOnce(&mut Confined),
) -> QuorraRasterizer {
    drop(backend);
    wait(confined);
    let mut backend = device();
    assert!(draw_confined(confined, &mut backend), "the warm-up drew");
    backend
}

/// Asks the worker for the frame and draws what crossed as marks on the device. Whether a page
/// crossed.
fn draw_confined(confined: &mut Confined, backend: &mut QuorraRasterizer) -> bool {
    let Ok(Reply::Frame(frames)) = confined.query(Query::Frame) else {
        return false;
    };
    for framed in &frames {
        match &framed.payload {
            Payload::List { list, target } => {
                if backend.rasterize(list, *target).is_err() {
                    return false;
                }
            }
            Payload::Raster(_) | Payload::Window { .. } => {
                println!(
                    "note page {} crossed as pixels",
                    framed.page.saturating_add(1)
                );
            }
        }
    }
    !frames.is_empty()
}
