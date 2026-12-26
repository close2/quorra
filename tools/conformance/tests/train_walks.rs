//! `tools/batch.sh gates --train` runs every walk a tree owes, leaves out only what the tree cannot
//! have changed, and says which is which.
//!
//! Not a conformance question; it lives here for `batch.rs`'s reason: a guard broken by an edit
//! should fail the round that broke it rather than the merge that trusts it. `ignored_tests.rs`
//! holds the list whole; this holds the choosing (ADR 10310).
//!
//! The script is the tree's own, with its gate lines replaced by five over a throwaway workspace:
//! `top` is built from `low`, `side` from neither, and `worker` is a program the walks start. `cargo`
//! and the lock's wrapper are stand-ins that write down what they were asked to run.

#![expect(
    clippy::expect_used,
    reason = "test code: a throwaway repository that cannot be made has not found a defect"
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repository_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("the manifest directory of a workspace member has two ancestors")
}

const LINES: &str = "    run build-worker cargo build --profile gates -p worker --bins
    run build-shown cargo build --release -p shown --bins
    run t2-top cargo test --profile gates -p top --test walk -- --ignored --nocapture
    run t2-side cargo test --profile gates -p side --test walk -- --ignored --nocapture
    run t3-render_raster cargo test --release -p side --test device -- --ignored --nocapture
    run t2-script_corpus cargo test --profile gates -p side --test long -- --ignored --nocapture
";

/// A cargo that answers `metadata` itself and otherwise writes its words down: a test whose name
/// stands in `red` fails, and one in `edits` changes the tree while it runs.
const CARGO: &str = r#"#!/bin/bash
base=__BASE__
[ "$1" = metadata ] && exec "$REAL_CARGO" "$@"
echo "$*" >> "$base/ran"
[ "$1" = test ] || exit 0
case "$*" in *"$(cat "$base/edits" 2> /dev/null || echo nothing)"*) echo "// edited" >> side/src/lib.rs ;; esac
case "$*" in *"$(cat "$base/red" 2> /dev/null || echo nothing)"*) echo "test result: FAILED. 0 passed; 1 failed"; exit 101 ;; esac
echo "test result: ok. 1 passed; 0 failed"
"#;

/// The lock's wrapper: it runs the command and says what the real one says last.
const BOUNDED: &str = r#"#!/bin/bash
[ "$1" = --task-budget ] && { ulimit -u | sed 's/unlimited/8192/'; exit; }
echo "bounded $*" >> __BASE__/ran
while [ "$1" != -- ]; do shift; done; shift
"$@"; rc=$?
echo "bounded: exit $rc after 7s; peak 1.25 GiB resident over the process tree"
exit $rc
"#;

struct Train {
    base: PathBuf,
}

