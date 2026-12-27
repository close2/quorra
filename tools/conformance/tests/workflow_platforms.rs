//! What the workflows say and run on each system is what the tree holds for that system.
//!
//! Not a conformance question, and it lives here for the reason `sandbox_gates.rs` does: this is
//! the crate whose gates read the repository's own files rather than a PDF.
//!
//! Two things rot in a workflow without turning anything red (ADR 9786):
//!
//! - **What a published archive's `README` says.** It is text inside a shell step, so the day a
//!   system gains a confinement, or a program is ported, the sentence that said otherwise stays. A
//!   person choosing whether to open a hostile file reads that sentence and nothing else.
//! - **Which Windows tests run.** A test under `#[cfg(windows)]` is not compiled on the machine that
//!   writes it, so one no Windows job names passes everywhere by running nowhere.
//!
//! Both are read as text. No YAML reader is in the tree, and the two shapes read here, a job's key
//! at two spaces and a step's dash at six, are the workflows' own throughout.

#![expect(
    clippy::expect_used,
    reason = "test code: a gate that cannot read its own workspace has not found a defect"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The repository root, two levels above this crate's manifest.
fn repository_root() -> &'static Path {
    // `CARGO_MANIFEST_DIR` is `<root>/tools/conformance`; a workspace member always has two
    // ancestors, which is the only way this test runs.
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("the manifest directory of a workspace member has two ancestors")
}

/// A file of the tree, by its path from the root.
fn read(path: &str) -> String {
    std::fs::read_to_string(repository_root().join(path)).expect("the file is in the tree")
}

/// A system a snapshot is made for: how its target triples name it, how prose does, the module of
/// `pdf-sandbox` that confines a worker there, and the layers that module lays on.
struct System {
    /// The part of a target triple that is this system's.
    triple: &'static str,
    /// The name a sentence calls it by.
    name: &'static str,
    /// The suffix of `crates/pdf-sandbox/src/lockdown_<module>.rs`.
    module: &'static str,
    /// What a sentence about its confinement has to name.
    layers: &'static [&'static str],
}

/// The three systems a snapshot is made for.
const SYSTEMS: [System; 3] = [
    System {
        triple: "-linux-",
        name: "Linux",
        module: "linux",
        layers: &["seccomp-BPF", "Landlock"],
    },
    System {
        triple: "-apple-",
        name: "macOS",
        module: "macos",
        layers: &["Seatbelt"],
    },
    System {
        triple: "-windows-",
        name: "Windows",
        module: "windows",
        layers: &["job object", "win32k", "restricted token", "AppContainer"],
    },
];

/// A workflow's lines without its comments, which nobody who unpacks an archive reads, joined with
/// one space so that a sentence wrapped over two lines is one sentence.
fn prose(workflow: &str) -> String {
    workflow
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with('#'))
        .flat_map(str::split_whitespace)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Each snapshot row's target and the programs it ships.
fn shipped(workflow: &str) -> BTreeMap<String, BTreeSet<String>> {
    let mut target = None;
    let mut rows = BTreeMap::new();
    for line in workflow.lines().map(str::trim) {
        if let Some(named) = line.strip_prefix("target: ") {
            target = Some(named.trim().to_owned());
        } else if let Some(bins) = line.strip_prefix("bins: ")
            && let Some(target) = target.take()
        {
            let bins = bins.split_whitespace().map(str::to_owned).collect();
            rows.insert(target, bins);
        }
    }
    rows
}

/// The sentence the packaging step's `case "$target"` chooses for `system`, or nothing.
fn confinement_sentence<'a>(prose: &'a str, system: &System) -> Option<&'a str> {
    let arm = format!("*{}*) confinement=\"", system.triple);
    let (_, rest) = prose.split_once(&arm)?;
    rest.split_once('"').map(|(sentence, _)| sentence)
}

