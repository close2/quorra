//! `tools/bounded.sh` is the wrapper every corpus walk, census and build runs under, and the
//! memory ceiling it enforces is what keeps the machine up (`doc/environment.md`'s parallel-round
//! agreements, ADR 0798). Its `--self-test` exercises the half of it that a gate can see without
//! a corpus: the sampler that measures the tree, the ceiling's kill, the wrapper's own answer to
//! a sampler that stalls, and the task limit a fork loop meets.
//!
//! Not a conformance question, and it lives here for the reason `sandbox_gates.rs`,
//! `submodules.rs` and `workspaces.rs` do: this is the crate whose gates read the repository's
//! own files rather than a PDF, and `cargo test -p conformance` is the sequence's last line, so
//! a wrapper broken by an edit fails a round before that round walks anything under it.
//!
//! # What it guards
//!
//! A sampler that walks the process table with an inner loop over every process for every node of
//! the tree is quadratic — 6 s a sample over a tree of 8 000 processes — and one with no guard
//! against visiting a pid twice and no bound on how long the `ps` underneath it might take can hang
//! under exactly the memory pressure the ceiling exists to prevent (ADR 0807). **A bound that
//! is not being measured is a bound that is not there**, which is
//! `doc/traps/instruments-and-reports.md`'s
//! trap 18 read from the other side: there the limit destroyed the channel that reports it; here
//! the channel that measures the limit could stop, and nothing said so.
//!
//! The self-test's cases are the script's own (`tools/bounded.sh --self-test` prints one line
//! each): a synthetic table of a hundred thousand children sampled at a cost that grows with the
//! table and no faster (ADR 3277), a chain, a cycle and a duplicated row walked once each, a live tree that fans out, a child
//! over the ceiling stopped with exit 137, a sampler that never returns stopping the tree after
//! the stated number of missed samples, a fork loop of at most 128 children refused under a
//! task limit of 64, and the heavy-walk lock on a file of the case's own — a run queued behind a
//! holder logs its wait, one finds the lock free, one runs under its caller's own `flock` and
//! finishes rather than queueing behind it (ADR 1646) — and the lock kept by the wrapper rather
//! than handed to its command: a daemon the command leaves running does not keep it, `--held`
//! reads the marker inside a hold and not outside it, and a `--lock` run nested in a hold runs
//! under it (ADR 1674) — and the lock's two lanes: a small walk granted the second lane beside a
//! large one, a clock run planted behind two lane holders that waits for the first while a small
//! walk asked after it is granted the second, and a large walk asked after it, a long run asked after
//! it, and a small walk asked once it has the first, are granted nothing until it ends, and a
//! `--clock` outside a lock or inside a hold of one lane refused (ADRs 1684, 1869) — and a `--build` run inside the hold before its command, a failed one
//! ending the run unstarted (ADR 1710) — and a `--long` run pinned to the second lane: a second long
//! run queues behind the first with the first lane free while a small walk takes that lane at once,
//! `--long` refused outside a lock, beside `--clock`, above 6 GiB and inside a hold of the first lane,
//! and a clock run waiting behind a long run without stopping the first lane while a long run asked
//! after it waits for it (ADR 1756) — and walks granted in the order they asked: three small walks
//! take a freed second lane first-asked first, the last of them asked while the lane was free, and a
//! large walk's ask holds back no lane but the first — and a wait that ends before a grant on a line:
//! a walk and a clock run stopped with `TERM` while they queue each leave `lane=-` at once, and a walk
//! killed with `KILL` leaves a ticket that holds back nobody (ADR 1790) — and a suspend on the line
//! rather than inside its clocks: a run the machine slept through part of its queue and its hold says
//! `slept_queued=` and `slept=` before `cmd=`, and one it did not says nothing (ADR 1903) — and a
//! two-line pipe into the wrapper read by its command, both lines in order (ADR 2044). Every hand-off between a case's runs waits for the run to say
//! what it was asked, never for a hold of so many seconds, and the one cost it bounds is processor
//! time: a hold an idle machine always outlasted failed inside the merge's whole-workspace test run at
//! a load of 16 (ADR 1710). This test runs the script and repeats what it said.
//!
//! **No memory bound sees a process count**, and trap 116 is the incident: a tool that forked a
//! task per package and never waited took the agent's scope to 52 259 tasks, and the OOM daemon
//! killed every round. `RLIMIT_NPROC` is the bound that acts at the `fork` itself, it counts every
//! task of the user, and its figure is the agent's budget, written once in the wrapper (ADR 1612).
//! The second test holds every heavy script under `tools/` to that figure.
//!
//! **A lock nobody logged is a wait nobody can count.** `tools/bounded.sh --lock` writes one line
//! per hold of the heavy-walk lock into `$HEAVY_WALK_LOG` (`tools/places.sh`), and `tools/state.sh
//! gates-cost` reads the batch's queue off those lines; a tool that takes the lock with a bare
//! `flock` holds it on no line, which is how the merge's gates and the arms export each held it for
//! half an hour unrecorded (ADR 1662). The third test holds every script under `tools/` but the
//! wrapper, and the rule line `doc/environment.md` gives the rounds, to taking it through `--lock`.
//!
//! **A lane is granted on what a run declared**, never on what it turns out to peak at, so every
//! `--lock` a person or a script is told to run says its kind: `--tree` (6 GiB or less a small walk,
//! more a large one) or `--clock` (ADR 1684). The next two tests hold every tracked instruction to
//! that, and the merge's list of clock gates to the gates the merge runs.
//!
//! **And no state section walks unlocked** (ADR 1698). `tools/state.sh` is run by rounds as often
//! as by a person, and a walk it ran bare took no lane and wrote no line. One test holds every
//! walk it runs to its `walk` helper and a declared kind, and a gate the merge also runs to the
//! merge's own answer on whether its verdict is a time.
//!
//! **Nor builds what a walk spawns outside the walk's hold** (trap 109, ADR 1710). A worker built
//! before the lock is as old as the moment the walk stopped queueing, and siblings edit the tree
//! meanwhile. The last test holds `tools/state.sh` to no `cargo build` of its own — each walk takes
//! its builds with `--build`, inside its hold — and holds the worker each walk derives, and the
//! `pdfref-hayro` a walk whose test asks `Reference::Hayro` declares, to what the script prints.
//!
//! **Nor tells a person to, nor builds in the merge what no gate needs** (ADR 1718). An instruction
//! that opens a line with `cargo build … -p pdf-sandbox --bins` is trap 109's defect spelled for a
//! person to copy, and one test holds every tracked instruction to the walk's own `--build`; another
//! holds every build `tools/batch.sh`'s merge runs to a gate after it that spawns that program from
//! another package, and every gate that spawns one to a build ahead of it under its own profile.
//!
//! **And a run whose length is its own choice holds the second lane only** (ADR 1756). A campaign and
//! a seed census declared small took the second lane or else the first, so two of them held both and
//! a 25 s gate queued 4 289 s. One test holds every tracked campaign and census instruction to
//! `--long`, and another holds `tools/state.sh gates-cost` to listing each long hold with the runs
//! that queued behind it.
//!
//! **And a run that is not a walk is named where the lock's cost is read.** The rule line says
//! `cargo test -p conformance` and crate-scoped tests are not walks; one waited 1 820.8 s behind the
//! lock all the same (ADR 1706). The last test plants a log and holds `tools/state.sh gates-cost` to
//! naming those runs, with their queue, and to passing every shape a walk has. Another plants the line
//! a wait that ended before its grant leaves and holds the reader to listing and summing it (ADR 1790).
//!
//! **And a locked run's threads are the wrapper's** (ADR 1766). `--lock` gives a run four rayon
//! threads, so an instruction that writes `RAYON_NUM_THREADS=4` before it is a copy of a rule the
//! wrapper holds, which drifts the day the figure does. One test holds the wrapper to the four, and
//! another every tracked instruction to leaving the prefix off.

#![expect(
    clippy::expect_used,
    reason = "test code: a gate that cannot run `bash` over its own tools directory has not \
              found a defect, and reporting that as one would be worse than stopping"
)]

use std::path::Path;
use std::process::Command;

fn repository_root() -> &'static Path {
    // `CARGO_MANIFEST_DIR` is `<root>/tools/conformance`, so two levels up is the root. This
    // cannot fail for a crate that is in the workspace, which is the only way this test runs.
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("the manifest directory of a workspace member has two ancestors")
}

#[test]
fn the_bounded_wrappers_self_test_holds() {
    let script = repository_root().join("tools/bounded.sh");
    let output = Command::new("bash")
        .arg(&script)
        .arg("--self-test")
        .current_dir(repository_root())
        .output()
        .expect("bash runs tools/bounded.sh");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "tools/bounded.sh --self-test failed ({}):\n{stdout}\n{stderr}",
        output.status
    );
    assert!(
        stdout.contains("every case holds"),
        "tools/bounded.sh --self-test exited 0 without its closing line:\n{stdout}\n{stderr}"
    );
    // A case that could not run says so on standard error rather than passing quietly; a machine
    // without `python3` is the one such case, and CI has it, so here it is a failure to read.
    assert!(
        !stderr.contains("NOT RUN"),
        "a self-test case did not run:\n{stderr}"
    );
}

/// Every script under `tools/` that runs a build, a test, a walk or a display server holds itself to
/// the agent's task budget before anything runs: it reads the figure from `tools/bounded.sh
/// --task-budget`, the one place it is written, and sets `ulimit -u` to it (trap 116, ADR 1612). A
/// line that only prints a command — a comment, an `echo`, a `printf` — runs nothing.
#[test]
fn every_heavy_script_in_tools_runs_under_the_task_budget() {
    let heavy = [
        "cargo build",
        "cargo test",
        "cargo run",
        "cargo nextest",
        "cargo clippy",
        "fuzz run",
        "xvfb-run",
        "Xvfb ",
    ];
    let mut scripts: Vec<_> = std::fs::read_dir(repository_root().join("tools"))
        .expect("tools/ is in the tree")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "sh"))
        .collect();
    scripts.sort();
    let mut checked = 0_usize;
    let mut unbounded = Vec::new();
    for script in &scripts {
        let name = script
            .file_name()
            .map_or_default(|name| name.to_string_lossy().into_owned());
        if name == "bounded.sh" {
            continue;
        }
        let source = std::fs::read_to_string(script).expect("a script under tools/ reads");
        let runs_heavy = source.lines().map(str::trim_start).any(|code| {
            !(code.starts_with('#') || code.contains("echo ") || code.contains("printf "))
                && heavy.iter().any(|shape| code.contains(shape))
        });
        if !runs_heavy {
            continue;
        }
        checked = checked.saturating_add(1);
        let reads = source.lines().any(|line| {
            line.contains("task_budget=$(") && line.contains("bounded.sh\" --task-budget)")
        });
        let sets = source.contains("ulimit -u \"$task_budget\"");
        if !(reads && sets) {
            unbounded.push(name);
        }
    }
    println!("{checked} heavy script(s) under tools/ hold themselves to the task budget");
    assert!(
        checked >= 3,
        "{checked} heavy script(s): the shapes are measuring nothing"
    );
    assert!(
        unbounded.is_empty(),
        "these scripts under tools/ run builds, tests or walks without the agent's task budget \
         (`task_budget=$(\"<root>/tools/bounded.sh\" --task-budget)` and `ulimit -u \"$task_budget\"`): \
         {unbounded:?}"
    );
}

/// The lines of a shell script that take a lock with `flock` themselves rather than through
/// `tools/bounded.sh --lock`, as `(line number, line)`. A comment, and a line that only prints, take
/// nothing.
fn bare_locks(source: &str) -> Vec<(usize, String)> {
    source
        .lines()
        .enumerate()
        .filter(|(_, line)| {
            let code = line.trim_start();
            !(code.starts_with('#') || code.starts_with("echo ") || code.starts_with("printf "))
                && code
                    .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
                    .any(|word| word == "flock")
        })
        .map(|(index, line)| (index.saturating_add(1), line.trim().to_owned()))
        .collect()
}

/// Every lock a tool takes is taken by `tools/bounded.sh --lock`, so that its wait and its hold are
/// a line of the lock's log: no script under `tools/` but the wrapper runs `flock` itself, and the
/// rule line `doc/environment.md` opens with spells the lock as the wrapper's flag, never as
/// `flock` on the lock's path (ADR 1662).
/// Calibrated by planting (trap 13): the reader names a bare `flock` on a line of its own, behind
/// `exec`, and inside a command substitution, and passes a comment and the wrapper's own spelling.
#[test]
fn every_lock_a_tool_takes_is_taken_by_the_wrapper_that_logs_it() {
    let planted = "# flock ~/scratch/agent/heavy-walk.lock is the old spelling\n\
                   out=$(flock \"$HEAVY_WALK_LOCK\" sh -c true)\n\
                   tools/bounded.sh --lock --round 1 -- true\n\
                   exec {lock}>/srv/agent/heavy-walk.lock; flock \"$lock\"\n\
                   \x20   flock -n 9\n";
    let found: Vec<usize> = bare_locks(planted).iter().map(|(line, _)| *line).collect();
    assert_eq!(found, [2, 4, 5], "the reader is not the shape it states");

    let mut scripts: Vec<_> = std::fs::read_dir(repository_root().join("tools"))
        .expect("tools/ is in the tree")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "sh"))
        .filter(|path| path.file_name().is_some_and(|name| name != "bounded.sh"))
        .collect();
    scripts.sort();
    assert!(
        scripts.len() >= 3,
        "{} script(s) under tools/: the population is not the tree",
        scripts.len()
    );
    let mut bare = Vec::new();
    for script in &scripts {
        let source = std::fs::read_to_string(script).expect("a script under tools/ reads");
        for (line, text) in bare_locks(&source) {
            bare.push(format!("{}:{line}: {text}", script.display()));
        }
    }
    println!(
        "{} script(s) under tools/ read for a lock taken outside tools/bounded.sh --lock",
        scripts.len()
    );
    assert!(
        bare.is_empty(),
        "these lines take a lock outside `tools/bounded.sh --lock`, so their wait is on no line of \
         the lock's log:\n{}",
        bare.join("\n")
    );

    let environment = std::fs::read_to_string(repository_root().join("doc/environment.md"))
        .expect("doc/environment.md is in the tree");
    let rule = environment
        .lines()
        .skip_while(|line| !line.starts_with("- **One heavy walk on the machine at a time**"))
        .take_while(|line| !line.is_empty() && !line.starts_with("- **No `git stash`"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        rule.contains("tools/bounded.sh --lock --round <session>")
            && !rule.lines().any(spells_a_bare_lock),
        "doc/environment.md's rule line does not spell the lock as `tools/bounded.sh --lock \
         --round <session>`, or still runs a bare `flock`:\n{rule}"
    );
}

