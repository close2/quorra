//! `tools/slow-release.sh` releases only what ADR 7997 (the owner's A2460) releases.
//!
//! The script reads `pdf-model`'s corpus walk and answers, for each `slow` entry, whether it holds
//! a merge. Its counting half needs `main`'s build and `perf`, which no test here makes; what is
//! held here is the half that decides before counting: a run that failed for anything but slow
//! entries is not offered to it, an entry the walk read at a quiet machine holds without a build,
//! and the line the walk prints is the line the script reads.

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

/// A walk's output written where the script can read it, and a build home it must not touch.
struct Walk {
    directory: PathBuf,
}

impl Walk {
    fn new(name: &str, output: &str) -> Self {
        let directory =
            std::env::temp_dir().join(format!("slow-release-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("a temporary directory");
        std::fs::write(directory.join("walk.log"), output).expect("the walk's output is written");
        Self { directory }
    }

    fn release(&self) -> Output {
        Command::new("bash")
            .arg(repository_root().join("tools/slow-release.sh"))
            .arg(self.directory.join("walk.log"))
            .env("SLOW_RELEASE_HOME", self.directory.join("home"))
            .current_dir(repository_root())
            .output()
            .expect("bash runs tools/slow-release.sh")
    }

    /// Whether the script started building `main`'s arm, which a decision before counting never does.
    fn built(&self) -> bool {
        self.directory.join("home").exists()
    }
}

impl Drop for Walk {
    fn drop(&mut self) {
        // Best effort: a directory left in the temporary tree is not a test failure.
        drop(std::fs::remove_dir_all(&self.directory));
    }
}

#[test]
fn a_run_that_failed_for_something_else_is_not_offered_for_release() {
    let walk = Walk::new(
        "other",
        "  slow: ContentStreamNoCycleType3insideType3.pdf: 45.8 s at load 52.30\n\
         thread 'the_corpus_opens_interprets_and_rasterises' panicked: documents that cannot be opened\n",
    );
    let output = walk.release();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(2), "{stdout}");
    assert!(
        stdout.contains("was not held by slow entries alone"),
        "{stdout}"
    );
    assert!(!walk.built());
}

#[test]
fn an_entry_read_at_a_quiet_machine_holds_without_a_build() {
    let walk = Walk::new(
        "quiet",
        "  slow: ContentStreamNoCycleType3insideType3.pdf: 31.2 s at load 4.10\n\
         held by slow entries alone: tools/slow-release.sh reads each (ADR 7997)\n",
    );
    let output = walk.release();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{stdout}");
    assert!(
        stdout
            .contains("ContentStreamNoCycleType3insideType3.pdf: held — walk 31.2 s at load 4.10"),
        "{stdout}"
    );
    assert!(
        stdout.contains("slow-release: 0 released, 1 held (ADR 7997)"),
        "{stdout}"
    );
    assert!(
        !walk.built(),
        "a load of ten or under decides before anything is built"
    );
}

#[test]
fn an_entry_whose_load_the_walk_could_not_read_holds() {
    let walk = Walk::new(
        "unread",
        "  slow: a.pdf: 40.0 s at load unread\n\
         held by slow entries alone: tools/slow-release.sh reads each (ADR 7997)\n",
    );
    let output = walk.release();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{stdout}");
    assert!(stdout.contains("a.pdf: held"), "{stdout}");
    assert!(!walk.built());
}

/// The walk's `Slow` prints the line the script's pattern reads, and the marker the script asks
/// for; a reworded line would leave every entry unread, and every run held for no reason it names.
#[test]
fn the_walk_prints_the_lines_the_script_reads() {
    let walk = std::fs::read_to_string(repository_root().join("crates/pdf-model/tests/corpus.rs"))
        .expect("the corpus walk is in the tree");
    let script = std::fs::read_to_string(repository_root().join("tools/slow-release.sh"))
        .expect("the script is in the tree");
    assert!(walk.contains(r#""slow: {}: {:.1} s at load {load}","#));
    assert!(
        walk.contains(
            r#""held by slow entries alone: tools/slow-release.sh reads each (ADR 7997)""#
        )
    );
    assert!(script.contains(r"slow:\ (.+):\ ([0-9.]+)\ s\ at\ load\ ([^ ]+)$"));
    assert!(script.contains("'^held by slow entries alone'"));
}
