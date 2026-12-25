//! `doc/performance.md`'s table of what a page turn and a zoom step cost, held to bands.
//!
//! # Why this exists
//!
//! `CLAUDE.md` principle 2: "Perf gates run at every merge: cold open, time-to-first-page,
//! page-turn latency, memory high-water". `crates/viewer-ui/tests/launch_path.rs`
//! holds the first two and one page turn inside one already-drawn document — the cheap end of
//! the gesture. The table `examples/frame_budget` prints is the other end, a turn onto a page whose
//! outlines the device has not seen and a notch of zoom on it, across ten page classes, and until
//! this gate nothing held it: three of its rows doubled over two batches and the table was the only
//! place it showed, the next time somebody re-took it by hand (ADR 1513).
//!
//! This holds the `turn` and `step` rows of every page of that table to a band each in
//! [`doc/checks/turn-path.toml`](../../../doc/checks/turn-path.toml), measured by the table's own
//! method — `support/frame_cost.rs` is the one copy of it, which `frame_budget` prints from — and
//! beside them the second table's `seventh`: the same turn drawn as the seventh frame of a device
//! that has lived through six, which is the device a window keeps. Every other row is drawn on a
//! device made for its round, and a change whose cost depends on the device's own state reads
//! differently there (trap 116, ADR 1607).
//!
//! # How a figure is taken, and when it is judged
//!
//! The launch gate's discipline, for its reasons, which that file's module comment argues:
//!
//! - **Each figure is the minimum of [`SAMPLES`] fresh processes of [`ROUNDS`] rounds each**,
//!   pinned to the machine's fastest cores (derived from `cpuinfo_max_freq`, never written down)
//!   with rayon given exactly those cores — the table's "minimum of three runs of five rounds,
//!   pinned". Contention adds time and never removes it. A machine with one class of core, or
//!   none that publishes its clock, is not pinned and is judged all the same, as the launch gate
//!   judges it: the pinning removes a choice between two classes, and there is none (ADR 2661).
//! - **Every round starts on warm cores**: `frame_cost::warm_the_cores` keeps each core the
//!   child is pinned to busy for 30 ms first, so that a light page is measured at the clock a
//!   working processor runs at and not at the one an idle core wakes at, which read the mesh
//!   page's turn a quarter high on alternate runs of a quiet machine (ADR 1577).
//! - **Every child runs the launch gate's calibration probe after its rounds**: the smallest
//!   committed document opened from memory and its first page interpreted, fifty times, the
//!   quickest. A child whose probe is outside the check file's band did not have the machine it
//!   claims to measure, and its figures are printed and not used.
//! - **A child is started only below a load average of one per physical core**, re-tried up to
//!   [`LOAD_ATTEMPTS`] times, because above it a child shares a core with a neighbour and nothing
//!   in a clock can subtract that (the launch gate's `the_load_ceiling`, ADR 0916).
//! - **And only on a device nobody else is drawing on**: a processor's load average does not
//!   count the graphics device, and a neighbour's GPU work stretches a step row 2.5× at a load
//!   the ceiling admits (trap 101). So each child is also bracketed by [`device_busy`] — the
//!   share of a short window the device's own counter says it was busy, read before the child
//!   starts and again after it exits — and a child either reading finds above the check file's
//!   `device_busy_percent` is printed with that figure and not judged (ADR 1537).
//! - **And against the band of the clock it ran at**: the device runs a child at its lowest clock
//!   level or at a raised one, both at a quiet busy share, and a page whose step is the device's
//!   own work reads about three times slower at the lowest (trap 274). So the child reads the
//!   driver's table of levels through every timed frame (`support/device_clock.rs`), each figure is
//!   printed with its residency per level, and a figure read wholly at the lowest level is judged
//!   against the row's `<figure>_lowest_ms` where the row states one ([`band_for`], ADR 2402).
//!   Where no device publishes the table the header line says so and every figure is judged as
//!   before.
//! - **Run only under the profile the bands state, and refused under any other** (ADR 9455): the
//!   witness below is part of the claim, and a test binary of another profile finds the sandbox's
//!   worker in that profile's directory, where nothing rebuilt it, so even a count moves. Judged
//!   pinned, with at least one fit child per row. A run with no fit child prints every figure and
//!   says why it judged none of them — the run is then a measurement, not a verdict, and says so
//!   rather than passing or failing on a machine nobody measured.
//! - **Each row carries a witness that cannot move with the machine**: the page's command count.
//!   A page that now draws a different list is a different measurement, and the run fails on it
//!   whatever the clock says, so that a band is never silently held by a page drawing less.
//!
//! A figure that falls out of the *bottom* of its band is printed `BELOW` and holds nothing (ADR
//! 7397): it names no slowdown, a band taken at a busier load reads a quicker machine this way, and
//! an instrument that stopped drawing is the command-count witness's failure, above. A page
//! twice as fast is a win, re-banded on purpose with its reason written beside it.
//!
//! # The counted half, and the clocks once a day
//!
//! **Without [`CLOCK_FIGURES`] in the environment the gate takes no clock at all**, and holds each
//! row's two figures that no machine can move, which is a merge's run at any load (ADR 9366). The
//! turn, seventh and step rows are wall clocks, claims about a machine, and they are taken once a day
//! on an idle machine by `tools/daily-clocks.sh`, which sets the variable; a round measuring what it
//! changed sets it too, and its figures are evidence for that round rather than a merge's verdict.
//! The counted half runs either way.
//!
//! - **The witness**: the page interpreted once, in this process, and its commands counted.
//! - **The instructions the interpretation executes** (`interpret_kinstructions`, ADR 9609), under
//!   callgrind, so that a page whose list is the same and whose making became dearer is seen by the
//!   merge that made it so. A child opens the document, reads the page before and turns to the page;
//!   a second stops where the turn begins ([`frame_cost::arrive`]); the figure is the difference, in
//!   this program's own object (ADR 2666). A difference and not callgrind's `--toggle-collect`, which
//!   collects on the thread that enters the function and leaves out what the interpretation gives
//!   to rayon's pool: a third to three quarters of a page of photographs.
//! - **The instructions finding a page executes** (`find_page_kinstructions`, ADR 9944), once for the
//!   gate: a row's two children have both found their page where the first of them stops, so the
//!   lookup is in no row. The last page of a flat tree of thousands is found, by the same difference.
//! - **The instructions naming a colour space executes** (`named_space_kinstructions`, ADR 10123),
//!   once for the gate, by the rows' own difference: a page that names one of four spaces before each
//!   of its marks, none of them `ICCBased`, because no page of the table names one often.
//! - **The instructions showing a bitmap font executes** (`bitmap_glyph_kinstructions`, ADR 10186),
//!   once for the gate and by the same difference: a page of a few letters shown thousands of times.
//!
//! **What no count holds**: what the sandbox's worker executes to decode an image, because it is a
//! program of its own and callgrind follows this one; and everything after the list, the scene walk,
//! raster's encode, the upload and the device's passes, because a child under callgrind has no
//! device. Those stay the clocks'.
//!
//! # What it needs beside it
//!
//! The pages carry `DCTDecode` images, which `pdf-sandbox`'s worker program decodes (ADR 4910), and
//! Cargo builds no other package's program for this test: [`require_the_sandbox`] stops a run that
//! has none before it counts a page (trap 10, ADR 9783). The check file's documents have to be on the
//! disk too, and one that is not fails the run by its path (`absent_documents.rs`, ADR 9783).
//!
//! # Running it
//!
//! ```text
//! cargo test --release -p render-raster --test turn_path -- --ignored --nocapture
//! PDFVIEWER_TURN_CLOCKS=1 cargo test --release -p render-raster --test turn_path -- --ignored --nocapture
//! ```
//!
//! The first takes two to three minutes of processor time, eight children at once, and needs
//! `valgrind`, without which it ends `NOT JUDGED`. The second draws on the real adapter without a
//! window, as `frame_budget` does, and takes a few minutes: ten pages, three children each, five
//! rounds a child.

#![expect(
    clippy::print_stdout,
    reason = "a gate whose output is the numbers a person reads to see what moved"
)]
#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::cast_precision_loss,
    reason = "a gate states a broken measurement by stopping, and its window is a few thousand \
              pixels"
)]

#[path = "../../../tools/conformance/test-support/absent_documents.rs"]
mod absent_documents;
#[path = "support/bitmap_glyphs.rs"]
mod bitmap_glyphs;
#[path = "../../../tools/conformance/test-support/callgrind.rs"]
mod callgrind;
#[path = "support/device_clock.rs"]
mod device_clock;
#[path = "support/flat_pages.rs"]
mod flat_pages;
#[path = "support/frame_cost.rs"]
mod frame_cost;
#[path = "../../../tools/conformance/test-support/gpu_lock.rs"]
mod gpu_lock;
#[path = "../../../tools/conformance/test-support/gpu_lock_hook.rs"]
mod gpu_lock_hook;
#[path = "../../../tools/conformance/test-support/machine_bands.rs"]
mod machine_bands;
#[path = "support/named_spaces.rs"]
mod named_spaces;
#[path = "../../../tools/conformance/test-support/not_judged.rs"]
mod not_judged;
#[path = "../../../tools/conformance/test-support/own_processors.rs"]
mod own_processors;
#[path = "../../../tools/conformance/test-support/physical_cores.rs"]
mod physical_cores;
#[path = "support/shared_resources.rs"]
mod shared_resources;

use std::path::PathBuf;
use std::process::Command as Child;
use std::time::Instant;

use device_clock::{LEVELS, Residency};
use frame_cost::{Before, Stages, WINDOW, keep, round};

/// Names what a child process is to do; unset in the parent.
const PHASE: &str = "PDFVIEWER_TURN_PHASE";

/// Asks for the figures that are wall clocks, which are otherwise not taken at all.
///
/// The launch gate's `PDFVIEWER_LAUNCH_CLOCKS`, for this gate's rows: an environment variable, the
/// owner's stated house style for such a switch (`doc/questions/A28`). Unset, the gate holds each
/// row's counted figures and draws no frame; set, it takes every clock row after them (ADR 9366).
const CLOCK_FIGURES: &str = "PDFVIEWER_TURN_CLOCKS";

/// Set, to `1`, where a child's turn is inside its document ([`Row::within`]).
const WITHIN: &str = "PDFVIEWER_TURN_WITHIN";

/// Names the document a child measures, as its row names it: relative to the repository root, or
/// [`shared_resources::ROW_PATH`].
const DOCUMENT: &str = "PDFVIEWER_TURN_DOCUMENT";

/// Names the page of it, one-based.
const PAGE: &str = "PDFVIEWER_TURN_PAGE";

/// The phase of a counted child that turns to its page and interprets it.
const COUNT_THE_TURN: &str = "count-the-turn";

/// The phase of the counted child beside it, which stops where the turn begins.
const COUNT_BEFORE_THE_TURN: &str = "count-before-the-turn";

/// The phase of a counted child that finds the last page of [`flat_pages`]' document.
const COUNT_FINDING: &str = "count-finding";

/// The phase of the counted child beside it, which stops with the page before found.
const COUNT_BEFORE_FINDING: &str = "count-before-finding";

