//! `doc/crate-map.md` has one row for each workspace member, and no row for anything else but the
//! two non-members it names.
//!
//! Not a conformance question, and it lives here for `sandbox_gates.rs`'s reason: this is the crate
//! whose gates read the repository's own files rather than a PDF.
//!
//! The map's own preamble says the population is `cargo metadata --no-deps`'s and that a missing
//! row is "found by comparing the two, which is one command and cannot miss any". No gate ran that
//! command, and two members that decode or play a document's media in a process of their own —
//! `pdf-media-worker` and `quorra-sound` — had no row, which is exactly what a reader opening the
//! map for the sandbox needs to find (2365-B04). This is the command, run every round.
//!
//! A row's first column names a member by its package name or by its directory, as the map has
//! always done for the tools (`tools/conformance`); `kio/` and `hosts/windows/` are rows that are
//! deliberately not members (ADRs 0869, 2054).

#![expect(
    clippy::expect_used,
    reason = "test code: a gate that cannot run `cargo metadata` over its own workspace has not \
              found a defect"
)]

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

/// The rows that are not members, each named in the map's preamble with its ADR.
const NON_MEMBERS: [&str; 2] = ["kio/", "hosts/windows/"];

/// The repository root, two levels above this crate's manifest.
fn repository_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("the manifest directory of a workspace member has two ancestors")
}

/// The code span that opens the first column of every row of the map's tables — the crate, with
/// whatever the cell says after it (`` `kio/` (not a crate) ``) left off.
fn first_columns(map: &str) -> BTreeSet<String> {
    map.lines()
        .filter_map(|line| line.strip_prefix("| `"))
        .filter_map(|rest| rest.split_once(" | "))
        .filter_map(|(cell, _)| cell.split_once('`'))
        .map(|(name, _)| name.to_owned())
        .collect()
}

/// Every `"manifest_path":"…"` value of a `cargo metadata` document — one per package, since a
/// target carries a `src_path` and not a manifest.
fn manifest_paths(metadata: &str) -> Vec<String> {
    metadata
        .match_indices("\"manifest_path\":\"")
        .filter_map(|(at, marker)| {
            let rest = metadata.get(at.saturating_add(marker.len())..)?;
            rest.split_once('"').map(|(path, _)| path.to_owned())
        })
        .collect()
}

/// The `name` of a manifest's `[package]` table.
fn package_name(manifest: &str) -> Option<String> {
    let mut inside = false;
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            inside = line == "[package]";
            continue;
        }
        if inside
            && let Some(value) = line.strip_prefix("name")
            && let Some(value) = value.trim_start().strip_prefix('=')
        {
            return Some(value.trim().trim_matches('"').to_owned());
        }
    }
    None
}

