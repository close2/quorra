//! The build stamp a confined protocol's greeting carries: a hash of the sources on both ends of
//! its pipe (ADR 4123).
//!
//! **Not compiled into `confined-transport`.** It is the body of the build script of each crate
//! that speaks a protocol over this transport, which includes it with
//! `#[path = "../confined-transport/build_stamp.rs"]`: a build script may not depend on the crate
//! it serves, and one copy of the hash is the one a reader checks. `pdf-sandbox/build.rs` is the
//! construction this follows (ADR 0458), and the argument is its: two processes built from two
//! trees answer each other's messages perfectly well with two layouts, and only something that
//! changes with the sources can tell them apart.
//!
//! **What it covers**: every `.rs` file of the crate's own `src`, where its encoders and
//! decoders and both its ends are; of `confined-transport`'s `src`, the framing under every
//! protocol; and `pdf-font`'s `provider.rs`, whose face-request encoding that framing carries on
//! every pipe — and, through `emit_with`, of a sibling crate that holds one end of the pipe (ADR
//! 5829) or of one file in another crate that holds an encoding the protocol carries whole, as
//! `pdf-script`'s `wire.rs` is to the script worker's (ADR 9239). A comment edited in any of them
//! changes the stamp too, which costs one rebuild of the worker beside the host and is the price
//! of not asking a person to decide which edits change a wire. **What it does not cover**: the
//! compiler and the profile, as in ADR 0458, and the crates whose types a protocol carries
//! through an encoder named above, whose changes reach the wire only through an edit to that
//! encoder. **It is not a security control**: a subverted worker can send any stamp; what it
//! detects is a stale binary.

use std::path::{Path, PathBuf};

/// FNV-1a's 64-bit offset basis.
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
/// FNV-1a's 64-bit prime.
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// Folds bytes into an FNV-1a hash: an accident detector needs no digest, and a build script
/// buys no dependency for one (ADR 0458).
fn fold(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

/// Every `.rs` file under `root`, sorted, so that the stamp does not depend on the order a
/// filesystem lists a directory in.
fn sources(root: &Path) -> Result<Vec<PathBuf>, String> {
    // A root that is one file is that file: an encoding held in a crate whose other sources the
    // protocol does not carry.
    if root.is_file() {
        return Ok(vec![root.to_path_buf()]);
    }
    let mut found = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let entries = std::fs::read_dir(&directory)
            .map_err(|error| format!("{} is not readable: {error}", directory.display()))?;
        for entry in entries {
            let path = entry
                .map_err(|error| format!("{} is not readable: {error}", directory.display()))?
                .path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|suffix| suffix == "rs") {
                found.push(path);
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Prints the stamp of the crate at `manifest` into the environment variable `CONFINED_BUILD`,
/// as sixteen lowercase hexadecimal digits, and asks to be run again when a source changes.
///
/// # Errors
///
/// A directory or a file that cannot be read, or a source root that holds no Rust: a stamp of
/// nothing would describe no build.
pub(crate) fn emit(manifest: &Path) -> Result<(), String> {
    emit_with(manifest, &[])
}

/// As [`emit`], and over each entry of `also` as well: a bare name is a sibling crate whose `src`
/// holds one end of the pipe — `quorra-transform`'s worker over `pdf-transform::confined` (ADR
/// 5829) — and a path ending in `.rs`, relative to the crates' directory, is one file of another
/// crate whose encoding the protocol carries whole — `pdf-script/src/wire.rs` for the script
/// worker's (ADR 9239). The crate's own roots go in first and under the same names, so the entries
/// add to the stamp a crate has without them.
///
/// # Errors
///
/// As [`emit`]'s.
pub(crate) fn emit_with(manifest: &Path, also: &[&str]) -> Result<(), String> {
    let (hash, roots) = stamp(manifest, also)?;
    for root in roots {
        println!("cargo::rerun-if-changed={}", root.display());
    }
    println!("cargo::rustc-env=CONFINED_BUILD={hash:016x}");
    Ok(())
}

/// The stamp of the crate at `manifest` with `also`'s entries, as [`emit_with`] reads them, and
/// every root it read, for a build script to be run again when one changes.
///
/// # Errors
///
/// As [`emit`]'s.
pub(crate) fn stamp(manifest: &Path, also: &[&str]) -> Result<(u64, Vec<PathBuf>), String> {
    let crates = manifest.join("..");
    let mut roots = vec![
        ("src".to_owned(), manifest.join("src")),
        (
            "confined-transport/src".to_owned(),
            crates.join("confined-transport/src"),
        ),
        (
            "pdf-font/src/provider.rs".to_owned(),
            crates.join("pdf-font/src/provider.rs"),
        ),
    ];
    roots.extend(also.iter().map(|entry| {
        if Path::new(entry)
            .extension()
            .is_some_and(|suffix| suffix == "rs")
        {
            ((*entry).to_owned(), crates.join(entry))
        } else {
            (format!("{entry}/src"), crates.join(entry).join("src"))
        }
    }));
    let mut hash = FNV_OFFSET;
    for (name, root) in &roots {
        let files = sources(root)?;
        if files.is_empty() {
            return Err(format!("{} holds no Rust source", root.display()));
        }
        for file in files {
            // The path relative to its root goes in with the contents, so that a file moved
            // between two names is a change, and two checkouts in two places are one build.
            let relative = file.strip_prefix(root).unwrap_or(&file);
            hash = fold(hash, name.as_bytes());
            hash = fold(hash, relative.to_string_lossy().as_bytes());
            hash = fold(hash, b"\0");
            let bytes = std::fs::read(&file)
                .map_err(|error| format!("{} is not readable: {error}", file.display()))?;
            hash = fold(hash, &bytes);
        }
    }
    Ok((hash, roots.into_iter().map(|(_, root)| root).collect()))
}