/// How many counted children run beside each other. A count does not move with its neighbours, so
/// this bounds the children's memory and not their truth.
const COUNTED_AT_ONCE: usize = 8;

/// Names the document the child's calibration probe opens.
const CALIBRATION: &str = "PDFVIEWER_TURN_CALIBRATION";

/// What a child's one line of figures begins with.
const MARKER: &str = "measured ";

/// Rounds a child takes of its page, keeping the quickest of each row: the table's five.
const ROUNDS: usize = 5;

/// Children a figure is the minimum of: the table's three runs.
const SAMPLES: usize = 3;

/// How many times a child waits for the load to fall under the ceiling before it is started
/// anyway and its figures are printed unjudged.
const LOAD_ATTEMPTS: usize = 3;

/// Readings of the device's busy counter [`device_busy`] averages over, and the gap between
/// them: half a second, long enough that one idle or one busy instant does not decide it.
const DEVICE_READINGS: u32 = 20;

/// The gap between two of [`DEVICE_READINGS`].
const DEVICE_READING_GAP: std::time::Duration = std::time::Duration::from_millis(25);

/// How long a planted busy device keeps the device busy unless told otherwise.
const BUSY_SECONDS: &str = "PDFVIEWER_TURN_BUSY_SECONDS";

/// How long [`a_planted_busy_device_is_seen_as_busy`]'s plant keeps the device busy, counted from
/// just before the first dispatch that [`BUSY_FROM_HERE`] follows.
const PLANT_SECONDS: u64 = 6;

/// The line a planted busy device prints once its first dispatch has been answered: the device is
/// busy from here (ADR 1800).
const BUSY_FROM_HERE: &str = "busy device: the first dispatch is answered";

/// Held by each `#[ignore]`d test for its whole run, so that `-- --ignored` — which is how
/// `tools/batch.sh gates` runs this file — never has the planted busy device of
/// [`a_planted_busy_device_is_seen_as_busy`] running on a thread beside the gate it calibrates.
static THE_DEVICE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The calibration probe's passes: the launch gate's fifty.
const CALIBRATION_PASSES: usize = 50;

/// The repository root, where every path in the check file is relative to.
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The one test a child runs: nothing in the parent's run, one page's rounds in a child's.
///
/// Not `#[ignore]`d, so a workspace test run executes it — where it returns at once — and the
/// gate below re-executes this binary selecting it, the launch gate's own idiom.
#[test]
fn turn_probe() {
    let Ok(phase) = std::env::var(PHASE) else {
        return;
    };
    if phase == "busy" {
        let seconds = std::env::var(BUSY_SECONDS)
            .ok()
            .and_then(|text| text.parse().ok())
            .unwrap_or(30);
        keep_the_device_busy(std::time::Duration::from_secs(seconds));
        return;
    }
    if phase == COUNT_THE_TURN || phase == COUNT_BEFORE_THE_TURN {
        be_counted(&phase);
        return;
    }
    if phase == COUNT_FINDING || phase == COUNT_BEFORE_FINDING {
        be_counted_finding(&phase);
        return;
    }
    assert_eq!(
        phase, "measure",
        "a child measures, is counted or keeps the device busy"
    );
    // Every bring-up and frame outside the rounds' own holds takes the lock on its own (ADR 2664).
    gpu_lock_hook::install();
    let named = std::env::var(DOCUMENT).expect("a document");
    // A generated document is written by the parent before its children; a child run by hand
    // writes it where it is missing, so the same command measures it either way.
    let path = shared_resources::resolve(&root(), &named);
    if named == shared_resources::ROW_PATH && !path.is_file() {
        shared_resources::write(&root());
    }
    let document = path.to_string_lossy().into_owned();
    let page: usize = std::env::var(PAGE)
        .expect("a page")
        .parse()
        .expect("a page number");
    let (mut turn, mut warm, mut seventh, mut step) = (None, None, None, None);
    let (mut commands, mut preceded) = (0, false);
    let before = if std::env::var(WITHIN).is_ok_and(|set| set == "1") {
        Before::ThisDocument
    } else {
        Before::AnotherDocument
    };
    for _ in 0..ROUNDS {
        let sample = round(&document, page, WINDOW, before);
        (commands, preceded) = (sample.commands, sample.preceded);
        println!("adapter {}", sample.adapter);
        keep(&mut turn, sample.turn);
        keep(&mut warm, sample.warm);
        keep(&mut seventh, sample.seventh);
        keep(&mut step, sample.step);
    }
    let rounds = "five rounds";
    let (turn, warm, seventh, step) = (
        turn.expect(rounds),
        warm.expect(rounds),
        seventh.expect(rounds),
        step.expect(rounds),
    );
    let calibration = calibration_ms();
    println!(
        "{MARKER}turn_ms={:.3} turn_interp={:.3} turn_encode={:.3} turn_transfer={:.3} \
         turn_readback={:.3} warm_ms={:.3} seventh_ms={:.3} seventh_encode={:.3} \
         seventh_elsewhere={:.3} step_ms={:.3} step_encode={:.3} \
         step_transfer={:.3} step_bytes={} step_uploads={} commands={commands} \
         preceded={} calibration_ms={calibration:.3} turn_threads={} seventh_threads={} \
         step_threads={} {}",
        turn.budget(),
        turn.interpret,
        turn.encode,
        turn.transfer,
        turn.readback,
        warm.budget(),
        seventh.budget(),
        seventh.encode,
        seventh.elsewhere,
        step.budget(),
        step.encode,
        step.transfer,
        step.bytes,
        step.uploads,
        u8::from(preceded),
        turn.threads,
        seventh.threads,
        step.threads,
        [
            ("turn", turn.clock),
            ("seventh", seventh.clock),
            ("step", step.clock)
        ]
        .iter()
        .map(|(figure, clock)| clock_fields(figure, clock))
        .collect::<Vec<_>>()
        .join(" "),
    );
}

/// `residency` as the child's `key=value` fields — `step_sclk0=12 step_sclk0_low=600
/// step_sclk0_high=600 …` for each level read, and `step_sclk_beyond=…` — so the parent reads the
/// level a figure was taken at with the figures themselves (ADR 2402).
fn clock_fields(figure: &str, residency: &Residency) -> String {
    let mut fields: Vec<String> = (0..LEVELS)
        .filter(|&level| residency.samples[level] > 0)
        .map(|level| {
            format!(
                "{figure}_sclk{level}={} {figure}_sclk{level}_low={} {figure}_sclk{level}_high={}",
                residency.samples[level], residency.low_mhz[level], residency.high_mhz[level]
            )
        })
        .collect();
    fields.push(format!("{figure}_sclk_beyond={}", residency.beyond));
    fields.join(" ")
}

/// The residency `clock_fields` wrote for `figure`, read back from a child's fields.
fn clock_of(fields: &Fields, figure: &str) -> Residency {
    let mut residency = Residency::default();
    // The child prints whole numbers of readings and megahertz, each far under `u32::MAX`.
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let whole = |key: String| fields.get(&key).map_or(0, |value| *value as u32);
    for level in 0..LEVELS {
        residency.samples[level] = whole(format!("{figure}_sclk{level}"));
        residency.low_mhz[level] = whole(format!("{figure}_sclk{level}_low"));
        residency.high_mhz[level] = whole(format!("{figure}_sclk{level}_high"));
    }
    residency.beyond = whole(format!("{figure}_sclk_beyond"));
    residency
}

/// The launch gate's probe: the calibration document opened from bytes in memory and its first
/// page interpreted, [`CALIBRATION_PASSES`] times, the quickest, in milliseconds.
fn calibration_ms() -> f64 {
    let path = std::env::var(CALIBRATION).expect("a calibration document");
    let bytes = std::fs::read(&path).expect("the calibration document reads");
    let mut quickest = f64::INFINITY;
    for _ in 0..CALIBRATION_PASSES {
        let began = Instant::now();
        let opened = pdf_syntax::Document::open(bytes.clone()).expect("it opens");
        let pages = pdf_model::Pages::new(&opened);
        let page = pages.get(0).expect("a first page");
        let interpreted = pdf_model::interpret(&opened, &page);
        assert!(
            interpreted.display_list.command_count() > 0,
            "the calibration page draws"
        );
        quickest = quickest.min(frame_cost::ms(began.elapsed()));
    }
    quickest
}

/// The device's busy share over half a second, in percent: the mean of [`DEVICE_READINGS`] of
/// the kernel's own counter, the busiest device where there are several, or `None` where no
/// device offers one.
///
/// The counter is amdgpu's `gpu_busy_percent`, the driver's reading of how much of a recent
/// interval the graphics engine was working. It is read from outside the gate's own work — before
/// a child starts and after it exits — so the figure is a neighbour's and the compositor's, with
/// at most the tail of the child's own work in the second reading, since the driver averages over
/// an interval that lags. A device with no such file (another driver) is printed as unread and the
/// child judged on the processor's figures alone, which the print says, so that it is never taken
/// for a pass the device check gave (ADR 1537).
fn device_busy() -> Option<f64> {
    let counters: Vec<PathBuf> = std::fs::read_dir("/sys/class/drm")
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path().join("device/gpu_busy_percent"))
        .filter(|path| path.is_file())
        .collect();
    let read =
        |path: &PathBuf| -> Option<f64> { std::fs::read_to_string(path).ok()?.trim().parse().ok() };
    if counters.iter().all(|path| read(path).is_none()) {
        return None;
    }
    let mut sums = vec![0.0_f64; counters.len()];
    for reading in 0..DEVICE_READINGS {
        if reading > 0 {
            // A cadence, not a wait for an event: the figure is a mean over an interval, and the
            // gap is what spreads the readings across it (ADR 1800).
            std::thread::sleep(DEVICE_READING_GAP);
        }
        for (sum, path) in sums.iter_mut().zip(&counters) {
            *sum += read(path).unwrap_or(0.0);
        }
    }
    sums.into_iter()
        .map(|sum| sum / f64::from(DEVICE_READINGS))
        .reduce(f64::max)
}

/// The processes holding a render node open, as far as this account can see them, for the line
/// beside each child (trap 262).
///
/// A process's descriptors are readable only by its own account or by a privileged one: a
/// neighbour of this account — a sibling's walk, a window drive — is listed by pid and name, and
/// another account's — the desktop session's compositor, a browser — is not, nor is any other
/// listing of them open to this account (the DRM `clients` file is under a debugfs only root may
/// enter, a descriptor's `fdinfo` asks for the access `ptrace` does). So the line counts the
/// processes it could not read and leaves the device's own busy share and clock level to stand for
/// them (ADR 2403).
fn render_node_holders() -> String {
    let Ok(processes) = std::fs::read_dir("/proc") else {
        return "unlisted (no /proc)".to_owned();
    };
    let mine = std::process::id().to_string();
    let (mut held, mut unread) = (Vec::new(), 0_usize);
    for process in processes.filter_map(Result::ok) {
        let pid = process.file_name().to_string_lossy().into_owned();
        if pid == mine || !pid.bytes().all(|byte| byte.is_ascii_digit()) {
            continue;
        }
        let Ok(descriptors) = std::fs::read_dir(process.path().join("fd")) else {
            unread = unread.saturating_add(1);
            continue;
        };
        let holds = descriptors.filter_map(Result::ok).any(|descriptor| {
            std::fs::read_link(descriptor.path())
                .is_ok_and(|target| target.to_string_lossy().starts_with("/dev/dri/renderD"))
        });
        if holds {
            let name = std::fs::read_to_string(process.path().join("comm")).unwrap_or_default();
            held.push(format!("{pid} {}", name.trim()));
        }
    }
    let listed = if held.is_empty() {
        "held by no process of this account".to_owned()
    } else {
        format!("held by {}", held.join(", "))
    };
    format!("{listed}, {unread} process(es) of other accounts unreadable")
}