/// What a workflow says of a system that the tree contradicts: a denial of a confinement a module
/// lays on, and a program called absent where the snapshot's own row ships it.
fn contradictions(
    workflow: &str,
    rows: &BTreeMap<String, BTreeSet<String>>,
    confined: &[&System],
) -> Vec<String> {
    let prose = prose(workflow);
    let mut found = Vec::new();
    if !confined.is_empty() && prose.to_lowercase().contains("no kernel confinement") {
        found.push("it says a build has no kernel confinement".to_owned());
    }
    // A clause ends at a semicolon as well as at a full stop: "it is absent on Windows; and the two
    // native hosts" speaks of two sets of programs.
    for clause in prose.split([';', '.']) {
        for system in &SYSTEMS {
            if !clause.contains(&format!("absent on {}", system.name)) {
                continue;
            }
            for (target, bins) in rows {
                if !target.contains(system.triple) {
                    continue;
                }
                for word in clause.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')) {
                    if bins.contains(word) {
                        found.push(format!(
                            "it says {word} is absent on {}, and {target} ships it",
                            system.name
                        ));
                    }
                }
            }
        }
    }
    found
}

/// The systems whose module in `pdf-sandbox` confines a worker.
fn confined_systems() -> Vec<&'static System> {
    SYSTEMS
        .iter()
        .filter(|system| {
            repository_root()
                .join(format!(
                    "crates/pdf-sandbox/src/lockdown_{}.rs",
                    system.module
                ))
                .is_file()
        })
        .collect()
}

/// **A published archive says what confines a worker on its own system, and says nothing the tree
/// contradicts** (3213-E10, ADR 9786). The macOS and Windows archives said "NO kernel confinement"
/// after both had one, and that `pdf-vfs-worker` was absent from the Windows archive that ships it.
#[test]
fn a_published_archive_says_what_confines_a_worker_on_its_system() {
    let ci = read(".github/workflows/ci.yml");
    let rows = shipped(&ci);
    let confined = confined_systems();
    assert_eq!(
        confined.len(),
        SYSTEMS.len(),
        "a system a snapshot is made for lost its module in pdf-sandbox"
    );
    for path in [".github/workflows/ci.yml", ".github/workflows/snapshot.yml"] {
        let found = contradictions(&read(path), &rows, &confined);
        assert!(found.is_empty(), "{path}: {found:#?}");
    }

    let said = prose(&ci);
    for target in rows.keys() {
        let system = SYSTEMS
            .iter()
            .find(|system| target.contains(system.triple))
            .unwrap_or_else(|| panic!("{target} is a system this check does not know"));
        let sentence = confinement_sentence(&said, system)
            .unwrap_or_else(|| panic!("{target}'s README says nothing of what confines a worker"));
        for layer in system.layers {
            assert!(
                sentence.contains(layer),
                "{target}'s README does not name the {layer}: {sentence}"
            );
        }
        for other in SYSTEMS.iter().filter(|other| other.name != system.name) {
            for layer in other.layers {
                assert!(
                    !sentence.contains(layer),
                    "{target}'s README names the {layer}, which is {}'s: {sentence}",
                    other.name
                );
            }
        }
    }
}

/// A person grants the `AppContainer` once, by `quorra-print --install`, to the workers
/// `shipped-workers.txt` names (ADR 10612). So the list is the Windows archive's workers, no more and
/// no fewer, and each program of the tree's that is a worker is either in it or named here: a worker
/// added later cannot be left without its container by nobody noticing.
#[test]
fn the_workers_an_install_grants_are_those_the_windows_archive_ships() {
    let list = read("crates/print-windows/src/confined/shipped-workers.txt");
    let granted: BTreeSet<String> = list
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_owned)
        .collect();
    let rows = shipped(&read(".github/workflows/ci.yml"));
    let workers: BTreeSet<String> = rows
        .iter()
        .find(|(target, _)| target.contains("-windows-"))
        .map(|(_, bins)| bins)
        .expect("a snapshot is made for Windows")
        .iter()
        .filter(|name| name.ends_with("-worker"))
        .cloned()
        .collect();
    assert_eq!(granted, workers, "the grant's list and the Windows archive");

    // A worker is a program whose name says so, by its source file or by its manifest.
    let mut built = BTreeSet::new();
    for parent in ["crates", "tools"] {
        for package in entries(&repository_root().join(parent)) {
            for file in entries(&package.join("src/bin")) {
                if let Some(name) = file.file_stem().and_then(|name| name.to_str())
                    && name.ends_with("-worker")
                {
                    built.insert(name.to_owned());
                }
            }
            let manifest = std::fs::read_to_string(package.join("Cargo.toml")).unwrap_or_default();
            for section in manifest.split("[[bin]]").skip(1) {
                let name = section
                    .lines()
                    .map(str::trim)
                    .take_while(|line| !line.starts_with('['))
                    .find_map(|line| line.strip_prefix("name = \""))
                    .and_then(|rest| rest.split('"').next());
                if let Some(name) = name.filter(|name| name.ends_with("-worker")) {
                    built.insert(name.to_owned());
                }
            }
        }
    }
    assert_eq!(
        built, granted,
        "a worker the tree builds that no install would grant, or one it no longer builds"
    );
}

