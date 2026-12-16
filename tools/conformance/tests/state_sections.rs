//! Every gate line `doc/todo/02` §2 states is a line `tools/state.sh` runs.
//!
//! Not a conformance question; it lives here for `sandbox_gates.rs`'s reason — this is the crate
//! whose gates read the repository's own files rather than a PDF.
//!
//! # What it guards
//!
//! `doc/todo/02` §2 says of itself that it **owns** the gate sequence and nothing else states it,
//! and says of `tools/state.sh` that it "runs the same sequence and prints each gate's own summary
//! lines". Both are true only while somebody keeps them true: the sequence is a fenced block in a
//! document and the script is a list of shell functions, each written by hand, and a line added to
//! one and not the other reads as a gate that ran — `state.sh` prints a heading per section and a
//! round reading its output cannot see the section that is not there. That is the shape ADR 0232 §4
//! records for the *two copies* this document used to have of its own sequence, which drifted by
//! two tests and one whole gate before anybody compared them.
//!
//! The two may be unequal deliberately: a `state.sh` section can exist before its §2 line does
//! (ADR 1011). So the check is one-directional where it fails and
//! two-directional where it prints: a §2 line the script does not run **fails**, because the
//! document's claim about the script is false; a script section §2 does not list is **printed**,
//! because an instrument may honestly run ahead of the sequence while its numbers are watched.
//!
//! # Why the population is derived
//!
//! Both lists are read out of the files rather than restated here, which is the same rule
//! `sandbox_gates.rs` follows: a list in this test would be a third copy of the sequence.
//!
//! # And the other population: every `#[ignore]`d test file is in the sequence or says why not
//!
//! The direction review (`doc/reviews/984-direction-and-boundaries.md`, Finding 3) matched every
//! test file carrying `#[ignore]` against §2 and found seven in no gate line — among them the
//! validator's walk over the veraPDF corpus and the converter's walk over the same corpus, which
//! is the instrument that found ADR 1006's lying signature, on a merge, because nothing ran it
//! per round. A walk that is `#[ignore]`d is invisible to `cargo nextest run --workspace`, so the
//! sequence is the only thing that runs it, and a walk in neither is run when somebody remembers.
//! ADR 1005 §3 proposed the check and ADR 1015 built it.
//!
//! The second test derives that population from the index — every tracked `.rs` under `crates/`
//! and `tools/` with an `#[ignore` attribute at the start of a line — and fails, by name, on a
//! file of the shape a gate line can name (`<members>/<package>/tests/<target>.rs`) that no §2
//! line names and that carries no line beginning `// not a gate:` with its reason. It fails the
//! other way too: an excuse in a file the sequence does name has outlived its fact. Two things it
//! prints rather than fails, each for a stated reason in its message: an ignored test in a file no
//! `--test` line can name (a unit test under `src/`, run by `--lib -- --ignored`), and an
//! *untracked* test file carrying the attribute — that is somebody's mid-edit, and it will fail
//! this check the day it is added, which is the notice the print gives.
//!
//! The review's own count was one too many, and the reason is written into the matcher:
//! `viewer-confined --test confined` was counted on the evidence of a doc comment reading "[i]t
//! was `#[ignore]`d when it was written" — the attribute is gone since ADR 0888 and only the
//! sentence remains. A grep over source for a name finds comments (trap 11's sixth instance), so
//! the attribute is matched where an attribute is, at the start of a line.

#![expect(
    clippy::expect_used,
    clippy::print_stdout,
    reason = "test code: a gate that cannot read its own repository has not found a defect, and \
              reporting that as one would be worse than stopping"
)]

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

/// Where the repository root is, relative to this crate's manifest.
fn repository_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("the manifest directory of a workspace member has two ancestors")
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