/// A planted busy device, for calibrating [`device_busy`]: a compute shader of dependent
/// multiply-adds, dispatched and waited for back to back on the adapter the gate draws on, until
/// `for_how_long` has passed. One thread submits and waits, so it costs the processor about one
/// core, which the load ceiling admits, and the device nearly all of its time — the neighbour
/// trap 101 describes, made on purpose.
fn keep_the_device_busy(for_how_long: std::time::Duration) {
    use raster_gpu::wgpu;
    const SPIN: &str = "
        @group(0) @binding(0) var<storage, read_write> sink: array<f32>;
        @compute @workgroup_size(64)
        fn spin(@builtin(global_invocation_id) id: vec3<u32>) {
            var x = f32(id.x) * 1e-6;
            for (var i = 0u; i < 100000u; i = i + 1u) {
                x = fma(x, 1.0000001, 1e-7);
            }
            sink[id.x % 1024u] = x;
        }
    ";
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .expect("an adapter to keep busy");
    // A planted neighbour is device work for as long as it runs, and holds the lock for that long.
    let _held = gpu_lock::Hold::when(
        adapter.get_info().device_type != wgpu::DeviceType::Cpu,
        "busy-device",
    );
    let (gpu, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("a device to keep busy");
    let module = gpu.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("turn_path busy device"),
        source: wgpu::ShaderSource::Wgsl(SPIN.into()),
    });
    let pipeline = gpu.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("turn_path busy device"),
        layout: None,
        module: &module,
        entry_point: Some("spin"),
        compilation_options: wgpu::PipelineCompilationOptions::default(),
        cache: None,
    });
    let sink = gpu.create_buffer(&wgpu::BufferDescriptor {
        label: Some("turn_path busy device"),
        size: 4096,
        usage: wgpu::BufferUsages::STORAGE,
        mapped_at_creation: false,
    });
    let group = gpu.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("turn_path busy device"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: sink.as_entire_binding(),
        }],
    });
    let began = Instant::now();
    let mut dispatches = 0_u64;
    while began.elapsed() < for_how_long {
        let mut encoder = gpu.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(4096, 1, 1);
        }
        queue.submit([encoder.finish()]);
        gpu.poll(wgpu::PollType::wait_indefinitely())
            .expect("the busy device answers");
        if dispatches == 0 {
            println!("{BUSY_FROM_HERE}");
        }
        dispatches = dispatches.saturating_add(1);
    }
    println!(
        "busy device: {dispatches} dispatches in {:.1} s",
        began.elapsed().as_secs_f64()
    );
}

/// A band, `low .. high`.
#[derive(Debug, Clone, Copy)]
struct Band {
    low: f64,
    high: f64,
}

impl Band {
    fn holds(self, value: f64) -> bool {
        value >= self.low && value <= self.high
    }

    /// Which side of the band a figure is on. Only [`Side::Above`] is a slowdown (ADR 7397).
    fn side(self, value: f64) -> Side {
        if value < self.low {
            Side::Below
        } else if value > self.high {
            Side::Above
        } else {
            Side::Inside
        }
    }
}

/// Where a figure lies against its band.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Inside,
    /// Quicker than the band's floor: reported, and not a failure.
    Below,
    /// Slower than the band's ceiling: the failure.
    Above,
}

/// One `[[page]]` of the check file.
#[derive(Debug, Default)]
struct Row {
    path: String,
    page: usize,
    commands: usize,
    /// How many thousands of instructions the page's interpretation executes ([`count_the_turns`]).
    interpret_kinstructions: Option<Band>,
    /// Whether the row's `turn` and `seventh` are a turn inside the document: drawn on a device
    /// that showed the page before, rather than another document's ([`Before`]).
    within: bool,
    turn_ms: Option<Band>,
    /// The turn as a long-lived device's seventh frame (ADR 1607).
    seventh_ms: Option<Band>,
    step_ms: Option<Band>,
    /// The turn's band at the device's lowest clock, where the row states one ([`band_for`]).
    turn_lowest_ms: Option<Band>,
    /// The seventh frame's.
    seventh_lowest_ms: Option<Band>,
    /// The step's.
    step_lowest_ms: Option<Band>,
    /// The slowest clock the turn's `turn_ms` runs were read at, stated beside `turn_lowest_ms`
    /// ([`band_for`]).
    turn_raised_mhz: Option<u32>,
    /// The seventh frame's.
    seventh_raised_mhz: Option<u32>,
    /// The step's.
    step_raised_mhz: Option<u32>,
}

/// The check file.
#[derive(Debug, Default)]
struct Check {
    profile: String,
    calibration_document: String,
    calibration_ms: Option<Band>,
    /// The busiest [`device_busy`] a child may be bracketed by and still be judged.
    device_busy_percent: Option<f64>,
    /// How many thousands of instructions finding a page in the page tree executes
    /// ([`count_the_finding`]).
    find_page_kinstructions: Option<Band>,
    /// How many thousands of instructions a page that names a colour space before each of its marks
    /// takes to interpret ([`count_the_naming`]).
    named_space_kinstructions: Option<Band>,
    /// How many thousands of instructions a page set in a bitmap font takes to interpret
    /// ([`count_the_bitmap_glyphs`]).
    bitmap_glyph_kinstructions: Option<Band>,
    pages: Vec<Row>,
}

/// Reads `low .. high`.
fn band(value: &str, at: usize) -> Band {
    let (low, high) = value
        .split_once("..")
        .unwrap_or_else(|| panic!("line {at} is not `low .. high`"));
    let number = |part: &str| -> f64 {
        part.trim()
            .parse()
            .unwrap_or_else(|_| panic!("line {at}'s bound is not a number"))
    };
    Band {
        low: number(low),
        high: number(high),
    }
}

/// Reads the subset of TOML the check file is written in: comments, `key = value` lines and
/// `[[page]]` headers. A key it does not know is an error rather than a silence, so a band
/// misspelt is a failure rather than a figure nobody judges.
fn parse(text: &str) -> Check {
    let mut check = Check::default();
    // The keys the header or the row being read has stated: a key stated twice is how a row whose
    // `[[page]]` header was left out reads, its figures landing on the row above, and taking the
    // second would drop the first from the check without a word (review 2346, Q05).
    let mut stated: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for (index, line) in text.lines().enumerate() {
        let at = index.saturating_add(1);
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line == "[[page]]" {
            check.pages.push(Row::default());
            stated.clear();
            continue;
        }
        let (key, value) = line
            .split_once('=')
            .unwrap_or_else(|| panic!("line {at} is not `key = value`"));
        let (key, value) = (key.trim(), value.trim());
        assert!(
            stated.insert(key.to_owned()),
            "line {at} states `{key}` a second time; is a [[page]] header missing above it?"
        );
        let text = || value.trim_matches('"').to_owned();
        let count = || -> usize {
            value
                .parse()
                .unwrap_or_else(|_| panic!("line {at} is not a count"))
        };
        let mhz = || -> u32 {
            value
                .parse()
                .unwrap_or_else(|_| panic!("line {at} is not a clock in whole megahertz"))
        };
        match (check.pages.last_mut(), key) {
            (None, "machine") | (Some(_), "why") => {}
            (None, "profile") => check.profile = text(),
            (None, "calibration_document") => check.calibration_document = text(),
            (None, "calibration_ms") => check.calibration_ms = Some(band(value, at)),
            (None, "device_busy_percent") => {
                check.device_busy_percent = Some(
                    value
                        .parse()
                        .unwrap_or_else(|_| panic!("line {at}'s threshold is not a number")),
                );
            }
            (None, "find_page_kinstructions") => {
                check.find_page_kinstructions = Some(band(value, at));
            }
            (None, "named_space_kinstructions") => {
                check.named_space_kinstructions = Some(band(value, at));
            }
            (None, "bitmap_glyph_kinstructions") => {
                check.bitmap_glyph_kinstructions = Some(band(value, at));
            }
            (Some(row), "path") => row.path = text(),
            (Some(row), "page") => row.page = count(),
            (Some(row), "commands") => row.commands = count(),
            (Some(row), "interpret_kinstructions") => {
                row.interpret_kinstructions = Some(band(value, at));
            }
            (Some(row), "within") => {
                row.within = match value {
                    "true" => true,
                    "false" => false,
                    _ => panic!("line {at} is not `true` or `false`"),
                };
            }
            (Some(row), "turn_ms") => row.turn_ms = Some(band(value, at)),
            (Some(row), "seventh_ms") => row.seventh_ms = Some(band(value, at)),
            (Some(row), "step_ms") => row.step_ms = Some(band(value, at)),
            (Some(row), "turn_lowest_ms") => row.turn_lowest_ms = Some(band(value, at)),
            (Some(row), "seventh_lowest_ms") => row.seventh_lowest_ms = Some(band(value, at)),
            (Some(row), "step_lowest_ms") => row.step_lowest_ms = Some(band(value, at)),
            (Some(row), "turn_raised_mhz") => row.turn_raised_mhz = Some(mhz()),
            (Some(row), "seventh_raised_mhz") => row.seventh_raised_mhz = Some(mhz()),
            (Some(row), "step_raised_mhz") => row.step_raised_mhz = Some(mhz()),
            _ => panic!("line {at}: `{key}` is not a key of the check file"),
        }
    }
    check
}

/// The CPUs of the machine's fastest class, as `taskset` takes them, or `None` where every CPU
/// is of one class — the launch gate's `the_performance_cores`, among the CPUs this process may run
/// on for its reason.
fn performance_cores() -> Option<(String, usize)> {
    let mut speeds: Vec<(usize, u64)> = Vec::new();
    let allowed = physical_cores::the_cpus_this_process_may_run_on();
    for cpu in 0..1024_usize {
        if allowed
            .as_ref()
            .is_some_and(|allowed| !allowed.contains(&cpu))
        {
            continue;
        }
        let path = format!("/sys/devices/system/cpu/cpu{cpu}/cpufreq/cpuinfo_max_freq");
        let Ok(text) = std::fs::read_to_string(&path) else {
            break;
        };
        speeds.push((cpu, text.trim().parse().ok()?));
    }
    let fastest = speeds.iter().map(|&(_, speed)| speed).max()?;
    if speeds.iter().all(|&(_, speed)| speed == fastest) {
        return None;
    }
    let list: Vec<String> = speeds
        .iter()
        .filter(|&&(_, speed)| speed == fastest)
        .map(|&(cpu, _)| cpu.to_string())
        .collect();
    let count = list.len();
    Some((list.join(","), count))
}

