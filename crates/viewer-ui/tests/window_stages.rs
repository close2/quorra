//! `quorra`'s own window stages, held to a band: the part of the launch `tests/launch_path.rs`
//! does not see (review 2309's P04, ADR 6238).
//!
//! # Why this exists
//!
//! `tests/launch_path.rs` measures time to first page in a headless child: the open, page one
//! interpreted, the device brought up, the frame drawn. The window's own stages are outside it —
//! the arguments read and the sound helper looked for, `Chrome::new`, `EventLoop::new`, the
//! window, and the surface — and so is the panel's lists taken at `Event::Opened`, on the thread
//! that draws, before page one's render is asked for. A regression in any of them is a slower
//! launch that no banded figure saw. `quorra` already prints each of them, as the steps of its
//! `--trace=launch` table (`src/bin/quorra/timing.rs`); this reads that table.
//!
//! # What each figure is
//!
//! | figure | the table's steps, each its own duration (`+`) | what moves it |
//! |---|---|---|
//! | `window_stages_ms` | `arguments`, `chrome fonts`, `window state`, `event loop`, `window` and `surface configured` | the window's own work on its main thread: the words read, the sound helper's lookup, two threads spawned, the chrome's compiled-in faces parsed, `App::new`, `EventLoop::new` — the display server's connection — the window and the surface |
//! | `panel_lists_ms` | `panel lists`, from `document joined` | §12.3.3's outline where the preparation thread is not reading it, §7.11.4's embedded files, the article threads, the collection and the properties, taken by `App::gather` |
//!
//! The steps left out are the other two threads' and the device's: `graphics instance` and
//! `graphics device` are the cold bring-up `launch_path` bands as its own gate, and `document
//! joined` is the open and page one's interpretation, which its first-page figures hold.
//!
//! # How a figure is taken
//!
//! `viewer-host`'s toolkit windows' rule, on the same machinery (`launch_machine.rs`): a display of
//! the harness's own, the minimum of [`SAMPLES`] fresh windows each killed once its table is
//! printed, pinned to the machine's fastest cores, and judged only at or under one runnable task
//! per physical core; above it the run ends `NOT JUDGED`, a failed test and not a pass (ADR 9782), so
//! a merge does not run it and `tools/daily-clocks.sh` does, once a day on drained processors.
//! The table is printed at the first present, so every launch draws page one.
//! The bands are this machine's (`doc/checks/window-stages.toml`, ADR 2662).
//!
//! # Running it
//!
//! ```text
//! ulimit -u 8192; tools/bounded.sh --lock --clock --round <session> --tree 6 \
//!     --build '--release -p pdf-sandbox --bins' -- \
//!     cargo test --release -p viewer-ui --test window_stages -- --ignored --nocapture
//! ```
//!
//! Linux only: the window is drawn on an Xvfb display, and the X server's lock is judged by its
//! owner's uid (`x_lock`, ADR 2317).
#![cfg(target_os = "linux")]