/// Every `cargo test … -p <package> --test <target>` line in `text`, as `package --test target`.
///
/// The same parse `sandbox_gates.rs` makes of the document, applied to the script as well: a
/// gate line is recognised by its two flags and nothing else, so neither the profile nor the
/// arguments after `--` can make the two copies look different when they are not.
fn gate_lines(text: &str) -> BTreeSet<String> {
    // Only lines inside a fenced ```sh block are commands. `doc/todo/02` §2 also *mentions* gate
    // lines in prose and in the map's table cells — `` `cargo test … --test gate`, `` with the
    // backtick and comma still attached — and a scrape over every line took those for commands
    // and named a gate the script runs as one it does not.
    // A shell script has no fences and every `cargo test` in it is a command; a Markdown file
    // has them, and only what is inside one is.
    let has_fences = text.contains("```");
    let mut found = BTreeSet::new();
    let mut fenced = !has_fences;
    for line in text.lines() {
        let line = line.trim();
        if has_fences && line.starts_with("```") {
            fenced = line.starts_with("```sh") || line.starts_with("```bash");
            continue;
        }
        if !fenced || !line.contains("cargo test") {
            continue;
        }
        let mut fields = command_words(line);
        let mut package = None;
        let mut target = None;
        while let Some(field) = fields.next() {
            match field {
                "-p" => package = fields.next().map(str::to_owned),
                "--test" => target = fields.next().map(str::to_owned),
                _ => {}
            }
        }
        if let (Some(package), Some(target)) = (package, target) {
            found.insert(format!("{package} --test {target}"));
        }
    }
    found
}

/// A gate line's trailing comment says in words what the gate needs, and may name a flag while it
/// does; the flags read are the command's own, in the document and in the script alike. Calibrated
/// by planting (trap 13): each comment names another package and another target.
#[test]
fn a_flag_a_trailing_comment_names_is_not_the_line_s_own() {
    let document = "```sh\ncargo test  --profile gates -p pdf-model --test corpus -- --ignored   \
                    # its worker is -p pdf-sandbox; compare --test oracle\n```\n";
    let script = "    walk 12 -- cargo test --profile gates -p pdf-model --test corpus -- --ignored \
                  # not -p viewer-ui --test launch_path\n";
    for planted in [document, script] {
        assert_eq!(
            gate_lines(planted),
            BTreeSet::from(["pdf-model --test corpus".to_owned()]),
            "{planted}"
        );
    }
}

#[test]
fn every_gate_line_the_sequence_states_is_one_the_state_script_runs() {
    let root = repository_root();
    let read = |path: &str| {
        std::fs::read_to_string(root.join(path))
            .unwrap_or_else(|why| panic!("{path} is this gate's population: {why}"))
    };
    let sequence = gate_lines(&read("doc/todo/02-every-round.md"));
    let script = gate_lines(&read("tools/state.sh"));

    assert!(
        sequence.len() > 5 && script.len() > 5,
        "doc/todo/02 §2 yielded {} gate lines and tools/state.sh {}, so this check is measuring \
         nothing — either a file moved or the parse stopped working",
        sequence.len(),
        script.len()
    );

    let not_run: Vec<&String> = sequence.difference(&script).collect();
    let not_listed: Vec<&String> = script.difference(&sequence).collect();
    for line in &not_listed {
        println!("tools/state.sh runs `{line}`, which doc/todo/02 §2 does not list yet");
    }
    assert!(
        not_run.is_empty(),
        "doc/todo/02 §2 states these gate lines and tools/state.sh runs no section for them, so \
         its claim to run the same sequence is false — add the section or delete the line: \
         {not_run:?}"
    );
}

/// The attribute that keeps a test out of the ordinary workspace run.
///
/// Spelled in two pieces so that this file, which is in the population it scans, does not carry
/// what it looks for (`doc/habits/tests-gates-and-reports.md`: a scanner reads its own source).
/// Matched at the start of a trimmed line, which is where an attribute is and where a sentence
/// about one is not — see the module comment for the file that sentence miscounted.
const IGNORED: &str = concat!("#[", "ignore");

/// The line a `#[ignore]`d test file carries when it is deliberately in no gate line, with the
/// reason after the colon. The same shape as `sandbox_gates.rs`'s `// no sandbox worker:`, and
/// for the same reason: a forgetting and a decision look identical from outside the file.
const EXCUSE: &str = concat!("// not a gate", ":");