/// The load a child may start under: the ceiling handed over with this run's processors
/// ([`own_processors`], ADR 9805), and else the physical cores this process may run on — the launch
/// gate's `the_load_ceiling` and its argument ([`physical_cores`], ADR 3959).
fn load_ceiling() -> f64 {
    if let Some(handed) = own_processors::handed() {
        return handed.ceiling;
    }
    physical_cores::this_process_may_run_on()
        .and_then(|cores| u32::try_from(cores).ok())
        .filter(|&cores| cores > 0)
        .map_or(f64::INFINITY, f64::from)
}

/// How many of the processors handed to this run are busy, and where it was handed none the
/// one-minute load average, or infinity where there is no `/proc`.
fn the_load() -> f64 {
    if let Some(handed) = own_processors::handed() {
        return handed.busy();
    }
    std::fs::read_to_string("/proc/loadavg")
        .ok()
        .and_then(|text| text.split_whitespace().next()?.parse().ok())
        .unwrap_or(f64::INFINITY)
}

/// Fails the gate if this build cannot reach the sandboxed image decoder, with `launch_path`'s
/// function of the same name and for its reason: a `DCTDecode`, `CCITTFaxDecode`, `JBIG2Decode` or
/// `JPXDecode` image that no worker decodes draws nothing, so the page is quicker, draws fewer
/// commands, and is not the page the rows were taken on (trap 10, ADRs 0557, 9455).
fn require_the_sandbox() {
    if let Err(error) = pdf_model::image::sandboxed_decoder() {
        panic!(
            "turn path: the sandboxed image decoder is not available, so every page below would \
             draw without its images: {error}"
        );
    }
}

/// Fails the gate before it starts a child when this binary was built under `profile` and the
/// bands are a claim about `stated` (ADR 9455).
///
/// A refusal rather than a run that prints and judges nothing, because the witness is judged
/// under every profile and is not profile-free: a test binary finds the sandbox's worker beside
/// itself, in its own profile's directory, and `cargo test` builds no other package's binary, so a
/// `debug/` worker from an older tree refuses every confined decode and the page draws fewer
/// commands. Under `test` the witnesses of `issue12841_reduced`, `22060_A1_01_Plans`, `issue13931`,
/// `issue14415` and the shared-resources page moved for that reason alone.
fn refuse_another_profile(profile: &str, stated: &str) {
    assert!(
        profile == stated,
        "turn path: REFUSED — this binary was built under `{profile}`, and every band and witness \
         in doc/checks/turn-path.toml is a claim about `{stated}`; run it as \
         `cargo test --profile {stated} -p render-raster --test turn_path -- --ignored \
         --nocapture` (ADR 9455)"
    );
}

/// The cargo profile this binary was built under, by `pdf_sandbox::beside`'s reading of both of
/// Cargo's layouts for a test executable (ADR 2914).
fn profile_of_this_binary() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|exe| {
            pdf_sandbox::beside::cargo_profile_directory(&exe)
                .ok()?
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| "unknown".to_owned())
}

/// One child's figures, by key.
type Fields = std::collections::BTreeMap<String, f64>;

/// Runs one child on `row`, pinned where `pinning` names cores, and reads its line.
fn child(row: &Row, check: &Check, pinning: Option<&(String, usize)>) -> Fields {
    let exe = std::env::current_exe().expect("this binary");
    let mut command = if let Some((cores, count)) = pinning {
        let mut wrapper = Child::new("taskset");
        wrapper.arg("-c").arg(cores).arg(exe);
        // Rayon is given the cores the child is pinned to, which is what it finds by itself
        // under `taskset` and what the table was taken with — and not the four a batch's gate
        // runner sets for its corpus walks.
        wrapper.env("RAYON_NUM_THREADS", count.to_string());
        wrapper
    } else {
        let mut bare = Child::new(exe);
        bare.env_remove("RAYON_NUM_THREADS");
        bare
    };
    let output = command
        .args(["--exact", "turn_probe", "--nocapture", "--test-threads=1"])
        .current_dir(root())
        // Headless, as `frame_budget` draws: a display the agent user has no cookie for costs
        // a failed handshake per device.
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env(PHASE, "measure")
        .env(DOCUMENT, &row.path)
        .env(WITHIN, if row.within { "1" } else { "0" })
        .env(PAGE, row.page.to_string())
        .env(CALIBRATION, &check.calibration_document)
        .output()
        .expect("the child runs");
    let said = String::from_utf8_lossy(&output.stdout);
    let Some(line) = said
        .lines()
        .find_map(|line| line.split_once(MARKER).map(|(_, figures)| figures))
    else {
        let complaint = String::from_utf8_lossy(&output.stderr);
        let last: Vec<&str> = complaint.lines().rev().take(4).collect();
        panic!(
            "the child for {} page {} measured nothing ({}): {}",
            row.path,
            row.page,
            output.status,
            last.join(" / ")
        );
    };
    line.split_whitespace()
        .filter_map(|piece| piece.split_once('='))
        .filter_map(|(key, value)| Some((key.to_owned(), value.parse().ok()?)))
        .collect()
}

/// One figure, in milliseconds, with the device's clock level through the frames it came from.
#[derive(Debug, Clone, Copy)]
struct Figure {
    ms: f64,
    clock: Residency,
}

impl Figure {
    /// The quicker of two, with its own child's clock: the level is a fact about the frames the
    /// figure was read off, not about the row (ADR 2402).
    fn quicker(self, other: Self) -> Self {
        if other.ms < self.ms { other } else { self }
    }
}

/// One child's judged figures, or the quickest of each over several children.
#[derive(Debug, Clone, Copy)]
struct Figures {
    turn: Figure,
    /// The turn as a long-lived device's seventh frame (ADR 1607).
    seventh: Figure,
    step: Figure,
}

impl Figures {
    /// The quicker of each figure, taken figure by figure.
    fn quickest(self, other: Self) -> Self {
        Self {
            turn: self.turn.quicker(other.turn),
            seventh: self.seventh.quicker(other.seventh),
            step: self.step.quicker(other.step),
        }
    }
}

/// Where the device's clock stood through a figure's frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Level {
    /// Every reading at the table's first line, the device's lowest clock.
    Lowest,
    /// Every reading above it.
    Raised,
    /// Readings on both sides: the clock moved through the figure's frames.
    Mixed,
    /// No reading: no device here publishes its table, or no reading fell inside the frames.
    Unread,
}

/// The level `clock` says its frames ran at.
fn level(clock: &Residency) -> Level {
    match (clock.readings(), clock.samples[0]) {
        (0, _) => Level::Unread,
        (all, lowest) if lowest == all => Level::Lowest,
        (_, 0) => Level::Raised,
        _ => Level::Mixed,
    }
}

/// The slowest clock `clock` read on any line of the table above its first, where it read one.
fn slowest_raised_mhz(clock: &Residency) -> Option<u32> {
    (1..LEVELS)
        .filter(|&line| clock.samples[line] > 0)
        .map(|line| clock.low_mhz[line])
        .min()
}

/// What a row states for one figure: its band, and — where the device's lowest clock moves the
/// figure out of it — the band at that clock and the slowest clock the first band's runs were
/// read at ([`band_for`]).
#[derive(Debug, Clone, Copy)]
struct Bands {
    main: Band,
    lowest: Option<Band>,
    raised_from_mhz: Option<u32>,
}

/// The band a figure whose frames read `clock` is judged against, with the words that say which
/// it is, or why it is not judged.
///
/// **A band is a claim about the clock its figures were read at** (ADR 2402, trap 274). The device
/// runs a row at its lowest clock level or at a raised one, both with the device check's quiet
/// share, and most figures read inside one band at either; a figure that is the device's own work
/// does not — `issue19802.pdf`'s step reads about three times slower at the lowest. A row states
/// `<figure>_lowest_ms` for such a figure, taken at the lowest level by this file's rule, and its
/// `<figure>_ms` then holds the raised level only. So a figure read wholly at the lowest level is
/// judged against the lowest band where the row states one, a figure whose clock moved between
/// the two through its frames is not judged where the row states both, and every other figure —
/// one level, or a clock this machine does not publish — against `<figure>_ms`, as the gate
/// judged before it read the clock.
///
/// **The table's middle line is a continuum, and a raised band is a claim from the clock its runs
/// were read at** (ADR 2421). The middle line is the clock of the moment, read from 601 MHz up,
/// and a figure read there at 601 to 628 MHz can read as the lowest level does — `issue19802.pdf`'s
/// step 5.33 ms at 601 to 602 MHz, judged against the raised band and failed. So a row that states
/// both bands states `<figure>_raised_mhz` beside them, the slowest clock its raised band's runs
/// were read at, and a figure read on a raised line below it is not judged: no band was taken
/// there. The bound is an observation of the band's own runs, as the band is, never a cut chosen
/// to sort figures.
fn band_for(bands: Bands, clock: &Residency) -> Result<(Band, &'static str), String> {
    match (level(clock), bands.lowest) {
        (Level::Lowest, Some(band)) => Ok((band, " (the lowest clock's)")),
        (Level::Mixed, Some(_)) => Err(
            "the device's clock moved between its lowest level and a raised one through these \
             frames, and the row states a band for each"
                .to_owned(),
        ),
        (Level::Raised, Some(_)) => match (bands.raised_from_mhz, slowest_raised_mhz(clock)) {
            (Some(from), Some(read)) if read < from => Err(format!(
                "the device's clock read {read} MHz on a raised line, below the {from} MHz the \
                 row's raised band was taken from and above its lowest level, where neither \
                 band was taken"
            )),
            _ => Ok((bands.main, "")),
        },
        _ => Ok((bands.main, "")),
    }
}

/// What one row's children came to: the quickest fit child's figures, or why there is none.
struct Taken {
    /// The quickest of each figure over fit children, and the quickest turn's child's other
    /// fields.
    best: Option<(Figures, Fields)>,
    /// The quickest over every child, fit or not, printed where nothing fit.
    any: Option<Figures>,
    commands: Option<f64>,
    unfit: Vec<String>,
}