use std::io::{BufRead as _, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

#[path = "../../viewer-host/tests/toolkit_launch/x_lock.rs"]
mod x_lock;

#[path = "../../viewer-host/tests/toolkit_launch/launch_machine.rs"]
mod launch_machine;

#[path = "../../../tools/conformance/test-support/gpu_lock.rs"]
mod gpu_lock;

#[path = "../../../tools/conformance/test-support/machine_bands.rs"]
mod machine_bands;

#[path = "../../../tools/conformance/test-support/not_judged.rs"]
mod not_judged;

#[path = "../../../tools/conformance/test-support/own_processors.rs"]
mod own_processors;

#[path = "../../../tools/conformance/test-support/physical_cores.rs"]
mod physical_cores;

use launch_machine::{
    Display, Load, Verdict, clock_row, every_clock_row_is_printed, the_performance_cores,
};
use render_raster::QuorraRasterizer;

/// Fresh windows, and each figure is their minimum: `launch_path`'s count and its reason.
const SAMPLES: usize = 9;

/// How long one window may take to print its table before it is a failure.
const PATIENCE: Duration = Duration::from_secs(20);

/// The document every window opens: the drive's small page, the toolkit windows' document.
const DOCUMENT: &str = "doc/PDF20_AN001-BPC.pdf";

/// The table's steps whose durations are the window's own stages, in the order they run.
const WINDOW_STAGES: [&str; 6] = [
    "arguments",
    "chrome fonts",
    "window state",
    "event loop",
    "window",
    "surface configured",
];

/// The table's step that is the panel's lists, taken at `Event::Opened` (ADR 6239).
const PANEL_LISTS: &str = "panel lists";

/// The words `quorra`'s table opens with (`Launch::arrived`).
const TABLE: &str = "launch path, process start to first present:";

/// The step that closes the table.
const LAST_STEP: &str = "first present";

/// One step of the table: its name, and its own duration in milliseconds — the `(+…)` column.
///
/// The line is `trace:` and an empty clock column, then `{step:<22} {at:8.3} ms  (+{own:.3})`;
/// a step's name may hold spaces, so the line is read from its right.
fn step(line: &str) -> Option<(String, f64)> {
    let rest = line.strip_prefix("trace:")?.trim();
    let (left, own) = rest.rsplit_once(" ms  (+")?;
    let own = own.strip_suffix(')')?.parse::<f64>().ok()?;
    let (name, at) = left.trim_end().rsplit_once(' ')?;
    at.parse::<f64>().ok()?;
    Some((name.trim().to_owned(), own))
}

/// One launch's steps, in the order the table printed them.
type Steps = Vec<(String, f64)>;

/// The two figures of one launch's table; `None` for a figure whose steps it did not print.
fn figures(steps: &Steps) -> [(&'static str, Option<f64>); 2] {
    let own = |name: &str| {
        steps
            .iter()
            .find(|(step, _)| step == name)
            .map(|&(_, own)| own)
    };
    let stages = WINDOW_STAGES
        .iter()
        .map(|name| own(name))
        .sum::<Option<f64>>();
    [
        ("window_stages_ms", stages),
        ("panel_lists_ms", own(PANEL_LISTS)),
    ]
}

/// One fresh `quorra` window on `document`, killed once its launch table is printed.
fn launch(
    binary: &Path,
    display: &Display,
    cores: Option<&str>,
    document: &Path,
) -> Result<Steps, String> {
    let mut command = if let Some(cores) = cores {
        let mut taskset = Command::new("taskset");
        taskset.arg("-c").arg(cores).arg(binary);
        taskset.env("RAYON_NUM_THREADS", cores.split(',').count().to_string());
        taskset
    } else {
        let mut command = Command::new(binary);
        command.env_remove("RAYON_NUM_THREADS");
        command
    };
    let mut child = command
        .arg("--trace=launch")
        .arg(document)
        .env("DISPLAY", &display.name)
        .env_remove("WAYLAND_DISPLAY")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("{} would not start: {error}", binary.display()))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "the window's output was not piped".to_owned())?;
    // A thread reads the pipe so that a window that never draws is a timeout here rather than a
    // read that blocks for ever.
    let (sender, arrived) = channel();
    let reader = std::thread::spawn(move || {
        for said in BufReader::new(stdout).lines().map_while(Result::ok) {
            if sender.send(said).is_err() {
                return;
            }
        }
    });
    let began = Instant::now();
    let mut in_table = false;
    let mut steps = Steps::new();
    let outcome = loop {
        let left = PATIENCE.saturating_sub(began.elapsed());
        match arrived.recv_timeout(left) {
            Ok(said) if said.contains(TABLE) => in_table = true,
            Ok(said) if in_table => {
                if let Some((name, own)) = step(&said) {
                    let last = name == LAST_STEP;
                    steps.push((name, own));
                    if last {
                        break Ok(steps);
                    }
                }
            }
            Ok(_) => {}
            Err(RecvTimeoutError::Timeout) => {
                break Err(format!("quorra: no launch table in {PATIENCE:?}"));
            }
            Err(RecvTimeoutError::Disconnected) => {
                break Err("quorra: the window ended before its launch table".to_owned());
            }
        }
    };
    drop(child.kill());
    drop(child.wait());
    drop(arrived);
    drop(reader.join());
    outcome
}

/// The band file's figures as `(name, Some((low, high)))`, or `None` for one stated `none` — a
/// figure this machine has not been measured for (ADR 5223's rule for a machine not yet read).
type Bands = Vec<(String, Option<(f64, f64)>)>;

