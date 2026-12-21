//! `tools/daily-clocks.sh` waits for a drained machine and writes the day's clock verdict (ADR 9366,
//! ADR 9415).
//!
//! The script's walks need `main`, the graphics device and an idle machine, which no test here has;
//! what is held here is the half that decides: which processes and which load the drain waits on,
//! and what the record says — its verdict, its rows and its merge range — from two walks' output.
//! The rows are the lines the two harnesses print, so their prefix is read out of the harnesses
//! too, and a harness that renamed its line fails here rather than leaving the record empty.

#![cfg(unix)]
#![expect(
    clippy::expect_used,
    reason = "test code: a gate that cannot write a temporary file or run `bash` over its own tools \
              directory has not found a defect, and reporting that as one would be worse than stopping"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repository_root() -> &'static Path {
    // `CARGO_MANIFEST_DIR` is `<root>/tools/conformance`, so two levels up is the root. This
    // cannot fail for a crate that is in the workspace, which is the only way this test runs.
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("the manifest directory of a workspace member has two ancestors")
}

/// A directory of planted inputs, removed when the case ends.
struct Planted {
    directory: PathBuf,
}

impl Planted {
    fn new(name: &str) -> Self {
        let directory =
            std::env::temp_dir().join(format!("daily-clocks-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("a temporary directory");
        Self { directory }
    }

    fn file(&self, name: &str, text: &str) -> PathBuf {
        let path = self.directory.join(name);
        std::fs::write(&path, text).expect("a planted file is written");
        path
    }

    /// `quiet` over a planted process table and load, against a ceiling of four.
    fn quiet(&self, table: &str, load: &str) -> Output {
        Command::new("bash")
            .arg(repository_root().join("tools/daily-clocks.sh"))
            .arg("quiet")
            .env("DAILY_CLOCKS_PS", self.file("ps", table))
            .env("DAILY_CLOCKS_LOADAVG", self.file("loadavg", load))
            .env("DAILY_CLOCKS_LOAD_CEILING", "4")
            .output()
            .expect("bash runs tools/daily-clocks.sh")
    }

    /// `record` over two planted walks' output and exits, into this directory.
    fn record(&self, launch: (&str, i32), turn: (&str, i32)) -> (Output, String) {
        let into = self.directory.join("record.md");
        let output = Command::new("bash")
            .arg(repository_root().join("tools/daily-clocks.sh"))
            .arg("record")
            .arg(self.file("launch.log", launch.0))
            .arg(launch.1.to_string())
            .arg(self.file("turn.log", turn.0))
            .arg(turn.1.to_string())
            .arg(&into)
            .args(["--from", "HEAD", "--load", "0.40 0.80 1.20"])
            .output()
            .expect("bash runs tools/daily-clocks.sh");
        let record = std::fs::read_to_string(&into).unwrap_or_default();
        (output, record)
    }
}

impl Drop for Planted {
    fn drop(&mut self) {
        // Best effort: a directory left in the temporary tree is not a test failure.
        drop(std::fs::remove_dir_all(&self.directory));
    }
}

fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

/// **The drain waits on every build and walk, and on the load, and on nothing else.** A build of any
/// toolchain process, a valgrind child and a queued walk are each named with their owner; the cache
/// server, a shell and an editor are not; a load over the ceiling is named with both figures.
/// Calibrated by planting (trap 13): with the `walking` pattern taken out of the script, the
/// `bounded.sh` line went unnamed and this failed.
#[test]
fn the_drain_names_each_build_walk_and_load_it_waits_on() {
    let planted = Planted::new("quiet");
    let busy = planted.quiet(
        "  101 quorra cargo /usr/bin/cargo build --release -p viewer-ui\n  \
           102 quorra rustc /usr/bin/rustc --crate-name pdf_model\n  \
           103 other callgrind-amd64 valgrind --tool=callgrind ./launch_path\n  \
           104 quorra bash bash tools/bounded.sh --lock --clock --round 3131 -- cargo test\n  \
           105 quorra sccache /usr/bin/sccache --start-server\n  \
           106 quorra bash -bash\n  \
           107 quorra vim vim tools/daily-clocks.sh\n",
        "1.00 1.00 1.00 1/100 200\n",
    );
    let said = text(&busy);
    assert_eq!(busy.status.code(), Some(1), "{said}");
    for pid in [
        "101 (quorra) cargo",
        "102 (quorra) rustc",
        "103 (other) callgrind-amd64",
        "104 (quorra) bash",
    ] {
        assert!(
            said.contains(&format!("waiting on pid {pid}")),
            "{pid} unnamed: {said}"
        );
    }
    for pid in ["105", "106", "107"] {
        assert!(
            !said.contains(&format!("pid {pid} ")),
            "{pid} named: {said}"
        );
    }

    let loaded = planted.quiet(
        "  105 quorra sccache /usr/bin/sccache\n",
        "9.50 3.00 1.00 1/100 200\n",
    );
    let said = text(&loaded);
    assert_eq!(loaded.status.code(), Some(1), "{said}");
    assert!(
        said.contains("waiting on the load: 9.50 over one minute, against a ceiling of 4"),
        "{said}"
    );

    let drained = planted.quiet(
        "  105 quorra sccache /usr/bin/sccache\n",
        "0.50 3.00 9.00 1/100 200\n",
    );
    let said = text(&drained);
    assert_eq!(drained.status.code(), Some(0), "{said}");
    assert!(
        said.contains("drained: nothing building or walking, load 0.50 against 4"),
        "{said}"
    );
}

const LAUNCH_INSIDE: &str = "launch-path: calibration 1.0 ms\n\
    clock row: | launch_path | doc/a.pdf: the cold open (open_ms) | 4.100 | 3.000 .. 5.000 | inside |\n\
    clock row: | launch_path | doc/a.pdf: page one (first_page_ms) | 9.000 | 7.000 .. 11.000 | not judged |\n\
    launch-path: 1 documents measured, 0 absent, 4 figures banded, 1 not judged, 0 outside, 0 failed otherwise\n";

const TURN_INSIDE: &str = "turn path: 1 page(s)\n\
    clock row: | turn_path | b.pdf p1 turn | 12.00 ms | 10.00 .. 14.00 | inside |\n\
    clock row: | turn_path | b.pdf p1 step | 3.00 ms | 4.00 .. 6.00 | BELOW (holds nothing, ADR 7397) |\n\
    2 figures banded, 2 judged, 0 outside; 0 page(s) absent\n";

/// **A day whose judged rows all held is green, and its record carries every row and the range.**
#[test]
fn a_day_inside_every_band_is_green_with_every_row_recorded() {
    let planted = Planted::new("green");
    let (output, record) = planted.record((LAUNCH_INSIDE, 0), (TURN_INSIDE, 0));
    assert_eq!(output.status.code(), Some(0), "{}", text(&output));
    assert!(
        record.contains("**GREEN** — 3 clock row(s) judged, 0 outside, 1 not judged"),
        "{record}"
    );
    assert!(
        record.contains(
            "| launch_path | doc/a.pdf: the cold open (open_ms) | 4.100 | 3.000 .. 5.000 | inside |"
        ),
        "{record}"
    );
    assert!(record.contains("| turn_path | b.pdf p1 step | 3.00 ms | 4.00 .. 6.00 | BELOW (holds nothing, ADR 7397) |"), "{record}");
    assert!(
        record.contains("Tree: `main` at `"),
        "the next run reads its range from this: {record}"
    );
    assert!(
        record.contains("load at the start: 0.40 0.80 1.20"),
        "{record}"
    );
    assert!(record.contains("0 commit(s)"), "{record}");
    assert!(
        record.contains("- `turn_path`: 2 figures banded, 2 judged, 0 outside"),
        "{record}"
    );
}

/// **A row outside its band, or a walk that failed otherwise, is red and names the bisect range.**
/// Calibrated by planting (trap 13): with the exit-status half of the verdict removed, the walk that
/// panicked with every row inside was recorded green and this failed.
#[test]
fn a_row_outside_or_a_failed_walk_is_red_and_names_the_range() {
    let planted = Planted::new("red");
    let outside = TURN_INSIDE.replace(
        "12.00 ms | 10.00 .. 14.00 | inside",
        "15.00 ms | 10.00 .. 14.00 | OUTSIDE",
    );
    let (output, record) = planted.record((LAUNCH_INSIDE, 0), (&outside, 101));
    let said = text(&output);
    assert_eq!(output.status.code(), Some(1), "{said}");
    assert!(
        record.contains("**RED** — 3 clock row(s) judged, 1 outside"),
        "{record}"
    );
    assert!(
        said.contains("bisect within the day's merges: git log --oneline"),
        "{said}"
    );

    let (output, record) = planted.record((LAUNCH_INSIDE, 101), (TURN_INSIDE, 0));
    assert_eq!(output.status.code(), Some(1), "{}", text(&output));
    assert!(
        record.contains("**RED** — 3 clock row(s) judged, 0 outside"),
        "{record}"
    );
}

/// **Two walks that judged nothing are not a pass** (ADR 3958's status 3, ADR 9415).
#[test]
fn a_day_that_judged_no_clock_row_is_not_judged() {
    let planted = Planted::new("unjudged");
    let launch = "clock row: | launch_path | doc/a.pdf: the cold open (open_ms) | 4.100 | 3.000 .. 5.000 | not judged |\n";
    let turn = "clock row: | turn_path | b.pdf p1 turn | 12.00 ms | 10.00 .. 14.00 | not judged (load 40.00 against 32) |\n";
    let (output, record) = planted.record((launch, 3), (turn, 3));
    assert_eq!(output.status.code(), Some(3), "{}", text(&output));
    assert!(
        record.contains("**NOT JUDGED** — 0 clock row(s) judged, 0 outside, 2 not judged"),
        "{record}"
    );
}

/// **The record's rows are the lines the two harnesses print**: each harness prints its clock rows
/// behind the prefix the script reads, naming its own walk in the row's first cell.
#[test]
fn both_harnesses_print_the_rows_the_record_reads() {
    for (harness, walk) in [
        ("crates/viewer-ui/tests/launch_path.rs", "launch_path"),
        ("crates/render-raster/tests/turn_path.rs", "turn_path"),
    ] {
        let source = std::fs::read_to_string(repository_root().join(harness))
            .expect("the harness is in the tree");
        assert!(
            source.contains(&format!("\"clock row: | {walk} | ")),
            "{harness} prints no `clock row: | {walk} | ` line, so tools/daily-clocks.sh records nothing of it"
        );
    }
    let script = std::fs::read_to_string(repository_root().join("tools/daily-clocks.sh"))
        .expect("the script is in the tree");
    assert!(
        script.contains("sed -n 's/^clock row: //p'"),
        "the script reads another prefix"
    );
}
