//! No wait for the device in this crate's source is unbounded (ADR 7118): every poll that
//! blocks names `DEVICE_WAIT`, so a wedged device is a typed refusal instead of a window that
//! freezes at close. The spellings refused are the two wgpu gives an unbounded wait,
//! `PollType::wait_indefinitely()` and a `Wait` whose `timeout` is `None`; test modules are
//! read too, because a test that hangs on a wedged device hangs the suite.

// Test-file lint policy as in the crate's other tests.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;

/// Every `.rs` file under `dir`, recursively.
fn sources(dir: &Path, into: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("the source directory reads") {
        let path = entry.expect("an entry reads").path();
        if path.is_dir() {
            sources(&path, into);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            into.push(path);
        }
    }
}

#[test]
fn every_device_wait_names_its_bound() {
    let mut files = Vec::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    assert_ne!(files.len(), 0, "the crate has source files to read");
    let unbounded: Vec<String> = files
        .iter()
        .flat_map(|file| {
            let text = std::fs::read_to_string(file).expect("a source file reads");
            text.lines()
                .enumerate()
                .filter(|(_, line)| {
                    line.contains("wait_indefinitely") || line.contains("timeout: None")
                })
                .map(|(index, _)| format!("{}:{}", file.display(), index + 1))
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(
        unbounded.is_empty(),
        "unbounded device waits: {unbounded:?}"
    );
}
