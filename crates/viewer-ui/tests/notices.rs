//! The attribution this binary is obliged to carry, checked by this tree because nothing else
//! can.
//!
//! `cargo deny check licenses` reads Cargo metadata. **It cannot see vendored data**, so the
//! fourteen font programs compiled into this binary are invisible to it — and those are the ones
//! whose licences place an obligation on a *binary* distribution rather than on a source one.
//! BSD-3-Clause's second condition is the one with teeth: a redistribution in binary form must
//! reproduce the copyright notice, the conditions and the disclaimer "in the documentation
//! and/or other materials provided with the distribution", and a program with no such material
//! is not distributing them.
//!
//! So the check is a test of our own, and what it checks is the thing that actually decays: a
//! font added to `data/` without a line in `NOTICE`.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a missing notice must fail loudly, and naming the file it is missing \
              for is what makes the failure useful"
)]

use std::path::{Path, PathBuf};

/// The repository root, from this crate's manifest.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The `NOTICE` the binary carries, read from the same file `--licences` prints.
fn notice() -> String {
    std::fs::read_to_string(root().join("NOTICE")).expect("NOTICE is committed at the root")
}

#[test]
fn every_vendored_font_is_named_in_the_notice() {
    let dir = root().join("data/standard-fonts");
    let notice = notice();
    let mut checked = 0;
    for entry in std::fs::read_dir(&dir).expect("data/standard-fonts exists") {
        let path = entry.expect("a readable directory entry").path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        // Only the font programs. The licence texts, the provenance note and the digests are
        // *about* them and are named in the notice as files rather than one by one.
        let extension = path
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or_default();
        if !matches!(extension, "pfb" | "ttf") {
            continue;
        }
        // By file name, not by family. A family glob would let a fifth Liberation weight arrive
        // under a line that was written about four, and the whole point of this test is the
        // file that gets added without its notice.
        assert!(
            notice.contains(name),
            "{name} is compiled into the binary and NOTICE does not name it"
        );
        checked += 1;
    }
    assert_eq!(checked, 14, "§9.6.2.2's fourteen are what is vendored");
}

/// Adobe's Core 14 AFM files travel with `MustRead.html`, and its paragraph is in `NOTICE` as the
/// file states it: "that the AFM files are not distributed without this file" and "that this
/// paragraph is not modified" are two of its four conditions (ADR 1916). The paragraph is checked
/// against the file itself, so a `NOTICE` that drifted from it fails here; every `.afm` is named by
/// file name, and the bytes are the ones `afm/SHA256SUMS` records.
#[test]
fn the_afm_files_travel_with_their_notice_paragraph_unmodified() {
    const PARAGRAPH: &str = "This file and the 14 PostScript(R) AFM files it accompanies may be \
        used, copied, and distributed for any purpose and without charge, with or without \
        modification, provided that all copyright notices are retained; that the AFM files are \
        not distributed without this file; that all modifications to this file or any of the AFM \
        files are prominently noted in the modified file(s); and that this paragraph is not \
        modified. Adobe Systems has no responsibility or obligation to support the use of the AFM \
        files.";
    let dir = root().join("data/standard-fonts/afm");
    let must_read =
        std::fs::read_to_string(dir.join("MustRead.html")).expect("MustRead.html is beside them");
    assert!(
        must_read.contains(PARAGRAPH),
        "MustRead.html is not Adobe's"
    );
    let notice = notice();
    assert!(
        notice.contains(PARAGRAPH),
        "NOTICE does not carry MustRead.html's paragraph"
    );

    let mut named = 0;
    for entry in std::fs::read_dir(&dir).expect("data/standard-fonts/afm exists") {
        let path = entry.expect("a readable directory entry").path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if path.extension().is_some_and(|extension| extension == "afm") {
            assert!(
                notice.contains(name),
                "{name} is held and NOTICE does not name it"
            );
            named += 1;
        }
    }
    assert_eq!(named, 14, "the Core 14 are fourteen files");

    let sums =
        std::fs::read_to_string(dir.join("SHA256SUMS")).expect("afm/SHA256SUMS is committed");
    let mut checked = 0;
    for line in sums.lines() {
        let Some((expected, name)) = line.split_once("  ") else {
            continue;
        };
        let bytes = std::fs::read(dir.join(name))
            .unwrap_or_else(|error| panic!("{name} is committed: {error}"));
        let digest = <sha2::Sha256 as sha2::Digest>::digest(&bytes);
        let actual = digest.iter().fold(String::new(), |mut text, byte| {
            use std::fmt::Write as _;
            let _ = write!(text, "{byte:02x}");
            text
        });
        assert_eq!(actual, expected, "{name}");
        checked += 1;
    }
    assert_eq!(checked, 15, "the fourteen files and MustRead.html");
}

