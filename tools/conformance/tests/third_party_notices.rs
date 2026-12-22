//! Every package a release archive's programs link has its notice in the archive.
//!
//! `tools/third-party-notices.py` writes `THIRD-PARTY-NOTICES` beside `NOTICE` in each snapshot
//! archive, from `Cargo.lock`, for the binaries `ci.yml`'s snapshot matrix names: each package's
//! own licence files, or the upstream files `data/third-party-notices/index.toml` supplies where the
//! published source holds none (review 2364 D06, ADRs 6877 and 6878). This file holds four things:
//! that every target the matrix names has a notice for every shipped package and that the index
//! names nothing no archive ships; that a package without one is refused by name, planted rather
//! than assumed (trap 13); that each library the script adds to a target's roots is one `ci.yml`
//! builds; and that the snapshot's packaging runs the script and the `WinUI` folder carries its file.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a gate that cannot run `python3` or read its own workflow has not found a \
              defect, and reporting that as one would be worse than stopping"
)]

use std::path::Path;
use std::process::{Command, Output};

fn repository_root() -> &'static Path {
    // `CARGO_MANIFEST_DIR` is `<root>/tools/conformance`, so two levels up is the root. This
    // cannot fail for a crate that is in the workspace, which is the only way this test runs.
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("the manifest directory of a workspace member has two ancestors")
}

fn read(relative: &str) -> String {
    std::fs::read_to_string(repository_root().join(relative))
        .unwrap_or_else(|error| panic!("{relative} is readable: {error}"))
}

/// Every `target:` of the snapshot matrix, read as the script reads it: a `target:` line followed
/// within five lines by a `bins:` line.
fn snapshot_targets() -> Vec<String> {
    let ci = read(".github/workflows/ci.yml");
    let lines: Vec<&str> = ci.lines().collect();
    lines
        .iter()
        .enumerate()
        .filter_map(|(index, line)| {
            let target = line.trim().strip_prefix("target: ")?;
            lines
                .iter()
                .skip(index.saturating_add(1))
                .take(5)
                .any(|following| following.trim().starts_with("bins:"))
                .then(|| target.to_owned())
        })
        .collect()
}

fn notices(arguments: &[&str]) -> Output {
    Command::new("python3")
        .args(["-I", "-B"])
        .arg(repository_root().join("tools/third-party-notices.py"))
        .args(arguments)
        .current_dir(repository_root())
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .output()
        .expect("python3 runs tools/third-party-notices.py")
}

#[test]
fn every_shipped_package_of_every_snapshot_target_has_its_notice() {
    let targets = snapshot_targets();
    assert_eq!(
        targets.len(),
        3,
        "the snapshot matrix names three targets: {targets:?}"
    );
    let mut arguments = vec!["--check"];
    for target in &targets {
        arguments.extend(["--target", target.as_str()]);
    }
    let output = notices(&arguments);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "a shipped package has no notice, or the index names what no archive ships:\n{stdout}\n{stderr}"
    );
    for target in &targets {
        assert!(
            stdout.contains(&format!("third-party notices for {target}: ")),
            "{target} was not checked:\n{stdout}"
        );
    }
}

/// The calibration: tiny-skia is BSD-3-Clause, linked into every window, and carries its own
/// `LICENSE`; hidden, the check must fail and name it, or a clean answer above says nothing.
#[test]
fn a_shipped_package_without_a_notice_is_refused_by_name() {
    let output = notices(&[
        "--check",
        "--target",
        "x86_64-unknown-linux-gnu",
        "--without-licence-of",
        "tiny-skia",
    ]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success(),
        "the planted gap passed:\n{stderr}"
    );
    assert!(
        stderr.contains("tiny-skia ") && stderr.contains("no licence file"),
        "the refusal does not name the planted package:\n{stderr}"
    );
}

#[test]
fn each_library_the_script_adds_is_one_ci_builds() {
    let script = read("tools/third-party-notices.py");
    let ci = read(".github/workflows/ci.yml");
    let block = script
        .split_once("LIBRARIES = {")
        .and_then(|(_, rest)| rest.split_once('}'))
        .map(|(block, _)| block)
        .expect("the script spells its libraries as `LIBRARIES = {...}`");
    let libraries: Vec<&str> = block
        .lines()
        .filter_map(|line| line.split_once(':').map(|(_, names)| names))
        .flat_map(|names| names.split('"').skip(1).step_by(2))
        .collect();
    assert!(!libraries.is_empty(), "no library read out of:\n{block}");
    for library in libraries {
        assert!(
            ci.contains(&format!("cargo build --release -p {library}")),
            "the script adds {library} to an archive's roots, and ci.yml builds no such package"
        );
    }
}

#[test]
fn the_snapshot_packaging_writes_the_file_and_the_window_folder_carries_it() {
    let ci = read(".github/workflows/ci.yml");
    assert!(
        ci.contains(
            "tools/third-party-notices.py --target \"$target\" --out \"$stage/THIRD-PARTY-NOTICES\""
        ),
        "the snapshot's Package step does not write THIRD-PARTY-NOTICES"
    );
    assert!(
        ci.contains(
            "for name in pdf-sandbox-worker.exe LICENSE LICENSE-EPSG LICENSE-ESRI NOTICE \
             THIRD-PARTY-NOTICES; do"
        ),
        "the WinUI folder does not copy every licence and THIRD-PARTY-NOTICES from the Windows \
         archive"
    );
}

/// **The coordinate-system table travels with the terms it is carried under** (ADR 9406): the
/// EPSG Dataset's terms and the Apache License of Esri's datum names are each in the tree, named by
/// the generated table and by `NOTICE`, and copied into every snapshot archive.
#[test]
fn the_carried_registry_and_esris_names_travel_with_their_licences() {
    let ci = read(".github/workflows/ci.yml");
    assert!(
        ci.contains("cp LICENSE LICENSE-EPSG LICENSE-ESRI NOTICE \"$stage\"/"),
        "the snapshot's Package step does not copy both of the table's licences"
    );
    let table = read("crates/pdf-model/src/geospatial/epsg/dataset.rs");
    let notice = read("NOTICE");
    for (file, words) in [
        ("LICENSE-EPSG", "EPSG Dataset Terms of Use"),
        (
            "LICENSE-ESRI",
            "Apache License\n                           Version 2.0, January 2004",
        ),
        (
            "LICENSE-ESRI",
            "Copyright (c) 2010-2018 Environmental Systems Research Institute, Inc.",
        ),
    ] {
        assert!(read(file).contains(words), "{file} does not hold {words:?}");
        assert!(table.contains(file), "dataset.rs does not name {file}");
        assert!(notice.contains(file), "NOTICE does not name {file}");
    }
}