impl Drop for Train {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

impl Train {
    fn new(name: &str) -> Self {
        let base = std::env::temp_dir().join(format!("train-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let train = Self { base };
        for (package, needs) in [
            ("low", ""),
            ("top", "low = { path = \"../low\" }"),
            ("side", ""),
            ("worker", ""),
            ("shown", ""),
        ] {
            train.write(
                &format!("{package}/Cargo.toml"),
                &format!(
                    "[package]\nname = \"{package}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n\
                     [dependencies]\n{needs}\n"
                ),
            );
            train.write(&format!("{package}/src/lib.rs"), "//! A crate.\n");
            train.write(&format!("{package}/tests/walk.rs"), "//! A walk.\n");
        }
        train.write(
            "Cargo.toml",
            "[workspace]\nresolver = \"3\"\nmembers = [\"low\", \"top\", \"side\", \"worker\", \"shown\"]\n",
        );
        train.write("doc/adr/0001-a-decision.md", "A decision.\n");
        for tool in ["places.sh", "owed-walks.py", "state.sh"] {
            train.write(&format!("tools/{tool}"), &real(tool));
        }
        let script = real("batch.sh");
        let (before, rest) = script
            .split_once("    run build-sandbox ")
            .expect("gates() begins with the worker's build");
        let last = rest
            .rfind("\n    run ")
            .expect("gates() runs more than one line");
        let after = rest
            .get(last.saturating_add(1)..)
            .and_then(|rest| rest.split_once('\n'))
            .map(|(_, after)| after)
            .expect("a line ends");
        train.write(
            "tools/batch.sh",
            &format!(
                "{before}{}{after}",
                LINES.trim_start_matches(' ').replacen("run", "    run", 1)
            ),
        );
        let here = train.base.to_string_lossy().into_owned();
        train.write("tools/bounded.sh", &BOUNDED.replace("__BASE__", &here));
        fs::create_dir_all(train.base.join("bin")).expect("a directory for the stand-in");
        fs::write(
            train.base.join("bin/cargo"),
            CARGO.replace("__BASE__", &here),
        )
        .expect("the stand-in cargo");
        for program in ["bin/cargo", "repo/tools/bounded.sh", "repo/tools/batch.sh"] {
            let made = Command::new("chmod")
                .arg("+x")
                .arg(train.base.join(program))
                .status();
            assert!(
                made.is_ok_and(|status| status.success()),
                "{program} was not made runnable"
            );
        }
        train.git(&["init", "-q", "-b", "round-1"]);
        train.commit();
        train
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.base.join("repo").join(path);
        fs::create_dir_all(path.parent().expect("a file is in a directory")).expect("a directory");
        fs::write(path, text).expect("a file of the throwaway repository");
    }

    fn git(&self, arguments: &[&str]) {
        let done = Command::new("git")
            .arg("-C")
            .arg(self.base.join("repo"))
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.invalid",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(arguments)
            .output()
            .expect("git runs");
        assert!(done.status.success(), "git {arguments:?}: {}", said(&done));
    }

    fn commit(&self) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", "a train"]);
    }

    /// The file a stand-in reads, set or taken away.
    fn plant(&self, name: &str, words: Option<&str>) {
        let path = self.base.join(name);
        match words {
            Some(words) => fs::write(path, words).expect("a word for the stand-in"),
            None => fs::remove_file(path).expect("the word was planted"),
        }
    }

    /// `tools/batch.sh gates <mode>`: its exit status, what it printed, and what `cargo` ran.
    fn gates(&self, mode: &str) -> (Option<i32>, String, Vec<String>) {
        let _ = fs::remove_file(self.base.join("ran"));
        let path = format!(
            "{}:{}",
            self.base.join("bin").display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let done = Command::new("bash")
            .arg(self.base.join("repo/tools/batch.sh"))
            .args(["gates", mode])
            .env("PATH", path)
            .env("REAL_CARGO", env!("CARGO"))
            .env("CARGO_NET_OFFLINE", "true")
            .env("BATCH_WORKTREE", self.base.join("repo"))
            .env("BATCH_GATES_LOG", self.base.join("gates.log"))
            .env("WALK_STANDING", self.base.join("standing.tsv"))
            .env("PDF_VIEWER_GPU_LOCK", self.base.join("gpu.lock"))
            .output()
            .expect("bash runs the script");
        let ran = fs::read_to_string(self.base.join("ran")).unwrap_or_default();
        let ran = ran
            .lines()
            .filter(|line| line.starts_with("test ") || line.starts_with("build "))
            .map(|line| {
                let words: Vec<&str> = line.split_whitespace().collect();
                let after = |flag: &str| {
                    words
                        .windows(2)
                        .find(|pair| pair.first() == Some(&flag))
                        .and_then(|pair| pair.get(1))
                };
                match after("--test") {
                    Some(test) => format!("{} {test}", after("-p").unwrap_or(&"?")),
                    None => format!("build {}", after("-p").unwrap_or(&"?")),
                }
            })
            .collect();
        (done.status.code(), said(&done), ran)
    }
}

fn real(tool: &str) -> String {
    fs::read_to_string(repository_root().join("tools").join(tool)).expect("the tree's own tool")
}

fn said(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

/// One train after another over one record: all of it, nothing, what a change reaches, and a walk
/// that went red until it is green.
#[test]
fn a_train_runs_what_its_tree_can_have_changed_and_nothing_it_leaves_out_is_unsaid() {
    let train = Train::new("owed");
    let everything = [
        "build worker",
        "top walk",
        "side walk",
        "build shown",
        "side device",
    ];
    let (code, text, ran) = train.gates("--train");
    assert_eq!(
        ran, everything,
        "no walk has a green, so all are owed: {text}"
    );
    assert_eq!(
        code,
        Some(3),
        "the week's walk is due, which is not a train that owes nothing: {text}"
    );
    assert!(
        text.contains("t2-script_corpus") && text.contains("due"),
        "{text}"
    );
    let (code, text, ran) = train.gates("--week");
    assert_eq!(
        (code, ran.as_slice()),
        (
            Some(0),
            ["build worker".to_owned(), "side long".to_owned()].as_slice()
        ),
        "{text}"
    );

    // The same tree owes nothing, and so does one that changed only what no walk reads.
    let (code, text, ran) = train.gates("--train");
    assert_eq!((code, ran.len()), (Some(0), 0), "{text}");
    train.write("doc/adr/0002-another.md", "Another.\n");
    train.write("low/tests/walk.rs", "//! Another package's test.\n");
    train.write("top/tests/other.rs", "//! Another target of its own.\n");
    train.commit();
    let (code, text, ran) = train.gates("--train");
    assert_eq!((code, ran.len()), (Some(0), 0), "{text}");
    assert!(text.contains("4 left out with a reason"), "{text}");

    // The same file once the walk takes it in as a module.
    train.write("top/tests/walk.rs", "//! A walk.\n\nmod other;\n");
    train.gates("--train");
    train.write("top/tests/other.rs", "//! A module of the walk.\n");
    let (code, text, ran) = train.gates("--train");
    assert_eq!(
        (code, ran),
        (
            Some(0),
            vec!["build worker".to_owned(), "top walk".to_owned()]
        ),
        "{text}"
    );

    // A crate the walk is built from, uncommitted, and then one that everything is built from.
    train.write("low/src/lib.rs", "//! A crate, changed.\n");
    let (code, text, ran) = train.gates("--train");
    assert_eq!(
        (code, ran),
        (
            Some(0),
            vec!["build worker".to_owned(), "top walk".to_owned()]
        ),
        "{text}"
    );
    train.write("worker/src/lib.rs", "//! A program the walks start.\n");
    train.commit();
    let (_, text, ran) = train.gates("--train");
    assert_eq!(ran, ["build worker", "top walk", "side walk"], "{text}");

    // Red: the exit says so, the line is printed, and the next train owes it though nothing changed.
    train.plant("red", Some("-p side --test walk"));
    train.write("side/src/lib.rs", "//! Broken.\n");
    let (code, text, _) = train.gates("--train");
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("RED") && text.contains("t2-side"), "{text}");
    train.commit();
    let (code, text, ran) = train.gates("--train");
    assert_eq!(
        (code, ran.last().map(String::as_str)),
        (Some(1), Some("side walk")),
        "{text}"
    );
    train.plant("red", None);
    let (code, text, _) = train.gates("--train");
    assert_eq!(code, Some(0), "{text}");
}

/// A module that only a crate's unit tests compile is in no other package's walk.
#[test]
fn a_module_under_cfg_test_owes_no_walk_of_another_package() {
    let train = Train::new("unit-tests");
    train.gates("--week");
    // A module only the unit tests of a crate it is built from compile, and the same module once
    // the crate itself takes it in.
    train.write(
        "low/src/lib.rs",
        "//! A crate.\n\n#[cfg(test)]\n#[path = \"kept.rs\"]\nmod kept;\n",
    );
    train.write("low/src/kept.rs", "//! Unit tests.\n");
    train.gates("--train");
    train.write("low/src/kept.rs", "//! Unit tests, changed.\n");
    let (code, text, ran) = train.gates("--train");
    assert_eq!((code, ran.len()), (Some(0), 0), "{text}");
    train.write("low/src/lib.rs", "//! A crate.\n\nmod kept;\n");
    train.gates("--train");
    train.write("low/src/kept.rs", "//! A module of the crate.\n");
    let (code, text, ran) = train.gates("--train");
    assert_eq!(
        (code, ran),
        (
            Some(0),
            vec!["build worker".to_owned(), "top walk".to_owned()]
        ),
        "{text}"
    );
}

/// The graphics card's hang marker holds the walk that opens the card, a file edited under a walk
/// leaves its green to no tree, and a listing runs nothing.
#[test]
fn a_held_walk_stays_owed_and_a_tree_that_moved_has_no_green() {
    let train = Train::new("held");
    train.plant("gpu.lock.pdf-viewer-hung", Some(""));
    let (code, text, ran) = train.gates("--list");
    assert_eq!(
        (code, ran.len()),
        (Some(0), 0),
        "a listing ran something: {text}"
    );
    let (_, text, ran) = train.gates("--train");
    assert_eq!(ran, ["build worker", "top walk", "side walk"], "{text}");
    assert!(
        text.contains("t3-render_raster") && text.contains("held"),
        "{text}"
    );
    train.plant("gpu.lock.pdf-viewer-hung", None);
    let (_, text, ran) = train.gates("--train");
    assert_eq!(
        ran,
        ["build shown", "side device"],
        "only the held walk is owed: {text}"
    );

    train.plant("edits", Some("-p side --test walk"));
    train.write("side/src/lib.rs", "//! A crate, changed.\n");
    train.gates("--train");
    train.plant("edits", None);
    let (_, text, ran) = train.gates("--train");
    assert!(
        ran.contains(&"side walk".to_owned()),
        "a walk its tree moved under was taken for green: {text}"
    );
}