/// The `CMap`s are named as a set rather than one by one, and the set's size is the assertion.
///
/// 239 file names in `NOTICE` would be a page of noise nobody reads, and BSD-3-Clause asks for
/// the notice and the disclaimer rather than for an inventory. What this checks instead is the
/// thing that decays: that the count in `NOTICE` still matches what is on disk, and that each
/// file carries Adobe's notice inline as Adobe published it — which is the other, stronger way
/// the obligation is met.
#[test]
fn every_vendored_cmap_carries_the_notice_it_was_published_with() {
    let dir = root().join("data/cmaps");
    let notice = notice();
    let mut checked = 0;
    for entry in std::fs::read_dir(&dir).expect("data/cmaps exists") {
        let path = entry.expect("a readable directory entry").path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if matches!(name, "LICENSE_ADOBE" | "SHA256SUMS" | "PROVENANCE.md") {
            continue;
        }
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("{name} is readable: {error}"));
        // The year varies by file — Adobe reissued some of them in 2020 — so the assertion is
        // on the sentence rather than on the date, and on the disclaimer that must travel with
        // it. Pinning the year would have been a test that fails on the next reissue for a
        // reason that is not a licence question.
        assert!(
            text.contains("Adobe. All rights reserved."),
            "{name} does not carry Adobe's copyright line, so it is not the file that was vetted"
        );
        assert!(
            text.contains("THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS"),
            "{name} does not carry the disclaimer BSD-3-Clause requires beside the notice"
        );
        checked += 1;
    }
    assert_eq!(checked, 239, "the count NOTICE states is the count on disk");
    assert!(
        notice.contains("All 239 of"),
        "NOTICE states a different number of CMaps than data/cmaps holds"
    );
}

#[test]
fn the_notice_carries_what_each_licence_requires_verbatim() {
    let notice = notice();

    // BSD-3-Clause's three obligations, and the disclaimer it says must come with them.
    for required in [
        "Copyright 2014 PDFium Authors. All rights reserved.",
        "Redistributions in binary form must reproduce the above copyright notice",
        "Neither the name of Google Inc. nor the names of its contributors may be used to endorse",
        "THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS \"AS IS\"",
    ] {
        assert!(
            notice.contains(required),
            "NOTICE is missing the Foxit licence's: {required}"
        );
    }

    // SIL OFL 1.1's copyright lines and the reserved font name, which is the obligation that
    // decides what may be done with the files rather than only who is credited.
    for required in [
        "Copyright (c) 2012 Red Hat, Inc.",
        "with Reserved Font Name Liberation.",
        "SIL Open Font License, Version 1.1",
    ] {
        assert!(
            notice.contains(required),
            "NOTICE is missing the Liberation licence's: {required}"
        );
    }
}

#[test]
fn the_licence_texts_are_beside_what_they_cover() {
    for (dir, names) in [
        (
            "data/standard-fonts",
            ["LICENSE_FOXIT", "LICENSE_LIBERATION", "PROVENANCE.md"].as_slice(),
        ),
        ("data/cmaps", ["LICENSE_ADOBE", "PROVENANCE.md"].as_slice()),
    ] {
        licences_beside(&root().join(dir), names);
    }
}

/// Every named file is present beside the data and is not a stub.
fn licences_beside(dir: &Path, names: &[&str]) {
    {
        for name in names {
            let path = dir.join(name);
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("{} is committed: {error}", path.display()));
            assert!(text.len() > 512, "{name} is present but nearly empty");
        }
    }
}

#[test]
fn the_vendored_fonts_are_the_bytes_that_were_vetted() {
    // `SHA256SUMS` is not a security boundary — anyone who can change the fonts can change the
    // sums. It is a record that these fourteen files are the fourteen that were read, licensed
    // and measured, so that a later "where did this glyph come from" has an answer. What this
    // catches is a font replaced or truncated without the record moving with it.
    let dir = root().join("data/standard-fonts");
    let sums = std::fs::read_to_string(dir.join("SHA256SUMS")).expect("SHA256SUMS is committed");
    let mut checked = 0;
    for line in sums.lines() {
        let Some((expected, name)) = line.split_once("  ") else {
            continue;
        };
        let bytes = std::fs::read(dir.join(name))
            .unwrap_or_else(|error| panic!("{name} is committed: {error}"));
        let digest = <sha2::Sha256 as sha2::Digest>::digest(&bytes);
        let actual = digest.iter().fold(String::new(), |mut text, byte| {
            use std::fmt::Write as _;
            let _ = write!(text, "{byte:02x}");
            text
        });
        assert_eq!(actual, expected, "{name}");
        checked += 1;
    }
    assert_eq!(checked, 14, "one line per vendored font program");
}