/// `tools/state.sh gates-cost` counts a lock line for the batch it belongs to even where the line
/// names no batch branch: a wrapper run from a detached export of HEAD writes `batch=HEAD`, and
/// such a line is placed by its round, which is where a round's queue would otherwise go uncounted
/// (ADR 1675). The planted log puts such a line inside a batch, one whose round
/// no batch holds, and that one last, so the last batch is found by its branch and not by the last
/// line. Calibrated by planting (trap 13): the previous reading, which took the last line's branch
/// and counted only lines naming it, printed `batch HEAD` and nothing of the batch.
#[test]
fn the_lock_cost_counts_a_line_that_names_no_batch_for_the_batch_its_round_is_in() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let scratch = std::env::temp_dir().join(format!("lock-cost-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&scratch).expect("a temporary directory");
    let log = scratch.join("heavy-walk.log");
    std::fs::write(
        &log,
        "2026-10-07T10:00:00 batch=batch-100-105 round=101 wait=1.0s hold=2.0s exit=0 peak=0.10GiB behind=- cmd=walk one\n\
         2026-10-07T10:01:00 batch=HEAD round=103 wait=30.0s hold=4.0s exit=0 cmd=walk two\n\
         2026-10-07T10:03:00 batch=batch-100-105 round=batch-100-105 wait=0.0s hold=5.0s exit=0 cmd=a gate\n\
         2026-10-07T10:04:00 batch=HEAD round=999 wait=7.0s hold=1.0s exit=0 cmd=walk three\n",
    )
    .expect("a planted lock log");
    let gates = scratch.join("batch-gates.log");
    std::fs::write(&gates, "").expect("an empty gate log");
    let output = Command::new("bash")
        .arg(repository_root().join("tools/state.sh"))
        .arg("gates-cost")
        .env("HEAVY_WALK_LOG", &log)
        .env("BATCH_GATES_LOG", &gates)
        .output()
        .expect("bash runs tools/state.sh");
    let _ = std::fs::remove_dir_all(&scratch);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let by_round = |round: &str| {
        stdout
            .lines()
            .find(|line| {
                line.trim_start().starts_with(&format!("round {round} ")) && line.contains("run(s)")
            })
            .map_or_default(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
    };
    assert!(
        stdout.contains("batch batch-100-105, by round:"),
        "the last batch was not found by its branch:\n{stdout}"
    );
    assert_eq!(
        by_round("103"),
        "round 103 1 run(s) queued 30.0s held 4.0s",
        "a line naming no batch was not counted for the batch its round is in:\n{stdout}"
    );
    assert_eq!(by_round("101"), "round 101 1 run(s) queued 1.0s held 2.0s");
    assert!(
        by_round("999").is_empty()
            && stdout.contains("[batch=HEAD, by its round]")
            && stdout.contains("1 of those line(s) name no batch branch and are counted by their round, 30.0s of queue")
            && stdout.contains("1 line(s) of the log name no batch branch and a round no batch on the log holds"),
        "a line counted by its round is not marked so, or one no batch holds was counted:\n{stdout}"
    );
}

/// `tools/state.sh gates-cost` sums the small walks' queue that passed while the second lane stood
/// free, the figure ADR 1869's side lane is to bring to a poll a walk (review 1513 section 1.1.1
/// measured the gate's cost as lane 2's idle time instead). The planted batch: a large walk holds the
/// first lane for 100 s and a small walk the second for 10 s; a small walk asked two seconds in
/// queues 8 s behind that holder, all of it with the lane held, so it adds nothing — the calibration,
/// since a reading that took a wait as free time adds its 8 s; a clock run asked at 5 s waits 95 s
/// and holds both lanes for 5 s; a small walk asked at 20 s waits 85 s, of which the clock run's
/// hold covers the last 5 s, so 80 s of it passed with the lane free — and a reading that left out
/// the clock run's `1+2` hold of the second lane says 85.
#[test]
fn the_lock_cost_sums_the_small_walks_queue_while_the_second_lane_stood_free() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let scratch = std::env::temp_dir().join(format!("lane2-free-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&scratch).expect("a temporary directory");
    let log = scratch.join("heavy-walk.log");
    let line = |at: &str, round: u32, wait: &str, hold: &str, kind: &str, lane: &str| {
        format!(
            "2026-10-12T10:{at} batch=batch-100-105 round={round} wait={wait}s hold={hold}s exit=0 \
             peak=0.10GiB behind=- kind={kind} lane={lane} cmd=walk {round}\n"
        )
    };
    let planted = [
        line("00:00", 101, "0.0", "100.0", "large", "1"),
        line("00:00", 102, "0.0", "10.0", "small", "2"),
        line("00:02", 103, "8.0", "5.0", "small", "2"),
        line("00:05", 104, "95.0", "5.0", "clock", "1+2"),
        line("00:20", 105, "85.0", "1.0", "small", "2"),
    ]
    .concat();
    std::fs::write(&log, planted).expect("a planted lock log");
    let gates = scratch.join("batch-gates.log");
    std::fs::write(&gates, "").expect("an empty gate log");
    let output = Command::new("bash")
        .arg(repository_root().join("tools/state.sh"))
        .arg("gates-cost")
        .env("HEAVY_WALK_LOG", &log)
        .env("BATCH_GATES_LOG", &gates)
        .output()
        .expect("bash runs tools/state.sh");
    let _ = std::fs::remove_dir_all(&scratch);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(
            "2 small walk(s) of batch batch-100-105 queued; 80.0s of their queue passed while the \
             second lane stood free, the longest 80.0s"
        ),
        "the small walks' queue while the second lane stood free is not the planted 80 s:\n{stdout}"
    );
}

/// `tools/state.sh gates-cost` takes a suspend off the line it was inside (trap 164, ADR 1903).
/// Trap 164's two lines: a build that read `hold=10178s` for 350 s of cargo, and a clock run that
/// queued 11 120 s behind a machine that slept about 9 800 s of it. Planted with the wrapper's
/// `slept=` and `slept_queued=`, the rounds' sums are 350 s held and 1 320 s queued, and the batch's
/// one line says how much was taken off. A third line with neither is summed as written — the calibration,
/// since a reading that subtracted something from every line would move it.
#[test]
fn the_lock_cost_takes_a_suspend_off_the_line_it_was_inside() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let scratch = std::env::temp_dir().join(format!("slept-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&scratch).expect("a temporary directory");
    let log = scratch.join("heavy-walk.log");
    let planted = "2026-10-12T10:00:00 batch=batch-100-105 round=101 wait=1.0s hold=10178.0s exit=0 \
                   peak=0.10GiB behind=- kind=large lane=1 slept=9828.0s cmd=walk 101\n\
                   2026-10-12T10:01:00 batch=batch-100-105 round=102 wait=11120.0s hold=60.0s exit=0 \
                   peak=0.10GiB behind=- kind=clock lane=1+2 slept_queued=9800.0s cmd=walk 102\n\
                   2026-10-12T10:03:00 batch=batch-100-105 round=103 wait=2.0s hold=5.0s exit=0 \
                   peak=0.10GiB behind=- kind=small lane=2 cmd=walk 103\n";
    std::fs::write(&log, planted).expect("a planted lock log");
    let gates = scratch.join("batch-gates.log");
    std::fs::write(&gates, "").expect("an empty gate log");
    let output = Command::new("bash")
        .arg(repository_root().join("tools/state.sh"))
        .arg("gates-cost")
        .env("HEAVY_WALK_LOG", &log)
        .env("BATCH_GATES_LOG", &gates)
        .output()
        .expect("bash runs tools/state.sh");
    let _ = std::fs::remove_dir_all(&scratch);
    let stdout = String::from_utf8_lossy(&output.stdout);
    for expected in [
        "round 101     1 run(s)  queued      1.0s  held    350.0s",
        "round 102     1 run(s)  queued   1320.0s  held     60.0s",
        "round 103     1 run(s)  queued      2.0s  held      5.0s",
        "2 of those line(s) say the machine was suspended inside them, 19628.0s taken off their \
         waits and holds (trap 164)",
    ] {
        assert!(
            stdout.contains(expected),
            "the lock cost does not say `{expected}`:\n{stdout}"
        );
    }
}

/// Whether `line` tells a person to take the heavy-walk lock with `flock` on the lock's path, as
/// `flock ~/scratch/agent/heavy-walk.lock <command>` or `flock "$HEAVY_WALK_LOCK" <command>` —
/// options between the two allowed, the path spelled as a file or as `tools/places.sh`'s name for
/// it (ADR 2656) — rather than through `tools/bounded.sh --lock`.
fn spells_a_bare_lock(line: &str) -> bool {
    let words: Vec<&str> = line.split_whitespace().collect();
    words.iter().enumerate().any(|(at, word)| {
        let bare = word
            .rsplit(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '/' | '.')))
            .next()
            .unwrap_or_default();
        (bare == "flock" || bare.ends_with("/flock"))
            && words
                .iter()
                .skip(at.saturating_add(1))
                .find(|next| !next.starts_with('-'))
                .is_some_and(|path| {
                    let path = path
                        .trim_matches(|c: char| matches!(c, '`' | '"' | '\'' | ')' | ';' | ','));
                    path.ends_with("heavy-walk.lock")
                        || path == "$HEAVY_WALK_LOCK"
                        || path == "${HEAVY_WALK_LOCK}"
                })
    })
}

/// The files that still tell a person to take the lock with a bare `flock`, each another round's to
/// re-spell: a ratchet, so a file leaves this list the day it is re-spelled and none joins it.
const HELD_BARE_LOCK_INSTRUCTIONS: [&str; 0] = [];

/// Every instruction a person reads spells the lock as the wrapper does, not only the scripts and
/// the rule line above: a census's doc comment, `fuzz/seeds.sh`'s header and `doc/verify.md` told a
/// person to run a walk under a bare `flock`, whose wait is on no line of the lock's log and whose
/// descriptor any daemon the walk starts keeps (ADR 1662 section 3, ADR 1674). The population is
/// every tracked text file but the records — `doc/adr/`, `doc/history/` and `doc/reviews/` keep the
/// spelling of their day — and this file, which plants the shape. Calibrated by planting (trap 13):
/// the reader names the bare spelling in a code span, behind `RAYON_NUM_THREADS=4`, with `-n`, and
/// inside `$(…)`, and passes the wrapper's spelling and a `flock` on another file.
#[test]
fn every_instruction_a_person_reads_spells_the_lock_as_the_wrapper() {
    for planted in [
        "run it behind the lock, `flock ~/scratch/agent/heavy-walk.lock fuzz/seeds.sh`.",
        "//! RAYON_NUM_THREADS=4 flock /srv/agent/heavy-walk.lock tools/bounded.sh --data 12 -- \\",
        "flock -n \"$HEAVY_WALK_LOCK\" true",
        "out=$(flock \"${HEAVY_WALK_LOCK}\" true)",
    ] {
        assert!(spells_a_bare_lock(planted), "the reader passed {planted:?}");
    }
    for clean in [
        "tools/bounded.sh --lock --round <session> --tree 12 -- fuzz/seeds.sh",
        "timeout 20 flock \"$scratch/lock\" env HEAVY_WALK_LOCK=\"$scratch/lock\"",
        "a bare `flock`, which is on no line",
    ] {
        assert!(!spells_a_bare_lock(clean), "the reader named {clean:?}");
    }

    let listed = Command::new("git")
        .arg("-C")
        .arg(repository_root())
        .args(["ls-files", "-z"])
        .output()
        .expect("git lists the tree");
    assert!(listed.status.success(), "git ls-files failed");
    let records = ["doc/adr/", "doc/history/", "doc/reviews/"];
    let text = ["rs", "md", "sh", "py", "toml", "txt", "yml", "yaml"];
    let mut read = 0_usize;
    let mut bare = Vec::new();
    let mut spelled: Vec<String> = Vec::new();
    for path in String::from_utf8_lossy(&listed.stdout).split('\0') {
        let is_text = Path::new(path)
            .extension()
            .is_some_and(|extension| text.iter().any(|kind| extension == *kind));
        if !is_text
            || records.iter().any(|record| path.starts_with(record))
            || path == "tools/conformance/tests/bounded.rs"
        {
            continue;
        }
        let Ok(source) = std::fs::read_to_string(repository_root().join(path)) else {
            continue;
        };
        read = read.saturating_add(1);
        let lines: Vec<usize> = source
            .lines()
            .enumerate()
            .filter(|(_, line)| spells_a_bare_lock(line))
            .map(|(index, _)| index.saturating_add(1))
            .collect();
        if lines.is_empty() {
            continue;
        }
        spelled.push(path.to_owned());
        if !HELD_BARE_LOCK_INSTRUCTIONS.contains(&path) {
            bare.push(format!("{path}:{lines:?}"));
        }
    }
    println!(
        "{read} tracked text file(s) read for a bare `flock` on the lock; {} held, {} owed",
        spelled.len().saturating_sub(bare.len()),
        bare.len()
    );
    assert!(
        read >= 1000,
        "{read} file(s) read: the population is not the tree"
    );
    assert!(
        bare.is_empty(),
        "these lines tell a person to take the heavy-walk lock with a bare `flock`; spell it \
         `tools/bounded.sh --lock --round <session> … --`:\n{}",
        bare.join("\n")
    );
    let fixed: Vec<&str> = HELD_BARE_LOCK_INSTRUCTIONS
        .iter()
        .copied()
        .filter(|held| !spelled.iter().any(|path| path == held))
        .collect();
    assert!(
        fixed.is_empty(),
        "these files no longer spell a bare `flock`, so they leave the held list: {fixed:?}"
    );
}

/// The `--lock` invocations in `source` that declare no kind — none of `--tree`, `--clock` and
/// `--long` — as
/// `(line number, invocation)`. A command continued with `\` is read as one line, and the line it
/// starts on is the one named. Only the wrapper's path followed by the flag is an invocation, so
/// prose that names the flag on its own is not one.
fn undeclared_locks(source: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let lines: Vec<&str> = source.lines().collect();
    let mut at = 0;
    while let Some(first) = lines.get(at) {
        let start = at;
        let mut joined = (*first).to_owned();
        while joined.trim_end().ends_with('\\') {
            at = at.saturating_add(1);
            let Some(next) = lines.get(at) else { break };
            joined.push(' ');
            joined.push_str(next);
        }
        at = at.saturating_add(1);
        let words: Vec<&str> = joined.split_whitespace().collect();
        let invokes = words.windows(2).any(|pair| {
            pair.first().is_some_and(|word| {
                word.trim_matches(|c: char| matches!(c, '`' | '"' | '\'' | '(' | '$'))
                    .ends_with("bounded.sh")
            }) && pair.get(1).is_some_and(|word| *word == "--lock")
        });
        if invokes
            && !(joined.contains("--tree ")
                || joined.contains("--clock")
                || joined.contains("--long"))
        {
            found.push((start.saturating_add(1), joined.trim().to_owned()));
        }
    }
    found
}

/// The files that still tell a person to run `--lock` with no kind, each another round's to
/// declare: a ratchet, so a file leaves this list the day it says `--tree`, `--clock` or `--long`.
const HELD_UNDECLARED_LOCKS: [&str; 0] = [];

/// Every `--lock` a tool runs or a document tells a person to run declares its kind, so the lane it
/// is granted is a decision written down rather than the wrapper's default (ADR 1684). The
/// population is every tracked text file but the records and this file, as the bare-`flock` test's
/// is. Calibrated by planting (trap 13): the reader names an undeclared invocation in a code span,
/// behind a quoted path, and across a continuation, and passes `--tree 6`, `--clock` on the
/// continued line, `--long`, and prose that names the flag.
#[test]
fn every_lock_a_caller_takes_declares_its_kind() {
    let planted = "run it as `tools/bounded.sh --lock --round <session> -- walk`.\n\
                   \"$wt/tools/bounded.sh\" --lock --round arms -- \\\n\
                   \x20   tools/batch.sh arms-held\n\
                   tools/bounded.sh --lock --round 1 --tree 6 -- walk\n\
                   tools/bounded.sh --lock --round 1 \\\n\
                   \x20   --clock -- gate\n\
                   tools/bounded.sh --lock --long --round 1 -- campaign\n\
                   the wrapper's `--lock` takes the lock\n";
    let found: Vec<usize> = undeclared_locks(planted)
        .iter()
        .map(|(line, _)| *line)
        .collect();
    assert_eq!(found, [1, 2], "the reader is not the shape it states");

    let listed = Command::new("git")
        .arg("-C")
        .arg(repository_root())
        .args(["ls-files", "-z"])
        .output()
        .expect("git lists the tree");
    assert!(listed.status.success(), "git ls-files failed");
    let records = ["doc/adr/", "doc/history/", "doc/reviews/"];
    let text = ["rs", "md", "sh", "py", "toml", "txt", "yml", "yaml"];
    let mut read = 0_usize;
    let mut invoking = 0_usize;
    let mut owed = Vec::new();
    let mut undeclared: Vec<String> = Vec::new();
    for path in String::from_utf8_lossy(&listed.stdout).split('\0') {
        let is_text = Path::new(path)
            .extension()
            .is_some_and(|extension| text.iter().any(|kind| extension == *kind));
        if !is_text
            || records.iter().any(|record| path.starts_with(record))
            || path == "tools/conformance/tests/bounded.rs"
            || path == "tools/bounded.sh"
        {
            continue;
        }
        let Ok(source) = std::fs::read_to_string(repository_root().join(path)) else {
            continue;
        };
        read = read.saturating_add(1);
        if source.contains("bounded.sh\" --lock") || source.contains("bounded.sh --lock") {
            invoking = invoking.saturating_add(1);
        }
        let lines: Vec<usize> = undeclared_locks(&source)
            .iter()
            .map(|(line, _)| *line)
            .collect();
        if lines.is_empty() {
            continue;
        }
        undeclared.push(path.to_owned());
        if !HELD_UNDECLARED_LOCKS.contains(&path) {
            owed.push(format!("{path}:{lines:?}"));
        }
    }
    println!(
        "{read} tracked text file(s) read, {invoking} of them run or name `--lock`; {} held, {} owed",
        undeclared.len().saturating_sub(owed.len()),
        owed.len()
    );
    assert!(
        read >= 1000 && invoking >= 5,
        "{read} file(s) read, {invoking} naming `--lock`: the population is not the tree"
    );
    assert!(
        owed.is_empty(),
        "these `--lock` runs declare no kind; give each `--tree <GiB>` (6 or less for a small walk), \
         `--clock` or `--long` (ADRs 1684, 1756):\n{}",
        owed.join("\n")
    );
    let fixed: Vec<&str> = HELD_UNDECLARED_LOCKS
        .iter()
        .copied()
        .filter(|held| !undeclared.iter().any(|path| path == held))
        .collect();
    assert!(
        fixed.is_empty(),
        "these files now declare every `--lock`'s kind, so they leave the held list: {fixed:?}"
    );
}

/// The names `tools/batch.sh`'s `gates()` runs, with its `for t in …` loops expanded, whether the
/// loop's `run` is on the `for` line or the next.
fn merge_gate_names(source: &str) -> Vec<String> {
    merge_gates(source)
        .into_iter()
        .map(|(name, _)| name)
        .collect()
}

/// Every gate `tools/batch.sh`'s `gates()` runs, as its name and its command line — a command
/// continued with `\` joined into one, and a loop's `$t` replaced by each of the loop's words in
/// both.
fn merge_gates(source: &str) -> Vec<(String, String)> {
    let mut gates = Vec::new();
    let mut inside = false;
    let mut looped: Vec<String> = Vec::new();
    for (_, line) in joined_lines(source) {
        let line = line.as_str();
        if line.starts_with("gates() {") {
            inside = true;
            continue;
        }
        if inside && line.starts_with('}') {
            break;
        }
        if !inside {
            continue;
        }
        let mut call = line.trim_start();
        if let Some(rest) = call.strip_prefix("for t in ")
            && let Some((list, after)) = rest.split_once(';')
        {
            looped = list.split_whitespace().map(str::to_owned).collect();
            call = after
                .trim_start()
                .strip_prefix("do")
                .unwrap_or(after)
                .trim_start();
        }
        if let Some(name) = call
            .strip_prefix("run ")
            .and_then(|rest| rest.split_whitespace().next())
            .map(|name| name.trim_matches('"'))
        {
            if name.contains("$t") {
                gates.extend(
                    looped
                        .iter()
                        .map(|each| (name.replace("$t", each), call.replace("$t", each))),
                );
            } else {
                gates.push((name.to_owned(), call.to_owned()));
            }
        }
        if call.contains("done") {
            looped.clear();
        }
    }
    gates
}

/// The lines of a shell script with every command continued by `\` joined into the line it starts
/// on, so that a reader of words sees one command per line, each with the number of that first line.
fn joined_lines(source: &str) -> Vec<(usize, String)> {
    let mut joined: Vec<(usize, String)> = Vec::new();
    let mut continuing = false;
    for (index, line) in source.lines().enumerate() {
        match joined.last_mut() {
            Some((_, last)) if continuing => {
                last.push(' ');
                last.push_str(line.trim_start());
            }
            _ => joined.push((index.saturating_add(1), line.to_owned())),
        }
        continuing = line.trim_end().ends_with('\\');
        if continuing && let Some((_, last)) = joined.last_mut() {
            let kept = last.trim_end().trim_end_matches('\\').len();
            last.truncate(kept);
        }
    }
    joined
}

/// The merge's clock gates — the ones `tools/batch.sh` runs `--clock`, alone on both lanes — are
/// gates the merge runs: a name in `clock_gates` that no gate carries would leave the gate it meant
/// to name on one lane beside a walk, and say nothing (trap 25). And the list holds `t2-turn_path`,
/// whose bands are clocks by construction (ADR 1513). Calibrated by planting (trap 13): the reader
/// expands a loop and reads a quoted name.
#[test]
fn every_clock_gate_the_merge_names_is_a_gate_it_runs() {
    let planted = "gates() {\n    run build cargo build\n    for t in a b; do\n        \
                   run \"t3-$t\" cargo test; done\n    for t in c d; do run \"t2-$t\" cargo test; done\n\
                   \x20   run last cargo test\n}\nrun outside\n";
    assert_eq!(
        merge_gate_names(planted),
        ["build", "t3-a", "t3-b", "t2-c", "t2-d", "last"],
        "the reader is not the shape it states"
    );
    let source = std::fs::read_to_string(repository_root().join("tools/batch.sh"))
        .expect("tools/batch.sh is in the tree");
    let names = merge_gate_names(&source);
    assert!(
        names.len() > 20,
        "{} gate name(s) read from tools/batch.sh: the population is not the merge's",
        names.len()
    );
    let clocks: Vec<&str> = source
        .lines()
        .find_map(|line| line.strip_prefix("clock_gates=\""))
        .and_then(|rest| rest.strip_suffix('"'))
        .map_or_default(|list| list.split_whitespace().collect());
    assert!(
        clocks.contains(&"t2-turn_path"),
        "tools/batch.sh's clock_gates does not hold t2-turn_path: {clocks:?}"
    );
    let strangers: Vec<&&str> = clocks
        .iter()
        .filter(|clock| !names.iter().any(|name| name == *clock))
        .collect();
    assert!(
        strangers.is_empty(),
        "tools/batch.sh's clock_gates names gates the merge does not run: {strangers:?}"
    );
}

/// One walk a shell script runs: the line it starts on, the kind its `walk` declares, and the gate
/// it is where the line states one literally.
#[derive(Debug, PartialEq, Eq)]
struct Walk {
    /// The number of the line the command starts on.
    line: usize,
    /// The word after `walk`, or `None` where the command runs no `walk`.
    kind: Option<String>,
    /// `<package> --test <target>` or `<package> --example <name>`, where both are literal.
    gate: Option<String>,
    /// The command's words, continued lines joined.
    text: String,
}

/// The `<package> --test <target>` or `<package> --example <name>` a command's words state, where
/// both are literal rather than a shell variable.
fn gate_of(words: &[&str]) -> Option<String> {
    let after = |flag: &str| {
        words
            .windows(2)
            .find(|pair| pair.first() == Some(&flag))
            .and_then(|pair| pair.get(1))
            .map(|word| word.trim_matches('"'))
            .filter(|word| !word.contains('$'))
    };
    let package = after("-p")?;
    ["--test", "--example"]
        .iter()
        .find_map(|flag| after(flag).map(|name| format!("{package} {flag} {name}")))
}

/// The words of a shell command line up to its comment.
///
/// The shell's own rule: a word that begins with `#` begins a comment, and no word after it is an
/// argument. A gate line's trailing comment says in words what the gate needs and may name a flag
/// as it does, so a flag read off the whole line can be the comment's rather than the command's
/// (ADR 1744).
fn command_words(line: &str) -> impl Iterator<Item = &str> {
    line.split_whitespace()
        .take_while(|word| !word.starts_with('#'))
}

/// Every walk in a shell script: a command, continued lines joined, whose `cargo test`, `cargo
/// nextest run` or `cargo run` builds under `--profile gates` or `--release` (or a profile held in a
/// variable), or runs over the whole `--workspace`. Every other `cargo` a state section runs is a
/// `conformance` count or a dev-profile lookup that holds no corpus, and a `cargo build` is a build.
/// A comment is not a command.
fn state_walks(source: &str) -> Vec<Walk> {
    let mut walks = Vec::new();
    for (line, text) in joined_lines(source) {
        if text.trim_start().starts_with('#') {
            continue;
        }
        let words: Vec<&str> = command_words(&text).collect();
        let runs_cargo = words.windows(2).any(|pair| {
            pair.first()
                .is_some_and(|word| word.trim_matches('"').ends_with("cargo"))
                && pair
                    .get(1)
                    .is_some_and(|verb| matches!(*verb, "test" | "nextest" | "run"))
        });
        let profile = words.windows(2).any(|pair| pair == ["--profile", "gates"])
            || words
                .iter()
                .any(|word| matches!(*word, "--release" | "--workspace" | "$profile"));
        if !(runs_cargo && profile) {
            continue;
        }
        let at = words.iter().position(|word| *word == "walk");
        let kind = at
            .and_then(|at| words.get(at.saturating_add(1)))
            .map(|kind| (*kind).to_owned());
        // The gate is the command's, after the walk's own `--`: a `--build` before it names a
        // package of its own (`-p hayro-compare`), and that is a build rather than the gate.
        let command = at
            .and_then(|at| {
                words
                    .iter()
                    .skip(at)
                    .position(|word| *word == "--")
                    .map(|end| at.saturating_add(end).saturating_add(1))
            })
            .and_then(|start| words.get(start..))
            .unwrap_or(&words);
        walks.push(Walk {
            line,
            kind,
            gate: gate_of(command),
            text: text.clone(),
        });
    }
    walks
}

/// A walk line's trailing comment says in words what the walk needs, and may name a flag while it
/// does; the gate and the profile read are the command's own. Calibrated by planting (trap 13): the
/// first comment names a target the command does not run, the second a profile it does not build.
#[test]
fn a_flag_a_trailing_comment_names_is_not_the_walk_s_own() {
    let planted = "section_a() {\n    run \"a\" 'x' walk small -- cargo run --release -p e --bin x \
                   # not --test clocked\n    \
                   run \"b\" 'x' cargo test -p conformance --test f # a --release walk would lock\n}\n";
    let walks = state_walks(planted);
    assert_eq!(
        walks
            .iter()
            .map(|walk| (walk.line, walk.gate.clone()))
            .collect::<Vec<_>>(),
        [(2, None)],
        "{walks:?}"
    );
}

/// The kind a state section's walk owes beside the merge's own line for the same gate: `clock` where
/// `tools/batch.sh` runs the gate as a clock run, and anything but `clock` where it runs it as a walk.
fn merge_clocks(batch: &str) -> Vec<(String, bool)> {
    let clocks: Vec<&str> = batch
        .lines()
        .find_map(|line| line.strip_prefix("clock_gates=\""))
        .and_then(|rest| rest.strip_suffix('"'))
        .map_or_default(|list| list.split_whitespace().collect());
    merge_gates(batch)
        .into_iter()
        .filter_map(|(name, call)| {
            let words: Vec<&str> = call.split_whitespace().collect();
            gate_of(&words).map(|gate| (gate, clocks.contains(&name.as_str())))
        })
        .collect()
}

/// The findings for one script against the merge's gates: a walk with no `walk`, a kind that is not
/// one of the four, and a gate the merge runs as a clock run declared as a walk here, or the other
/// way round.
fn walk_findings(script: &str, merge: &[(String, bool)]) -> Vec<String> {
    let mut found = Vec::new();
    for walk in state_walks(script) {
        let Walk {
            line, kind, gate, ..
        } = &walk;
        let named = gate.as_deref().unwrap_or("a command with no literal gate");
        let Some(kind) = kind else {
            found.push(format!("line {line}: {named} walks unlocked"));
            continue;
        };
        if !matches!(kind.as_str(), "small" | "large" | "clock" | "long") {
            found.push(format!("line {line}: {named} declares `{kind}`"));
            continue;
        }
        let merge_clock = gate
            .as_ref()
            .and_then(|gate| merge.iter().find(|(merged, _)| merged == gate))
            .map(|(_, clock)| *clock);
        if let Some(clock) = merge_clock
            && clock != (kind == "clock")
        {
            let merge_kind = if clock { "a clock run" } else { "a walk" };
            found.push(format!(
                "line {line}: {named} is `{kind}` here and {merge_kind} in the merge"
            ));
        }
    }
    found
}

/// **No `tools/state.sh` section walks unlocked** (ADR 1698). Every walk it runs goes through its
/// `walk` helper, which takes the heavy-walk lock in the lane the declared kind takes (ADR 1684), and
/// a gate the merge also runs is a `clock` walk here exactly where `tools/batch.sh`'s `clock_gates`
/// makes it a clock run there — a gate whose verdict is a time is one whoever runs it. Calibrated by
/// planting (trap 13): the reader names a walk run bare across a continuation, a kind no lane
/// knows, and a merge clock gate declared `large`, and passes a declared walk, a walk whose gate is
/// a variable, a `conformance` count and a comment.
#[test]
fn every_walk_a_state_section_runs_is_locked_in_its_declared_lane() {
    let merge_planted = "gates() {\n    run t2-clocked cargo test --release -p e --test clocked -- --ignored\n    \
                         for t in d; do\n        run \"t2-$t\" cargo test --profile gates -p c --test \"$t\" -- --ignored; done\n}\n\
                         clock_gates=\"t2-clocked\"\n";
    let merge = merge_clocks(merge_planted);
    assert_eq!(
        merge,
        [
            ("e --test clocked".to_owned(), true),
            ("c --test d".to_owned(), false)
        ],
        "the merge's reader is not the shape it states"
    );
    let planted = "section_a() {\n    run \"a\" 'x' \\\n        cargo test --profile gates -p a --test b -- --ignored\n    \
                   run \"c\" 'x' walk small -- cargo test --profile gates -p c --test d -- --ignored\n    \
                   run \"e\" 'x' walk large -- cargo test --release -p e --test clocked -- --ignored\n    \
                   run \"f\" 'x' cargo test -p conformance --test f -- --nocapture\n    \
                   # cargo test --profile gates -p g --test h\n    \
                   run \"g\" 'x' walk tiny -- cargo nextest run --workspace\n    \
                   run \"h\" 'x' walk clock -- \"$cargo\" test $profile -p \"$package\" --test \"$target\"\n    \
                   run \"i\" 'x' walk large --build '--profile gates -p other --bin x' -- \\\n        \
                   cargo test --release -p e --test clocked -- --ignored\n}\n";
    assert_eq!(
        walk_findings(planted, &merge),
        [
            "line 2: a --test b walks unlocked",
            "line 5: e --test clocked is `large` here and a clock run in the merge",
            "line 8: a command with no literal gate declares `tiny`",
            "line 10: e --test clocked is `large` here and a clock run in the merge",
        ],
        "the reader is not the shape it states"
    );

    let read = |path: &str| {
        std::fs::read_to_string(repository_root().join(path))
            .unwrap_or_else(|why| panic!("{path} is this gate's population: {why}"))
    };
    let merge = merge_clocks(&read("tools/batch.sh"));
    let script = read("tools/state.sh");
    let walks = state_walks(&script);
    let count = |kind: &str| {
        walks
            .iter()
            .filter(|walk| walk.kind.as_deref() == Some(kind))
            .count()
    };
    let shared = walks
        .iter()
        .filter(|walk| {
            walk.gate
                .as_ref()
                .is_some_and(|gate| merge.iter().any(|(merged, _)| merged == gate))
        })
        .count();
    println!(
        "tools/state.sh runs {} walk(s): {} small, {} large, {} clock; {shared} of them gates the \
         merge's {} also run",
        walks.len(),
        count("small"),
        count("large"),
        count("clock"),
        merge.len()
    );
    assert!(
        walks.len() > 30 && merge.len() > 20 && shared > 20,
        "{} walk(s) in tools/state.sh, {} gate(s) in the merge, {shared} shared: the population is \
         not the scripts'",
        walks.len(),
        merge.len()
    );
    let found = walk_findings(&script, &merge);
    assert!(
        found.is_empty(),
        "tools/state.sh walks outside its `walk` helper, or in a lane the merge does not; run each \
         as `walk small|large|clock|long -- <command>` (ADR 1698):\n{}",
        found.join("\n")
    );
}

/// The lines of a shell script that run `cargo build` themselves, as `(line number, line)`, continued
/// lines joined; a comment, and a line that only prints, build nothing.
fn builds_of_its_own(source: &str) -> Vec<(usize, String)> {
    joined_lines(source)
        .into_iter()
        .filter(|(_, text)| {
            let code = text.trim_start();
            let words: Vec<&str> = code.split_whitespace().collect();
            !(code.starts_with('#') || code.starts_with("echo ") || code.starts_with("printf "))
                && words.windows(2).any(|pair| {
                    pair.first().is_some_and(|word| {
                        word.trim_start_matches(['$', '(', '"', '\''])
                            .trim_end_matches('"')
                            .ends_with("cargo")
                    }) && pair.get(1) == Some(&"build")
                })
        })
        .map(|(line, text)| (line, text.trim().to_owned()))
        .collect()
}

/// The test file a `<package> --test <target>` gate runs, in whichever of the tree's crate roots holds
/// it.
fn test_source(gate: &str) -> Option<String> {
    let mut words = gate.split_whitespace();
    let (package, flag, target) = (words.next()?, words.next()?, words.next()?);
    (flag == "--test")
        .then(|| {
            ["crates", "raster/crates", "tools"]
                .iter()
                .find_map(|root| {
                    std::fs::read_to_string(
                        repository_root().join(format!("{root}/{package}/tests/{target}.rs")),
                    )
                    .ok()
                })
        })
        .flatten()
}

/// The walks whose test asks `Reference::Hayro` and whose command builds no `pdfref-hayro`: that
/// reading is another package's binary, and a walk without it votes with three references and says
/// nothing (trap 10, ADR 0222). `source_of` reads a gate's test file.
fn hayro_findings(
    script: &str,
    source_of: impl Fn(&str) -> Option<String>,
) -> (Vec<String>, usize) {
    let mut found = Vec::new();
    let mut asking = 0_usize;
    for walk in state_walks(script) {
        let Some(gate) = walk.gate.as_deref() else {
            continue;
        };
        if !source_of(gate).is_some_and(|source| source.contains("Reference::Hayro")) {
            continue;
        }
        asking = asking.saturating_add(1);
        if !walk.text.contains("--bin pdfref-hayro") {
            found.push(format!(
                "line {}: {gate} asks Reference::Hayro and builds no pdfref-hayro",
                walk.line
            ));
        }
    }
    (found, asking)
}

/// **What a walk spawns is built inside the walk's hold** (trap 109, ADR 1710). A worker
/// `tools/state.sh` built before the lock is as old as the moment its walk stopped queueing, and five
/// siblings edit the tree meanwhile, so the script runs no `cargo build` of its own: `walk` hands
/// `tools/bounded.sh` a `--build` for the sandbox worker of the command's profile, which the wrapper
/// runs inside the hold before the command, and a walk that spawns another package's program declares
/// it. This test names a build outside a walk; the two after it hold the worker the script derives,
/// and a walk whose test asks `Reference::Hayro`. Calibrated by planting (trap 13): the reader names
/// a build on a line of its own, inside a command substitution and through a variable across a
/// continuation, and passes a comment, a printed command and a walk's `--build`.
#[test]
fn no_state_section_builds_outside_the_hold_of_the_walk_that_needs_it() {
    let planted = "section_a() {\n    cargo build --profile gates -p pdf-sandbox --bins >/dev/null 2>&1 || status=1\n    \
                   out=$(cargo build -p x 2>&1)\n    \"$cargo\" build \\\n        --release -p y\n    \
                   # cargo build -p z\n    printf 'cargo build -p w\\n'\n    \
                   run \"a\" 'x' walk small --build '-p v --bins' -- cargo test --profile gates -p a --test b\n}\n";
    let found: Vec<usize> = builds_of_its_own(planted)
        .iter()
        .map(|(line, _)| *line)
        .collect();
    assert_eq!(
        found,
        [2, 3, 4],
        "the build reader is not the shape it states"
    );

    let script = std::fs::read_to_string(repository_root().join("tools/state.sh"))
        .expect("tools/state.sh is in the tree");
    let builds: Vec<String> = builds_of_its_own(&script)
        .iter()
        .map(|(line, text)| format!("line {line}: {text}"))
        .collect();
    assert!(
        builds.is_empty(),
        "tools/state.sh builds outside the hold of the walk that spawns what it builds; give the walk \
         `--build '<cargo build arguments>'` (trap 109, ADR 1710):\n{}",
        builds.join("\n")
    );
}

/// The sandbox worker each walk takes is the one the script derives from the command's own words: the
/// command's profile, nothing for a whole-`--workspace` command, which builds every package's binaries,
/// and nothing for a command that is not cargo's. Asked of the script itself, `--walk-worker`, so the
/// derivation that runs is the one held (ADR 1710).
#[test]
fn a_walk_builds_the_sandbox_worker_of_its_own_profile() {
    let worker = |command: &[&str]| {
        let output = Command::new("bash")
            .arg(repository_root().join("tools/state.sh"))
            .arg("--walk-worker")
            .args(command)
            .output()
            .expect("bash runs tools/state.sh");
        assert!(
            output.status.success(),
            "tools/state.sh --walk-worker {command:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    };
    for (command, wanted) in [
        (
            &[
                "cargo",
                "test",
                "--profile",
                "gates",
                "-p",
                "a",
                "--test",
                "b",
                "--",
                "--ignored",
            ][..],
            "--profile gates -p pdf-sandbox --bins",
        ),
        (
            &[
                "cargo",
                "run",
                "--release",
                "-q",
                "-p",
                "a",
                "--example",
                "b",
            ][..],
            "--release -p pdf-sandbox --bins",
        ),
        (
            &["cargo", "test", "-p", "a", "--", "--release"][..],
            "-p pdf-sandbox --bins",
        ),
        (&["cargo", "nextest", "run", "--workspace"][..], ""),
        (&["python3", "tools/x.py"][..], ""),
    ] {
        assert_eq!(
            worker(command),
            wanted,
            "the worker tools/state.sh derives for `{}`",
            command.join(" ")
        );
    }
}

/// A walk whose test asks `Reference::Hayro` builds `pdfref-hayro` inside its hold: the oracle's fourth
/// reading is another package's binary, and without it the walk votes with three references and says
/// nothing (trap 10, ADR 0222). Calibrated by planting (trap 13): the reader names a walk that asks and
/// builds nothing, and passes one that builds it and one that does not ask.
#[test]
fn a_walk_whose_test_asks_hayro_builds_it_inside_its_hold() {
    let script = std::fs::read_to_string(repository_root().join("tools/state.sh"))
        .expect("tools/state.sh is in the tree");
    let planted = "section_b() {\n    run \"a\" 'x' walk clock -- cargo test --profile gates -p m --test asks -- --ignored\n    \
                   run \"b\" 'x' walk clock --build '--profile gates -p hayro-compare --bin pdfref-hayro' -- \\\n        \
                   cargo test --profile gates -p m --test asks -- --ignored\n    \
                   run \"c\" 'x' walk small -- cargo test --profile gates -p m --test quiet -- --ignored\n}\n";
    let (found, asking) = hayro_findings(planted, |gate| {
        Some(
            if gate.ends_with("asks") {
                "Reference::Hayro"
            } else {
                "Reference::Poppler"
            }
            .to_owned(),
        )
    });
    assert_eq!(
        (found, asking),
        (
            vec![
                "line 2: m --test asks asks Reference::Hayro and builds no pdfref-hayro".to_owned()
            ],
            2
        ),
        "the hayro reader is not the shape it states"
    );
    let (found, asking) = hayro_findings(&script, test_source);
    println!("{asking} walk(s) in tools/state.sh ask Reference::Hayro");
    assert!(
        asking >= 1,
        "no walk in tools/state.sh asks Reference::Hayro, so the oracle is not in the population"
    );
    assert!(
        found.is_empty(),
        "these walks ask Reference::Hayro and build no pdfref-hayro inside their hold:\n{}",
        found.join("\n")
    );
}

/// Whether `line` tells a person to build the sandbox worker with a `cargo build` of its own: a
/// command that opens the line — after a comment's marker, behind environment assignments, or after a
/// `;` or `&&` — naming `pdf-sandbox` with `--bins`, or `pdf-sandbox-worker`. A walk takes that build
/// as its wrapper's `--build`, inside its hold (trap 109, ADR 1710), and a build spelled before the
/// lock is as old as the moment the walk stopped queueing. Prose that names the build as what makes
/// the worker opens no line with it, and is not an instruction to run it before anything.
fn spells_a_worker_build_outside_the_hold(line: &str) -> bool {
    let text = line.trim_start();
    let text = ["//!", "///", "//", "#"]
        .iter()
        .find_map(|marker| text.strip_prefix(marker))
        .unwrap_or(text);
    let words: Vec<&str> = text.split_whitespace().collect();
    words.windows(2).enumerate().any(|(at, pair)| {
        let opens = words.get(..at).is_some_and(|before| {
            before
                .iter()
                .all(|word| word.contains('=') && !word.starts_with('-'))
                || before
                    .last()
                    .is_some_and(|word| *word == "&&" || word.ends_with(';'))
        });
        let builds = pair.first().is_some_and(|word| word.ends_with("cargo"))
            && pair.get(1) == Some(&"build");
        let command: Vec<&str> = words
            .iter()
            .skip(at.saturating_add(2))
            .take_while(|word| !matches!(**word, "&&" | "||" | "|" | "#") && !word.ends_with(';'))
            .copied()
            .collect();
        opens
            && builds
            && ((command.contains(&"pdf-sandbox") && command.contains(&"--bins"))
                || command.contains(&"pdf-sandbox-worker"))
    })
}

/// The files that still tell a person to run the worker's build before a walk rather than as its
/// `--build`, each another round's to re-spell: a ratchet, so a file leaves this list the day it is
/// re-spelled and none joins it.
const HELD_WORKER_BUILD_INSTRUCTIONS: [&str; 0] = [];

/// Every instruction a person reads builds the sandbox worker inside the walk's hold: the scripts
/// already do (the test above), and the doc comments a round copies a walk from told it to run
/// `cargo build … -p pdf-sandbox --bins` first, which is trap 109's defect spelled as an instruction.
/// The population is the bare-`flock` sweep's: every tracked text file but the records and this
/// file. Calibrated by planting (trap 13): the reader names the build in a doc comment, in a shell
/// comment, behind an assignment and after `;`, and by the worker's own name; it passes the
/// wrapper's `--build`, the merge's gate line, a build of another package and the build named in
/// prose.
#[test]
fn every_instruction_a_person_reads_builds_the_worker_inside_the_walks_hold() {
    for planted in [
        "//! cargo build --profile gates -p pdf-sandbox --bins     # trap 10",
        "#   cargo build --release -p pdf-sandbox --bins",
        "RAYON_NUM_THREADS=4 cargo build -p pdf-sandbox --bins",
        "ulimit -u 8192; cargo build --profile gates -p pdf-sandbox --bins && tools/bounded.sh --lock",
        "cargo build --release --bin quorra --bin pdf-sandbox-worker   # what the measurement runs",
    ] {
        assert!(
            spells_a_worker_build_outside_the_hold(planted),
            "the reader passed {planted:?}"
        );
    }
    for clean in [
        "//! tools/bounded.sh --lock --round <session> --tree 12 --build '--profile gates -p pdf-sandbox --bins' -- \\",
        "    run build-sandbox  cargo build --profile gates -p pdf-sandbox --bins",
        "//! cargo build --release -p pdf-script-worker --features engine --bins",
        "Build it with `cargo build --release -p pdf-sandbox --bins` and put it beside this binary.",
        "`cargo build --release -p pdf-sandbox --bins`, and `$C` is",
    ] {
        assert!(
            !spells_a_worker_build_outside_the_hold(clean),
            "the reader named {clean:?}"
        );
    }

    let listed = Command::new("git")
        .arg("-C")
        .arg(repository_root())
        .args(["ls-files", "-z"])
        .output()
        .expect("git lists the tree");
    assert!(listed.status.success(), "git ls-files failed");
    let records = ["doc/adr/", "doc/history/", "doc/reviews/"];
    let text = ["rs", "md", "sh", "py", "toml", "txt", "yml", "yaml"];
    let mut read = 0_usize;
    let mut owed = Vec::new();
    let mut spelled: Vec<String> = Vec::new();
    for path in String::from_utf8_lossy(&listed.stdout).split('\0') {
        let is_text = Path::new(path)
            .extension()
            .is_some_and(|extension| text.iter().any(|kind| extension == *kind));
        if !is_text
            || records.iter().any(|record| path.starts_with(record))
            || path == "tools/conformance/tests/bounded.rs"
        {
            continue;
        }
        let Ok(source) = std::fs::read_to_string(repository_root().join(path)) else {
            continue;
        };
        read = read.saturating_add(1);
        let lines: Vec<usize> = source
            .lines()
            .enumerate()
            .filter(|(_, line)| spells_a_worker_build_outside_the_hold(line))
            .map(|(index, _)| index.saturating_add(1))
            .collect();
        if lines.is_empty() {
            continue;
        }
        spelled.push(path.to_owned());
        if !HELD_WORKER_BUILD_INSTRUCTIONS.contains(&path) {
            owed.push(format!("{path}:{lines:?}"));
        }
    }
    println!(
        "{read} tracked text file(s) read for a worker build outside a walk's hold; {} held, {} owed",
        spelled.len().saturating_sub(owed.len()),
        owed.len()
    );
    assert!(
        read >= 1000,
        "{read} file(s) read: the population is not the tree"
    );
    assert!(
        owed.is_empty(),
        "these lines tell a person to build the sandbox worker before a walk; spell it as the walk's \
         own `tools/bounded.sh --lock … --build '--profile <name> -p pdf-sandbox --bins' --`:\n{}",
        owed.join("\n")
    );
    let fixed: Vec<&str> = HELD_WORKER_BUILD_INSTRUCTIONS
        .iter()
        .copied()
        .filter(|held| !spelled.iter().any(|path| path == held))
        .collect();
    assert!(
        fixed.is_empty(),
        "these files no longer build the worker outside a walk's hold, so they leave the held list: \
         {fixed:?}"
    );
}

/// The programs a gate's test spawns from another package, which Cargo does not build for it (trap
/// 10): what the test file says that shows it spawns one — a call, since an exemption may name the
/// requirement it does not make — and the package whose build makes it. A
/// package's own programs are not here, because Cargo builds those for its integration tests. The
/// script stage's worker is the launch gate's second, asked for by name where the gate looks for it
/// beside itself (ADRs 1620, 1851).
const SPAWNED_PROGRAMS: [(&str, &str); 4] = [
    ("require_the_sandbox(", "pdf-sandbox"),
    ("Reference::Hayro", "hayro-compare"),
    ("pdf_script_worker::WORKER_PROGRAM", "pdf-script-worker"),
    ("Confined::start(", "viewer-confined"),
];

/// The examples a gate's test spawns, which Cargo does not build for an integration test even in
/// the test's own package, so each is owed a build whichever package the gate is: what the test
/// file says that names it, and its package. The launch gate's live-heap child is one (ADR 4533), and the counted worker of the
/// confined path another (ADR 10427).
const SPAWNED_EXAMPLES: [(&str, &str); 2] = [
    ("\"launch_heap\"", "viewer-ui"),
    ("\"confined_count\"", "viewer-confined"),
];

/// The cargo subcommand a gate's command runs and the words of that command up to its own `--`:
/// a command under `tools/bounded.sh` is read after the wrapper's `--`.
fn cargo_command(call: &str) -> Option<(String, Vec<String>)> {
    let words: Vec<&str> = call.split_whitespace().collect();
    let at = words.windows(2).position(|pair| {
        pair.first().is_some_and(|word| word.ends_with("cargo"))
            && pair
                .get(1)
                .is_some_and(|word| matches!(*word, "build" | "test"))
    })?;
    let subcommand = (*words.get(at.saturating_add(1))?).to_owned();
    let command = words
        .iter()
        .skip(at.saturating_add(2))
        .take_while(|word| **word != "--")
        .map(|word| (*word).to_owned())
        .collect();
    Some((subcommand, command))
}

/// The profile a cargo command's words state, as `cargo build` takes it: `--release`, `--profile
/// <name>`, or nothing for the dev profile.
fn profile_of(words: &[String]) -> String {
    if words.iter().any(|word| word == "--release") {
        return "--release".to_owned();
    }
    words
        .windows(2)
        .find(|pair| pair.first().is_some_and(|word| word == "--profile"))
        .and_then(|pair| pair.get(1))
        .map_or_else(String::new, |name| format!("--profile {name}"))
}

/// What the merge's builds and gates disagree on: a gate whose test spawns another package's
/// program that no build ahead of it makes under the gate's profile, and a build that no gate after
/// it spawns from another package. `source_of` reads a gate's test file; the count is of the gates
/// that spawn one.
fn merge_build_findings(
    script: &str,
    source_of: impl Fn(&str) -> Option<String>,
) -> (Vec<String>, usize) {
    let mut found = Vec::new();
    let mut spawning = 0_usize;
    let mut builds: Vec<(String, String, String, bool)> = Vec::new();
    for (name, call) in merge_gates(script) {
        let Some((subcommand, words)) = cargo_command(&call) else {
            continue;
        };
        let profile = profile_of(&words);
        let package = words
            .windows(2)
            .find(|pair| pair.first().is_some_and(|word| word == "-p"))
            .and_then(|pair| pair.get(1))
            .cloned()
            .unwrap_or_default();
        if subcommand == "build" {
            builds.push((name, profile, package, false));
            continue;
        }
        let refs: Vec<&str> = words.iter().map(String::as_str).collect();
        let Some(source) = gate_of(&refs).and_then(|gate| source_of(&gate)) else {
            continue;
        };
        let mut spawns = false;
        let programs = SPAWNED_PROGRAMS
            .iter()
            .filter(|(_, program)| package != *program)
            .chain(SPAWNED_EXAMPLES.iter());
        for &(marker, program) in programs {
            if !source.contains(marker) {
                continue;
            }
            spawns = true;
            match builds
                .iter_mut()
                .find(|(_, built, made, _)| *built == profile && made == program)
            {
                Some(build) => build.3 = true,
                None => found.push(format!(
                    "{name}: its test spawns {program}'s program under `{}` and no build ahead of \
                     it makes one",
                    if profile.is_empty() { "dev" } else { &profile }
                )),
            }
        }
        spawns.then(|| spawning = spawning.saturating_add(1));
    }
    for (name, profile, package, used) in builds {
        if !used {
            found.push(format!(
                "{name}: builds {package} under `{profile}` and no gate after it spawns that \
                 program from another package"
            ));
        }
    }
    (found, spawning)
}

/// **Every program a merge gate spawns from another package is built ahead of it, and every build
/// the merge runs is one a gate needs** (trap 10, ADR 1718). A gate whose worker no build makes
/// measures whatever worker the last build left, and a build no gate needs is a line nobody can say
/// the reason for: the `pdf-vfs` and `viewer-confined` builds were their packages' own programs,
/// which Cargo builds for the package's integration tests. Calibrated by planting (trap 13): the
/// reader names a gate with no build, one whose build is another profile's, one whose build comes
/// after it, a build of a gate's own package, and a gate that spawns its own package's example with
/// no build ahead of it, which Cargo does not build for the test; it passes a gate that spawns
/// nothing and one whose exemption names the requirement without calling it.
#[test]
fn every_program_a_merge_gate_spawns_is_built_ahead_of_it_and_no_build_is_idle() {
    let planted = "gates() {\n    run build-sandbox cargo build --profile gates -p pdf-sandbox --bins\n    \
                   run build-own cargo build --profile gates -p own --bins\n    \
                   for t in decodes plain; do\n        run \"t2-$t\" cargo test --profile gates -p m --test \"$t\" -- --ignored; done\n    \
                   run t2-release cargo test --release -p m --test decodes -- --ignored\n    \
                   run t2-says cargo test --release -p m --test says -- --ignored\n    \
                   run t2-wrapped tools/bounded.sh --data 8 --tree 12 -- cargo test --profile gates -p m --test asks -- --ignored\n    \
                   run build-hayro cargo build --profile gates -p hayro-compare --bin pdfref-hayro\n    \
                   run t3-own cargo test --profile gates -p own --test plain -- --ignored\n    \
                   run t2-heap cargo test --release -p viewer-ui --test heap -- --ignored\n}\n";
    let (found, spawning) = merge_build_findings(planted, |gate| {
        Some(
            match gate.rsplit(' ').next() {
                Some("decodes") => "require_the_sandbox();",
                Some("asks") => "require_the_sandbox(); Reference::Hayro",
                Some("says") => {
                    "// no sandbox worker: a page that adds one owes `require_the_sandbox`"
                }
                Some("heap") => "const HEAP_PROGRAM: &str = \"launch_heap\";",
                _ => "// no sandbox worker: none",
            }
            .to_owned(),
        )
    });
    assert_eq!(
        (found, spawning),
        (
            vec![
                "t2-release: its test spawns pdf-sandbox's program under `--release` and no build \
                 ahead of it makes one"
                    .to_owned(),
                "t2-wrapped: its test spawns hayro-compare's program under `--profile gates` and no \
                 build ahead of it makes one"
                    .to_owned(),
                "t2-heap: its test spawns viewer-ui's program under `--release` and no build ahead \
                 of it makes one"
                    .to_owned(),
                "build-own: builds own under `--profile gates` and no gate after it spawns that \
                 program from another package"
                    .to_owned(),
                "build-hayro: builds hayro-compare under `--profile gates` and no gate after it \
                 spawns that program from another package"
                    .to_owned(),
            ],
            4
        ),
        "the merge's build reader is not the shape it states"
    );

    let script = std::fs::read_to_string(repository_root().join("tools/batch.sh"))
        .expect("tools/batch.sh is in the tree");
    let (found, spawning) = merge_build_findings(&script, test_source);
    println!("{spawning} merge gate(s) spawn a program another package builds");
    assert!(
        spawning >= 5,
        "{spawning} merge gate(s) spawn another package's program: the population is not the merge's"
    );
    assert!(
        found.is_empty(),
        "the merge's builds and the programs its gates spawn disagree:\n{}",
        found.join("\n")
    );
}

/// The feature a test file is compiled only with, by its `#![cfg(feature = "…")]` line.
fn gating_feature(source: &str) -> Option<&str> {
    source
        .lines()
        .find_map(|line| line.strip_prefix("#![cfg(feature = \""))
        .and_then(|rest| rest.split_once('"'))
        .map(|(feature, _)| feature)
}

/// Whether one of `calls` is a `cargo test` of the whole test file `<package> --test <target>` under
/// `feature`: it names the package and the feature, and no other target and no `--ignored`.
fn runs_with_its_feature(calls: &[String], package: &str, target: &str, feature: &str) -> bool {
    calls.iter().any(|call| {
        let Some((subcommand, words)) = cargo_command(call) else {
            return false;
        };
        let each = |flag: &str| {
            words
                .windows(2)
                .filter(|pair| pair.first().is_some_and(|word| word == flag))
                .filter_map(|pair| pair.get(1).map(String::as_str))
                .collect::<Vec<_>>()
        };
        let targets = each("--test");
        subcommand == "test"
            && each("-p").contains(&package)
            && each("--features")
                .iter()
                .any(|list| list.split(',').any(|name| name == feature))
            && (targets.is_empty() || targets.contains(&target))
            && !call.split_whitespace().any(|word| word == "--ignored")
    })
}

/// **A test file compiled only with a feature is run by a merge line that turns the feature on**
/// (ADR 9784). The workspace's test run builds such a file to nothing where no member enables the
/// feature by default, and says so nowhere: the script engine's deadline, its memory ceiling and its
/// worker's own tests were run by CI alone, which holds back no merge. Calibrated by planting (trap
/// 13): the reader passes the package's whole run and the file's own, and not a run without the
/// feature, of another file, or of the file's ignored walk.
#[test]
fn every_test_file_behind_a_feature_is_run_by_the_merge_with_it() {
    let gated = "//! A.\n#![cfg(feature = \"engine\")]\n";
    assert_eq!(gating_feature(gated), Some("engine"));
    assert_eq!(
        gating_feature("//! `#![cfg(feature = \"engine\")]`\n"),
        None
    );
    for (call, runs) in [
        (
            "cargo test --profile gates -p a -p b --features engine",
            true,
        ),
        ("cargo test -p a --features engine --test t", true),
        ("cargo test -p a", false),
        ("cargo test -p a --features engine --test other", false),
        (
            "cargo test -p a --features engine --test t -- --ignored",
            false,
        ),
        ("cargo build -p a --features engine", false),
    ] {
        assert_eq!(
            runs_with_its_feature(&[call.to_owned()], "a", "t", "engine"),
            runs,
            "{call}"
        );
    }

    let script = std::fs::read_to_string(repository_root().join("tools/batch.sh"))
        .expect("tools/batch.sh is in the tree");
    let calls: Vec<String> = merge_gates(&script)
        .into_iter()
        .map(|(_, call)| call)
        .collect();
    let (mut unrun, mut behind) = (Vec::new(), 0_usize);
    for root in ["crates", "tools"] {
        let packages =
            std::fs::read_dir(repository_root().join(root)).expect("the member directories");
        for package in packages.flatten().map(|entry| entry.path()) {
            let name = package
                .file_name()
                .map_or_default(|name| name.to_string_lossy().into_owned());
            // A package with no `tests/` has no file to ask about.
            let Ok(files) = std::fs::read_dir(package.join("tests")) else {
                continue;
            };
            for file in files.flatten().map(|entry| entry.path()) {
                if file.extension().is_none_or(|extension| extension != "rs") {
                    continue;
                }
                let source = std::fs::read_to_string(&file).expect("a test file is readable");
                let Some(feature) = gating_feature(&source) else {
                    continue;
                };
                behind = behind.saturating_add(1);
                let target = file
                    .file_stem()
                    .map_or_default(|stem| stem.to_string_lossy().into_owned());
                if !runs_with_its_feature(&calls, &name, &target, feature) {
                    unrun.push(format!("-p {name} --features {feature} --test {target}"));
                }
            }
        }
    }
    assert!(
        behind > 0,
        "no test file is behind a feature, so this check reads nothing: the attribute's spelling \
         has probably changed"
    );
    assert!(
        unrun.is_empty(),
        "these test files are compiled only with a feature no line of tools/batch.sh's gates() \
         turns on for them, so no merge runs them: {unrun:#?}"
    );
}

/// `tools/state.sh gates-cost` names every run of the last batch that took the lock for a command
/// the rule line says is not a walk — `cargo test -p conformance` and a crate-scoped test, which is
/// a dev-profile `cargo test` or `cargo nextest run` asking no `--ignored` test — with its queue, and
/// sums them (ADR 1706's 1 820.8 s, ADR 1718). Calibrated by planting (trap 13): the reader names
/// the conformance run, a crate's `nextest` and one under `bash -c`, and passes a gate under
/// `--profile gates`, a `--release` test, an `--ignored` dev walk, a `--workspace` run, a build,
/// and a conformance run of an earlier batch.
#[test]
fn the_lock_cost_names_a_run_that_is_not_a_walk() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let scratch = std::env::temp_dir().join(format!("not-a-walk-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&scratch).expect("a temporary directory");
    let log = scratch.join("heavy-walk.log");
    let line = |round: &str, wait: &str, cmd: &str| {
        format!(
            "2026-10-08T05:00:00 batch=batch-{} round={round} wait={wait}s hold=1.0s exit=0 peak=0.10GiB behind=- kind=small lane=1 cmd={cmd} \n",
            if round == "90" { "90-95" } else { "100-105" }
        )
    };
    let planted = [
        line("90", "50.0", "cargo test -p conformance"),
        line(
            "101",
            "1820.8",
            "cargo test -j 4 -p conformance --test round_numbers",
        ),
        line(
            "101",
            "2.0",
            "cargo nextest run -j 6 -p raster-gpu --no-fail-fast",
        ),
        line(
            "102",
            "3.0",
            "bash -c cargo clippy -p a --all-targets && cargo nextest run -p a",
        ),
        line(
            "102",
            "4.0",
            "cargo test --profile gates -p pdf-model --test jpeg2000 -- --nocapture",
        ),
        line(
            "103",
            "5.0",
            "cargo test --release -p viewer-ui --test launch_path -- --ignored --nocapture",
        ),
        line(
            "103",
            "6.0",
            "cargo test -p pdf-model --test corpus -- --ignored --nocapture",
        ),
        line("104", "7.0", "cargo nextest run --workspace"),
        line("104", "8.0", "cargo build --release -p pdf-sandbox --bins"),
    ]
    .concat();
    std::fs::write(&log, planted).expect("a planted lock log");
    let gates = scratch.join("batch-gates.log");
    std::fs::write(&gates, "").expect("an empty gate log");
    let output = Command::new("bash")
        .arg(repository_root().join("tools/state.sh"))
        .arg("gates-cost")
        .env("HEAVY_WALK_LOG", &log)
        .env("BATCH_GATES_LOG", &gates)
        .output()
        .expect("bash runs tools/state.sh");
    let _ = std::fs::remove_dir_all(&scratch);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let named: Vec<String> = stdout
        .lines()
        .filter(|line| line.trim_start().starts_with("not a walk:"))
        .map(|line| {
            line.split_whitespace()
                .skip(4)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    assert_eq!(
        named,
        [
            "round 101 wait 1820.8s cargo test -j 4 -p conformance --test round_numbers",
            "round 101 wait 2.0s cargo nextest run -j 6 -p raster-gpu --no-fail-fast",
            "round 102 wait 3.0s bash -c cargo clippy -p a --all-targets && cargo nextest run -p a",
        ],
        "the runs named as not walks are not the planted ones:\n{stdout}"
    );
    assert!(
        stdout.contains(
            "3 run(s) of batch batch-100-105 took the lock for a dev-profile test asking no --ignored, \
             which the rule line says is not a walk: 1825.8s of queue"
        ),
        "the not-a-walk runs are not summed:\n{stdout}"
    );
}

/// `tools/state.sh gates-cost` lists every run of the last batch that stopped while it queued —
/// the line `tools/bounded.sh` writes with `lane=-` and `hold=0.0s` for a wait that ended before a
/// grant (ADR 1790) — marks it among the batch's lines, and sums those runs' queue on their own,
/// while each still counts in its round's queue. Calibrated by planting (trap 13): before the reader
/// knew the shape, the two planted stops were two lines of lane `-` and no sum. A stop of an earlier
/// batch and a run that was granted its lane are not listed.
#[test]
fn the_lock_cost_lists_each_wait_that_ended_before_a_grant() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let scratch = std::env::temp_dir().join(format!("stopped-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&scratch).expect("a temporary directory");
    let log = scratch.join("heavy-walk.log");
    let line = |batch: &str, round: &str, wait: &str, hold: &str, code: &str, lane: &str| {
        format!(
            "2026-10-09T05:00:00 batch=batch-{batch} round={round} wait={wait}s hold={hold}s exit={code} peak=0.00GiB behind=- kind=small lane={lane} cmd=walk {round} \n"
        )
    };
    let planted = [
        line("90-95", "91", "70.0", "0.0", "143", "-"),
        line("100-105", "101", "600.0", "0.0", "143", "-"),
        line("100-105", "101", "5.0", "9.0", "0", "2"),
        line("100-105", "102", "1500.0", "0.0", "124", "-"),
    ]
    .concat();
    std::fs::write(&log, planted).expect("a planted lock log");
    let gates = scratch.join("batch-gates.log");
    std::fs::write(&gates, "").expect("an empty gate log");
    let output = Command::new("bash")
        .arg(repository_root().join("tools/state.sh"))
        .arg("gates-cost")
        .env("HEAVY_WALK_LOG", &log)
        .env("BATCH_GATES_LOG", &gates)
        .output()
        .expect("bash runs tools/state.sh");
    let _ = std::fs::remove_dir_all(&scratch);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let listed: Vec<String> = stdout
        .lines()
        .filter(|line| line.trim_start().starts_with("stopped before a grant:"))
        .map(|line| {
            line.split_whitespace()
                .skip(5)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    assert_eq!(
        listed,
        [
            "round 101 wait 600.0s exit 143 walk 101",
            "round 102 wait 1500.0s exit 124 walk 102",
        ],
        "the runs listed as stopped before a grant are not the planted ones:\n{stdout}"
    );
    assert!(
        stdout.contains(
            "2 run(s) of batch batch-100-105 stopped while they queued, before a grant: 2100.0s of queue"
        ) && stdout.contains("[stopped before a grant] walk 102"),
        "the stopped runs are not summed, or not marked among the batch's lines:\n{stdout}"
    );
    assert!(
        stdout.lines().any(|line| {
            line.split_whitespace().collect::<Vec<_>>().join(" ")
                == "round 101 2 run(s) queued 605.0s held 9.0s"
        }),
        "a stopped run's queue is not counted in its round's:\n{stdout}"
    );
}

/// `tools/state.sh gates-cost` names each pair of walks granted out of ask order — the later ask
/// granted, more than a second before the earlier, a lane the earlier ask's ticket takes (ADR 1790
/// section 6) — reads the batch `LOCK_COST_BATCH` names in place of the last, and prints the re-take
/// command with that batch filled in (ADR 1806). The controls are the rule's own exceptions: a small
/// walk granted the second lane while an earlier large walk waits for the first, two asks in the
/// same second, a clock run, and a stop before a grant. Calibrated by planting (trap 13): with the
/// lane test removed the small walk on the second lane was named and this test failed; the same
/// pairs are what `retake.py` names on batch seventy-four's and seventy-five's real lines.
#[test]
fn the_lock_cost_names_a_walk_granted_before_one_that_asked_first() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let scratch = std::env::temp_dir().join(format!("ask-order-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&scratch).expect("a temporary directory");
    let log = scratch.join("heavy-walk.log");
    let line = |batch: &str, at: &str, round: &str, wait: &str, kind: &str, lane: &str| {
        format!(
            "2026-10-09T{at} batch=batch-{batch} round={round} wait={wait}s hold=10.0s exit=0 peak=0.00GiB behind=- kind={kind} lane={lane} cmd=walk {round} \n"
        )
    };
    let planted = [
        line("90-95", "04:00:00", "91", "300.0", "small", "1"),
        line("90-95", "04:01:00", "92", "0.0", "small", "1"),
        line("100-105", "05:00:00", "101", "600.0", "large", "1"),
        line("100-105", "05:01:00", "102", "0.0", "small", "2"),
        line("100-105", "05:02:00", "103", "60.0", "small", "1"),
        line("100-105", "05:02:00", "104", "0.0", "small", "1"),
        line("100-105", "05:03:00", "105", "0.0", "clock", "1+2"),
        line("100-105", "05:04:00", "102", "1.0", "small", "-"),
    ]
    .concat();
    std::fs::write(&log, planted).expect("a planted lock log");
    let gates = scratch.join("batch-gates.log");
    std::fs::write(&gates, "").expect("an empty gate log");
    let cost = |batch: Option<&str>| {
        let mut command = Command::new("bash");
        command
            .arg(repository_root().join("tools/state.sh"))
            .arg("gates-cost")
            .env("HEAVY_WALK_LOG", &log)
            .env("BATCH_GATES_LOG", &gates)
            .env_remove("LOCK_COST_BATCH");
        if let Some(batch) = batch {
            command.env("LOCK_COST_BATCH", batch);
        }
        let output = command.output().expect("bash runs tools/state.sh");
        String::from_utf8_lossy(&output.stdout).into_owned()
    };
    let last = cost(None);
    let earlier = cost(Some("batch-90-95"));
    let absent = cost(Some("batch-1-2"));
    let _ = std::fs::remove_dir_all(&scratch);
    let pairs = |stdout: &str| -> Vec<String> {
        stdout
            .lines()
            .filter(|line| line.trim_start().starts_with("out of ask order:"))
            .map(|line| {
                let words: Vec<&str> = line.split_whitespace().collect();
                format!(
                    "{} granted before {}",
                    words.get(6).copied().unwrap_or_default(),
                    words.get(16).copied().unwrap_or_default()
                )
            })
            .collect()
    };
    assert_eq!(
        pairs(&last),
        ["103 granted before 101", "104 granted before 101"],
        "the pairs granted out of ask order are not the planted ones:\n{last}"
    );
    assert!(
        last.contains("2 pair(s) of batch batch-100-105 granted out of ask order")
            && last.contains("python3 retake.py batch-100-105\n"),
        "the pairs are not counted, or the re-take command does not name the batch read:\n{last}"
    );
    assert_eq!(
        pairs(&earlier),
        ["92 granted before 91"],
        "LOCK_COST_BATCH did not select the batch it names:\n{earlier}"
    );
    assert!(
        earlier.contains("batch batch-90-95, by round:")
            && earlier.contains("python3 retake.py batch-90-95\n"),
        "LOCK_COST_BATCH's batch is not the one summed and re-taken:\n{earlier}"
    );
    assert!(
        absent.contains("the lock log holds no line naming batch=batch-1-2")
            && !absent.contains("by round:"),
        "a batch the log does not hold was not said, or another was read in its place:\n{absent}"
    );
}

/// The targets a seed census names: the words after `fuzz/seeds.sh` and its mode — `check` or the
/// corpus directory — up to the first word that is not a target's name, a quote or a backtick
/// trimmed from each.
fn census_targets<'a>(words: &[&'a str]) -> Vec<&'a str> {
    let Some(at) = words.iter().position(|word| word.ends_with("seeds.sh")) else {
        return Vec::new();
    };
    words
        .iter()
        .skip(at.saturating_add(2))
        .map(|word| word.trim_end_matches(['`', '"', '\'', ')', ';', '.', ',']))
        .take_while(|word| {
            !word.is_empty()
                && word
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        })
        .collect()
}

/// The campaign and census instructions in `source`, as `(line number, instruction, whether it holds
/// the second lane only)`. An instruction is a `tools/bounded.sh --lock` invocation, or a
/// `tools/state.sh` `walk <kind>`, continued lines joined, whose words run a fuzz campaign — a
/// `-max_total_time=` or a `fuzz run` — or a seed census, `fuzz/seeds.sh`. It holds the second lane
/// when it says `--long` or `walk long`. A census of `jbig2` or `jpx` alone may instead be a large
/// walk, `--tree` above 6 or `walk large`, because their census peaked within half a gibibyte of the
/// second lane's kill (ADRs 1710, 1756); a campaign has no such exception. A comment is read, since
/// a document's instructions are in comments; `fuzz build` is a build and not a campaign.
fn campaign_instructions(source: &str) -> Vec<(usize, String, bool)> {
    let mut found = Vec::new();
    for (line, text) in joined_lines(source) {
        let words: Vec<&str> = text.split_whitespace().collect();
        let locks = words.windows(2).any(|pair| {
            pair.first().is_some_and(|word| {
                word.trim_matches(|c: char| matches!(c, '`' | '"' | '\'' | '(' | '$'))
                    .ends_with("bounded.sh")
            }) && pair.get(1) == Some(&"--lock")
        });
        let walk = words
            .windows(2)
            .find(|pair| pair.first() == Some(&"walk"))
            .and_then(|pair| pair.get(1).copied())
            .filter(|kind| matches!(*kind, "small" | "large" | "clock" | "long"));
        if !locks && walk.is_none() {
            continue;
        }
        let campaign = words.iter().any(|word| word.contains("-max_total_time="))
            || words.windows(2).any(|pair| pair == ["fuzz", "run"]);
        let census = words.iter().any(|word| word.ends_with("seeds.sh"));
        if !(campaign || census) {
            continue;
        }
        let long = words.contains(&"--long") || walk == Some("long");
        let tree = words
            .windows(2)
            .find(|pair| pair.first() == Some(&"--tree"))
            .and_then(|pair| pair.get(1))
            .and_then(|gib| gib.parse::<u32>().ok());
        let large = tree.is_some_and(|gib| gib > 6) || walk == Some("large");
        let targets = census_targets(&words);
        let only_the_two = !targets.is_empty()
            && targets
                .iter()
                .all(|target| matches!(*target, "jbig2" | "jpx"));
        let exempt = census && !campaign && large && only_the_two;
        found.push((line, text.trim().to_owned(), long || exempt));
    }
    found
}

/// **Every campaign and seed census a person or a script is told to run holds the second lane only**
/// (ADR 1756). A campaign or a census holds its lane for as long as it chooses; declared a small walk
/// it took the second lane, or the first when the second was busy, and two of them held both while a
/// round's 25 s corpus gate queued 4 289 s. So each instruction says `--long`, which `tools/bounded.sh`
/// pins to the second lane, but a census of `jbig2` or `jpx` alone, a large walk by its peak. The
/// population is every tracked text file but the records and this file, as the kind test's is.
/// Calibrated by planting (trap 13): the reader names a campaign declared small across a
/// continuation, a census declared small, a campaign of `jbig2` declared large, a census naming
/// `page` beside `jpx` at `--tree 12` and a state section's `walk small` census, and passes a
/// `--long` campaign, a `--long` census, a large census of `jbig2 jpx`, a `walk long` census, a
/// `fuzz build` and a walk that is no campaign.
#[test]
fn every_campaign_and_seed_census_holds_the_second_lane_only() {
    let planted = "tools/bounded.sh --lock --round 1 --tree 6 -- \\\n\
                   \x20   target corpus -max_total_time=600\n\
                   `tools/bounded.sh --lock --round 1 --tree 6 -- fuzz/seeds.sh check <target>`\n\
                   tools/bounded.sh --lock --round 1 --tree 12 -- cargo +nightly fuzz run jbig2\n\
                   `tools/bounded.sh --lock --round 1 --tree 12 -- fuzz/seeds.sh check page jpx`\n\
                   \x20   walk small -- fuzz/seeds.sh check $targets\n\
                   tools/bounded.sh --lock --long --round 1 --tree 4 -- target corpus -max_total_time=600\n\
                   `tools/bounded.sh --lock --long --round 1 -- fuzz/seeds.sh fuzz/corpus <target>`\n\
                   `tools/bounded.sh --lock --round 1 --tree 12 -- fuzz/seeds.sh check jbig2 jpx`.\n\
                   \x20   walk long -- fuzz/seeds.sh check $lane2\n\
                   tools/bounded.sh --lock --round 1 --tree 6 -- bash -c 'cd fuzz && cargo +nightly fuzz build'\n\
                   \x20   walk small -- cargo test --profile gates -p a --test b\n";
    let read = campaign_instructions(planted);
    let found: Vec<usize> = read
        .iter()
        .filter(|(_, _, second)| !second)
        .map(|(line, _, _)| *line)
        .collect();
    assert_eq!(
        found,
        [1, 3, 4, 5, 6],
        "the reader is not the shape it states"
    );
    assert_eq!(
        read.len(),
        9,
        "the reader does not find every planted instruction: {read:?}"
    );

    let listed = Command::new("git")
        .arg("-C")
        .arg(repository_root())
        .args(["ls-files", "-z"])
        .output()
        .expect("git lists the tree");
    assert!(listed.status.success(), "git ls-files failed");
    let records = ["doc/adr/", "doc/history/", "doc/reviews/"];
    let text = ["rs", "md", "sh", "py", "toml", "txt", "yml", "yaml"];
    let mut instructions = 0_usize;
    let mut owed = Vec::new();
    for path in String::from_utf8_lossy(&listed.stdout).split('\0') {
        let is_text = Path::new(path)
            .extension()
            .is_some_and(|extension| text.iter().any(|kind| extension == *kind));
        if !is_text
            || records.iter().any(|record| path.starts_with(record))
            || path == "tools/conformance/tests/bounded.rs"
            || path == "tools/bounded.sh"
        {
            continue;
        }
        let Ok(source) = std::fs::read_to_string(repository_root().join(path)) else {
            continue;
        };
        for (line, text, second) in campaign_instructions(&source) {
            instructions = instructions.saturating_add(1);
            println!(
                "  {path}:{line}: {}",
                if second {
                    "the second lane only"
                } else {
                    "off the second lane"
                }
            );
            if !second {
                owed.push(format!("{path}:{line}: {text}"));
            }
        }
    }
    println!(
        "{instructions} campaign or census instruction(s) under the lock; {} off the second lane",
        owed.len()
    );
    assert!(
        instructions >= 5,
        "{instructions} campaign or census instruction(s) found: the population is not the tree's"
    );
    assert!(
        owed.is_empty(),
        "these campaigns or seed censuses do not declare `--long`, so they may hold the first lane for \
         as long as they run; give each `--long` (a census of `jbig2` or `jpx` alone may be a large walk, \
         `--tree 12`; ADR 1756):\n{}",
        owed.join("\n")
    );
}

/// `tools/state.sh gates-cost` lists each of the batch's long holds with the runs that queued behind
/// it — a run whose `behind=` names the hold's holder word, `round=<N>_<command>`, and whose ask fell
/// inside the hold — and sums those runs' queue once each (ADR 1756). Calibrated by planting
/// (trap 13): the reader names a run behind the first long hold, one that names it beside a second
/// holder, and one behind a later hold of the same command under that later hold only, and passes a
/// run behind another holder, a run whose holder's command extends the long hold's, and the
/// same command's earlier hold for the run that came after it.
#[test]
fn the_lock_cost_lists_each_long_hold_and_what_queued_behind_it() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let scratch = std::env::temp_dir().join(format!("long-holds-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&scratch).expect("a temporary directory");
    let log = scratch.join("heavy-walk.log");
    // Each run as `<time> <round> <wait> <hold> <behind> <kind>` and its command.
    let holder = "round=201_fuzz/seeds.sh_check_page";
    let runs = [
        (
            "10:00:00 201 0.0 3600.0 - long".to_owned(),
            "fuzz/seeds.sh check page",
        ),
        (
            format!("10:10:00 202 300.0 20.0 {holder} small"),
            "cargo test -p a --test b --release",
        ),
        (
            "10:20:00 203 50.0 20.0 round=999_other small".to_owned(),
            "cargo test -p c --test d --release",
        ),
        (
            format!("10:30:00 205 100.0 20.0 {holder}+round=206_x small"),
            "cargo test -p e --test f --release",
        ),
        (
            format!("10:40:00 207 10.0 20.0 {holder}_jpx small"),
            "cargo test -p g --test h --release",
        ),
        (
            "11:30:00 201 0.0 1200.0 - long".to_owned(),
            "fuzz/seeds.sh check page",
        ),
        (
            format!("11:40:00 204 40.0 20.0 {holder} large"),
            "cargo test -p i --test j --release",
        ),
    ];
    let planted = runs
        .iter()
        .map(|(run, cmd)| {
            let fields: Vec<&str> = run.split(' ').collect();
            let [at, round, wait, hold, behind, kind] = fields[..] else {
                panic!("a planted run has six fields: {run}");
            };
            let lane = if kind == "long" { "2" } else { "1" };
            format!(
                "2026-10-08T{at} batch=batch-200-210 round={round} wait={wait}s hold={hold}s exit=0 \
                 peak=0.50GiB behind={behind} kind={kind} lane={lane} cmd={cmd} \n"
            )
        })
        .collect::<Vec<_>>()
        .concat();
    std::fs::write(&log, planted).expect("a planted lock log");
    let gates = scratch.join("batch-gates.log");
    std::fs::write(&gates, "").expect("an empty gate log");
    let output = Command::new("bash")
        .arg(repository_root().join("tools/state.sh"))
        .arg("gates-cost")
        .env("HEAVY_WALK_LOG", &log)
        .env("BATCH_GATES_LOG", &gates)
        .output()
        .expect("bash runs tools/state.sh");
    let _ = std::fs::remove_dir_all(&scratch);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut listed: Vec<String> = Vec::new();
    let mut long_hold = String::new();
    for line in stdout.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        if line.trim_start().starts_with("long:") {
            long_hold = words.get(1).map_or_else(String::new, |at| (*at).to_owned());
        } else if line.trim_start().starts_with("queued behind it:") {
            let round = words.get(5).copied().unwrap_or_default();
            listed.push(format!("{long_hold} {round}"));
        }
    }
    assert_eq!(
        listed,
        [
            "2026-10-08T10:00:00 202",
            "2026-10-08T10:00:00 205",
            "2026-10-08T11:30:00 204",
        ],
        "the runs listed behind each long hold are not the planted ones:\n{stdout}"
    );
    assert!(
        stdout.contains(
            "2 long hold(s) of batch batch-200-210, 4800.0s held; 3 run(s) queued behind one or more \
             of them, 440.0s of their queue"
        ),
        "the long holds are not summed:\n{stdout}"
    );
}

/// The `--build '…'` arguments in `source` whose first word is not one of cargo's own flags, as
/// `(line number, arguments)`: a profile spelled as a bare word or a placeholder for one,
/// `--build 'gates -p pdf-sandbox --bins'` or `--build '<profile> -p …'`, which a round copied as
/// the word and cargo refused. The whole-argument placeholder `<cargo build arguments>` is the
/// option's own name for what it takes and passes.
fn builds_not_spelled_as_cargo_takes_them(source: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for (index, line) in source.lines().enumerate() {
        for (at, _) in line.match_indices("--build '") {
            let rest = line
                .get(at.saturating_add("--build '".len())..)
                .unwrap_or_default();
            let arguments = rest.split('\'').next().unwrap_or_default();
            if arguments == "<cargo build arguments>" || arguments.starts_with('-') {
                continue;
            }
            found.push((index.saturating_add(1), arguments.to_owned()));
        }
    }
    found
}

/// The files that still spell a walk's worker build with a placeholder for its profile, each another
/// round's to re-spell: a ratchet, so a file leaves this list the day it is re-spelled and none
/// joins it. The two trap files carry trap 10's row verbatim, so they change together.
const HELD_PROFILE_PLACEHOLDERS: [&str; 0] = [];

/// **A walk's `--build` is spelled as cargo takes it**: `--build '--profile gates -p pdf-sandbox
/// --bins'`, or `--release`, never a placeholder for the profile. The rule line spelled it
/// `--build '<profile> -p pdf-sandbox --bins'` and a round wrote `--build 'gates -p …'`, which
/// `cargo build` refuses, so the walk never started (ADR 1756). The population is every tracked
/// text file but the records, this file and the wrapper, whose self-test builds `'fails'` on
/// purpose. Calibrated by planting (trap 13): the reader names a bare
/// profile and a placeholder, and passes `--profile <name>`, `--release`, `-p` first and the option's
/// own `<cargo build arguments>`.
#[test]
fn every_build_a_walk_declares_is_spelled_as_cargo_takes_it() {
    let planted = "--build 'gates -p pdf-sandbox --bins'\n\
                   `--build '<profile> -p pdf-sandbox --bins'`\n\
                   --build '--profile <name> -p pdf-sandbox --bins'\n\
                   --build '--release -p pdf-sandbox --bins' --build '-p pdfref-hayro'\n\
                   --build '<cargo build arguments>'\n";
    let found: Vec<usize> = builds_not_spelled_as_cargo_takes_them(planted)
        .iter()
        .map(|(line, _)| *line)
        .collect();
    assert_eq!(found, [1, 2], "the reader is not the shape it states");

    let listed = Command::new("git")
        .arg("-C")
        .arg(repository_root())
        .args(["ls-files", "-z"])
        .output()
        .expect("git lists the tree");
    assert!(listed.status.success(), "git ls-files failed");
    let records = ["doc/adr/", "doc/history/", "doc/reviews/"];
    let text = ["rs", "md", "sh", "py", "toml", "txt", "yml", "yaml"];
    let mut owed = Vec::new();
    let mut spelled: Vec<String> = Vec::new();
    for path in String::from_utf8_lossy(&listed.stdout).split('\0') {
        let is_text = Path::new(path)
            .extension()
            .is_some_and(|extension| text.iter().any(|kind| extension == *kind));
        if !is_text
            || records.iter().any(|record| path.starts_with(record))
            || path == "tools/conformance/tests/bounded.rs"
            || path == "tools/bounded.sh"
        {
            continue;
        }
        let Ok(source) = std::fs::read_to_string(repository_root().join(path)) else {
            continue;
        };
        let lines: Vec<usize> = builds_not_spelled_as_cargo_takes_them(&source)
            .iter()
            .map(|(line, _)| *line)
            .collect();
        if lines.is_empty() {
            continue;
        }
        spelled.push(path.to_owned());
        if !HELD_PROFILE_PLACEHOLDERS.contains(&path) {
            owed.push(format!("{path}:{lines:?}"));
        }
    }
    assert!(
        owed.is_empty(),
        "these lines spell a walk's --build with a placeholder or a bare word for its profile; \
         spell it as cargo takes it, `--build '--profile gates -p pdf-sandbox --bins'`:\n{}",
        owed.join("\n")
    );
    let fixed: Vec<&str> = HELD_PROFILE_PLACEHOLDERS
        .iter()
        .copied()
        .filter(|held| !spelled.iter().any(|path| path == held))
        .collect();
    assert!(
        fixed.is_empty(),
        "these files now spell every --build as cargo takes it, so they leave the held list: {fixed:?}"
    );
}

/// A run under `--lock` gets four rayon threads, the merge's figure and the one each lane's ceiling
/// was measured at, whatever the machine's cores; a run outside the lock keeps its share of them,
/// and a caller that set the variable keeps its own (ADR 1766). Calibrated (trap 13): the wrapper
/// before this rule handed a locked run the machine's 24.
#[test]
fn a_locked_run_walks_at_the_merges_four_threads() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let scratch = std::env::temp_dir().join(format!("threads-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&scratch).expect("a temporary directory");
    let threads = |arguments: &[&str], set: Option<&str>| {
        let mut command = Command::new("bash");
        command
            .arg(repository_root().join("tools/bounded.sh"))
            .args(arguments)
            .args([
                "--tree",
                "1",
                "--",
                "sh",
                "-c",
                "echo \"$RAYON_NUM_THREADS\"",
            ])
            .env("HEAVY_WALK_LOCK", scratch.join("lock"))
            .env("HEAVY_WALK_LOG", scratch.join("log"))
            .env_remove("RAYON_NUM_THREADS");
        if let Some(value) = set {
            command.env("RAYON_NUM_THREADS", value);
        }
        let output = command.output().expect("bash runs tools/bounded.sh");
        assert!(output.status.success(), "{output:?}");
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    };
    let cores = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let locked = threads(&["--lock", "--round", "1"], None);
    let unlocked = threads(&[], None);
    let caller = threads(&["--lock", "--round", "1"], Some("7"));
    let _ = std::fs::remove_dir_all(&scratch);
    assert_eq!(locked, "4", "a locked run's rayon threads");
    assert_eq!(
        unlocked,
        cores.to_string(),
        "an unlocked run's rayon threads"
    );
    assert_eq!(caller, "7", "a caller's own setting");
}

/// Whether `line` writes the wrapper's own thread count, `RAYON_NUM_THREADS=4`, as an assignment
/// before a `tools/bounded.sh` invocation that takes `--lock` ahead of its `--`. A caller's other
/// figure is its own choice, which the wrapper keeps (a clock child pins its cores, trap 122), and an
/// unlocked invocation gets the machine's share, so neither is a copy.
fn copies_the_locked_threads(line: &str) -> bool {
    let words: Vec<&str> = line.split_whitespace().collect();
    let Some(pinned) = words
        .iter()
        .position(|word| word.trim_start_matches(['`', '(', '"']) == "RAYON_NUM_THREADS=4")
    else {
        return false;
    };
    words
        .iter()
        .enumerate()
        .skip(pinned.saturating_add(1))
        .find(|(_, word)| {
            word.trim_matches(|c: char| matches!(c, '`' | '"' | '\''))
                .ends_with("bounded.sh")
        })
        .is_some_and(|(wrapper, _)| {
            words
                .iter()
                .skip(wrapper.saturating_add(1))
                .take_while(|word| **word != "--")
                .any(|word| *word == "--lock")
        })
}

/// The files that still write `RAYON_NUM_THREADS=4` before `tools/bounded.sh --lock`: a ratchet, so
/// a file leaves this list the day it is re-spelled and none joins it. It is empty, so the test below
/// holds every tracked instruction to the wrapper's own spelling.
const HELD_THREAD_PREFIXES: [&str; 0] = [];

/// **No instruction copies the wrapper's thread count.** Since ADR 1766 `tools/bounded.sh --lock`
/// gives its run four rayon threads, the figure each lane's ceiling was measured at, so the
/// `RAYON_NUM_THREADS=4` that `doc/todo/02`'s walk line, `doc/verify.md`'s campaign, `doc/todo/03`'s
/// fixed-documents walk and RFC 0008's census wrote before it said again what the wrapper says, and
/// would say the old figure the day the wrapper's moved. The population is every tracked text file
/// but the records — `doc/adr/`, `doc/history/` and `doc/reviews/` keep the spelling of their day —
/// and this file, which plants the shape; the traps keep the incident's words, which name no wrapper
/// after the prefix. Calibrated by planting (trap 13): the reader names the prefix alone, behind
/// another assignment, and in a code span, and passes another figure, an unlocked run, the
/// assignment inside the command after `--`, and the wrapper's own spelling.
#[test]
fn no_instruction_copies_the_threads_the_wrapper_gives_a_locked_run() {
    for planted in [
        "ulimit -u 8192; RAYON_NUM_THREADS=4 tools/bounded.sh --lock --round <session> --tree 6 \\",
        "//! PDFVIEWER_RASTER_GOLDEN=update RAYON_NUM_THREADS=4 tools/bounded.sh --lock \\",
        "run `RAYON_NUM_THREADS=4 tools/bounded.sh --lock --clock --round 1 -- true`",
    ] {
        assert!(
            copies_the_locked_threads(planted),
            "the reader passed {planted:?}"
        );
    }
    for clean in [
        "RAYON_NUM_THREADS=8 tools/bounded.sh --lock --clock --round 1 -- true",
        "if RAYON_NUM_THREADS=4 \"$wt/tools/bounded.sh\" --tree 12 -- cargo build",
        "tools/bounded.sh --lock --clock --round 1 -- env RAYON_NUM_THREADS=4 true",
        "tools/bounded.sh --lock --round <session> --tree 6 -- true",
        "the lock prefix `RAYON_NUM_THREADS=4` reaches whatever runs inside it",
    ] {
        assert!(
            !copies_the_locked_threads(clean),
            "the reader named {clean:?}"
        );
    }

    let listed = Command::new("git")
        .arg("-C")
        .arg(repository_root())
        .args(["ls-files", "-z"])
        .output()
        .expect("git lists the tree");
    assert!(listed.status.success(), "git ls-files failed");
    let records = ["doc/adr/", "doc/history/", "doc/reviews/"];
    let text = ["rs", "md", "sh", "py", "toml", "txt", "yml", "yaml"];
    let mut read = 0_usize;
    let mut owed = Vec::new();
    let mut spelled: Vec<String> = Vec::new();
    for path in String::from_utf8_lossy(&listed.stdout).split('\0') {
        let is_text = Path::new(path)
            .extension()
            .is_some_and(|extension| text.iter().any(|kind| extension == *kind));
        if !is_text
            || records.iter().any(|record| path.starts_with(record))
            || path == "tools/conformance/tests/bounded.rs"
        {
            continue;
        }
        let Ok(source) = std::fs::read_to_string(repository_root().join(path)) else {
            continue;
        };
        read = read.saturating_add(1);
        let lines: Vec<usize> = source
            .lines()
            .enumerate()
            .filter(|(_, line)| copies_the_locked_threads(line))
            .map(|(index, _)| index.saturating_add(1))
            .collect();
        if lines.is_empty() {
            continue;
        }
        spelled.push(path.to_owned());
        if !HELD_THREAD_PREFIXES.contains(&path) {
            owed.push(format!("{path}:{lines:?}"));
        }
    }
    println!(
        "{read} tracked text file(s) read for a copy of the locked run's threads; {} held, {} owed",
        spelled.len().saturating_sub(owed.len()),
        owed.len()
    );
    assert!(
        read >= 1000,
        "{read} file(s) read: the population is not the tree"
    );
    assert!(
        owed.is_empty(),
        "these lines write `RAYON_NUM_THREADS=4` before `tools/bounded.sh --lock`, which already gives \
         a locked run four threads (ADR 1766); leave the prefix off:\n{}",
        owed.join("\n")
    );
    let fixed: Vec<&str> = HELD_THREAD_PREFIXES
        .iter()
        .copied()
        .filter(|held| !spelled.iter().any(|path| path == held))
        .collect();
    assert!(
        fixed.is_empty(),
        "these files no longer copy the locked run's threads, so they leave the held list: {fixed:?}"
    );
}
