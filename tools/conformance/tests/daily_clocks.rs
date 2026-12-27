//! `tools/daily-clocks.sh` waits for drained processors and writes the day's clock verdict (ADR
//! 9366, ADR 9415, ADR 9782, ADR 9805).
//!
//! The script's walks need `main`, the graphics device and an idle machine, which no test here has;
//! what is held here is the half that decides: which processes and which load the drain waits on,
//! what the record says — its verdict, its rows and its merge range — from the walks' output, and
//! which walks a run is made of. The rows are the lines the harnesses print, so their prefix is read out of the harnesses
//! too, and a harness that renamed its line fails here rather than leaving the record empty.

#![cfg(unix)]
#![expect(
    clippy::expect_used,
    reason = "test code: a gate that cannot write a temporary file or run `bash` over its own tools \
              directory has not found a defect, and reporting that as one would be worse than stopping"
)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

#[path = "../test-support/runnable.rs"]
mod runnable;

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

    /// `quiet` over a planted process table and load, against a ceiling of four, on a machine whose
    /// cpusets cannot be read: the whole machine is judged.
    fn quiet(&self, table: &str, load: &str) -> Output {
        self.quiet_among(&self.directory.join("no-such-slices"), table, load)
    }

    /// `quiet` as [`Planted::quiet`], over the accounts whose cpusets `slices` holds, on processors
    /// 0 to 31, with processors 0 to 15 as busy as [`Planted::processors_busy`] last planted.
    fn quiet_among(&self, slices: &Path, table: &str, load: &str) -> Output {
        Command::new("bash")
            .arg(repository_root().join("tools/daily-clocks.sh"))
            .arg("quiet")
            .env("DAILY_CLOCKS_PS", self.file("ps", table))
            .env("DAILY_CLOCKS_LOADAVG", self.file("loadavg", load))
            .env("DAILY_CLOCKS_LOAD_CEILING", "4")
            .env("DAILY_CLOCKS_SLICES", slices)
            .env("DAILY_CLOCKS_ALLOWED", "0-31")
            .env("DAILY_CLOCKS_STAT", &self.directory)
            .output()
            .expect("bash runs tools/daily-clocks.sh")
    }

    /// The control groups of this account, on processors 0 to 31, and of one other, whose cpuset
    /// is `theirs`; `None` leaves the other's unwritten.
    fn slices(&self, theirs: Option<&str>) -> PathBuf {
        let slices = self.directory.join("user.slice");
        let own = said_by_id("-u");
        // Never this account's: one more than it.
        let other = own
            .parse::<u32>()
            .expect("an account's number")
            .wrapping_add(1);
        for (account, cpuset) in [(own, Some("0-31")), (other.to_string(), theirs)] {
            let slice = slices.join(format!("user-{account}.slice"));
            std::fs::create_dir_all(&slice).expect("a planted control group");
            let file = slice.join("cpuset.cpus.effective");
            drop(std::fs::remove_file(&file));
            if let Some(cpuset) = cpuset {
                std::fs::write(&file, format!("{cpuset}\n")).expect("a planted cpuset");
            }
        }
        slices
    }

    /// Two readings of `/proc/stat` a hundred ticks apart in which the first `busy` of processors
    /// 0 to 15 never idled, the rest of them did nothing else, and 16 to 31 were all busy.
    fn processors_busy(&self, busy: usize) {
        let (mut before, mut after) = (String::from("cpu  1 1 1 1 1 1 1 1 0 0\n"), String::new());
        for cpu in 0..32 {
            let working = cpu < busy || cpu >= 16;
            let spent = if working {
                "580 0 50 9000 60 0 0 10 0 0"
            } else {
                "500 0 40 9090 70 0 0 0 0 0"
            };
            // Writing to a `String` cannot fail.
            let _ = writeln!(before, "cpu{cpu} 500 0 40 9000 60 0 0 0 0 0");
            let _ = writeln!(after, "cpu{cpu} {spent}");
        }
        self.file("before", &before);
        self.file("after", &after);
    }

    /// `record` over the planted output and exits of `launch_path` and `turn_path`, into this
    /// directory.
    fn record(&self, launch: (&str, i32), turn: (&str, i32)) -> (Output, String) {
        self.record_of(&[
            ("launch_path", launch.0, launch.1),
            ("turn_path", turn.0, turn.1),
        ])
    }

    /// `record` over each walk's name, planted output and exit, into this directory.
    fn record_of(&self, walks: &[(&str, &str, i32)]) -> (Output, String) {
        let into = self.directory.join("record.md");
        let mut command = Command::new("bash");
        command
            .arg(repository_root().join("tools/daily-clocks.sh"))
            .arg("record")
            .arg(&into);
        for &(name, said, exit) in walks {
            command
                .args(["--walk", name])
                .arg(self.file(&format!("{name}.log"), said))
                .arg(exit.to_string());
        }
        let output = command
            .args(["--from", "HEAD", "--load", "0.40 0.80 1.20"])
            .args(["--on", "processors 0-15, planted"])
            .output()
            .expect("bash runs tools/daily-clocks.sh");
        let record = std::fs::read_to_string(&into).unwrap_or_default();
        (output, record)
    }

    /// A repository of two commits on `main`, and the two.
    fn two_commits(&self) -> (PathBuf, [String; 2]) {
        let tree = self.directory.join("tree");
        std::fs::create_dir_all(&tree).expect("a planted tree");
        let git = |arguments: &[&str]| {
            let output = Command::new("git")
                .current_dir(&tree)
                .args([
                    "-c",
                    "user.name=planted",
                    "-c",
                    "user.email=planted@example.org",
                ])
                .args([
                    "-c",
                    "commit.gpgsign=false",
                    "-c",
                    "core.hooksPath=/dev/null",
                ])
                .args(arguments)
                .output()
                .expect("git runs");
            assert!(output.status.success(), "{arguments:?}: {}", text(&output));
            String::from_utf8_lossy(&output.stdout).trim().to_owned()
        };
        git(&["init", "-q", "-b", "main"]);
        let commits = ["one", "two"].map(|subject| {
            git(&["commit", "-q", "--allow-empty", "-m", subject]);
            git(&["rev-parse", "HEAD"])
        });
        (tree, commits)
    }

    /// `tools/daily-clocks.sh`, and what it reads beside it, copied into the repository `tree` and
    /// kept out of its status, so that the tree it speaks of is that one.
    fn script_in(tree: &Path) -> PathBuf {
        let tools = tree.join("tools");
        std::fs::create_dir_all(&tools).expect("a planted directory");
        for name in ["daily-clocks.sh", "bounded.sh", "places.sh", "state.sh"] {
            std::fs::copy(repository_root().join("tools").join(name), tools.join(name))
                .expect("a tool is copied");
        }
        tools.join("daily-clocks.sh")
    }

    /// `--dry-run` over the repository `tree` and the records in `records`, on processors 0 to 15 of
    /// 32, which are idle and this account's own.
    fn dry_run(&self, tree: &Path, records: &Path) -> Output {
        self.processors_busy(0);
        Command::new("bash")
            .arg(repository_root().join("tools/daily-clocks.sh"))
            .arg("--dry-run")
            .arg("--tree")
            .arg(tree)
            .arg("--records")
            .arg(records)
            .env("DAILY_CLOCKS_PS", self.file("ps", ""))
            .env(
                "DAILY_CLOCKS_LOADAVG",
                self.file("loadavg", "0.1 0.1 0.1 1/100 200\n"),
            )
            .env("DAILY_CLOCKS_SLICES", self.slices(Some("16-47")))
            .env("DAILY_CLOCKS_ALLOWED", "0-31")
            .env("DAILY_CLOCKS_STAT", &self.directory)
            .env_remove("GPU_LOCK_TIMEOUT")
            .output()
            .expect("bash runs tools/daily-clocks.sh")
    }
}