/// The same record for the `CMap`s, where it is worth more: a mapping table that changed by a
/// line would draw the wrong glyph for one code and nothing in this tree would say so.
#[test]
fn the_vendored_cmaps_are_the_bytes_that_were_vetted() {
    let dir = root().join("data/cmaps");
    let sums = std::fs::read_to_string(dir.join("SHA256SUMS")).expect("SHA256SUMS is committed");
    let mut checked = 0;
    for line in sums.lines() {
        let Some((expected, name)) = line.split_once("  ") else {
            continue;
        };
        let bytes = std::fs::read(dir.join(name))
            .unwrap_or_else(|error| panic!("{name} is committed: {error}"));
        let digest = <sha2::Sha256 as sha2::Digest>::digest(&bytes);
        let actual = digest.iter().fold(String::new(), |mut text, byte| {
            use std::fmt::Write as _;
            let _ = write!(text, "{byte:02x}");
            text
        });
        assert_eq!(actual, expected, "{name}");
        checked += 1;
    }
    assert_eq!(
        checked, 241,
        "239 CMaps, the licence and the provenance note"
    );
}

/// The barcode tables `xfa-barcode` derived from rxing (ADR 2900) are acknowledged in `NOTICE` on
/// the owner's word of 2026-11-16. rxing ships no NOTICE file, so Apache-2.0 section 4(d) obliges
/// nothing; this pins the acknowledgement so that it is not lost in an edit of the file.
#[test]
fn the_barcode_tables_taken_from_rxing_are_acknowledged() {
    let notice = notice();
    assert!(
        notice.contains("Barcode tables derived from rxing"),
        "NOTICE lost its acknowledgement of rxing"
    );
    assert!(
        notice.contains("Jeremias Maerki"),
        "NOTICE lost the Data Matrix encoder's copyright line"
    );
}

/// `quorra` placed in a directory of its own, as a release archive places it, by a hard link where
/// the file system allows one: the program finds its notices file beside where it was started from.
fn program_in(directory: &Path) -> PathBuf {
    let built = Path::new(env!("CARGO_BIN_EXE_quorra"));
    std::fs::create_dir_all(directory).expect("the test's directory can be made");
    let placed = directory.join(built.file_name().expect("the program has a file name"));
    let _ = std::fs::remove_file(&placed);
    if std::fs::hard_link(built, &placed).is_err() {
        std::fs::copy(built, &placed).expect("the program can be copied");
    }
    placed
}

/// What `quorra --licences` printed, and whether it succeeded.
fn licences(program: &Path) -> (bool, String, String) {
    let output = std::process::Command::new(program)
        .arg("--licences")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .expect("quorra runs");
    (
        output.status.success(),
        String::from_utf8(output.stdout).expect("the notices are UTF-8"),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// `--licences` prints `NOTICE` and then the crates' notices the archive puts beside the program
/// (review 2364 D06, ADRs 6877 and 6934), each whole: a planted file's every line comes back after
/// the notice, verbatim.
#[test]
fn the_licences_flag_prints_the_crates_notices_beside_the_program() {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join("licences-beside");
    let program = program_in(&directory);
    let planted = "Third-party notices planted by the test.\n\nexample-crate 1.0.0 (MIT)\n\
                   Copyright (c) the example authors\n";
    std::fs::write(directory.join("THIRD-PARTY-NOTICES"), planted)
        .expect("the planted notices can be written");
    let (succeeded, printed, complaint) = licences(&program);
    assert!(
        succeeded,
        "--licences failed with both files present: {complaint}"
    );
    let notice = notice();
    assert!(
        printed.starts_with(&notice),
        "--licences no longer opens with NOTICE"
    );
    assert!(
        printed.ends_with(planted),
        "--licences did not end with the THIRD-PARTY-NOTICES beside it, whole"
    );
}

/// Without the file beside it, `--licences` still prints `NOTICE`, fails, and names the file it
/// could not read, rather than passing half of what was asked for off as all of it (ADR 6934).
#[test]
fn the_licences_flag_without_the_crates_notices_says_so_and_fails() {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join("licences-alone");
    let program = program_in(&directory);
    let _ = std::fs::remove_file(directory.join("THIRD-PARTY-NOTICES"));
    let (succeeded, printed, complaint) = licences(&program);
    assert!(
        !succeeded,
        "--licences succeeded without the crates' notices"
    );
    assert_eq!(
        printed,
        notice(),
        "NOTICE is printed whatever else is missing"
    );
    assert!(
        complaint.contains("THIRD-PARTY-NOTICES"),
        "the failure does not name the missing file: {complaint}"
    );
}