/// Takes [`SAMPLES`] children of `row`, keeping only those the machine was fit for.
fn take(row: &Row, check: &Check, pinning: Option<&(String, usize)>, ceiling: f64) -> Taken {
    let mut taken = Taken {
        best: None,
        any: None,
        commands: None,
        unfit: Vec::new(),
    };
    let threshold = check.device_busy_percent.unwrap_or(f64::INFINITY);
    let quiet = |busy: Option<f64>| busy.is_none_or(|busy| busy <= threshold);
    for _ in 0..SAMPLES {
        let (mut load, mut before) = (the_load(), device_busy());
        for _ in 1..LOAD_ATTEMPTS {
            if load <= ceiling && quiet(before) {
                break;
            }
            // A timed back-off, kept: a neighbour's load is nothing this test owns or can be told
            // the end of, and the one-minute load average the kernel recomputes every five
            // seconds cannot have moved much sooner than this (ADR 1800).
            std::thread::sleep(std::time::Duration::from_secs(10));
            (load, before) = (the_load(), device_busy());
        }
        let holders = render_node_holders();
        let fields = child(row, check, pinning);
        let after = device_busy();
        let figure = |key: &str| fields.get(key).copied().expect("the child printed it");
        let timed = |name: &str| Figure {
            ms: figure(&format!("{name}_ms")),
            clock: clock_of(&fields, name),
        };
        let figures = Figures {
            turn: timed("turn"),
            seventh: timed("seventh"),
            step: timed("step"),
        };
        let calibration = figure("calibration_ms");
        taken.commands = Some(figure("commands"));
        taken.any = Some(
            taken
                .any
                .map_or(figures, |quickest| quickest.quickest(figures)),
        );
        let device = match (before, after) {
            (Some(before), Some(after)) => format!("device {before:.0}% / {after:.0}% busy"),
            _ => "device busy unread".to_owned(),
        };
        println!(
            "    child: turn {:.2} seventh {:.2} step {:.2} ms, calibration {calibration:.3} ms, \
             load {load:.2}, {device}; render node before it {holders}",
            figures.turn.ms, figures.seventh.ms, figures.step.ms
        );
        println!(
            "      clock: turn {}; seventh {}; step {}",
            figures.turn.clock, figures.seventh.clock, figures.step.clock,
        );
        let fit_load = load <= ceiling;
        let fit_probe = check
            .calibration_ms
            .is_some_and(|band| band.holds(calibration));
        let fit_device = quiet(before) && quiet(after);
        if fit_load && fit_probe && fit_device {
            match &mut taken.best {
                Some((quickest, kept)) => {
                    if figures.turn.ms < quickest.turn.ms {
                        *kept = fields;
                    }
                    *quickest = quickest.quickest(figures);
                }
                None => taken.best = Some((figures, fields)),
            }
        } else {
            let busiest = [before, after].into_iter().flatten().fold(0.0, f64::max);
            let mut why = vec![format!(
                "load {load:.2} against {ceiling}, calibration {calibration:.3} ms"
            )];
            if !fit_device {
                why.insert(0, format!("device {busiest:.0}% busy against {threshold}%"));
            }
            taken.unfit.push(why.join(", "));
        }
    }
    taken
}

/// Every turn, seventh-frame and step row of `doc/performance.md`'s tables inside its band.
///
/// `#[ignore]`d for the launch gate's reason: it spawns thirty processes that each bring a
/// graphics device up ten times, and takes minutes. `tools/batch.sh gates` runs it behind the
/// lock, and `doc/verify.md` has the line.
#[test]
#[ignore = "spawns a pinned process per sample on the real adapter and takes minutes; run it from \
            tools/batch.sh gates or doc/verify.md"]
fn the_turn_path_stays_inside_its_bands() {
    let _device = THE_DEVICE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let file = root().join("doc/checks/turn-path.toml");
    // The clock bands are this machine's, found by its fingerprint, whose device is the adapter a
    // bring-up here takes — the one every child takes (ADR 2662).
    let bands = machine_bands::for_this_machine(&root(), "turn-path", &this_adapter())
        .unwrap_or_else(|complaint| panic!("{}: {complaint}", file.display()));
    println!("turn path: clock bands from {}", bands.said);
    let check = parse(&bands.text);
    assert!(!check.pages.is_empty(), "the check file names no page");
    // Before the counted half as well: a witness count is the release program's (ADRs 9415, 9455).
    let profile = profile_of_this_binary();
    refuse_another_profile(&profile, &check.profile);
    require_the_sandbox();
    let counted = count_the_rows(&check);
    if std::env::var_os(CLOCK_FIGURES).is_none() {
        println!(
            "turn path: no clock taken — the turn, seventh and step rows are wall clocks; \
             {CLOCK_FIGURES}=1 asks for them on an idle machine, and tools/daily-clocks.sh takes them \
             once a day (ADR 9366)"
        );
        assert!(
            counted.failures.is_empty(),
            "{}",
            counted.failures.join("\n")
        );
        if let Some(why) = counted.unjudged() {
            not_judged::fail("turn path", &why);
        }
        return;
    }
    let pinning = performance_cores();
    let load_limit = load_ceiling();
    let device = device_busy().map_or_else(
        || "unread on this machine, so a child is judged on the processor's figures".to_owned(),
        |busy| format!("{busy:.0}% now"),
    );
    let tables = device_clock::tables();
    let clock = match tables.as_slice() {
        [] => "the device's clock unread on this machine (no `pp_dpm_sclk`), so every figure is \
               judged against its row's one band"
            .to_owned(),
        [one] => format!("the device's clock read from {}", one.display()),
        [first, ..] => format!(
            "the device's clock read from {}, the first of {} devices that publish one",
            first.display(),
            tables.len()
        ),
    };
    println!(
        "turn path: {} page(s), {SAMPLES} children of {ROUNDS} rounds each, pinned to {}, load \
         ceiling {load_limit}{}, device ceiling {}% busy ({device}), {clock}, profile {profile}",
        check.pages.len(),
        pinning
            .as_ref()
            .map_or("nothing", |(cores, _)| cores.as_str()),
        own_processors::handed().map_or_else(String::new, |handed| format!(
            " busy of processors {}",
            handed.list
        )),
        check.device_busy_percent.unwrap_or(f64::INFINITY),
    );
    let mut tally = Tally {
        failures: counted.failures.clone(),
        no_set: bands.unjudged,
        ..Tally::default()
    };
    let mut documents = absent_documents::Documents::new();
    for row in &check.pages {
        if !is_here(row, &mut documents) {
            println!("  {} — absent, skipped", row.path);
            tally.not_here(row);
            continue;
        }
        let taken = take(row, &check, pinning.as_ref(), load_limit);
        tally.row(row, &taken);
    }
    println!(
        "{} figures banded, {} judged, {} outside; {} document(s) absent",
        tally.banded,
        tally.judged,
        tally.failures.len(),
        absent(&documents)
    );
    println!(
        "clock rows printed: {}",
        tally.banded.saturating_add(tally.not_taken)
    );
    assert!(tally.failures.is_empty(), "{}", tally.failures.join("\n"));
    // **A run that judged none of its banded figures is not a pass** (review 2346, Q03; ADR
    // 3958): it measured the machine, and it fails with a line of its own so the train can tell it
    // from a green run as well as from a red one. A failed test rather than an exit, so the other
    // `#[ignore]`d tests of this binary still run and still count (ADR 8101).
    if let Some(why) = counted.unjudged() {
        not_judged::fail("turn path", &why);
    }
    if let Some(why) = tally.judged_none() {
        not_judged::fail("turn path", &why);
    }
}

/// Whether `row`'s document is on the disk, noted in `documents` — but for the one this gate writes
/// itself just before, which is there whatever was checked out.
fn is_here(row: &Row, documents: &mut absent_documents::Documents) -> bool {
    let here = shared_resources::resolve(&root(), &row.path).is_file();
    if row.path != shared_resources::ROW_PATH {
        documents.insert(row.path.clone(), here);
    }
    here
}

/// How many of `documents` are not on the disk.
fn absent(documents: &absent_documents::Documents) -> usize {
    documents.values().filter(|&&here| !here).count()
}

/// What the counted half found.
struct Counted {
    /// Each figure outside its band, and the check file's documents that are not on the disk.
    failures: Vec<String>,
    /// How many banded counts were not taken, for want of `valgrind`.
    uncounted: usize,
}

impl Counted {
    /// Why the counted half is no verdict, where a banded count was not taken: a count is the same
    /// number on every machine, so a run without one was asked to hold it and did not (ADR 8102).
    fn unjudged(&self) -> Option<String> {
        (self.uncounted > 0).then(|| {
            format!(
                "{} banded interpret_kinstructions not counted: valgrind is not on this machine",
                self.uncounted
            )
        })
    }
}

/// The gate's counted half: each row's page interpreted once, here, and its command count held to
/// the row's witness, and the instructions that interpretation executes held to their band — no
/// clock and no device frame, so nothing a neighbour does can move either (ADRs 9366, 9609).
///
/// The same interpretation a child's round makes (`frame_cost::read`), so a witness this passes is
/// the witness a clock run would read.
fn count_the_rows(check: &Check) -> Counted {
    if check
        .pages
        .iter()
        .any(|row| row.path == shared_resources::ROW_PATH)
    {
        let written = shared_resources::write(&root());
        println!("turn path: {} written", written.display());
    }
    let mut documents = absent_documents::Documents::new();
    let mut here: Vec<&Row> = Vec::new();
    for row in &check.pages {
        if is_here(row, &mut documents) {
            here.push(row);
        } else {
            println!("  {} — absent, skipped", row.path);
        }
    }
    let mut failures: Vec<String> = Vec::new();
    let mut say = |row: &Row, figure: &str, complaint: Option<String>| {
        println!(
            "  {} p{} {figure}: {}",
            row.path,
            row.page,
            if complaint.is_some() {
                "OUTSIDE"
            } else {
                "inside"
            }
        );
        failures.extend(complaint);
    };
    for row in &here {
        let path = shared_resources::resolve(&root(), &row.path);
        let commands = frame_cost::read(&path.to_string_lossy(), row.page).commands;
        say(
            row,
            &format!("commands {commands}"),
            witness_moved(row, commands as f64),
        );
    }
    let mut uncounted = 0_usize;
    let turns = if callgrind::is_here() {
        count_the_turns(&here)
    } else {
        uncounted = here.len();
        Vec::new()
    };
    let interpretations = turns.len();
    for (row, turn) in here.iter().zip(turns) {
        let turn = turn.unwrap_or_else(|complaint| panic!("turn path: {complaint}"));
        say(
            row,
            &format!(
                "interpret_kinstructions {:.1} ({:.1} with the C library's and the loader's)",
                turn.own, turn.whole
            ),
            count_moved(row, turn.own),
        );
    }
    for single in singles(check) {
        if callgrind::is_here() {
            failures.extend(single.counted());
        } else {
            uncounted = uncounted.saturating_add(1);
        }
    }
    println!(
        "turn path: {} witnesses counted and {interpretations} interpretations, {uncounted} not \
         counted, {} outside; {} document(s) absent",
        here.len(),
        failures.len(),
        absent(&documents)
    );
    failures.extend(absent_documents::complaint(
        &documents,
        absent_documents::are_accepted(),
    ));
    Counted {
        failures,
        uncounted,
    }
}

/// One count that is no page's of the check file, with a document written for it.
struct Single {
    /// The band's key in the check file.
    key: &'static str,
    /// What is counted, in words.
    what: String,
    /// The band.
    band: Band,
    /// The count.
    count: fn() -> Result<Turn, String>,
}

impl Single {
    /// Counts and prints it, answering the complaint where it is outside its band.
    fn counted(&self) -> Option<String> {
        let Self {
            key, what, band, ..
        } = self;
        let turn = (self.count)().unwrap_or_else(|complaint| panic!("turn path: {complaint}"));
        let held = band.holds(turn.own);
        println!(
            "  {what}: {key} {:.2} ({:.2} with the C library's and the loader's): {}",
            turn.own,
            turn.whole,
            if held { "inside" } else { "OUTSIDE" }
        );
        (!held).then(|| {
            format!(
                "{key} {:.2} not in {:.2} .. {:.2}: {what} executes more or less than it did",
                turn.own, band.low, band.high
            )
        })
    }
}