/// Every archive for Windows that ships a worker says how a person grants it its container (3433-C08,
/// ADR 10689): the one with `quorra-print` by that program's `--install`, and the window's, which has
/// no such program, by the command `--install` runs, on each worker it copies in.
#[test]
fn each_windows_archive_that_ships_a_worker_says_how_to_grant_it() {
    let ci = read(".github/workflows/ci.yml");
    let rows = shipped(&ci);
    let (_, programs) = rows
        .iter()
        .find(|(target, _)| target.contains("-windows-"))
        .expect("a snapshot is made for Windows");
    assert!(programs.contains("quorra-print"), "{programs:?}");
    let windows = SYSTEMS
        .iter()
        .find(|system| system.name == "Windows")
        .expect("one of the three");
    let said = prose(&ci);
    let sentence = confinement_sentence(&said, windows).expect("its README says what confines");
    assert!(
        sentence.contains("quorra-print.exe --install"),
        "{sentence}"
    );

    // The SID as the crate that checks the grant names it.
    let confined = read("crates/print-windows/src/confined/mod.rs");
    let package = confined
        .split_once("pub const ANY_PACKAGE: &str = \"")
        .and_then(|(_, rest)| rest.split_once('"'))
        .map(|(sid, _)| sid)
        .expect("the SID a worker is granted to");
    let (_, job) = ci
        .split_once("\n  snapshot-window:\n")
        .expect("the window's archive has a job");
    let (_, rest) = job
        .split_once("for name in ")
        .expect("it copies programs in by name");
    let (copied, rest) = rest.split_once(';').expect("the list ends");
    let workers: Vec<&str> = copied
        .split_whitespace()
        .filter(|name| name.ends_with("-worker.exe"))
        .collect();
    assert!(!workers.is_empty(), "the window ships no worker: {copied}");
    let (_, readme) = rest.split_once("<<TXT\n").expect("it writes a README");
    let (readme, _) = readme
        .split_once("\n          TXT\n")
        .expect("the README ends");
    for worker in workers {
        let command = format!("icacls {worker} /grant \"*{package}:(RX)\"");
        assert!(
            readme.lines().any(|line| line.trim() == command),
            "the window's README does not say `{command}`: {readme}"
        );
    }
}

/// The reader of an archive's sentences finds both false ones it was written for, and passes the true
/// ones beside them.
#[test]
fn the_reader_finds_a_denied_confinement_and_a_program_called_absent() {
    let rows = BTreeMap::from([
        (
            "x86_64-pc-windows-msvc".to_owned(),
            BTreeSet::from(["pdf-vfs-worker".to_owned()]),
        ),
        ("aarch64-apple-darwin".to_owned(), BTreeSet::new()),
    ]);
    let confined: Vec<&System> = SYSTEMS.iter().collect();
    let denied = "  confinement=\"This build has NO kernel\n  confinement: they are Linux's.\"";
    assert_eq!(contradictions(denied, &rows, &confined).len(), 1);
    assert!(
        contradictions(denied, &rows, &[]).is_empty(),
        "where nothing confines a worker the sentence is true"
    );
    let absent = "quorrafs is Linux's; pdf-vfs-worker needs a socket, so it is absent\non Windows;";
    assert_eq!(contradictions(absent, &rows, &confined).len(), 1);
    for true_sentence in [
        "quorrafs is absent on Windows.",
        "pdf-vfs-worker is absent on macOS.",
        "pdf-vfs-worker is here. quorrafs is absent on Windows.",
        "# This build has no kernel confinement",
    ] {
        assert!(
            contradictions(true_sentence, &rows, &confined).is_empty(),
            "{true_sentence}"
        );
    }
}

/// One step of a workflow: its `if:` where it has one, and everything it says outside comments.
struct Step {
    /// The condition, empty where the step always runs.
    condition: String,
    /// The step's lines, joined.
    text: String,
}

