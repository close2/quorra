//! No window's program prints a line a terminal could obey: each is printed by
//! [`viewer_host::say!`] or [`viewer_host::tell!`], or passes its words through
//! [`viewer_host::untrusted`] in the same statement (ADR 10443).
//!
//! A line carries a document's words more often than it looks: an error quotes a name, a note a
//! field, a file's path is whoever's who made the file. Reading the sources is what holds it, since
//! a test of one line says nothing of the next one written. The command line programs, which do not
//! link this crate, are held by their own (ADR 10413).

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "a source that cannot be read stops the test, and its places are within one file"
)]

use std::path::{Path, PathBuf};

/// The sources read: the three windows' programs, and what they share.
const READ: [&str; 5] = [
    "viewer-ui/src",
    "viewer-gtk/src",
    "viewer-qt/src",
    "viewer-host/src",
    "viewer-confined/src",
];

/// What prints raw, a part of a path and why it may.
const EXEMPT: [(&str, &str); 5] = [
    ("tests", "a test's own words, to whoever runs it"),
    ("deep_names.rs", "a test's own words, to whoever runs it"),
    ("viewer-host/src/terminal.rs", "the two macros"),
    (
        "viewer-confined/src/bin/pdf-view-worker.rs",
        "a worker's standard error is the pipe its host reads and escapes (`pdf_sandbox`)",
    ),
    (
        "viewer-ui/src/bin/quorra/arguments.rs",
        "`print!` of the notices this program carries, a file of its own release",
    ),
];

fn sources(under: &Path, into: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(under).expect("a crate has its sources") {
        let path = entry.expect("the directory lists").path();
        if path.is_dir() {
            sources(&path, into);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            into.push(path);
        }
    }
}

/// The statements of `source` that print with the standard library's macros and name no escape,
/// each by its line. One with no placeholder prints this program's own words, as its usage is. What a file's own test module prints is not the program's.
fn raw_lines(source: &str) -> Vec<usize> {
    let program = source.split("#[cfg(test)]\nmod ").next().unwrap_or(source);
    let mut found = Vec::new();
    for (at, _) in program.match_indices("print") {
        let macro_starts = if program[..at].ends_with('e') {
            at - 1
        } else {
            at
        };
        let called = ["print!(", "println!("]
            .iter()
            .any(|call| program[at..].starts_with(call));
        let line_starts = program[..at].rfind('\n').map_or(0, |end| end + 1);
        let before = program[line_starts..macro_starts].trim_start();
        let part_of_a_name = before
            .chars()
            .next_back()
            .is_some_and(|last| last.is_alphanumeric() || matches!(last, '_' | '`'));
        if !called || part_of_a_name || before.starts_with("//") {
            continue;
        }
        let statement = &program[at..];
        let statement = &statement[..statement.find(");\n").unwrap_or(statement.len())];
        if statement.contains('{') && !statement.contains("untrusted::") {
            found.push(program[..at].matches('\n').count() + 1);
        }
    }
    found
}

/// The reading itself: what it must refuse and what it must let by.
#[test]
fn a_raw_line_is_found_and_an_escaped_one_is_not() {
    assert_eq!(raw_lines("fn a() {\n    eprintln!(\"{name}\");\n}"), [2]);
    assert_eq!(raw_lines("x(|| println!(\"{name}\"));\n"), [1]);
    assert_eq!(raw_lines("println!(\"usage\");\n"), [0_usize; 0]);
    assert_eq!(
        raw_lines("say!(\"{name}\");\n// eprintln!(\"x\");\n"),
        [0_usize; 0]
    );
    assert_eq!(
        raw_lines("eprintln!(\n    \"{}\",\n    untrusted::lines(said)\n);\n"),
        [0_usize; 0]
    );
}

#[test]
fn every_line_a_window_prints_is_escaped() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the crates stand beside each other");
    let mut files = Vec::new();
    for under in READ {
        sources(&crates.join(under), &mut files);
    }
    assert!(files.len() > 100, "the sources are read: {}", files.len());
    let mut raw = Vec::new();
    for path in files {
        let named = path
            .strip_prefix(crates)
            .expect("a source is under the crates")
            .to_string_lossy()
            .replace('\\', "/");
        if EXEMPT.iter().any(|(part, _)| named.contains(part)) {
            continue;
        }
        let source = std::fs::read_to_string(&path).expect("a source is text");
        raw.extend(
            raw_lines(&source)
                .into_iter()
                .map(|line| format!("{named}:{line}")),
        );
    }
    assert!(
        raw.is_empty(),
        "printed as they came, not through `viewer_host::say!` or `tell!`: {raw:#?}"
    );
}
