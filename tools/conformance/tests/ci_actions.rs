//! Every action a workflow runs is named by a commit, and CI's token reads and does not write.
//!
//! Not a conformance question, and it lives here for `sandbox_gates.rs`'s reason: this is the crate
//! whose gates read the repository's own files rather than a PDF.
//!
//! # What it guards
//!
//! A tag is a name its owner can move. The jobs in `.github/workflows/ci.yml` build the binaries
//! `snapshot.yml` publishes, and the cache action restores the very target directory a release is
//! linked from, so an action whose tag moved would run inside the build a person downloads
//! (2364-D08). Each `uses:` therefore names a forty-digit commit, with the release it was taken
//! from in a comment beside it for the reader and for whoever moves it; ADR 7736 says who that is
//! and how. A local action (`./…`) is this tree's own and is read with it.
//!
//! The token: `ci.yml` declares `permissions:` at its top, so the jobs that run third-party code
//! hold a token that can read the repository and nothing more. `snapshot.yml`, which publishes,
//! declares its own, job by job.

#![expect(
    clippy::expect_used,
    reason = "test code: a gate that cannot read the workflows it is about has not found a defect"
)]

use std::path::Path;

/// The repository root, two levels above this crate's manifest.
fn repository_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("the manifest directory of a workspace member has two ancestors")
}

/// Why one `uses:` line does not pin its action, or `None` where it does.
fn unpinned(line: &str) -> Option<String> {
    let rest = line
        .trim()
        .trim_start_matches("- ")
        .strip_prefix("uses:")?
        .trim();
    if rest.starts_with("./") {
        return None;
    }
    let (reference, comment) = match rest.split_once(" #") {
        Some((reference, comment)) => (reference.trim(), comment.trim()),
        None => (rest, ""),
    };
    let Some((_, commit)) = reference.rsplit_once('@') else {
        return Some(format!("`{reference}` names no version at all"));
    };
    if commit.len() != 40 || !commit.chars().all(|digit| digit.is_ascii_hexdigit()) {
        return Some(format!(
            "`{reference}` is a name its owner can move, not a commit"
        ));
    }
    if comment.is_empty() {
        return Some(format!(
            "`{reference}` says nothing of the release it was taken from"
        ));
    }
    None
}

/// Whether a workflow declares `permissions:` at its top level, outside every job.
fn declares_permissions(workflow: &str) -> bool {
    workflow
        .lines()
        .any(|line| line.starts_with("permissions:"))
}

/// **Every action is named by a commit, with its release beside it** (2364-D08, ADR 7736), and
/// CI's token is read-only.
#[test]
fn every_action_a_workflow_runs_is_pinned_to_a_commit() {
    let directory = repository_root().join(".github/workflows");
    let mut found = Vec::new();
    let mut read = 0_usize;
    for entry in std::fs::read_dir(&directory).expect("the workflows are in the tree") {
        let path = entry.expect("a directory entry").path();
        if path.extension().is_none_or(|extension| extension != "yml") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("a workflow reads");
        for (index, line) in text.lines().enumerate() {
            if line.trim().trim_start_matches("- ").starts_with("uses:") {
                read = read.saturating_add(1);
            }
            if let Some(why) = unpinned(line) {
                found.push(format!(
                    "{}:{}: {why}",
                    path.file_name()
                        .map_or_default(|name| name.to_string_lossy()),
                    index.saturating_add(1)
                ));
            }
        }
    }
    assert!(
        read > 30,
        "only {read} `uses:` line(s) were read, which is fewer than the workflows hold — the \
         reading is wrong rather than the workflows clean"
    );
    assert!(
        found.is_empty(),
        "an action is named by something its owner can move. Pin it to the commit its release \
         names (`gh api repos/<owner>/<repo>/commits/<tag> --jq .sha`), with the release in a \
         comment beside it:\n  {}",
        found.join("\n  ")
    );
    let ci = std::fs::read_to_string(directory.join("ci.yml")).expect("ci.yml is in the tree");
    assert!(
        declares_permissions(&ci),
        "ci.yml declares no `permissions:`, so its token has the repository's default"
    );
}

/// Trap 13: the reading above, planted both ways.
#[test]
fn a_tag_a_branch_and_a_bare_commit_are_each_named() {
    for (line, said) in [
        ("      - uses: actions/checkout@v5", "can move"),
        ("        uses: dtolnay/rust-toolchain@stable", "can move"),
        (
            "      - uses: actions/checkout@fbc6f3992d24b796d5a048ff273f7fcc4a7b6c09",
            "says nothing of the release",
        ),
        ("      - uses: actions/checkout", "no version"),
    ] {
        let why = unpinned(line).unwrap_or_default();
        assert!(why.contains(said), "{line:?} was said as {why:?}");
    }
    for line in [
        "      - uses: actions/checkout@fbc6f3992d24b796d5a048ff273f7fcc4a7b6c09 # v5.1.0",
        "        uses: ./.github/actions/local",
        "      - run: echo uses: nothing",
    ] {
        assert_eq!(unpinned(line), None, "{line:?} is pinned or is no action");
    }
    assert!(declares_permissions(
        "name: x\npermissions:\n  contents: read\njobs:\n"
    ));
    assert!(!declares_permissions(
        "name: x\njobs:\n  a:\n    permissions:\n      contents: write\n"
    ));
}
