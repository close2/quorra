//! What the build stamp covers (ADR 4123, ADR 9239), held over a scratch tree laid out as the
//! crates' directory is: an edit inside a covered root moves the stamp, and one outside it does
//! not.
#![expect(
    clippy::expect_used,
    reason = "the scratch tree's helpers stop the test where the filesystem refuses it"
)]

#[path = "../build_stamp.rs"]
#[expect(
    dead_code,
    reason = "the test asks `stamp` alone; `emit` and `emit_with` print for a build script"
)]
mod build_stamp;

use std::path::{Path, PathBuf};

/// A scratch crates' directory holding the worker crate, the transport, `pdf-font`'s provider and
/// two files of `pdf-script`, one of them the wire.
fn tree(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("build-stamp-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (path, body) in [
        ("worker/src/lib.rs", "// the worker's encoders"),
        ("confined-transport/src/frame.rs", "// the framing"),
        ("pdf-font/src/provider.rs", "// the face request"),
        ("pdf-font/src/lib.rs", "// the rest of pdf-font"),
        ("pdf-script/src/wire.rs", "// the script wire"),
        ("pdf-script/src/engine.rs", "// the rest of pdf-script"),
    ] {
        write(&root, path, body);
    }
    root
}

fn write(root: &Path, path: &str, body: &str) {
    let file = root.join(path);
    std::fs::create_dir_all(file.parent().expect("every path names a directory"))
        .expect("the scratch directory is writable");
    std::fs::write(file, body).expect("the scratch file is writable");
}

fn stamp_of(root: &Path, also: &[&str]) -> u64 {
    build_stamp::stamp(&root.join("worker"), also)
        .expect("every root holds Rust")
        .0
}

/// The crate's own source and the shared framing move the stamp, and each on its own: a host and a
/// worker whose encoders or whose frames differ are two builds (ADR 0458, ADR 4123).
#[test]
fn the_stamp_moves_with_the_crate_s_own_source_and_with_the_framing() {
    let root = tree("roots");
    let mut last = stamp_of(&root, &[]);
    for covered in ["worker/src/lib.rs", "confined-transport/src/frame.rs"] {
        write(&root, covered, "// changed");
        let now = stamp_of(&root, &[]);
        assert_ne!(now, last, "{covered} moves the stamp");
        last = now;
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// Review 2466-B07: `pdf-font`'s face-request encoding, which the framing carries on every pipe,
/// moves every stamp; `pdf-script`'s wire moves the stamp of a crate that names it; and the rest
/// of either crate, which reaches the wire only through those encoders, moves neither.
#[test]
fn the_stamp_moves_with_the_encodings_a_pipe_carries_and_with_nothing_else() {
    let root = tree("covers");
    let wire = ["pdf-script/src/wire.rs"];
    let (plain, carrying) = (stamp_of(&root, &[]), stamp_of(&root, &wire));
    assert_ne!(plain, carrying, "a named file is part of the build");

    write(
        &root,
        "pdf-font/src/provider.rs",
        "// the face request, changed",
    );
    let (plain_after, carrying_after) = (stamp_of(&root, &[]), stamp_of(&root, &wire));
    assert_ne!(
        plain, plain_after,
        "the face request moves a crate that names nothing"
    );
    assert_ne!(carrying, carrying_after);

    write(
        &root,
        "pdf-script/src/wire.rs",
        "// the script wire, changed",
    );
    assert_ne!(
        stamp_of(&root, &wire),
        carrying_after,
        "the wire moves its carrier"
    );
    assert_eq!(
        stamp_of(&root, &[]),
        plain_after,
        "and no crate that does not carry it"
    );

    let before = (stamp_of(&root, &[]), stamp_of(&root, &wire));
    write(
        &root,
        "pdf-script/src/engine.rs",
        "// the rest of pdf-script, changed",
    );
    write(
        &root,
        "pdf-font/src/lib.rs",
        "// the rest of pdf-font, changed",
    );
    assert_eq!(
        (stamp_of(&root, &[]), stamp_of(&root, &wire)),
        before,
        "what is not an encoding a pipe carries is outside the stamp"
    );

    assert!(
        build_stamp::stamp(&root.join("worker"), &["pdf-script/src/missing.rs"]).is_err(),
        "a named file that is not there fails the build rather than stamping nothing"
    );
    let _ = std::fs::remove_dir_all(&root);
}