/// Every `.rs` file under `crates/` and `tools/` the index knows, tracked and — separately —
/// untracked but not ignored, as paths relative to the repository root.
///
/// From git rather than a directory walk, for `workspaces.rs`'s reason: a worktree round's
/// submodules and corpus cache are symlinks into the primary checkout. The untracked list is
/// asked for on its own so that the test can tell a file somebody is still writing from one the
/// tree holds, and treat the two differently.
fn sources(root: &Path, untracked: bool) -> Vec<String> {
    let mut command = Command::new("git");
    command.arg("-C").arg(root).arg("ls-files");
    if untracked {
        command.args(["--others", "--exclude-standard"]);
    }
    let output = command
        .args(["--", "crates/*.rs", "tools/*.rs"])
        .output()
        .expect("git is on the path wherever this workspace builds");
    assert!(
        output.status.success(),
        "the index could not be listed, so this gate cannot say anything"
    );
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The `package --test target` a gate line would use to name `path`, if it has the shape one
/// can name: `<crates|tools>/<package>/tests/<target>.rs` and nothing deeper. A module under
/// `tests/support/` and a unit test under `src/` are `None` — no `--test` line reaches them.
fn gate_name(path: &str) -> Option<String> {
    let mut parts = path.split('/');
    let (members, package, tests, file) =
        (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || !matches!(members, "crates" | "tools") || tests != "tests" {
        return None;
    }
    let target = file.strip_suffix(".rs")?;
    Some(format!("{package} --test {target}"))
}

/// Whether `text` carries the attribute, and — if so — the first reason it gives, for the
/// messages below. `#[cfg_attr(miri, ignore = …)]` starts with `#[cfg_attr` and is not counted:
/// that test runs in the workspace line and is skipped only under miri.
fn ignored_reason(text: &str) -> Option<String> {
    text.lines()
        .map(str::trim)
        .find(|line| line.starts_with(IGNORED))
        .map(|line| {
            line.split_once('"')
                .and_then(|(_, rest)| rest.split_once('"'))
                .map_or_else(
                    || "(no reason given)".to_owned(),
                    |(reason, _)| reason.to_owned(),
                )
        })
}

#[test]
fn every_ignored_test_file_is_named_by_the_sequence_or_says_why_it_is_not() {
    let root = repository_root();
    let sequence = gate_lines(
        &std::fs::read_to_string(root.join("doc/todo/02-every-round.md"))
            .expect("doc/todo/02 is this gate's population"),
    );
    // This file is in the population and carries neither marker as an attribute; skipped by name
    // all the same, so that the statement above stays a fact a reader can check here rather than
    // one that depends on how the constants happen to be spelled.
    let this_file = "tools/conformance/tests/state_sections.rs";

    let mut population = 0_usize;
    let mut named = 0_usize;
    let mut unnamed: Vec<String> = Vec::new();
    let mut spent: Vec<String> = Vec::new();
    for path in sources(root, false) {
        if path == this_file {
            continue;
        }
        let text = std::fs::read_to_string(root.join(&path))
            .unwrap_or_else(|why| panic!("{path} is tracked and could not be read: {why}"));
        let Some(reason) = ignored_reason(&text) else {
            continue;
        };
        population = population.saturating_add(1);
        let excuse = text
            .lines()
            .map(str::trim)
            .find_map(|line| line.strip_prefix(EXCUSE))
            .map(str::trim);
        let in_sequence = gate_name(&path).is_some_and(|name| sequence.contains(&name));
        match (in_sequence, excuse, gate_name(&path)) {
            (true, Some(excuse), _) => spent.push(format!("{path}: {excuse}")),
            (true, None, _) => named = named.saturating_add(1),
            (false, Some(excuse), _) => println!("not a gate, and says why: {path} — {excuse}"),
            (false, None, Some(name)) => unnamed.push(format!(
                "{path} (`-p {name}`, ignored because \"{reason}\")"
            )),
            (false, None, None) => println!(
                "{path} carries an ignored test no `--test` line can name (\"{reason}\"); it runs \
                 only under `--lib -- --ignored`, and the `{EXCUSE}` line saying why it is not a \
                 gate is owed there too — printed rather than failed until the one instance \
                 carries it"
            ),
        }
    }
    for path in sources(root, true) {
        let Ok(text) = std::fs::read_to_string(root.join(&path)) else {
            continue;
        };
        if let Some(reason) = ignored_reason(&text) {
            println!(
                "{path} is not tracked yet and carries an ignored test (\"{reason}\"); it will fail \
                 this check when it is added unless a doc/todo/02 §2 line names it or it carries \
                 a `{EXCUSE}` line"
            );
        }
    }

    assert!(
        population > 5 && named > 5,
        "{population} tracked test files carry `{IGNORED}` and {named} of them are named by \
         doc/todo/02 §2, so this check is measuring nothing — either the index listing or the \
         attribute match stopped working"
    );
    assert!(
        spent.is_empty(),
        "these files say they are not a gate and doc/todo/02 §2 names them, so the excuse has \
         outlived its fact — delete the `{EXCUSE}` line or the gate line: {spent:?}"
    );
    assert!(
        unnamed.is_empty(),
        "these `{IGNORED}`d test files are in no doc/todo/02 §2 gate line and carry no line \
         beginning `{EXCUSE}` — nothing but memory runs them (review 984, Finding 3). Add the gate \
         line, with a `tools/state.sh` section, or the excuse with a reason a reader can check: \
         {unnamed:?}"
    );
}

/// The words of the shell assignment `name="…"` in `script`, which is how `tools/state.sh` writes
/// its `all`, `quick` and `composed` lists — empty where there is none, which the test refuses.
fn section_list(script: &str, name: &str) -> BTreeSet<String> {
    let prefix = format!("{name}=\"");
    script
        .lines()
        .find_map(|line| line.strip_prefix(prefix.as_str()))
        .and_then(|rest| rest.split('"').next())
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

/// Every section a list names is one the script can run, and every section it can run is one a
/// list names.
///
/// A name in `all` or `quick` with no `name) section_…` arm prints "no such section" in the middle
/// of a full run and sets the exit status, which a round reads as a gate failing; an arm in neither
/// `all` nor `composed` is a section `--list` never prints, which is a section nobody runs (the
/// script's own comment on `composed`). `prose` gathers the prose sweeps into one answer (ADR 1451)
/// and is the section this was written beside.
#[test]
fn every_section_a_list_names_is_one_the_script_runs_and_every_one_it_runs_is_listed() {
    let script = std::fs::read_to_string(repository_root().join("tools/state.sh"))
        .expect("tools/state.sh is this check's population");
    let arms: BTreeSet<String> = script
        .lines()
        .filter_map(|line| {
            let (name, body) = line.trim().split_once(") section_")?;
            let named = !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
                && body.ends_with(";;");
            named.then(|| name.to_owned())
        })
        .collect();
    let all = section_list(&script, "all");
    let quick = section_list(&script, "quick");
    let composed = section_list(&script, "composed");
    assert!(
        arms.len() > 20 && all.len() > 20 && !quick.is_empty() && !composed.is_empty(),
        "{} arms, and {} / {} / {} sections in `all` / `quick` / `composed`: the parse is \
         measuring nothing",
        arms.len(),
        all.len(),
        quick.len(),
        composed.len()
    );
    let unrunnable: Vec<&String> = all
        .iter()
        .chain(&quick)
        .chain(&composed)
        .filter(|name| !arms.contains(*name))
        .collect();
    let unlisted: Vec<&String> = arms
        .iter()
        .filter(|name| !all.contains(*name) && !composed.contains(*name))
        .collect();
    assert!(
        unrunnable.is_empty(),
        "tools/state.sh lists sections it has no arm for: {unrunnable:?}"
    );
    assert!(
        unlisted.is_empty(),
        "tools/state.sh runs sections neither `all` nor `composed` names, so `--list` hides them: \
         {unlisted:?}"
    );
    assert!(
        all.contains("prose") && quick.contains("prose"),
        "the prose section is in `all` and `quick` (ADR 1451)"
    );
}

/// What `tools/state.sh --batch-figures` reads off one batch body: its gate line and the sum of its
/// round durations.
fn batch_figures(body: &str) -> String {
    use std::io::Write as _;
    let mut child = Command::new("bash")
        .arg(repository_root().join("tools/state.sh"))
        .arg("--batch-figures")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("bash runs tools/state.sh");
    child
        .stdin
        .take()
        .expect("the child's standard input is piped")
        .write_all(body.as_bytes())
        .expect("the body is written");
    let output = child.wait_with_output().expect("tools/state.sh ends");
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

/// **`tools/state.sh batches` reads a grouped figure whole** (ADR 1756). Since batch sixty-four the
/// batch bodies group a number's digits in threes, with a space or a thin space, and the section took
/// the last group alone: 2 135 s for batch seventy-one's 47 135 s, and no gate line, whose shape had
/// moved too. Calibrated against bodies read by hand: batch seventy-one's (`8b8f86f0`, summed by
/// hand to 47 135 s over six rounds), batch sixty-eight's (`ebe5f2e2`, whose `974 s` beside a
/// session number must not join it, and whose `3 100 s + 1 600 s` is two figures), an ungrouped body
/// of the older shape, and a thin-spaced one. And from batch seventy-four the bodies say `gates
/// green`, which the pattern read as no gate line for eight batches (review 1513 section 1, ADR
/// 1869): batch seventy-four's (`02b035a8`) and batch eighty-one's (`88e5070b`), each of which
/// `tools/state.sh batches` printed as "no gate wall-time line" before.
#[test]
fn the_batches_section_reads_a_grouped_figure_whole() {
    let seventy_one = "Gates: tier 1 \u{2014} fmt 0, clippy 0, nextest 0 (6 814 passed), conformance 0 \
        (421 passed), the fuzz\nworkspace checks; the 33 gates \u{2014} 33 of 33 green, 1 755 s of gate \
        wall time.\n\nRound durations (wall, tool uses): 1450 7 000 s, 277; 1451 7 100 s, 241; \
        1452 6 431 s, 136;\n1453 10 938 s, 149; 1454 6 520 s, 106; 1455 9 146 s, 175.\n\n\
        Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n";
    assert_eq!(
        batch_figures(seventy_one),
        "gates: 33 of 33 green, 1755 s of gate wall time  rounds: 47135 s over 6 figure(s) for 6 round(s)"
    );
    let sixty_eight = "the gates \u{2014} 34 of 35 green at the run (1 792 s of gate wall time).\n\n\
        Round durations (wall, tool uses): 1432 4 300 s, 186; 1433 5 717 s, 233; 1434 3 100 s, 126; \
        1435 974 s, 52; 1436 3 100 s + 1 600 s, 199; 1437 3 580 s, 128.\n";
    assert_eq!(
        batch_figures(sixty_eight),
        "gates: 34 of 35 green at the run (1792 s of gate wall time  rounds: 22371 s over 7 figure(s) for 6 round(s)"
    );
    let ungrouped = "  Gates: 34 of 35 green in the batch run, 1576 s of gate wall time\n\
        Round durations (wall, tool uses): 1389 6020 s, 175; 1390 6319 s, 306.\n";
    assert_eq!(
        batch_figures(ungrouped),
        "gates: 34 of 35 green in the batch run, 1576 s of gate wall time  rounds: 12339 s over 2 figure(s) for 2 round(s)"
    );
    let thin = "33 of 33 green, 1\u{2009}755 s of gate wall time.\n\
        Round durations (wall, tool uses): 1450 7\u{2009}000 s, 277; 1451 10\u{2009}938 s, 241.\n";
    assert_eq!(
        batch_figures(thin),
        "gates: 33 of 33 green, 1755 s of gate wall time  rounds: 17938 s over 2 figure(s) for 2 round(s)"
    );
    let seventy_four = "Gates: tier 1 green (fmt, clippy, nextest 6 847 passed / 45 skipped, conformance, \
        fuzz check); 33 of 33 gates green, 1 836 s of gate wall time; `tools/batch.sh check` clean.\n\n\
        Round durations (wall, tool uses): 1468 4 100 s, 150; 1469 3 000 s, 120.\n";
    assert_eq!(
        batch_figures(seventy_four),
        "gates: 33 of 33 gates green, 1836 s of gate wall time  rounds: 7100 s over 2 figure(s) for 2 round(s)"
    );
    let eighty_one = "Gates: tier 1 green; 34 of 36 gates green at the run, 2 248 s of gate wall time; the \
        two others are timing.\n\nRound durations (wall, tool uses): 1509 12 000 s, 200.\n";
    assert_eq!(
        batch_figures(eighty_one),
        "gates: 34 of 36 gates green at the run, 2248 s of gate wall time  rounds: 12000 s over 1 figure(s) for 1 round(s)"
    );
}

/// **`tools/state.sh batches` counts what a batch commit names outside the tree** (ADR 2242 decision
/// 4), word by word as `evidence.rs` reads its newest records: a quoted path is one path, a word
/// holding both kinds of marker is one, counted under the machine's own directories, `${NAME}` is
/// read as `$NAME`, and a marker on its own names a kind of place and is none. The body is planted,
/// so each count is the one written into it.
#[test]
fn the_batches_section_counts_the_paths_a_body_names_outside_the_tree() {
    use std::io::Write as _;
    let body = "The six arms held against `/home/somebody/scratch/agent/arms-9999/`, and a gate's \
        log is scratchpad/r9999/gates.log. The export worked under \
        /scratch/somebody/worktrees/pdf-viewer-rounds/scratchpad/r9999/export/. The queue is in \
        ${PDF_VIEWER_AGENT}/heavy-walk.log. A path under `/home/`, `${PDF_VIEWER_AGENT}/`, `~/` or \
        `scratchpad/` is never the evidence.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n";
    let mut child = Command::new("bash")
        .arg(repository_root().join("tools/state.sh"))
        .arg("--outside-paths")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("bash runs tools/state.sh");
    child
        .stdin
        .take()
        .expect("the child's standard input is piped")
        .write_all(body.as_bytes())
        .expect("the body is written");
    let output = child.wait_with_output().expect("tools/state.sh ends");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        "outside the tree: 4 path(s) named, 3 under a machine's own directories and 1 under \
         scratchpad/"
    );
}

/// What `tools/state.sh` prints and exits with after one `run` of `script`.
fn one_run(script: &str) -> (Option<i32>, String) {
    one_run_filtered("^gate:", script)
}

/// What `tools/state.sh` prints and exits with after one `run` of `script` under `filter`.
fn one_run_filtered(filter: &str, script: &str) -> (Option<i32>, String) {
    let output = Command::new("bash")
        .arg(repository_root().join("tools/state.sh"))
        .args(["--run-one", "a gate", filter, "--", "sh", "-c", script])
        .output()
        .expect("bash runs tools/state.sh");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
    )
}

/// **A clock gate that judged nothing is neither green nor a failure, and says so by name**
/// (review 2346, Q03; ADR 3958, ADR 8101). The turn gate's "33 figures banded, 0 judged" exited 0
/// and the train read it as a pass; `not_judged.rs` now fails that one test with a `the run is NOT
/// JUDGED` message, and this is what the script makes of the run. The other tests of the binary
/// ran, and one of them failing beside it makes the run a failure (review 2387, Y24): a sibling's
/// failure is never folded into a verdict of "judged nothing". A bare `NOT JUDGED` line — one
/// figure's — never stands for the run's.
#[test]
fn a_gate_that_judged_nothing_is_named_not_judged_and_a_sibling_failure_is_not_hidden() {
    let unjudged = "echo \"thread 'gate' panicked at gate.rs:1:1:\"; \
                    echo 'gate: the run is NOT JUDGED — 0 of 33 judged'";
    let (code, said) = one_run(&format!(
        "{unjudged}; echo 'test result: FAILED. 2 passed; 1 failed; 0 ignored'; exit 101"
    ));
    assert_eq!(code, Some(3), "{said}");
    assert!(
        said.contains("✗ the gate exited 101: NOT JUDGED"),
        "the section names it: {said}"
    );

    let (code, said) = one_run(&format!(
        "{unjudged}; echo 'test result: FAILED. 1 passed; 2 failed; 0 ignored'; exit 101"
    ));
    assert_eq!(
        code,
        Some(101),
        "a sibling that failed beside it fails the run: {said}"
    );
    assert!(
        !said.contains("✗ the gate exited 101: NOT JUDGED"),
        "{said}"
    );

    let (code, said) = one_run(
        "echo 'gate: NOT JUDGED — one figure'; \
         echo 'test result: FAILED. 0 passed; 1 failed; 0 ignored'; exit 101",
    );
    assert_eq!(
        code,
        Some(101),
        "one figure's line is not the run's: {said}"
    );

    let (code, said) = one_run("echo 'gate: 2 outside'; exit 3");
    assert_eq!(code, Some(3), "{said}");
    assert!(
        !said.contains("NOT JUDGED"),
        "a 3 with no NOT JUDGED line is a failure: {said}"
    );

    let (code, said) = one_run("echo 'gate: 33 judged'");
    assert_eq!(code, Some(0), "{said}");
}

/// **A gate that failed says why, whatever its section's filter keeps** (ADR 4749, after ADR 4730).
/// One case per shape of filter `tools/state.sh` uses: a test runner's summary line, under which a
/// failing test's name and its panic were dropped; a gate's own report lines, beside which an
/// assertion's panic was dropped; and a command that printed no reason at all, whose last lines
/// stand in for one. A green run prints no more than its filter keeps.
#[test]
fn a_failed_gate_says_why_whatever_its_filter_keeps() {
    // A test runner's summary, with libtest's and nextest's own failure lines and a Cargo error.
    let (code, said) = one_run_filtered(
        "test result|Summary",
        "printf 'test a ... FAILED\\n\\nthread '\\''a'\\'' panicked at src/a.rs:3:5:\\n\
         the worker program `pdf-media-worker` is not built\\nnote: run with \\n\
         test result: FAILED. 1 passed; 1 failed\\n        FAIL [ 120.002s] viewer-ui b\\n\
         error: test failed\\n'; exit 101",
    );
    assert_eq!(code, Some(101), "{said}");
    // The heading echoes the command, so the reasons are read below their own line.
    let (_, said) = said
        .split_once("the gate said why:")
        .unwrap_or_else(|| panic!("the reasons have their line: {said}"));
    for reason in [
        "test a ... FAILED",
        "panicked at src/a.rs:3:5:",
        "the worker program `pdf-media-worker` is not built",
        "FAIL [ 120.002s] viewer-ui b",
        "error: test failed",
    ] {
        assert!(
            said.contains(reason),
            "the reason {reason:?} is said: {said}"
        );
    }
    assert!(
        !said.contains("note: run with"),
        "a panic's note is not a reason: {said}"
    );

    // A gate's own report lines, every one inside its band, and an assertion elsewhere.
    let (code, said) = one_run_filtered(
        "^gate:",
        "echo 'gate: 0 outside'; echo 'thread main panicked at gate.rs:9:1:'; \
         echo 'the profile was not written'; exit 101",
    );
    assert_eq!(code, Some(101), "{said}");
    assert!(said.contains("the profile was not written"), "{said}");

    // No line of any reason's shape: the command's last lines stand in.
    let (code, said) =
        one_run_filtered("^gate:", "echo 'gate: 0 outside'; echo 'Killed'; exit 137");
    assert_eq!(code, Some(137), "{said}");
    assert!(
        said.contains("no line says why") && said.contains("Killed"),
        "{said}"
    );

    // The reasons are bounded, and the rest counted.
    let (_, said) = one_run_filtered(
        "^gate:",
        "echo 'gate: 20 failed'; for n in $(seq 1 20); do echo \"test t$n ... FAILED\"; done; exit 1",
    );
    assert!(
        said.contains("test t16 ... FAILED") && !said.contains("test t17 ... FAILED"),
        "{said}"
    );
    assert!(said.contains("and 4 more such line(s)"), "{said}");

    // A green run reads as its filter keeps it.
    let (code, said) =
        one_run_filtered("^gate:", "echo 'gate: 0 outside'; echo 'test x ... FAILED'");
    assert_eq!(code, Some(0), "{said}");
    assert!(!said.contains("said why"), "{said}");
    assert_eq!(
        said.matches("test x ... FAILED").count(),
        1,
        "the heading's alone: {said}"
    );
}