/// The [`Single`] counts the check file states a band for.
fn singles(check: &Check) -> Vec<Single> {
    let finding = check.find_page_kinstructions.map(|band| Single {
        key: "find_page_kinstructions",
        what: format!("finding page {} of a flat page tree", flat_pages::PAGES),
        band,
        count: count_the_finding,
    });
    let naming = check.named_space_kinstructions.map(|band| Single {
        key: "named_space_kinstructions",
        what: format!("naming a colour space before {} marks", named_spaces::MARKS),
        band,
        count: count_the_naming,
    });
    let showing = check.bitmap_glyph_kinstructions.map(|band| Single {
        key: "bitmap_glyph_kinstructions",
        what: format!("showing {} glyphs of a bitmap font", bitmap_glyphs::GLYPHS),
        band,
        count: count_the_bitmap_glyphs,
    });
    finding.into_iter().chain(naming).chain(showing).collect()
}

/// What interpreting one row's page executes, in thousands of instructions.
#[derive(Debug, Clone, Copy)]
struct Turn {
    /// In this program's own object: the figure judged.
    own: f64,
    /// In every object of the process: printed beside it, and banded nowhere.
    whole: f64,
}

/// What the interpretation of each of `rows`' pages executes, in the rows' order: a child that turns
/// to the page and interprets it, less a child that stops before the interpretation,
/// [`COUNTED_AT_ONCE`] children beside each other.
///
/// The two do the same work up to there, so the open and the page before leave by the subtraction.
/// What does not leave with them is the process's hash seeds, a few hundred-thousandths of either
/// child, which is the whole of a row's spread.
fn count_the_turns(rows: &[&Row]) -> Vec<Result<Turn, String>> {
    let children: Vec<(&Row, &str)> = rows
        .iter()
        .flat_map(|&row| [(row, COUNT_BEFORE_THE_TURN), (row, COUNT_THE_TURN)])
        .collect();
    let mut counts = Vec::with_capacity(children.len());
    for together in children.chunks(COUNTED_AT_ONCE) {
        std::thread::scope(|scope| {
            let running: Vec<_> = together
                .iter()
                .map(|&(row, phase)| scope.spawn(move || count_a_child(row, phase)))
                .collect();
            counts.extend(running.into_iter().map(|child| {
                child
                    .join()
                    .unwrap_or_else(|_| Err("a counted child's thread panicked".to_owned()))
            }));
        });
    }
    let mut counts = counts.into_iter();
    rows.iter()
        .map_while(|row| Some(turn_of(row, counts.next()?, counts.next()?)))
        .collect()
}

/// What a counted child executed, and how many commands it says it drew.
type CountedChild = Result<(Turn, usize), String>;

/// `row`'s turn from its two children. A count is a number whatever the child did, so each child
/// says what it drew: nothing for the one that stopped, the row's page for the other (trap 16).
fn turn_of(row: &Row, before: CountedChild, after: CountedChild) -> Result<Turn, String> {
    let ((before, stopped), (after, drawn)) = (before?, after?);
    if (stopped, drawn) != (0, row.commands) {
        return Err(format!(
            "{} page {}: the counted children drew {stopped} and {drawn} commands, not 0 and {}",
            row.path, row.page, row.commands
        ));
    }
    Ok(Turn {
        own: after.own - before.own,
        whole: after.whole - before.whole,
    })
}

/// What finding one page executes: the last of a document whose page tree is one flat array, where the
/// lookup has every other leaf to step over and its cost can therefore be the largest, and with the page
/// before it found already, as a turn has it (ADR 9944).
///
/// Both of a row's children have found their page where the first of them stops, so the lookup is in
/// no row's `interpret_kinstructions`; this is its own count, by the same difference.
fn count_the_finding() -> Result<Turn, String> {
    flat_pages::write();
    let row = Row {
        path: "generated/flat-pages.pdf".to_owned(),
        page: flat_pages::PAGES,
        commands: 1,
        ..Row::default()
    };
    turn_of(
        &row,
        count_a_child(&row, COUNT_BEFORE_FINDING),
        count_a_child(&row, COUNT_FINDING),
    )
}

/// What interpreting a page executes that names a colour space before each of its marks, as
/// [`count_the_turns`] counts a row's page.
///
/// A count of its own because no page the check file names has the shape: their spaces are the device
/// families' and `ICCBased` ones, which are remembered by their streams (ADR 1813).
fn count_the_naming() -> Result<Turn, String> {
    named_spaces::write();
    let row = Row {
        path: named_spaces::path().to_string_lossy().into_owned(),
        page: 1,
        commands: named_spaces::MARKS,
        ..Row::default()
    };
    turn_of(
        &row,
        count_a_child(&row, COUNT_BEFORE_THE_TURN),
        count_a_child(&row, COUNT_THE_TURN),
    )
}

/// What interpreting a page set in a bitmap font executes, as [`count_the_turns`] counts a row's
/// page.
///
/// A count of its own because no page the check file names shows a Type 3 glyph often enough for the
/// second show of a description to weigh.
fn count_the_bitmap_glyphs() -> Result<Turn, String> {
    bitmap_glyphs::write();
    let row = Row {
        path: bitmap_glyphs::path().to_string_lossy().into_owned(),
        page: 1,
        commands: bitmap_glyphs::GLYPHS,
        ..Row::default()
    };
    turn_of(
        &row,
        count_a_child(&row, COUNT_BEFORE_THE_TURN),
        count_a_child(&row, COUNT_THE_TURN),
    )
}

/// A counted child of [`count_the_finding`]: a turn finds its page as `viewer-core` does, through a
/// [`pdf_model::Pages`] made for the gesture. Says whether it found the last page, as
/// one command or none.
fn be_counted_finding(phase: &str) {
    let bytes = std::fs::read(flat_pages::path()).expect("the gate wrote it");
    let document = pdf_syntax::Document::open(bytes).expect("it opens");
    let find = |page: usize| {
        pdf_model::Pages::new(std::hint::black_box(&document))
            .get(page.saturating_sub(1))
            .is_some()
    };
    assert!(
        find(flat_pages::PAGES.saturating_sub(1)),
        "the page before is there"
    );
    let found = phase == COUNT_FINDING && find(flat_pages::PAGES);
    println!("{MARKER}commands={}", usize::from(found));
}

/// Runs one child of `row` in `phase` under callgrind: what it executes, and the commands it says
/// it drew.
fn count_a_child(row: &Row, phase: &str) -> CountedChild {
    let exe = std::env::current_exe().map_err(|error| format!("no current exe: {error}"))?;
    let name: String = row
        .path
        .chars()
        .map(|letter| {
            if letter.is_ascii_alphanumeric() {
                letter
            } else {
                '-'
            }
        })
        .collect();
    let profile = std::env::temp_dir().join(format!(
        "turn-path-{}-{phase}-{name}.out",
        std::process::id()
    ));
    let output = Child::new("valgrind")
        .arg("--tool=callgrind")
        .arg(format!("--callgrind-out-file={}", profile.display()))
        .arg(&exe)
        .args(["--exact", "turn_probe", "--nocapture", "--test-threads=1"])
        // The launch gate's two choices, for its reasons: a cleared environment, which a process
        // copies and walks at its start, and rayon's pool at one thread, which turns off the decode
        // ahead of the interpreter, a race between the two (ADRs 0917, 2944).
        .env_clear()
        .env("RAYON_NUM_THREADS", "1")
        .env(PHASE, phase)
        .env(DOCUMENT, &row.path)
        .env(PAGE, row.page.to_string())
        .output()
        .map_err(|error| format!("valgrind did not run: {error}"))?;
    let drawn = String::from_utf8_lossy(&output.stdout)
        .lines()
        .find_map(|line| {
            line.split_once(MARKER)?
                .1
                .strip_prefix("commands=")?
                .parse()
                .ok()
        })
        .ok_or_else(|| {
            let said = String::from_utf8_lossy(&output.stderr);
            format!(
                "the counted child for {} page {} said nothing ({}): {}",
                row.path,
                row.page,
                output.status,
                said.lines().next_back().unwrap_or("no stderr")
            )
        });
    let read = callgrind::instructions(&profile, &exe);
    // The profile is tens of mebibytes and nobody reads it after its sum.
    let _ = std::fs::remove_file(&profile);
    let drawn = drawn?;
    let (own, whole) = read?;
    Ok((
        Turn {
            own: own / 1e3,
            whole: whole / 1e3,
        },
        drawn,
    ))
}

/// A counted child: turns to its page and, in [`COUNT_THE_TURN`], interprets it, and says how many
/// commands it drew. No probe and no device, because every instruction beside the turn is an
/// instruction in the figure.
fn be_counted(phase: &str) {
    let named = std::env::var(DOCUMENT).expect("a document");
    let path = shared_resources::resolve(&root(), &named);
    let path = path.to_string_lossy();
    let page: usize = std::env::var(PAGE)
        .expect("a page")
        .parse()
        .expect("a page number");
    let commands = if phase == COUNT_THE_TURN {
        frame_cost::read(&path, page).commands
    } else {
        frame_cost::arrive(&path, page, Before::AnotherDocument, |_| ());
        0
    };
    println!("{MARKER}commands={commands}");
}

/// Why `counted` thousands of instructions is not what `row`'s page took when its band was taken, or
/// `None` where it is. Out of either end, as the launch gate's counts are: a count has no quicker
/// machine to explain a fall, so one is a page drawn with less done, or a win to re-band on purpose.
fn count_moved(row: &Row, counted: f64) -> Option<String> {
    let band = row.interpret_kinstructions?;
    (!band.holds(counted)).then(|| {
        format!(
            "{} page {} interpret_kinstructions {counted:.1} not in {:.1} .. {:.1}: the page's \
             interpretation executes more or less than it did",
            row.path, row.page, band.low, band.high
        )
    })
}

/// Why `row`'s page drawing `commands` commands is not the page its bands were taken on, or `None`
/// where it is: the witness no clock moves, which fails a run of either half.
fn witness_moved(row: &Row, commands: f64) -> Option<String> {
    #[expect(clippy::float_cmp)] // a count printed as an integer, compared exactly
    let held = commands == row.commands as f64;
    (!held).then(|| {
        format!(
            "{} page {} drew {commands} commands where its bands were taken on {}: a different \
             list is a different measurement",
            row.path, row.page, row.commands
        )
    })
}

/// What a run has judged so far.
#[derive(Default)]
struct Tally {
    banded: usize,
    judged: usize,
    /// Banded figures of a document that is not here, each with its clock row all the same.
    not_taken: usize,
    failures: Vec<String>,
    /// Why this walk's processors have no bands to judge a clock by, where they have none (ADR
    /// 10074): the bands are then unbounded, and each figure is printed for a set to be taken from.
    no_set: Option<String>,
}