impl Drop for Planted {
    fn drop(&mut self) {
        // Best effort: a directory left in the temporary tree is not a test failure.
        drop(std::fs::remove_dir_all(&self.directory));
    }
}

/// What `id` answers `option` with: this account's number or name.
fn said_by_id(option: &str) -> String {
    let output = Command::new("id").arg(option).output().expect("`id` runs");
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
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

/// **The shell that starts the run is not a walk** (ADR 9943): the documented one call starts the run
/// detached and waits for it, so its text names `tools/wait.sh --start` and it is no ancestor of the
/// run. A shell handed any text is left out; the walk it starts is a process of its own, as is one
/// queued behind `flock`.
#[test]
fn the_shell_that_starts_the_run_is_not_waited_on() {
    let planted = Planted::new("starter");
    let quiet = "0.50 3.00 9.00 1/100 200\n";
    let starter = "  201 quorra bash /bin/bash -c source /tmp/env.sh && eval 'tools/wait.sh --start L -- \
                   tools/daily-clocks.sh --wait 1800 && tools/wait.sh L'\n  \
                   202 quorra sh sh -e -c tools/bounded.sh --lock --long -- true\n";
    let alone = planted.quiet(starter, quiet);
    assert_eq!(alone.status.code(), Some(0), "{}", text(&alone));
    for walk in [
        "bash tools/bounded.sh --lock --long -- cargo test",
        "bash -e tools/bounded.sh --lock --long -- cargo test",
        "bash /home/quorra/tree/tools/wait.sh --start L -- cargo test",
        "flock -o walk.lock tools/bounded.sh --lock --long -- cargo test",
        "bash tools/bounded.sh --lock --long -- bash -c true",
    ] {
        let held = planted.quiet(&format!("{starter}  203 quorra bash {walk}\n"), quiet);
        let said = text(&held);
        assert_eq!(held.status.code(), Some(1), "{walk}: {said}");
        assert!(said.contains("waiting on pid 203 (quorra) bash"), "{said}");
    }
}

/// **Another account's processes are not waited on where its cpuset does not reach the walks'
/// processors, and this account's are, wherever they run** (ADR 9805). The other account builds at a
/// machine-wide load of forty on processors 16 to 47; the walks' are 0 to 15, and what declines a
/// run there is this account's build or those sixteen being busy, against a quarter of their cores.
/// The ceiling asserted is a quarter of the cores the machine running this test puts 0 to 15 on, so
/// the count is read from the script's own line.
#[test]
fn another_accounts_build_is_not_waited_on_beside_processors_of_this_accounts_own() {
    let planted = Planted::new("two-accounts");
    let slices = planted.slices(Some("16-47"));
    let me = said_by_id("-un");
    let load = "40.00 50.00 60.00 30/100 200\n";
    let theirs = "  201 other rustc /usr/bin/rustc --crate-name game\n";

    planted.processors_busy(0);
    let drained = planted.quiet_among(&slices, theirs, load);
    let said = text(&drained);
    assert_eq!(drained.status.code(), Some(0), "{said}");
    assert!(
        said.contains("not waiting on 1 process(es) of other accounts, whose cpusets do not reach processors 0-15"),
        "{said}"
    );
    assert!(
        said.contains("0.00 of processors 0-15 busy against "),
        "{said}"
    );

    let ours = format!("{theirs}  202 {me} cargo /usr/bin/cargo build\n");
    let building = planted.quiet_among(&slices, &ours, load);
    let said = text(&building);
    assert_eq!(building.status.code(), Some(1), "{said}");
    assert!(
        said.contains(&format!("waiting on pid 202 ({me}) cargo")),
        "{said}"
    );
    assert!(!said.contains("waiting on pid 201"), "{said}");

    planted.processors_busy(9);
    let busy = planted.quiet_among(&slices, theirs, load);
    let said = text(&busy);
    assert_eq!(busy.status.code(), Some(1), "{said}");
    assert!(
        said.contains(
            "waiting on processors 0-15: 9.00 of them busy over ten seconds, against a ceiling of "
        ),
        "{said}"
    );
}

/// **Where no processor is this account's alone, or a cpuset is unread, the whole machine is judged
/// as it is without cpusets, and the script says why** (ADR 9805).
#[test]
fn without_processors_of_its_own_the_run_judges_the_whole_machine_and_says_so() {
    let planted = Planted::new("no-processors");
    planted.processors_busy(0);
    let theirs = "  201 other rustc /usr/bin/rustc --crate-name game\n";
    for (cpuset, why) in [
        (
            Some("0-47"),
            "other accounts' cpusets reach every processor this one may run on",
        ),
        (None, "cannot be read"),
        (Some(""), "cannot be read"),
    ] {
        let waits = planted.quiet_among(
            &planted.slices(cpuset),
            theirs,
            "9.50 3.00 1.00 1/100 200\n",
        );
        let said = text(&waits);
        assert_eq!(waits.status.code(), Some(1), "{cpuset:?}: {said}");
        assert!(
            said.contains("judging the whole machine: "),
            "{cpuset:?}: {said}"
        );
        assert!(said.contains(why), "{cpuset:?}: {said}");
        assert!(
            said.contains("waiting on pid 201 (other) rustc"),
            "{cpuset:?}: {said}"
        );
        assert!(
            said.contains("waiting on the load: 9.50 over one minute, against a ceiling of 4"),
            "{cpuset:?}: {said}"
        );
    }
}

/// **The walks read the variables the script hands them** (ADR 9805): every harness takes its load and
/// ceiling from `own_processors.rs`, and it names the two the script sets.
#[test]
fn every_walk_reads_the_processors_and_the_ceiling_the_script_hands_it() {
    let read = |path: &str| {
        std::fs::read_to_string(repository_root().join(path)).expect("the file is in the tree")
    };
    let script = read("tools/daily-clocks.sh");
    let support = read("tools/conformance/test-support/own_processors.rs");
    for variable in ["PDFVIEWER_CLOCK_PROCESSORS", "PDFVIEWER_CLOCK_BUSY_CEILING"] {
        assert!(
            script.contains(&format!("\"{variable}=$own_")),
            "the script sets no {variable}"
        );
        assert!(
            support.contains(&format!("\"{variable}\"")),
            "no walk reads {variable}"
        );
    }
    for harness in [
        "crates/viewer-ui/tests/launch_path.rs",
        "crates/render-raster/tests/turn_path.rs",
        // What the two toolkit windows' launches and `window_stages` share.
        "crates/viewer-host/tests/toolkit_launch/launch_machine.rs",
    ] {
        assert!(
            read(harness).contains("own_processors::handed()"),
            "{harness} does not ask which processors it was handed"
        );
    }
}

/// **A walk on some of the processors is told how many there are** (ADR 10074): `taskset` narrows the
/// mask the bands' fingerprint reads, so the script states the count it read before it, and
/// `machine_bands.rs` names the walk's processors out of that many. The dry run plants processors 0 to
/// 31 for the account and hands the walks 0 to 15.
#[test]
fn a_walk_is_told_how_many_processors_its_own_are_out_of() {
    let planted = Planted::new("fingerprint");
    let (tree, _) = planted.two_commits();
    let dry = planted.dry_run(&tree, &planted.directory.join("records"));
    let said = text(&dry);
    assert_eq!(dry.status.code(), Some(0), "{said}");
    let walks: Vec<&str> = said
        .lines()
        .filter(|line| line.contains("would walk, alone"))
        .collect();
    assert!(!walks.is_empty(), "{said}");
    for walk in walks {
        assert!(
            walk.contains("PDFVIEWER_CLOCK_MACHINE_PROCESSORS=32 taskset -c 0-15 cargo test"),
            "{walk}"
        );
    }
    let bands = std::fs::read_to_string(
        repository_root().join("tools/conformance/test-support/machine_bands.rs"),
    )
    .expect("the file is in the tree");
    assert!(
        bands.contains("\"PDFVIEWER_CLOCK_MACHINE_PROCESSORS\""),
        "no fingerprint reads the count the script states"
    );
}

/// **Each build runs with a stated number of jobs under the ceiling its binary is walked in, and each
/// walk waits for the device longer than another account has held it** (ADR 9943). A cold build at a
/// job a processor passed 12 GiB, and the other account's holds are ten minutes long, one behind
/// another, where the lock's own default gives up at ten.
#[test]
fn the_plan_states_the_builds_jobs_and_the_walks_wait_for_the_device() {
    let planted = Planted::new("plan");
    let (tree, _) = planted.two_commits();
    let said = text(&planted.dry_run(&tree, &planted.directory.join("records")));
    let number_behind = |line: &str, name: &str| -> usize {
        line.split_once(name)
            .and_then(|(_, rest)| rest.split_whitespace().next())
            .and_then(|number| number.parse().ok())
            .unwrap_or_else(|| panic!("no number behind {name}: {line}"))
    };
    let lines_of = |what: &str| -> Vec<String> {
        let lines: Vec<String> = said
            .lines()
            .filter(|line| line.contains(what))
            .map(ToOwned::to_owned)
            .collect();
        assert!(!lines.is_empty(), "no `{what}`: {said}");
        lines
    };
    let walks = lines_of("would walk, alone");
    let walked_in = walks
        .iter()
        .map(|walk| number_behind(walk, "--tree "))
        .max()
        .unwrap_or_default();
    for build in lines_of("would build:") {
        assert!((1..=8).contains(&number_behind(&build, "CARGO_BUILD_JOBS=")));
        assert!(number_behind(&build, "--tree ") >= walked_in, "{build}");
    }
    for walk in walks {
        assert!(number_behind(&walk, "GPU_LOCK_TIMEOUT=") > 1200, "{walk}");
    }
}

/// The walks of each gate `tools/bands.sh` retakes the bands of, as the arguments that name them.
const WALKS: [(&str, &[&str]); 4] = [
    ("launch", &["-p viewer-ui --test launch_path"]),
    ("turn", &["-p render-raster --test turn_path"]),
    (
        "toolkit",
        &[
            "-p viewer-qt --test launch_path",
            "-p viewer-gtk --test launch_path",
        ],
    ),
    ("window", &["-p viewer-ui --test window_stages"]),
];

/// **The day's run walks every gate that has clock bands** (ADR 9782): each gate of `tools/bands.sh`'s
/// `gate_args` is a walk of `--dry-run`'s plan, and a gate added there without one fails here.
#[test]
fn the_day_walks_every_gate_whose_bands_are_retaken() {
    let planted = Planted::new("every-gate");
    let (tree, _) = planted.two_commits();
    let said = text(&planted.dry_run(&tree, &planted.directory.join("records")));
    let bands = std::fs::read_to_string(repository_root().join("tools/bands.sh"))
        .expect("the script is in the tree");
    let gates: Vec<&str> = bands
        .lines()
        .skip_while(|line| !line.starts_with("gate_args() {"))
        .take_while(|line| *line != "}")
        .filter_map(|line| line.trim().split_once(") args=("))
        .map(|(gate, _)| gate)
        .collect();
    let named: Vec<&str> = WALKS.iter().map(|&(gate, _)| gate).collect();
    assert_eq!(
        gates, named,
        "tools/bands.sh's gates are not the ones this test knows the walks of"
    );
    for (gate, walks) in WALKS {
        for walk in walks {
            assert!(
                said.lines().any(|line| line.contains("would walk, alone")
                    && line.contains(&format!("cargo test --release {walk} -- "))),
                "no walk of the day is {gate}'s `{walk}`: {said}"
            );
        }
    }
}

/// **A day's second record is the newest of the two**: it carries its time behind the date, and `-`
/// sorts below the `.` of the first one's extension.
#[test]
fn the_next_day_starts_from_the_second_record_of_a_day() {
    let planted = Planted::new("second-record");
    let (tree, [first, second]) = planted.two_commits();
    let records = planted.directory.join("records");
    std::fs::create_dir_all(&records).expect("a planted directory");
    for (name, commit) in [("2026-12-21.md", &first), ("2026-12-21-1430.md", &second)] {
        std::fs::write(
            records.join(name),
            format!("# The clock rows\n\nThe next range starts at `{commit}`, planted.\n"),
        )
        .expect("a planted record");
    }
    let said = text(&planted.dry_run(&tree, &records));
    assert!(
        said.contains("the day's merges ") && said.contains(", 0 commit(s)"),
        "the range does not start at the second record's commit: {said}"
    );
}

/// **A day that left a clock row unjudged does not move the start of the next range** (ADR 9610): a
/// regression merged that day is red only on the day after, and a range starting at the unjudged
/// day's commit does not hold the merge that made it. Three days are recorded over two commits: the
/// first, at the first commit, judges every row; the second, at the second, leaves one unjudged — its
/// walk judged nothing, or one row of a walk that judged others, or its walk stopped before a row, or
/// behind its first, or lost one of the rows it says it printed.
/// The run after it starts at the first commit, and the run after a day that judged them all at the
/// second.
#[test]
fn a_day_that_left_a_row_unjudged_does_not_move_the_start_of_the_next_range() {
    let launch_whole = LAUNCH_INSIDE.replace("| not judged |", "| inside |");
    let short_of_a_row = TURN_INSIDE.replace("printed: 2", "printed: 3");
    for (launch, launch_exit, turn, turn_exit) in [
        (launch_whole.as_str(), 0, "", 3),
        (LAUNCH_INSIDE, 0, TURN_INSIDE, 0),
        (launch_whole.as_str(), 0, "error: could not compile\n", 101),
        (launch_whole.as_str(), 0, TURN_HALFWAY, 101),
        (launch_whole.as_str(), 0, short_of_a_row.as_str(), 0),
    ] {
        let planted = Planted::new("unjudged-start");
        let (tree, [first, second]) = planted.two_commits();
        let records = planted.directory.join("records");
        let take = |commit: &str, day: &str, launch: (&str, i32), turn: (&str, i32)| {
            let moved = Command::new("git")
                .current_dir(&tree)
                .args([
                    "-c",
                    "core.hooksPath=/dev/null",
                    "reset",
                    "-q",
                    "--soft",
                    commit,
                ])
                .status()
                .expect("git runs");
            assert!(moved.success(), "the planted tree moves to {commit}");
            let output = Command::new("bash")
                .arg(Planted::script_in(&tree))
                .arg("record")
                .arg(records.join(day))
                .args(["--walk", "launch_path"])
                .arg(planted.file("launch.log", launch.0))
                .arg(launch.1.to_string())
                .args(["--walk", "turn_path"])
                .arg(planted.file("turn.log", turn.0))
                .arg(turn.1.to_string())
                .args(["--from", &first])
                .output()
                .expect("bash runs the script");
            text(&output)
        };
        let whole = (launch_whole.as_str(), 0);
        let _ = take(&first, "2026-12-20.md", whole, (TURN_INSIDE, 0));
        let recorded = take(
            &second,
            "2026-12-21.md",
            (launch, launch_exit),
            (turn, turn_exit),
        );
        let said = text(&planted.dry_run(&tree, &records));
        assert!(
            said.contains(", 1 commit(s)"),
            "the range skips the unjudged day's merges: {said}\n{recorded}"
        );
        let recorded = take(&second, "2026-12-22.md", whole, (TURN_INSIDE, 0));
        let said = text(&planted.dry_run(&tree, &records));
        assert!(
            said.contains(", 0 commit(s)"),
            "a day that judged every row does not start the next range: {said}\n{recorded}"
        );
    }
}

/// A run of the script in a planted repository, over a planted process table, whose builds and walks
/// are shell lines.
struct PlantedRun {
    planted: Planted,
    tree: PathBuf,
    script: PathBuf,
    ps: PathBuf,
}

impl PlantedRun {
    /// `on_build` is run where the script builds and `on_walk` where it walks, each with `$PS` the
    /// process table, `$BUSY` a build of this account's in its form and `$ROWS` a walk's output.
    fn new(name: &str, on_build: &str, on_walk: &str) -> Self {
        let planted = Planted::new(name);
        let (tree, _) = planted.two_commits();
        let script = Planted::script_in(&tree);
        let ps = planted.file("ps", "");
        let rows = planted.file("rows", LAUNCH_INSIDE);
        let hold = format!(
            "#!/usr/bin/env bash\nPS='{}' ROWS='{}' BUSY='7 {} rustc rustc --crate-name planted'\n\
             case \"$1\" in\n--task-budget) ulimit -u ;;\n--lock) {on_walk} ;;\n*) {on_build} ;;\nesac\n",
            ps.display(),
            rows.display(),
            said_by_id("-un"),
        );
        for (tool, text) in [
            ("bounded.sh", hold.as_str()),
            ("state.sh", "#!/usr/bin/env bash\nexit 1\n"),
        ] {
            runnable::write_runnable(&tree.join("tools").join(tool), text)
                .expect("a planted tool is written");
        }
        planted.processors_busy(0);
        Self {
            planted,
            tree,
            script,
            ps,
        }
    }

    /// The run, given `settle` seconds for the machine to be drained before a walk and none before
    /// the first build.
    fn run(&self, settle: u32) -> Output {
        self.run_with(settle, &[])
    }

    /// [`PlantedRun::run`], with `arguments` behind its own.
    fn run_with(&self, settle: u32, arguments: &[&str]) -> Output {
        self.run_by(settle, arguments, None)
    }

    /// [`PlantedRun::run_with`], by `clock` in place of the machine's.
    fn run_by(&self, settle: u32, arguments: &[&str], clock: Option<&Path>) -> Output {
        Command::new("bash")
            .envs(clock.map(|clock| ("DAILY_CLOCKS_CLOCK", clock)))
            .arg(&self.script)
            .current_dir(&self.tree)
            .arg("--records")
            .arg(self.records())
            .args(arguments)
            .env("DAILY_CLOCKS_PS", &self.ps)
            .env("DAILY_CLOCKS_SLICES", self.planted.slices(Some("16-47")))
            .env("DAILY_CLOCKS_ALLOWED", "0-31")
            .env("DAILY_CLOCKS_STAT", &self.planted.directory)
            .env("DAILY_CLOCKS_LOGS", self.planted.directory.join("logs"))
            .env("DAILY_CLOCKS_SETTLE", settle.to_string())
            .output()
            .expect("bash runs the script")
    }

    fn records(&self) -> PathBuf {
        self.planted.directory.join("records")
    }

    /// The one record the run wrote.
    fn record(&self, said: &str) -> String {
        let written: Vec<PathBuf> = std::fs::read_dir(self.records())
            .map_or_default(|entries| entries.flatten().map(|entry| entry.path()).collect());
        assert_eq!(written.len(), 1, "one record: {written:?}\n{said}");
        let record = written.first().expect("the one just counted");
        std::fs::read_to_string(record).expect("the record is read")
    }
}

/// **A machine busy again between the walks leaves the rows already taken recorded, and names the
/// walks not made** (ADR 9611). The first walk leaves a build of this account's in the process table.
/// A second run finds that build before its first, and takes nothing.
#[test]
fn a_run_stopped_between_its_walks_records_the_rows_it_took() {
    let planted = PlantedRun::new(
        "between-walks",
        "true",
        "cat \"$ROWS\"; echo \"$BUSY\" > \"$PS\"",
    );
    let output = planted.run(0);
    let said = text(&output);
    assert_eq!(output.status.code(), Some(3), "{said}");
    let record = planted.record(&said);
    assert!(
        record.contains("**PARTLY JUDGED** — 1 clock row(s) judged, 0 outside, 1 not judged"),
        "{record}"
    );
    assert!(
        record.contains(
            "Not walked, because the machine was busy again before them: turn_path \
             toolkit_launch_qt toolkit_launch_gtk window_stages transform_gate."
        ),
        "{record}"
    );
    let output = planted.run(0);
    assert_eq!(output.status.code(), Some(75), "{}", text(&output));
}

/// **A run's readings stay beside the commit they are of, a day's second run beside its first's**: they
/// are what `tools/bands.sh retake --days` takes the bands of these processors from (ADR 10074).
#[test]
fn the_readings_of_a_run_are_kept_beside_their_commit() {
    let planted = PlantedRun::new("readings", "true", "cat \"$ROWS\"");
    for expected in 1..=2_usize {
        let said = text(&planted.run(0));
        let kept: Vec<PathBuf> = std::fs::read_dir(planted.planted.directory.join("logs"))
            .expect("the run wrote its logs")
            .flatten()
            .map(|entry| entry.path())
            .collect();
        assert_eq!(kept.len(), expected, "{kept:?}\n{said}");
        for run in kept {
            let commit = std::fs::read_to_string(run.join("commit")).expect("a commit is written");
            assert_eq!(commit.trim(), head_of(&planted.tree), "{said}");
            assert!(run.join("turn_path.log").is_file(), "{said}");
            let name = run.file_name().expect("a run's directory has a name");
            let record = planted.records().join(name).with_extension("md");
            assert!(record.is_file(), "{} names no record", record.display());
        }
    }
}

/// **A run waits for what its own builds left busy, whatever `--wait` it was given** (ADR 9611): the
/// load it reads before the first walk holds the minute it built in itself, and a run that asks for
/// no wait would stop at it every time its builds were cold. Each build here leaves the process table
/// busy until sixty seconds have been waited, by a clock the run is handed (ADR 10416): a run given
/// fewer to settle in stops, and one given more walks.
#[test]
fn a_run_waits_out_what_its_own_builds_left_busy() {
    let planted = PlantedRun::new(
        "own-load",
        "echo \"$BUSY\" > \"$PS\"; echo 0 > \"$PS.waited\"",
        "cat \"$ROWS\"",
    );
    let clock = planted.planted.directory.join("clock");
    runnable::write_runnable(
        &clock,
        format!(
            "#!/usr/bin/env bash\nPS='{}'\ncase \"$1\" in\nnow) cat \"$PS.now\" ;;\nwait)\n\
             echo $(( $(cat \"$PS.now\") + $2 )) > \"$PS.now\"\n\
             waited=$(( $(cat \"$PS.waited\") + $2 ))\necho \"$waited\" > \"$PS.waited\"\n\
             [ \"$waited\" -lt 60 ] || : > \"$PS\" ;;\nesac\n",
            planted.ps.display()
        ),
    )
    .expect("the clock is written");
    planted.planted.file("ps.now", "1000\n");
    let output = planted.run_by(59, &[], Some(&clock));
    assert_eq!(output.status.code(), Some(75), "{}", text(&output));
    std::fs::write(&planted.ps, "").expect("the table is emptied");
    let output = planted.run_by(61, &[], Some(&clock));
    let said = text(&output);
    let record = planted.record(&said);
    assert!(!record.contains("Not walked"), "{record}\n{said}");
    assert!(record.contains("- `window_stages`: "), "{record}");
}

/// **The record names the commit the run began at, and a tree that moved ends the walking and says
/// so** (ADR 9943): a merge that lands beside the walks is not what was measured, and the next walk
/// would build it under the clock. The first walk commits, or changes a tracked file; the range after
/// it stays open.
#[test]
fn a_tree_that_moved_is_recorded_at_the_commit_the_run_began_at() {
    let commit = "git -c user.name=p -c user.email=p@example.org -c commit.gpgsign=false \
                  -c core.hooksPath=/dev/null commit -q --allow-empty -m three";
    for (moves, how) in [
        (commit, "its head is "),
        (
            "echo more >> tools/places.sh; git add -f tools/places.sh",
            "its tracked files changed",
        ),
    ] {
        let planted = PlantedRun::new("moved", "true", &format!("cat \"$ROWS\"; {moves}"));
        let began = head_of(&planted.tree);
        let output = planted.run(0);
        let said = text(&output);
        assert_eq!(output.status.code(), Some(3), "{said}");
        let record = planted.record(&said);
        assert!(
            record.contains(&format!("Tree: `main` at `{began}` (two).")),
            "{record}\n{said}"
        );
        assert!(
            record.contains("The tree moved while this was taken") && record.contains(how),
            "{record}\n{said}"
        );
        assert!(
            record.contains(
                "Not walked, because the tree had moved before them: turn_path \
                 toolkit_launch_qt toolkit_launch_gtk window_stages transform_gate."
            ),
            "{record}\n{said}"
        );
        assert!(
            !record.contains(&format!("The next range starts at `{began}`")),
            "{record}"
        );
        let kept = std::fs::read_dir(planted.planted.directory.join("logs"))
            .expect("the run wrote its logs")
            .flatten()
            .any(|run| run.path().join("commit").exists());
        assert!(!kept, "readings of a tree that moved are of no commit");
    }
}

/// The commit `tree` stands at.
fn head_of(tree: &Path) -> String {
    let output = Command::new("git")
        .current_dir(tree)
        .args(["rev-parse", "HEAD"])
        .output()
        .expect("git runs");
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

/// **A start of the range the repository does not hold is refused before anything is built** (ADR
/// 9943), whether `--from` or the newest record names it: found with the record, it costs the run.
#[test]
fn a_start_nobody_can_resolve_is_refused_before_the_first_build() {
    let planted = PlantedRun::new("no-such-start", "touch built", "cat \"$ROWS\"");
    let built = planted.tree.join("built");
    let refused = |arguments: &[&str], named: &str| {
        let output = planted.run_with(0, arguments);
        let said = text(&output);
        assert_eq!(output.status.code(), Some(2), "{said}");
        assert!(
            said.contains("refused: this repository holds no commit deadbeef")
                && said.contains(named),
            "{said}"
        );
        assert!(!built.exists(), "something was built: {said}");
    };
    refused(&["--from", "deadbeef"], "--from");
    let records = planted.records();
    std::fs::create_dir_all(&records).expect("a planted directory");
    std::fs::write(
        records.join("2026-12-20.md"),
        "The next range starts at `deadbeef`: planted.\n",
    )
    .expect("a planted record");
    refused(&[], "newest record");
}

const LAUNCH_INSIDE: &str = "launch-path: calibration 1.0 ms\n\
    clock row: | launch_path | doc/a.pdf: the cold open (open_ms) | 4.100 | 3.000 .. 5.000 | inside |\n\
    clock row: | launch_path | doc/a.pdf: page one (first_page_ms) | 9.000 | 7.000 .. 11.000 | not judged |\n\
    launch-path: 1 documents measured, 0 absent, 4 figures banded, 1 not judged, 0 outside, 0 failed otherwise\n\
    clock rows printed: 2\n";

const TURN_INSIDE: &str = "turn path: 1 page(s)\n\
    clock row: | turn_path | b.pdf p1 turn | 12.00 ms | 10.00 .. 14.00 | inside |\n\
    clock row: | turn_path | b.pdf p1 step | 3.00 ms | 4.00 .. 6.00 | BELOW (holds nothing, ADR 7397) |\n\
    2 figures banded, 2 judged, 0 outside; 0 page(s) absent\n\
    clock rows printed: 2\n";

/// A walk that panicked behind its first clock row: what a device lost to another account's hold
/// leaves.
const TURN_HALFWAY: &str = "turn path: 1 page(s)\n\
    clock row: | turn_path | b.pdf p1 turn | 12.00 ms | 10.00 .. 14.00 | inside |\n\
    thread 'the_turn_path_stays_inside_its_bands' panicked at turn_path.rs:1\n";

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
    assert!(record.contains("Tree: `main` at `"), "{record}");
    assert!(
        record.contains("load at the start: 0.40 0.80 1.20"),
        "{record}"
    );
    assert!(
        record.contains("Walked on processors 0-15, planted."),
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

const WINDOW_UNJUDGED: &str = "window stages: load 40.00 before and 41.00 after, against 32, above the \
    ceiling, so printed and NOT JUDGED\n\
    clock row: | window_stages | window_ms | 80.00 ms | 60.00 .. 90.00 | not judged |\n\
    window stages: the run is NOT JUDGED \u{2014} load 40.00 before and 41.00 after, against 32\n";

/// **A walk that judged nothing beside walks that did is named, and the day is not green** (ADR
/// 9782): the verdict of three other walks says nothing about how long a window takes to open. The
/// same holds of a walk that exited green and printed no judged row.
#[test]
fn a_walk_that_judged_nothing_keeps_the_day_from_green_and_is_named() {
    let planted = Planted::new("partly");
    for (said, exit) in [(WINDOW_UNJUDGED, 3), ("test result: ok. 1 passed\n", 0)] {
        let (output, record) = planted.record_of(&[
            ("launch_path", LAUNCH_INSIDE, 0),
            ("turn_path", TURN_INSIDE, 0),
            ("window_stages", said, exit),
        ]);
        assert_eq!(output.status.code(), Some(3), "{}", text(&output));
        assert!(
            record.contains("**PARTLY JUDGED** — 3 clock row(s) judged, 0 outside"),
            "{record}"
        );
        assert!(
            record.contains("Left unjudged, so nothing is said of it today: window_stages."),
            "{record}"
        );
    }
    let (output, record) = planted.record_of(&[
        ("launch_path", LAUNCH_INSIDE, 0),
        ("window_stages", WINDOW_UNJUDGED, 3),
        ("turn_path", TURN_INSIDE, 101),
    ]);
    assert_eq!(output.status.code(), Some(1), "{}", text(&output));
    assert!(record.contains("**RED** — "), "{record}");
    assert!(
        record.contains("- `window_stages`: window stages: the run is NOT JUDGED"),
        "{record}"
    );
}

/// **The record's rows are the lines the harnesses print**: each prints its clock rows behind the
/// prefix the script reads, naming its own walk in the row's first cell.
#[test]
fn every_harness_prints_the_rows_the_record_reads() {
    let read = |path: &str| {
        std::fs::read_to_string(repository_root().join(path)).expect("the harness is in the tree")
    };
    assert!(
        read("crates/viewer-host/tests/toolkit_launch/launch_machine.rs")
            .contains("\"clock row: | {walk} | {figure} | "),
        "the windows' harnesses print no `clock row: ` line"
    );
    for (harness, walk) in [
        (
            "crates/viewer-host/tests/toolkit_launch/mod.rs",
            "toolkit_launch",
        ),
        ("crates/viewer-ui/tests/window_stages.rs", "window_stages"),
    ] {
        let source = read(harness);
        assert!(
            source.contains("clock_row(") && source.contains(&format!("\"{walk}\",")),
            "{harness} prints no row of {walk}"
        );
    }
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
    for harness in [
        "crates/viewer-host/tests/toolkit_launch/launch_machine.rs",
        "crates/viewer-ui/tests/launch_path.rs",
        "crates/render-raster/tests/turn_path.rs",
    ] {
        assert!(
            read(harness).contains("\"clock rows printed: {"),
            "{harness} does not say how many rows it printed, so a day it finished reads as halfway"
        );
    }
    let script = std::fs::read_to_string(repository_root().join("tools/daily-clocks.sh"))
        .expect("the script is in the tree");
    assert!(
        script.contains("sed -n 's/^clock row: //p'"),
        "the script reads another prefix"
    );
}
