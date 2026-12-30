//! Where the close is, and where it is called: read off the sources (ADRs 1945, 3361).
//!
//! [`inherited_descriptors::keep_only_the_standard_descriptors`] is a safe function whose soundness
//! rests on a position — `main`'s first statement, before anything owns a descriptor past the
//! three — which no type can state. So this file states it, as `viewer-qt`'s `unsafe_position.rs`
//! states its own crate's position: the crate lifts the denial twice, on the first statement's
//! close and on [`inherited_descriptors::give_back`]'s, each `unsafe` the one call; every source in
//! the workspace that names the crate is a helper program whose root forbids `unsafe` and whose
//! `main` calls it first, or one of [`MAPPERS`], which map shared memory or give a decoder's
//! descriptor back; and the ring's mapping lifts it twice, once for each side's copy (ADR 3515).
//!
//! **The census reads every workspace member, by the workspace's own `members`** — `crates/`,
//! `tools/` and `raster/crates/` today — and not a directory written here: read off `crates/`
//! alone, it named neither `tools/stream-witness` nor `quorra-retrieve-worker` (ADR 7630). And a
//! member whose manifest depends on the crate, read independently of the walk, must have a source
//! the census names.
//!
//! What the close *does* is asked of a running worker by `pdf-sandbox`'s
//! `tests/inherited_descriptors.rs`.

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};

/// The helpers that close what they inherited, each started with exactly standard input, output and
/// error: the image decoder, the confined viewer, the script engine, the media decoder, the
/// comparison of a signed file with what was signed (ADR 11435), the sound helper, the transform suite's worker, the document-as-a-directory generator (ADR 3378), the
/// retrieval worker (ADR 7597) and the transport's stream witness (ADR 3502), as paths from the
/// workspace's root.
const CALLERS: [&str; 10] = [
    "crates/pdf-difference-worker/src/bin/pdf-difference-worker.rs",
    "crates/pdf-media-worker/src/bin/pdf-media-worker.rs",
    "crates/pdf-sandbox/src/bin/pdf-sandbox-worker.rs",
    "crates/pdf-script-worker/src/bin/pdf-script-worker.rs",
    "crates/pdf-vfs/src/bin/pdf-vfs-worker.rs",
    "crates/quorra-sound/src/bin/quorra-sound.rs",
    "crates/quorra-transform/src/bin/quorra-transform-worker.rs",
    "crates/viewer-confined/src/bin/pdf-view-worker.rs",
    "tools/pdf-retrieve/src/bin/quorra-retrieve-worker.rs",
    "tools/stream-witness/src/main.rs",
];

/// The sources that map shared memory: the transport's ring (ADRs 3513, 3515), and the decoder's
/// raster region, made and read by the parent's `region.rs`, written by the worker's loop through
/// the protocol's encoder (ADR 4304).
const MAPPERS: [&str; 4] = [
    "crates/confined-transport/src/ring.rs",
    "crates/pdf-sandbox/src/protocol.rs",
    "crates/pdf-sandbox/src/region.rs",
    "crates/pdf-sandbox/src/worker.rs",
];

/// The workspace's root.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The tree's crates directory.
fn crates() -> PathBuf {
    root().join("crates")
}

/// Every workspace member's directory, relative to the root, as the root manifest's `members`
/// names them: a pattern ending `/*` is every directory under it that holds a manifest.
///
/// A manifest or a directory that cannot be read contributes nothing, which the assertions on the
/// members, on `CALLERS` and on the dependents then fail, as [`sources`] does for its walk.
fn members() -> Vec<String> {
    let root = root();
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).unwrap_or_default();
    let listed = manifest
        .lines()
        .find_map(|line| line.trim().strip_prefix("members = ["))
        .and_then(|rest| rest.strip_suffix(']'))
        .unwrap_or_default();
    let mut found = Vec::new();
    for pattern in listed.split(',').map(|one| one.trim().trim_matches('"')) {
        match pattern.strip_suffix("/*") {
            Some(parent) => {
                let Ok(entries) = std::fs::read_dir(root.join(parent)) else {
                    continue;
                };
                found.extend(
                    entries
                        .flatten()
                        .filter(|entry| entry.path().join("Cargo.toml").is_file())
                        .map(|entry| format!("{parent}/{}", entry.file_name().to_string_lossy())),
                );
            }
            None if !pattern.is_empty() => found.push(pattern.to_owned()),
            None => {}
        }
    }
    found.sort();
    found
}