impl Tally {
    /// Why none of the figures with a band was judged, or `None` where one was or none has a band.
    fn judged_none(&self) -> Option<String> {
        (self.banded > 0 && self.judged == 0).then(|| {
            format!(
                "0 of {} banded figures judged: {}",
                self.banded,
                self.no_set
                    .as_deref()
                    .unwrap_or("no child of any row was fit, and each row's line above says why")
            )
        })
    }

    /// Prints and judges one row's three figures and its witness.
    fn row(&mut self, row: &Row, taken: &Taken) {
        let commands = taken.commands.unwrap_or(0.0);
        self.failures.extend(witness_moved(row, commands));
        let name = std::path::Path::new(&row.path).file_name().map_or_else(
            || row.path.clone(),
            |name| name.to_string_lossy().into_owned(),
        );
        let why = taken.unfit.join("; ");
        let best = taken.best.as_ref();
        let judged = |of: fn(&Figures) -> Figure| best.map(|(figures, _)| of(figures));
        let any = |of: fn(&Figures) -> Figure| taken.any.as_ref().map(of);
        self.figure(
            (&name, row.page, "turn"),
            (row.turn_ms, row.turn_lowest_ms, row.turn_raised_mhz),
            judged(|figures| figures.turn),
            (any(|figures| figures.turn), &why),
        );
        self.figure(
            (&name, row.page, "seventh"),
            (
                row.seventh_ms,
                row.seventh_lowest_ms,
                row.seventh_raised_mhz,
            ),
            judged(|figures| figures.seventh),
            (any(|figures| figures.seventh), &why),
        );
        self.figure(
            (&name, row.page, "step"),
            (row.step_ms, row.step_lowest_ms, row.step_raised_mhz),
            judged(|figures| figures.step),
            (any(|figures| figures.step), &why),
        );
        if let Some((_, fields)) = best {
            let stage = |key: &str| fields.get(key).map_or(0.0, |value| *value);
            println!(
                "    turn interp {:.2} encode {:.2} transfer {:.2}; seventh encode {:.2} elsewhere \
                 {:.2}; step encode {:.2} transfer {:.2}; calibration {:.3} ms; {commands} commands",
                stage("turn_interp"),
                stage("turn_encode"),
                stage("turn_transfer"),
                stage("seventh_encode"),
                stage("seventh_elsewhere"),
                stage("step_encode"),
                stage("step_transfer"),
                stage("calibration_ms"),
            );
        }
    }

    /// Prints a clock row for each figure `row` bands and nothing was measured of, its document being
    /// absent, so that the day's record counts them as left unjudged and not as nothing (ADR 9943).
    fn not_here(&mut self, row: &Row) {
        let name = row.path.rsplit('/').next().unwrap_or(&row.path);
        for (figure, band) in [
            ("turn", row.turn_ms),
            ("seventh", row.seventh_ms),
            ("step", row.step_ms),
        ] {
            let Some(band) = band else { continue };
            self.not_taken = self.not_taken.saturating_add(1);
            clock_row(
                &format!("{name} p{} {figure}", row.page),
                None,
                band,
                "not judged (the document is not here)",
            );
        }
    }

    /// Prints one figure, with the device's clock through its frames, and judges it where `fit` is
    /// the figure of a fit child; otherwise prints the quickest of any child and why it was not
    /// judged.
    fn figure(
        &mut self,
        (name, page, figure): (&str, usize, &str),
        (main, lowest, raised_from_mhz): (Option<Band>, Option<Band>, Option<u32>),
        fit: Option<Figure>,
        (any, why): (Option<Figure>, &str),
    ) {
        let Some(main) = main else {
            println!("  {name} p{page} {figure}: no band stated");
            return;
        };
        self.banded = self.banded.saturating_add(1);
        let bands = Bands {
            main,
            lowest,
            raised_from_mhz,
        };
        let unjudged = |value: Option<Figure>, why: &str| {
            let (band, which) = value
                .and_then(|value| band_for(bands, &value.clock).ok())
                .unwrap_or((main, ""));
            println!(
                "  {name} p{page} {figure} {} ms, band {:.2} .. {:.2}{which}, {}: not judged ({why})",
                value.map_or_else(|| "?".to_owned(), |value| format!("{:.2}", value.ms)),
                band.low,
                band.high,
                value.map_or_else(Residency::default, |value| value.clock),
            );
            clock_row(
                &format!("{name} p{page} {figure}{which}"),
                value.map(|value| value.ms),
                band,
                &format!("not judged ({why})"),
            );
        };
        let Some(Figure { ms: value, clock }) = fit else {
            unjudged(any, why);
            return;
        };
        let (band, which) = match band_for(bands, &clock) {
            Ok(chosen) => chosen,
            Err(why) => {
                unjudged(fit, &why);
                return;
            }
        };
        if let Some(why) = &self.no_set {
            unjudged(fit, why);
            return;
        }
        self.judged = self.judged.saturating_add(1);
        let verdict = match band.side(value) {
            Side::Inside => "inside",
            Side::Below => "BELOW (holds nothing, ADR 7397)",
            Side::Above => {
                self.failures.push(format!(
                    "{name} p{page} {figure} {value:.2} ms outside {:.2} .. {:.2}{which}, {clock}",
                    band.low, band.high
                ));
                "OUTSIDE"
            }
        };
        println!(
            "  {name} p{page} {figure} {value:.2} ms, band {:.2} .. {:.2}{which}, {clock}: {verdict}",
            band.low, band.high
        );
        clock_row(
            &format!("{name} p{page} {figure}{which}"),
            Some(value),
            band,
            verdict,
        );
    }
}

/// One clock figure as a row of a Markdown table behind the prefix `clock row: `, the line
/// `tools/daily-clocks.sh` copies into the day's record: the figure, its value, its band and the
/// verdict, whatever the verdict was (ADR 9366). A `|` in the verdict would split the row, so it is
/// written `/`.
fn clock_row(what: &str, value: Option<f64>, band: Band, verdict: &str) {
    println!(
        "clock row: | turn_path | {what} | {} | {:.2} .. {:.2} | {} |",
        value.map_or_else(|| "?".to_owned(), |value| format!("{value:.2} ms")),
        band.low,
        band.high,
        verdict.replace('|', "/")
    );
}

/// The adapter a headless bring-up takes here, as it names itself.
fn this_adapter() -> String {
    // A bring-up and nothing else: the hook holds the lock for that section alone (ADR 2664).
    gpu_lock_hook::install();
    match render_raster::QuorraRasterizer::new_headless() {
        Ok(raster) => raster.adapter_description().to_owned(),
        Err(error) => panic!("no graphics device to name this machine by: {error}"),
    }
}

/// Prints this machine's fingerprint, the line `tools/bands.sh fingerprint` reads (ADR 2662).
///
/// `#[ignore]`d because it brings the real adapter up.
#[test]
#[ignore = "brings the real adapter up; tools/bands.sh fingerprint runs it"]
fn this_machine_s_fingerprint() {
    println!(
        "bands: fingerprint {}",
        machine_bands::fingerprint(&this_adapter())
    );
}

/// The check file parses with every machine's clock bands put in, names no key the gate does not
/// read, and states all three bands of every row with a floor below its ceiling — read without
/// measuring anything, so it runs in every workspace test run (ADR 2662).
#[test]
fn the_check_file_states_a_band_for_every_row() {
    let dirs = machine_bands::machine_dirs(&root());
    assert!(!dirs.is_empty(), "doc/checks/machines holds no machine");
    for dir in dirs {
        let text = machine_bands::for_dir(&root(), "turn-path", &dir)
            .unwrap_or_else(|complaint| panic!("{complaint}"));
        every_row_is_banded(&parse(&text));
    }
}

/// A row stating one figure twice is refused, naming the second line, rather than read with the
/// second band in place of the first (review 2346, Q05).
#[test]
#[should_panic(expected = "line 4 states `turn_ms` a second time")]
fn a_figure_stated_twice_in_one_row_is_refused_by_its_line() {
    parse("[[page]]\npath = \"a.pdf\"\nturn_ms = 1.0 .. 2.0\nturn_ms = 3.0 .. 4.0\n");
}

/// The same key in the next row is that row's own.
#[test]
fn a_figure_stated_once_in_each_of_two_rows_is_read() {
    let check = parse("[[page]]\nturn_ms = 1.0 .. 2.0\n[[page]]\nturn_ms = 3.0 .. 4.0\n");
    assert_eq!(check.pages.len(), 2);
}

/// What [`the_check_file_states_a_band_for_every_row`] asks of one machine's merged file.
fn every_row_is_banded(check: &Check) {
    assert!(check.calibration_ms.is_some(), "a calibration band");
    assert!(
        check
            .device_busy_percent
            .is_some_and(|busy| busy > 0.0 && busy < 100.0),
        "a device threshold between idle and saturated"
    );
    assert!(!check.pages.is_empty(), "a page");
    for row in &check.pages {
        assert!(
            row.page > 0 && row.commands > 0,
            "{} names its page",
            row.path
        );
        assert!(
            row.interpret_kinstructions
                .is_some_and(|band| band.low < band.high),
            "{} bands its interpretation's count, floor below ceiling",
            row.path
        );
        for band in [row.turn_ms, row.seventh_ms, row.step_ms] {
            let band = band.unwrap_or_else(|| panic!("{} states all three bands", row.path));
            assert!(
                band.low < band.high,
                "{}'s floor is below its ceiling",
                row.path
            );
        }
        for (figure, lowest, raised_from) in [
            ("turn", row.turn_lowest_ms, row.turn_raised_mhz),
            ("seventh", row.seventh_lowest_ms, row.seventh_raised_mhz),
            ("step", row.step_lowest_ms, row.step_raised_mhz),
        ] {
            assert_eq!(
                lowest.is_some(),
                raised_from.is_some(),
                "{} states `{figure}_lowest_ms` and `{figure}_raised_mhz` together (ADR 2421)",
                row.path
            );
            let Some(band) = lowest else {
                continue;
            };
            assert!(
                band.low < band.high,
                "{}'s lowest-clock floor is below its ceiling",
                row.path
            );
        }
    }
}