/// Each member as its package name and its directory relative to the root.
fn members(root: &Path) -> Vec<(String, String)> {
    let output = Command::new(env!("CARGO"))
        .current_dir(root)
        .args([
            "metadata",
            "--no-deps",
            "--format-version",
            "1",
            "--offline",
        ])
        .output()
        .expect("cargo runs");
    assert!(
        output.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    manifest_paths(&String::from_utf8_lossy(&output.stdout))
        .into_iter()
        .map(|manifest| {
            let manifest = Path::new(&manifest);
            let name = package_name(
                &std::fs::read_to_string(manifest).expect("a member's manifest reads"),
            )
            .expect("a member's manifest names its package");
            let directory = manifest
                .parent()
                .and_then(|directory| directory.strip_prefix(root).ok())
                .map_or_default(|directory| directory.display().to_string());
            (name, directory)
        })
        .collect()
}

/// **One row a member, and no row for anything else** (2365-B04).
#[test]
fn the_crate_map_has_a_row_for_every_member_and_for_nothing_else() {
    let root = repository_root();
    let map = std::fs::read_to_string(root.join("doc/crate-map.md"))
        .expect("doc/crate-map.md is in the tree");
    let rows = first_columns(&map);
    let members = members(root);
    assert!(
        members.len() > 40 && rows.len() > 40,
        "{} member(s) and {} row(s) were read, which is fewer than the tree holds — the reading is \
         wrong rather than the map whole",
        members.len(),
        rows.len()
    );
    let unmapped: Vec<&str> = members
        .iter()
        .filter(|(name, directory)| !rows.contains(name) && !rows.contains(directory))
        .map(|(name, _)| name.as_str())
        .collect();
    let named: BTreeSet<&str> = members
        .iter()
        .flat_map(|(name, directory)| [name.as_str(), directory.as_str()])
        .chain(NON_MEMBERS)
        .collect();
    let strangers: Vec<&str> = rows
        .iter()
        .map(String::as_str)
        .filter(|row| !named.contains(row))
        .collect();
    assert!(
        unmapped.is_empty(),
        "a workspace member has no row in doc/crate-map.md — say what it is responsible for and \
         which decision sits in it: {unmapped:?}"
    );
    assert!(
        strangers.is_empty(),
        "doc/crate-map.md has a row for something that is not a member, nor one of the two \
         non-members it names: {strangers:?}"
    );
}

/// Trap 13: the readings above, planted.
#[test]
fn the_readings_take_the_rows_the_manifests_and_the_names() {
    assert_eq!(
        first_columns(
            "| Crate | Does |\n|---|---|\n| `pdf-a` | x |\n| `tools/b` | y |\n\
             | `kio/` (not a crate) | z |\nprose `pdf-c` |\n"
        ),
        BTreeSet::from(["kio/".to_owned(), "pdf-a".to_owned(), "tools/b".to_owned()])
    );
    assert_eq!(
        manifest_paths(
            r#"{"packages":[{"name":"a","targets":[{"src_path":"/r/a/src/lib.rs"}],"manifest_path":"/r/a/Cargo.toml"},{"manifest_path":"/r/b/Cargo.toml"}]}"#
        ),
        ["/r/a/Cargo.toml", "/r/b/Cargo.toml"]
    );
    assert_eq!(
        package_name("[package]\nname = \"pdf-a\"\n[[bin]]\nname = \"other\"\n").as_deref(),
        Some("pdf-a")
    );
}

/// The crates whose row is held to name every large subtree. One so far: review 2312's A03 found
/// `pdf-model`'s row silent on `xfa/`, `media/`, `submission.rs` and `pdfua/`, and ADR 8839 lists
/// the other rows the same reading finds silent, each owed its own restatement before it joins.
const ROWS_THAT_NAME_THEIR_SUBTREES: [&str; 1] = ["pdf-model"];

/// A module holding more than one part in this many of its crate's lines is large enough that a
/// student opening the row for "where does this live" must find it there.
const LARGE: usize = 20;

/// The lines of every `.rs` file under `path`, or of `path` itself where it is one.
fn lines_under(path: &Path) -> usize {
    if path.is_file() {
        return std::fs::read_to_string(path).map_or(0, |text| text.lines().count());
    }
    std::fs::read_dir(path).map_or(0, |entries| {
        entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|p| p.is_dir() || p.extension().is_some_and(|e| e == "rs"))
            .map(|p| lines_under(&p))
            .sum()
    })
}

/// Whether `text` holds `word` with no identifier character on either side.
fn names(text: &str, word: &str) -> bool {
    let identifier = |c: char| c.is_ascii_alphanumeric() || c == '_';
    text.match_indices(word).any(|(at, _)| {
        let before = text.get(..at).and_then(|t| t.chars().next_back());
        let after = text
            .get(at.saturating_add(word.len())..)
            .and_then(|t| t.chars().next());
        !before.is_some_and(identifier) && !after.is_some_and(identifier)
    })
}

/// The top-level modules of the crate whose sources are `src` that hold more than one part in
/// [`LARGE`] of its lines and that `row` does not name, smallest name first.
fn unnamed_large_modules(row: &str, src: &Path) -> Vec<String> {
    let total = lines_under(src);
    let mut modules: BTreeSet<String> = BTreeSet::new();
    if let Ok(entries) = std::fs::read_dir(src) {
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if !matches!(stem, "lib" | "main" | "bin")
                && (path.is_dir() || path.extension().is_some_and(|e| e == "rs"))
            {
                modules.insert(stem.to_owned());
            }
        }
    }
    modules
        .into_iter()
        .filter(|module| {
            let lines = lines_under(&src.join(format!("{module}.rs")))
                .saturating_add(lines_under(&src.join(module)));
            lines.saturating_mul(LARGE) > total && !names(row, module)
        })
        .collect()
}

/// **A row names what its crate holds** (2312-A03): every top-level module over one part in
/// [`LARGE`] of the crate's lines is named in the crate's `doc/crate-map.md` row.
#[test]
fn a_crates_row_names_every_large_subtree() {
    let root = repository_root();
    let map = std::fs::read_to_string(root.join("doc/crate-map.md")).expect("the crate map");
    for crate_name in ROWS_THAT_NAME_THEIR_SUBTREES {
        let opening = format!("| `{crate_name}` |");
        let row = map
            .lines()
            .find(|line| line.starts_with(&opening))
            .expect("the crate has a row");
        let unnamed = unnamed_large_modules(row, &root.join("crates").join(crate_name).join("src"));
        assert!(
            unnamed.is_empty(),
            "`{crate_name}`'s row in doc/crate-map.md names none of {unnamed:?}, each over one \
             part in {LARGE} of the crate's lines"
        );
    }
}

/// Trap 13: the word reading, planted.
#[test]
fn a_module_is_named_as_a_word_and_not_inside_one() {
    assert!(names("`xfa/` is the PDF half", "xfa"));
    assert!(!names("`xfa_form::layout`", "xfa"));
    assert!(!names("intermediate", "media"));
    assert!(names("clause 13's media", "media"));
}