/// The steps of every job that a Windows runner takes, named outright or as a row of its matrix.
fn windows_steps(workflow: &str) -> Vec<Step> {
    let mut jobs: Vec<Vec<&str>> = Vec::new();
    let mut inside = false;
    for line in workflow.lines() {
        if line.trim_start().starts_with('#') || line.trim().is_empty() {
            continue;
        }
        if !line.starts_with(' ') {
            inside = line.trim_end() == "jobs:";
        } else if inside && line.starts_with("  ") && !line.starts_with("   ") {
            jobs.push(Vec::new());
        } else if inside && let Some(job) = jobs.last_mut() {
            job.push(line);
        }
    }
    jobs.iter()
        .filter(|job| {
            job.iter().any(|line| {
                let line = line.trim().trim_start_matches("- ");
                line == "os: windows-latest" || line == "runs-on: windows-latest"
            })
        })
        .flat_map(|job| {
            let mut steps: Vec<Step> = Vec::new();
            for line in job {
                if line.starts_with("      - ") {
                    steps.push(Step {
                        condition: String::new(),
                        text: String::new(),
                    });
                }
                if let Some(step) = steps.last_mut() {
                    let said = line.trim().trim_start_matches("- ");
                    if let Some(condition) = said.strip_prefix("if: ") {
                        condition.clone_into(&mut step.condition);
                    }
                    step.text.push_str(said);
                    step.text.push('\n');
                }
            }
            steps
        })
        .filter(|step| {
            // A condition that names a system names the only one the step runs on; the workflows
            // write none that excludes one.
            let condition = &step.condition;
            !(condition.contains("runner.os ==") || condition.contains("matrix.target =="))
                || condition.contains("Windows")
                || condition.contains("-windows-")
        })
        .collect()
}

/// One `cargo test` command: the packages, the test targets and the features it names.
#[derive(Default)]
struct TestRun {
    /// `-p`.
    packages: BTreeSet<String>,
    /// `--test`; empty together with [`TestRun::narrowed`] false means every target.
    tests: BTreeSet<String>,
    /// `--features`.
    features: BTreeSet<String>,
    /// Whether a selector other than `--test` leaves the integration tests out.
    narrowed: bool,
}

impl TestRun {
    /// Whether this command runs the integration test `test` of `package`, which needs `features`.
    fn runs(&self, package: &str, test: &str, features: &BTreeSet<String>) -> bool {
        self.packages.contains(package)
            && (self.tests.contains(test) || (self.tests.is_empty() && !self.narrowed))
            && features.iter().all(|feature| {
                self.features.contains(feature)
                    || self.features.contains(&format!("{package}/{feature}"))
            })
    }
}

/// The `cargo test` commands the Windows jobs run, one a line.
fn windows_test_runs(workflow: &str) -> Vec<TestRun> {
    windows_steps(workflow)
        .iter()
        .flat_map(|step| step.text.lines())
        .filter_map(|line| {
            let line = line.strip_prefix("run: ").unwrap_or(line);
            line.strip_prefix("cargo test ")
        })
        .map(|arguments| {
            let mut run = TestRun::default();
            // What follows `--` is the test programs' own and selects no target.
            let mut words = arguments
                .split_whitespace()
                .take_while(|word| *word != "--");
            while let Some(word) = words.next() {
                match word {
                    "-p" => run.packages.extend(words.next().map(str::to_owned)),
                    "--test" => run.tests.extend(words.next().map(str::to_owned)),
                    "--features" => run.features.extend(
                        words
                            .next()
                            .into_iter()
                            .flat_map(|list| list.split(','))
                            .map(str::to_owned),
                    ),
                    "--lib" | "--bins" | "--bin" | "--doc" | "--examples" => run.narrowed = true,
                    _ => {}
                }
            }
            run
        })
        .collect()
}

/// Whether an integration test's source holds something only Windows compiles.
fn holds_a_windows_test(source: &str) -> bool {
    source
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("#[cfg(") || line.starts_with("#![cfg("))
        .any(|line| {
            (line.contains("(windows") || line.contains(" windows") || line.contains("\"windows\""))
                && !line.contains("not(windows)")
                && !line.contains("not(target_os = \"windows\")")
        })
}