/// A planted busy device reads above the check file's threshold, and the device it was planted on
/// reads under it again once the plant has gone: the calibration of [`device_busy`] (ADR 1537).
///
/// `#[ignore]`d because it occupies the real adapter for seconds; `doc/verify.md` has the line.
#[test]
#[ignore = "occupies the real adapter for seconds; run it from doc/verify.md"]
fn a_planted_busy_device_is_seen_as_busy() {
    let _device = THE_DEVICE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // The threshold is the band file's own, the same under every machine's clock bands.
    let dir = machine_bands::machine_dirs(&root())
        .into_iter()
        .next()
        .expect("doc/checks/machines holds a machine");
    let check = parse(
        &machine_bands::for_dir(&root(), "turn-path", &dir)
            .unwrap_or_else(|complaint| panic!("{complaint}")),
    );
    let threshold = check.device_busy_percent.expect("a device threshold");
    let Some(idle) = device_busy() else {
        println!("device busy: no device here offers a counter, so nothing to calibrate");
        return;
    };
    let mut plant = Child::new(std::env::current_exe().expect("this binary"))
        .args(["--exact", "turn_probe", "--nocapture", "--test-threads=1"])
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env(PHASE, "busy")
        .env(BUSY_SECONDS, PLANT_SECONDS.to_string())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("the plant starts");
    // Held at the plant's own line rather than at a guess at its bring-up of instance, adapter
    // and pipeline: its seconds start at that line, however long the bring-up took (ADR 1800).
    let mut said = std::io::BufReader::new(plant.stdout.take().expect("the plant's stdout"));
    let mut line = String::new();
    // `ends_with`, because the harness may have begun the line with the test's name.
    while !line.trim_end().ends_with(BUSY_FROM_HERE) {
        line.clear();
        let read = std::io::BufRead::read_line(&mut said, &mut line).expect("the plant's stdout");
        assert!(
            read > 0,
            "the plant ended before its first dispatch was answered"
        );
    }
    let busy_from = Instant::now();
    let sampler = device_clock::Sampler::start();
    // The gate reads a neighbour that has been busy for a while, and the driver's counter is an
    // average that lags: read straight after the first dispatch it was barely over the threshold,
    // and far above it once the plant had ended (ADR 1800). So readings are taken until one is
    // above the threshold, for as long as the plant is still busy, with a second to spare.
    let mut readings = Vec::new();
    let busy = loop {
        let busy = device_busy().expect("the counter read a moment ago");
        readings.push(format!("{busy:.1}"));
        let left =
            std::time::Duration::from_secs(PLANT_SECONDS).saturating_sub(busy_from.elapsed());
        if busy > threshold || left < std::time::Duration::from_secs(1) {
            break busy;
        }
    };
    let clock_readings = sampler.map_or_default(device_clock::Sampler::stop);
    let clock = Residency::during(&clock_readings, (busy_from, Instant::now()));
    // Drained to its end, so the plant's last line has somewhere to go and it exits on its own.
    std::io::copy(&mut said, &mut std::io::sink()).expect("the plant's stdout");
    let status = plant.wait().expect("the plant ends");
    let after = device_busy().expect("the counter read a moment ago");
    println!(
        "device busy: {idle:.1}% before, {busy:.1}% planted (readings {}), {after:.1}% after; \
         threshold {threshold}%; planted {clock}",
        readings.join(", ")
    );
    assert!(status.success(), "the plant ran to its end");
    assert!(
        busy > threshold,
        "a device kept busy read {busy:.1}%, under the {threshold}% the gate would judge at"
    );
    // The clock reading's calibration beside the counter's: a device kept busy climbs off its
    // lowest level, and [`level`] reads it as having done so (ADR 2402).
    assert!(
        device_clock::table().is_none() || matches!(level(&clock), Level::Raised | Level::Mixed),
        "a device kept busy read {clock}, which the gate would judge as a quiet device's"
    );
}

/// A figure read wholly at the lowest clock is judged against the row's lowest band where it
/// states one; a raised or unread one against the row's band; a mixed one is not judged where the
/// row states both, and is judged against its one band where it does not (ADR 2402).
#[test]
fn a_figure_is_judged_against_the_band_of_its_clock() {
    let (main, lowest) = (
        Band {
            low: 1.1,
            high: 1.8,
        },
        Band {
            low: 4.3,
            high: 7.3,
        },
    );
    let mut at_lowest = Residency::default();
    at_lowest.samples[0] = 12;
    let mut raised = Residency::default();
    raised.samples[1] = 6;
    let mut mixed = at_lowest;
    mixed.samples[1] = 1;
    assert_eq!(level(&at_lowest), Level::Lowest);
    assert_eq!(level(&raised), Level::Raised);
    assert_eq!(level(&mixed), Level::Mixed);
    assert_eq!(level(&Residency::default()), Level::Unread);
    let chosen = |clock: &Residency, lowest: Option<Band>, raised_from_mhz: Option<u32>| {
        let bands = Bands {
            main,
            lowest,
            raised_from_mhz,
        };
        band_for(bands, clock).map(|(band, _)| band.low)
    };
    let unread = Residency::default();
    assert_eq!(chosen(&at_lowest, Some(lowest), Some(860)), Ok(4.3));
    assert_eq!(chosen(&unread, Some(lowest), Some(860)), Ok(1.1));
    assert!(chosen(&mixed, Some(lowest), Some(860)).is_err());
    assert_eq!(chosen(&at_lowest, None, None), Ok(1.1));
    assert_eq!(chosen(&mixed, None, None), Ok(1.1));
    // The middle line from its slowest reading: 601 MHz is below the raised band's runs and not
    // judged, 900 MHz is inside them, and a row with one band judges both against it (ADR 2421).
    let on_the_middle_line = |low: u32, high: u32| {
        let mut clock = raised;
        (clock.low_mhz[1], clock.high_mhz[1]) = (low, high);
        clock
    };
    let (slow, quick) = (on_the_middle_line(601, 602), on_the_middle_line(900, 1163));
    assert_eq!(slowest_raised_mhz(&slow), Some(601));
    assert!(chosen(&slow, Some(lowest), Some(860)).is_err());
    assert_eq!(chosen(&quick, Some(lowest), Some(860)), Ok(1.1));
    assert_eq!(chosen(&quick, Some(lowest), Some(900)), Ok(1.1));
    assert_eq!(chosen(&slow, None, None), Ok(1.1));
    assert_eq!(chosen(&slow, Some(lowest), None), Ok(1.1));
}

/// A figure under its band's floor is not a failure; one over its ceiling is, and one on an edge
/// is inside (ADR 7397).
#[test]
fn only_a_figure_above_its_band_is_a_failure() {
    let band = Band {
        low: 6.5,
        high: 11.0,
    };
    assert_eq!(band.side(4.4), Side::Below);
    assert_eq!(band.side(6.5), Side::Inside);
    assert_eq!(band.side(11.0), Side::Inside);
    assert_eq!(band.side(11.01), Side::Above);
    let mut tally = Tally::default();
    let (main, none) = (Some(band), None);
    let fit = |ms: f64| {
        Some(Figure {
            ms,
            clock: Residency::default(),
        })
    };
    tally.figure(
        ("quick", 1, "step"),
        (main, none, None),
        fit(4.4),
        (None, ""),
    );
    assert_eq!((tally.judged, tally.failures.len()), (1, 0));
    tally.figure(
        ("slow", 1, "step"),
        (main, none, None),
        fit(12.0),
        (None, ""),
    );
    assert_eq!((tally.judged, tally.failures.len()), (2, 1));
}

/// [`Stages`] is the table's quantity: the budget a window waits for, the readback left out.
#[test]
fn a_budget_leaves_the_readback_out() {
    let stages = Stages {
        interpret: 1.0,
        encode: 2.0,
        readback: 100.0,
        ..Stages::default()
    };
    assert!((stages.budget() - 3.0).abs() < 1e-12);
}

/// **The document this gate writes does not stand for a checkout** (ADR 9783): beside it, a run whose
/// every named document is absent is one that has no document.
#[test]
fn the_page_this_gate_writes_is_no_document_of_the_check_file() {
    let row = |path: &str| Row {
        path: path.to_owned(),
        ..Row::default()
    };
    let mut documents = absent_documents::Documents::new();
    is_here(&row(shared_resources::ROW_PATH), &mut documents);
    assert!(documents.is_empty(), "{documents:?}");
    assert!(!is_here(&row("doc/no-such-document.pdf"), &mut documents));
    assert_eq!(absent(&documents), 1);
    assert!(absent_documents::complaint(&documents, true).is_some());
}

/// A run under another profile than the bands' is refused before it measures anything (ADR 9455);
/// `the_ignored_walk_refuses_and_requires_before_it_measures` (`tools/conformance`) holds that the walk asks.
#[test]
#[should_panic(expected = "REFUSED")]
fn a_gate_under_another_profile_is_refused() {
    refuse_another_profile("debug", "release");
}

/// The profile the bands are stated for is not refused.
#[test]
fn a_gate_under_the_bands_own_profile_is_not_refused() {
    refuse_another_profile("release", "release");
}

/// **The witness is the counted half's whole verdict**, so it is held both ways (ADR 9366): a page
/// drawing the count its bands were taken on passes, and one drawing a single command more or less
/// is named with both counts. Calibrated by planting (trap 13): a comparison that always held passed
/// the moved page and failed here.
#[test]
fn a_witness_that_moved_is_named_and_one_that_held_is_not() {
    let row = Row {
        path: "doc/a.pdf".to_owned(),
        page: 3,
        commands: 412,
        ..Row::default()
    };
    assert_eq!(witness_moved(&row, 412.0), None);
    for moved in [411.0, 413.0] {
        let complaint = witness_moved(&row, moved).expect("a moved witness is named");
        assert!(
            complaint.starts_with(&format!("doc/a.pdf page 3 drew {moved} commands"))
                && complaint.contains("taken on 412"),
            "{complaint}"
        );
    }
}

/// A page whose interpretation executes a second one's work is outside its band by its name, and one
/// inside its band is not: the verdict half of the count, whose reading the walk itself takes.
#[test]
fn a_dearer_interpretation_is_named_and_an_unmoved_one_is_not() {
    let row = Row {
        path: "a.pdf".to_owned(),
        page: 3,
        interpret_kinstructions: Some(Band {
            low: 990.0,
            high: 1010.0,
        }),
        ..Row::default()
    };
    assert_eq!(count_moved(&row, 1000.0), None);
    for moved in [2000.0, 500.0] {
        let said = count_moved(&row, moved).expect("outside");
        assert!(
            said.contains("a.pdf page 3 interpret_kinstructions")
                && said.contains("990.0 .. 1010.0"),
            "{said}"
        );
    }
}

/// A run without `valgrind` is no verdict on the counts it was asked to hold.
#[test]
fn a_count_that_was_not_taken_is_not_a_pass() {
    let counted = |uncounted| Counted {
        failures: Vec::new(),
        uncounted,
    };
    assert_eq!(counted(0).unjudged(), None);
    assert!(
        counted(12)
            .unjudged()
            .is_some_and(|why| why.contains("12 banded"))
    );
}

/// **A figure read where the walk's processors have no bands is printed and judged by nothing**, and a
/// run made of such figures is no pass and says why (ADR 10074); with bands the same reading is judged.
#[test]
fn a_figure_without_a_set_for_its_processors_is_not_judged() {
    let read = |no_set: Option<&str>| {
        let mut tally = Tally {
            no_set: no_set.map(str::to_owned),
            ..Tally::default()
        };
        let any = Band {
            low: 0.0,
            high: 1.0e6,
        };
        let figure = Figure {
            ms: 5.0,
            clock: Residency::default(),
        };
        tally.figure(
            ("a.pdf", 3, "turn"),
            (Some(any), None, None),
            Some(figure),
            (None, ""),
        );
        (tally.judged, tally.judged_none(), tally.failures.len())
    };
    let (judged, why, failures) = read(Some("no bands taken here yet"));
    assert_eq!((judged, failures), (0, 0));
    assert!(
        why.as_ref()
            .is_some_and(|why| why.contains("no bands taken here yet")),
        "{why:?}"
    );
    assert_eq!(read(None), (1, None, 0));
}