/// The merged band file's `key = value` lines, in its order; every figure the harness measures
/// must be in it, once.
fn bands(file: &str) -> Result<Bands, String> {
    let mut bands = Bands::new();
    for (at, line) in file.lines().enumerate() {
        let line = line.split('#').next().unwrap_or_default().trim();
        if line.is_empty() {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(format!(
                "line {}: `{line}` is not `key = value`",
                at.saturating_add(1)
            ));
        };
        let (key, value) = (key.trim(), value.trim());
        if key == "machine" {
            continue;
        }
        if value == "none" {
            bands.push((key.to_owned(), None));
            continue;
        }
        let band = value.split_once("..").and_then(|(low, high)| {
            Some((
                low.trim().parse::<f64>().ok()?,
                high.trim().parse::<f64>().ok()?,
            ))
        });
        let Some(band) = band.filter(|(low, high)| low <= high) else {
            return Err(format!(
                "line {}: `{value}` is not `low .. high` or `none`",
                at.saturating_add(1)
            ));
        };
        bands.push((key.to_owned(), Some(band)));
    }
    let wanted: Vec<&str> = figures(&Steps::new()).map(|(name, _)| name).to_vec();
    let stated: Vec<&str> = bands.iter().map(|(key, _)| key.as_str()).collect();
    if stated != wanted {
        return Err(format!(
            "the band file states {stated:?}; the harness measures {wanted:?}, one band each"
        ));
    }
    Ok(bands)
}

/// Fails the gate where this build cannot reach the sandboxed image decoder: a window that cannot
/// decode a `DCTDecode`, `CCITTFaxDecode`, `JBIG2Decode` or `JPXDecode` image launches faster and is
/// not the program (trap 10, trap 16, ADR 0557).
fn require_the_sandbox() -> Result<(), String> {
    pdf_model::image::sandboxed_decoder().map_err(|error| {
        format!(
            "the sandboxed image decoder is not available, so the figures would be wrong: {error}"
        )
    })
}

/// Prints each step's own minimum over `launches`, so that a figure that moved says which of its
/// steps moved it.
fn print_each_step(launches: &[Steps]) {
    let mut names: Vec<&str> = Vec::new();
    for steps in launches {
        for (name, _) in steps {
            if !names.contains(&name.as_str()) {
                names.push(name);
            }
        }
    }
    for name in names {
        let least = launches
            .iter()
            .filter_map(|steps| steps.iter().find(|(step, _)| step == name).map(|s| s.1))
            .fold(f64::INFINITY, f64::min);
        println!("window stages: step {name:<26} {least:8.3} ms at least");
    }
}

/// The gate: nine windows, each figure's minimum against this machine's band.
#[test]
#[ignore = "a clock gate: run alone under tools/bounded.sh --clock, with Xvfb installed (ADR 6238)"]
fn the_window_s_own_stages_are_inside_their_bands() {
    if let Err(said) = hold() {
        panic!("{said}");
    }
}