/// The features a whole test file is gated on.
fn features_it_needs(source: &str) -> BTreeSet<String> {
    source
        .lines()
        .filter_map(|line| line.trim().strip_prefix("#![cfg(feature = \""))
        .filter_map(|rest| rest.split_once('"'))
        .map(|(feature, _)| feature.to_owned())
        .collect()
}

/// The paths a directory holds, in order.
fn entries(directory: &Path) -> Vec<PathBuf> {
    let Ok(listing) = std::fs::read_dir(directory) else {
        // A crate without a `tests` directory has no integration test.
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = listing
        .map(|entry| entry.expect("a directory of the tree lists").path())
        .collect();
    paths.sort();
    paths
}

/// **Every integration test only Windows compiles is one a Windows job runs** (3213-E09,
/// ADR 9786). The script worker's and the media worker's proofs that every layer of their
/// confinement is on were written under `#[cfg(windows)]` and named by no step, so nothing had
/// reported them.
///
/// The population is derived: every file in every member's `tests` directory. A crate's directory
/// and its package have one name throughout this workspace.
#[test]
fn every_windows_only_integration_test_is_run_by_a_windows_job() {
    let runs = windows_test_runs(&read(".github/workflows/ci.yml"));
    let mut found = 0_usize;
    let mut unrun = Vec::new();
    for parent in ["crates", "tools"] {
        for member in entries(&repository_root().join(parent)) {
            let package = member
                .file_name()
                .expect("a listed path has a name")
                .to_string_lossy()
                .into_owned();
            for file in entries(&member.join("tests")) {
                if file.extension().is_none_or(|extension| extension != "rs") {
                    continue;
                }
                let source = std::fs::read_to_string(&file).expect("a test file is readable");
                if !holds_a_windows_test(&source) {
                    continue;
                }
                found += 1;
                let test = file
                    .file_stem()
                    .expect("a source file has a stem")
                    .to_string_lossy();
                let features = features_it_needs(&source);
                if !runs.iter().any(|run| run.runs(&package, &test, &features)) {
                    unrun.push(format!("{package} --test {test} {features:?}"));
                }
            }
        }
    }
    assert!(
        found > 0,
        "no Windows-only integration test was found, so this check read nothing"
    );
    assert!(
        unrun.is_empty(),
        "compiled only on Windows and run by no Windows job of ci.yml: {unrun:#?}"
    );
}

/// The reader of the test above, over a planted workflow: a command counts where a Windows runner
/// takes its step, selects the target and turns on the feature the file needs.
#[test]
fn the_reader_counts_only_what_a_windows_runner_runs() {
    let workflow = "\
on:
  push:
jobs:
  linux:
    runs-on: ubuntu-latest
    steps:
      - run: cargo test -p elsewhere
  # a comment between two jobs
  platforms:
    strategy:
      matrix:
        include:
          - os: windows-latest
          - os: macos-latest
    steps:
      - name: Every target
        run: cargo test -p whole -p second
      - name: Not here
        if: runner.os == 'macOS'
        run: cargo test -p seatbelt
      - name: Named targets
        if: ${{ !cancelled() && runner.os == 'Windows' }}
        run: cargo test -p narrow --test one --features engine -- --test two
      - name: No integration test
        run: |
          cargo test -p narrow --lib
";
    let runs = windows_test_runs(workflow);
    let none = BTreeSet::new();
    let engine = BTreeSet::from(["engine".to_owned()]);
    let run = |package: &str, test: &str, features: &BTreeSet<String>| {
        runs.iter().any(|run| run.runs(package, test, features))
    };
    assert!(run("whole", "any", &none));
    assert!(run("second", "any", &none));
    assert!(
        !run("whole", "any", &engine),
        "the feature is not turned on"
    );
    assert!(run("narrow", "one", &engine));
    assert!(
        !run("narrow", "two", &none),
        "after `--` nothing is selected"
    );
    assert!(!run("elsewhere", "any", &none), "a Linux job's");
    assert!(!run("seatbelt", "any", &none), "a macOS step's");

    assert!(holds_a_windows_test("#![cfg(windows)]"));
    assert!(holds_a_windows_test("    #[cfg(target_os = \"windows\")]"));
    assert!(holds_a_windows_test(
        "#[cfg(all(windows, feature = \"x\"))]"
    ));
    assert!(!holds_a_windows_test("#[cfg(not(windows))]"));
    assert!(!holds_a_windows_test("//! `#![cfg(windows)]`"));
}