/// A line with its comment removed and the lint's own name taken out, so that only a use of the
/// permission is left to find: the attributes that name `unsafe_code` state the rule.
fn code_only(line: &str) -> String {
    let code = line.find("//").map_or(line, |at| &line[..at]);
    code.replace("unsafe_code", "")
}

/// Every Rust source under a member's `src/`, as a path relative to the workspace's root.
fn sources() -> Vec<String> {
    let root = root();
    let mut found = Vec::new();
    for member in members() {
        let mut stack = vec![root.join(&member).join("src")];
        while let Some(path) = stack.pop() {
            if path.is_dir() {
                let Ok(inner) = std::fs::read_dir(&path) else {
                    continue;
                };
                stack.extend(inner.flatten().map(|one| one.path()));
            } else if path.extension().is_some_and(|extension| extension == "rs")
                && let Ok(relative) = path.strip_prefix(&root)
            {
                found.push(relative.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    found.sort();
    found
}

/// The sources other than the crate's own that name it.
fn naming() -> Vec<String> {
    let root = root();
    sources()
        .into_iter()
        .filter(|path| !path.starts_with("crates/inherited-descriptors/"))
        .filter(|path| {
            std::fs::read_to_string(root.join(path))
                .is_ok_and(|text| text.contains("inherited_descriptors"))
        })
        .collect()
}

#[test]
fn the_crate_lifts_the_denial_twice_and_each_unsafe_is_a_close() {
    let path = crates().join("inherited-descriptors/src/lib.rs");
    let source = std::fs::read_to_string(&path).expect("the crate's root");
    assert_eq!(
        source.matches("#![deny(unsafe_code)]").count(),
        1,
        "the root denies it"
    );
    let lines: Vec<&str> = source.lines().collect();
    let lifts: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(at, line)| {
            line.trim() == "#[expect("
                && lines
                    .get(at.saturating_add(1))
                    .is_some_and(|next| next.trim() == "unsafe_code,")
        })
        .map(|(at, _)| at)
        .collect();
    let lifted: Vec<&str> = lifts
        .iter()
        .filter_map(|lift| {
            lines
                .iter()
                .skip(lift.saturating_add(1))
                .map(|line| line.trim())
                .find(|line| line.starts_with("pub fn "))
        })
        .collect();
    assert_eq!(
        lifted,
        vec![
            "pub fn keep_only_the_standard_descriptors() -> std::io::Result<()> {",
            "pub fn give_back(descriptor: std::os::fd::OwnedFd) -> std::io::Result<()> {",
        ],
        "the denial is lifted on the two closes and nowhere else (ADRs 1945, 4304)"
    );
    let uses: Vec<String> = lines
        .iter()
        .map(|line| code_only(line))
        .filter(|line| line.contains("unsafe"))
        .map(|line| line.trim().to_owned())
        .collect();
    assert_eq!(
        uses,
        vec![
            "let closed = unsafe { libc::close_range(3, u32::MAX, 0) };".to_owned(),
            "if unsafe { libc::close(number) } == 0 {".to_owned(),
        ],
        "each `unsafe` is its one call"
    );
}

#[test]
fn every_caller_is_a_helper_whose_main_calls_it_first() {
    let root = root();
    let naming = naming();
    let mut expected: Vec<&str> = CALLERS.iter().chain(MAPPERS.iter()).copied().collect();
    expected.sort_unstable();
    assert_eq!(
        naming, expected,
        "the sources that name the crate are the nine helpers' programs and the sources that map \
         shared memory, and a new caller is a new helper to name here (ADRs 3361, 3515, 4304, 7630)"
    );
    for path in MAPPERS {
        let source = std::fs::read_to_string(root.join(path))
            .unwrap_or_else(|error| panic!("{path} maps the ring: {error}"));
        assert!(
            source.contains("inherited_descriptors::shared_mapping")
                && !source.contains("keep_only_the_standard_descriptors"),
            "{path}: it maps shared memory and never closes by number"
        );
    }
    for path in CALLERS {
        let source = std::fs::read_to_string(root.join(path))
            .unwrap_or_else(|error| panic!("{path} is a helper: {error}"));
        assert_eq!(
            source.matches("#![forbid(unsafe_code)]").count(),
            1,
            "{path}: the program forbids `unsafe`, because the close is not its own"
        );
        assert_eq!(
            source.matches("inherited_descriptors::").count(),
            1,
            "{path}: it calls the close once"
        );
        let first = source
            .lines()
            .skip_while(|line| !line.starts_with("fn main()"))
            .nth(1)
            .map(str::trim);
        assert_eq!(
            first,
            Some(
                "if let Err(error) = inherited_descriptors::keep_only_the_standard_descriptors() {"
            ),
            "{path}: and the call is `main`'s first statement"
        );
    }
}

/// **The census reaches every member that depends on the crate**: read from each member's own
/// manifest, independently of the walk, every dependent has a source the census names. With the
/// walk read off `crates/` alone, `tools/stream-witness` and `tools/pdf-retrieve` failed here
/// (ADR 7630).
#[test]
fn every_member_depending_on_the_crate_is_in_the_census() {
    let root = root();
    let members = members();
    assert!(
        members.iter().any(|member| member.starts_with("tools/")),
        "the walk reads the workspace's members, and `tools/` is among them: {members:?}"
    );
    let naming = naming();
    let dependents: Vec<&String> = members
        .iter()
        .filter(|member| member.as_str() != "crates/inherited-descriptors")
        .filter(|member| {
            std::fs::read_to_string(root.join(member).join("Cargo.toml")).is_ok_and(|manifest| {
                manifest.lines().any(|line| {
                    line.trim_start()
                        .strip_prefix("inherited-descriptors")
                        .is_some_and(|rest| rest.starts_with([' ', '=', '.']))
                })
            })
        })
        .collect();
    assert!(
        dependents.len() >= CALLERS.len(),
        "every helper's package depends on the crate: {dependents:?}"
    );
    let unnamed: Vec<&&String> = dependents
        .iter()
        .filter(|member| {
            !naming
                .iter()
                .any(|path| path.starts_with(&format!("{member}/")))
        })
        .collect();
    assert!(
        unnamed.is_empty(),
        "these members depend on the crate and the census names no source of theirs: {unnamed:?}"
    );
}

#[test]
fn the_mapping_lifts_the_denial_twice_each_on_one_copy() {
    let path = crates().join("inherited-descriptors/src/shared_mapping.rs");
    let source = std::fs::read_to_string(&path).expect("the mapping's module");
    let lines: Vec<&str> = source.lines().collect();
    let lifted: Vec<&str> = lines
        .iter()
        .enumerate()
        .filter(|(at, line)| {
            line.trim() == "#[expect("
                && lines
                    .get(at.saturating_add(1))
                    .is_some_and(|next| next.trim() == "unsafe_code,")
        })
        .filter_map(|(at, _)| {
            lines
                .iter()
                .skip(at.saturating_add(1))
                .map(|line| line.trim())
                .find(|line| line.starts_with("pub fn "))
        })
        .collect();
    assert_eq!(
        lifted,
        vec![
            "pub fn copy_out(&self, offset: usize, into: &mut [u8]) -> bool {",
            "pub fn region_mut(&mut self, offset: usize, length: usize) -> Option<&mut [u8]> {",
        ],
        "the host's copy out and the worker's slot are the two lifts (ADR 3515)"
    );
    let uses: Vec<String> = lines
        .iter()
        .map(|line| code_only(line))
        .filter(|line| line.contains("unsafe"))
        .map(|line| line.trim().to_owned())
        .collect();
    assert_eq!(
        uses,
        vec![
            "unsafe {".to_owned(),
            "Some(unsafe { std::slice::from_raw_parts_mut(self.map.as_mut_ptr().add(offset), length) })"
                .to_owned(),
        ],
        "and each has one `unsafe`"
    );
}
