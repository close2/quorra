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
