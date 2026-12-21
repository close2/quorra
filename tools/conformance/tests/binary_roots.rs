//! Every binary root under `crates/` forbids `unsafe`, as every library root that touches PDF bytes
//! does.
//!
//! `CLAUDE.md` principle 3 makes `#![forbid(unsafe_code)]` compiler-enforced rather than a
//! convention, and a binary is a crate of its own: the attribute on a package's `lib.rs` does not
//! reach `src/main.rs` or `src/bin/*.rs`. Three program roots that read documents carried none, so a
//! bare `unsafe {}` block added to any of them compiled and passed every gate (2307-S11, ADR 9219).
//! This is the command that finds the next one.
//!
//! One root is named rather than held: `viewer-qt`'s `quorra-qt` binds Qt through C++, writes
//! `#![deny(unsafe_code)]`, and lifts it only where `crates/viewer-qt/tests/unsafe_position.rs`
//! allows a lift. `deny` and that sweep together are its rule; `forbid` could not be lifted at all.

#![expect(
    clippy::expect_used,
    reason = "test code: a gate that cannot list or read its own repository's sources has not found \
              a defect"
)]

use std::path::{Path, PathBuf};

/// The repository root, two levels above this crate's manifest.
fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("tools/conformance sits two levels below the repository root")
        .to_path_buf()
}

/// The binary roots that answer to a rule of their own, each beside the file that holds it.
const NAMED: &[(&str, &str)] = &[(
    "crates/viewer-qt/src/bin/quorra-qt.rs",
    "crates/viewer-qt/tests/unsafe_position.rs",
)];

/// Every `src/main.rs` and `src/bin/*.rs` of every package under `crates/`, relative to the root.
fn binary_roots(root: &Path) -> Vec<String> {
    let mut roots = Vec::new();
    let packages = std::fs::read_dir(root.join("crates")).expect("the crates directory");
    for package in packages {
        let source = package
            .expect("an entry of the crates directory")
            .path()
            .join("src");
        let main = source.join("main.rs");
        if main.is_file() {
            roots.push(main);
        }
        if let Ok(bins) = std::fs::read_dir(source.join("bin")) {
            for bin in bins {
                let path = bin.expect("an entry of a bin directory").path();
                if path.extension().is_some_and(|extension| extension == "rs") {
                    roots.push(path);
                }
            }
        }
    }
    let mut relative: Vec<String> = roots
        .iter()
        .filter_map(|path| path.strip_prefix(root).ok())
        .map(|path| path.to_string_lossy().replace('\\', "/"))
        .collect();
    relative.sort();
    relative
}

/// Whether a crate root carries the inner attribute on a line of its own.
fn forbids_unsafe(text: &str) -> bool {
    text.lines()
        .any(|line| line.trim() == "#![forbid(unsafe_code)]")
}

#[test]
fn every_binary_root_forbids_unsafe_or_is_named_with_its_rule() {
    let root = repository_root();
    let roots = binary_roots(&root);
    assert!(
        roots.len() >= 10,
        "the sweep found {} binary roots under crates/, too few for it to have read the tree",
        roots.len()
    );
    let mut missing = Vec::new();
    for path in &roots {
        if NAMED.iter().any(|(named, _)| named == path) {
            continue;
        }
        let text = std::fs::read_to_string(root.join(path)).expect("a binary root reads");
        if !forbids_unsafe(&text) {
            missing.push(path.clone());
        }
    }
    for (named, rule) in NAMED {
        assert!(
            roots.iter().any(|path| path == named),
            "{named} is named as answering to {rule}, and is no longer a binary root"
        );
        assert!(root.join(rule).is_file(), "{named}'s rule {rule} is gone");
    }
    assert!(
        missing.is_empty(),
        "binary roots without #![forbid(unsafe_code)] (CLAUDE.md principle 3; a binary is a crate \
         of its own, so its library's attribute does not reach it): {missing:?}"
    );
}

#[test]
fn the_check_reads_the_attribute_and_not_a_mention_of_it() {
    assert!(forbids_unsafe(
        "//! a root\n\n#![forbid(unsafe_code)]\n\nfn main() {}\n"
    ));
    assert!(!forbids_unsafe(
        "//! says `#![forbid(unsafe_code)]` in prose\n#![deny(unsafe_code)]\n"
    ));
}