/// [`the_window_s_own_stages_are_inside_their_bands`]'s work, its failures as one sentence; a run
/// that judged nothing ends in `not_judged`'s line.
fn hold() -> Result<(), String> {
    require_the_sandbox()?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let binary = Path::new(env!("CARGO_BIN_EXE_quorra"));
    let document = root.join(DOCUMENT);
    // The machine's bands are found by the adapter a bring-up here takes, `launch_path`'s way of
    // naming it (ADR 2662); the device is dropped before any window starts.
    let adapter = {
        let _device_section = gpu_lock::Hold::when(
            !gpu_lock::environment_pins_software(),
            "window-stages-adapter",
        );
        QuorraRasterizer::new_headless()
            .map_err(|error| format!("no graphics device to name this machine by: {error}"))?
            .adapter_description()
            .to_owned()
    };
    let file = machine_bands::for_this_machine(&root, "window-stages", &adapter)?;
    let bands = bands(&file.text)?;
    let display = Display::start()?;
    let cores = the_performance_cores();
    println!(
        "window stages: quorra ({}), {DOCUMENT} on {}, pinned to {}",
        binary.display(),
        display.name,
        cores
            .as_deref()
            .unwrap_or("nothing — one class of core, or no taskset"),
    );
    println!("window stages: clock bands from {}", file.said);
    let load = Load::before_the_launches();
    let mut launches: Vec<Steps> = Vec::new();
    for _ in 0..SAMPLES {
        // A window is a device section from its start to its first frame, locked before its clock
        // starts (ADR 2664).
        let _device_section =
            gpu_lock::Hold::when(!gpu_lock::environment_pins_software(), "window-stages");
        launches.push(launch(binary, &display, cores.as_deref(), &document)?);
    }
    let load = load.and_after_them();
    drop(display);
    let declined = load.declines(file.unjudged.as_deref());
    println!("window stages: {}", load.whether_judged());
    print_each_step(&launches);
    let mut failures: Vec<String> = Vec::new();
    let mut judged = 0_usize;
    for (key, band) in &bands {
        let values: Vec<f64> = launches
            .iter()
            .filter_map(|steps| {
                figures(steps)
                    .into_iter()
                    .find(|(name, _)| name == key)
                    .and_then(|(_, value)| value)
            })
            .collect();
        if values.len() != launches.len() {
            failures.push(format!(
                "{key}: {} of {} launches printed every step it is made of",
                values.len(),
                launches.len()
            ));
            clock_row("window_stages", key, None, *band, "not judged (not taken)");
            continue;
        }
        let least = values.iter().copied().fold(f64::INFINITY, f64::min);
        let spelled: Vec<String> = values.iter().map(|v| format!("{v:.2}")).collect();
        println!("window stages: {key} {least:.2}, of {}", spelled.join(" "));
        let Some((low, high)) = *band else {
            println!("window stages: {key} has no band on this machine (`none`): printed only");
            clock_row(
                "window_stages",
                key,
                Some(least),
                None,
                "not judged (no band)",
            );
            continue;
        };
        gate_ratchet::band(&format!("quorra {key}"), least, low, high);
        let verdict = if let Some(declined) = &declined {
            declined.as_str()
        } else if (low..=high).contains(&least) {
            "inside"
        } else {
            failures.push(format!("{key}: {least:.2} outside {low} .. {high}"));
            "OUTSIDE"
        };
        judged = judged.saturating_add(usize::from(declined.is_none()));
        clock_row(
            "window_stages",
            key,
            Some(least),
            Some((low, high)),
            verdict,
        );
    }
    every_clock_row_is_printed(bands.len());
    match load.verdict(judged, &failures, file.unjudged.as_deref()) {
        Verdict::Held => Ok(()),
        Verdict::Moved(said) => Err(format!("quorra's window stages: {said}")),
        Verdict::NotJudged(why) => not_judged::fail("window stages", &why),
    }
}

/// A table as `quorra --trace=launch` printed it, read into its steps and its two figures.
#[test]
fn a_launch_table_is_read_into_its_figures() {
    let mut steps = Steps::new();
    for line in [
        "trace:              arguments                 0.912 ms  (+0.912)",
        "trace:              chrome fonts              4.020 ms  (+3.108)",
        "trace:              window state              4.100 ms  (+0.080)",
        "trace:              event loop                6.500 ms  (+2.400)",
        "trace:              window                   11.000 ms  (+4.500)",
        "trace:              graphics instance        30.000 ms  (+19.000)",
        "trace:              graphics device          50.000 ms  (+20.000)",
        "trace:              surface configured       52.000 ms  (+2.000)",
        "trace:              document joined          52.100 ms  (+0.100)",
        "trace:              panel lists              52.400 ms  (+0.300)",
        "trace:              first present            70.000 ms  (+17.600)",
        "trace:     0.070 the first frame was drawn",
    ] {
        if let Some(read) = step(line) {
            steps.push(read);
        }
    }
    assert_eq!(steps.len(), 11, "{steps:?}");
    assert_eq!(steps[1], ("chrome fonts".to_owned(), 3.108));
    let [(stages_name, stages), (lists_name, lists)] = figures(&steps);
    assert_eq!(
        (stages_name, lists_name),
        ("window_stages_ms", "panel_lists_ms")
    );
    let close = |found: Option<f64>, wanted: f64| found.is_some_and(|f| (f - wanted).abs() < 1e-9);
    assert!(
        close(stages, 0.912 + 3.108 + 0.08 + 2.4 + 4.5 + 2.0),
        "{stages:?}"
    );
    assert!(close(lists, 0.3), "{lists:?}");
    // A table without one of the window's steps has no window-stages figure.
    steps.retain(|(name, _)| name != "event loop");
    assert_eq!(figures(&steps)[0].1, None);
}

/// Every machine's band file merges and states one band, or `none`, for each figure.
#[test]
fn every_machine_s_window_stage_bands_merge_and_parse() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dirs = machine_bands::machine_dirs(&root);
    assert!(!dirs.is_empty(), "doc/checks/machines holds no machine");
    for dir in dirs {
        let file = machine_bands::for_dir(&root, "window-stages", &dir)
            .unwrap_or_else(|complaint| panic!("{complaint}"));
        if let Err(complaint) = bands(&file) {
            panic!("{}: {complaint}", dir.display());
        }
    }
}
