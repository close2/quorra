//! Every gate in `doc/todo/02` §2's sequence either requires the sandboxed image decoder or says
//! why it does not.
//!
//! Not a conformance question, and it lives here for the reason `submodules.rs` does: this is the
//! crate whose gates read the repository's own files rather than a PDF.
//!
//! # What it guards
//!
//! `DCTDecode` (ADR 4910), `CCITTFaxDecode`, `JBIG2Decode` and `JPXDecode` are decoded by
//! `pdf-sandbox`'s separate worker program, and **Cargo does not build another package's binaries
//! when it tests this one** — trap 10. A gate line run on its own therefore measures a build that
//! draws every other image and none of those four. Nothing fails: the documents open, the pages draw, and a count comes out that is
//! about the build rather than about the tree.
//!
//! That is not hypothetical and it is not small. **One binary, run twice in one directory, reads
//! nine structure elements differently** depending on whether the worker is beside it: the nine are
//! `issue5481.pdf`'s, whose `JPXDecode` image drew nothing, so §14.8.3.3 could derive no rectangle
//! for them — and the accessibility census's ratchet passes on one of those readings and fails on
//! the other. Four rounds read that difference as a build directory, as staleness, and as Cargo
//! feature unification before the seven-hundredth ran the two conditions against the same binary
//! (ADR 0557, and `doc/traps/instruments-and-reports.md` traps 10 and 16).
//!
//! # Why the sequence is the population
//!
//! `doc/todo/02-every-round.md` §2 **owns** the gate sequence and nothing else states it, which
//! makes its command block the one list that cannot drift from what a round runs. So this gate
//! reads that block rather than a list of its own: a line added there is a gate this check demands
//! an answer from, and a gate deleted there stops being asked. A list here would be a second copy
//! of the sequence, which is the drift ADR 0232 §4 is about.
//!
//! # The exemption, and why it is a sentence rather than a silence
//!
//! A gate that never decodes an image does not need the worker, and `dates` and `xmp` are two. They
//! say so in their own file, in a line beginning [`EXEMPTION`], with the reason after it — because
//! the failure this gate exists to catch is a gate that *forgot*, and a forgetting and a decision
//! look identical from outside the file. Writing the reason down is what tells them apart.
//!
//! **A comment that names the requirement does not meet it** (ADR 9783): `turn_path` passed this gate
//! by the words of the exemption that explained why it called nothing, and drew its photographs with
//! whatever worker lay in the build directory. So a call is looked for with the comments cut off, and
//! an exemption that names the worker's filters names all of them: one that lists three has not been
//! read since JPEG crossed.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a gate that cannot read its own repository has not found a defect, and \
              reporting that as one would be worse than stopping"
)]

use std::path::{Path, PathBuf};

/// The function a gate that decodes images calls before it measures, which panics or returns an error
/// where there is no worker. Each gate defines it for itself, or shares it.
const REQUIREMENT: &str = "require_the_sandbox";

/// The filters whose streams the worker decodes, each under the words an exemption may name it by.
const WORKER_FILTERS: [(&str, &[&str]); 4] = [
    ("DCTDecode", &["DCT", "JPEG image"]),
    ("CCITTFaxDecode", &["CCITT"]),
    ("JBIG2Decode", &["JBIG2"]),
    ("JPXDecode", &["JPX", "JPEG 2000"]),
];

/// The line a gate that needs no decoder carries instead, with its reason after the colon.
const EXEMPTION: &str = "// no sandbox worker:";

/// Where the repository root is, relative to this crate's manifest.
///
/// Compiled in, which is trap 15 — and correct here, because what this gate reads is the tree it
/// was built from. `cargo test -p conformance` is how it runs and that cannot pick another tree.
fn repository_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("the manifest directory of a workspace member has two ancestors")
}

/// One `cargo test … -p <package> --test <target>` line of the sequence.
#[derive(Debug, PartialEq, Eq)]
struct Gate {
    /// The package the line names.
    package: String,
    /// The integration-test target the line names.
    target: String,
}

/// The words of a shell command line up to its comment.
///
/// The shell's own rule: a word that begins with `#` begins a comment, and no word after it is an
/// argument. A gate line's trailing comment says in words what the gate needs and may name a flag
/// as it does, so a flag read off the whole line can be the comment's rather than the command's
/// (ADR 1744).
fn command_words(line: &str) -> impl Iterator<Item = &str> {
    line.split_whitespace()
        .take_while(|word| !word.starts_with('#'))
}

/// Every gate line in `doc/todo/02` §2's command block.
///
/// Parsed from the whole file rather than from the block alone: `cargo test … --test …` appears
/// nowhere else in it, so narrowing to the fenced block would buy nothing and would add a second
/// thing that can break when the document is edited.
fn gates(root: &Path) -> Vec<Gate> {
    let path = root.join("doc/todo/02-every-round.md");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|why| panic!("{} is this gate's population: {why}", path.display()));
    gates_in(&text)
}

/// Every gate line in `text`, read as [`gates`] reads the sequence.
fn gates_in(text: &str) -> Vec<Gate> {
    let mut found = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if !line.starts_with("cargo test") {
            continue;
        }
        let mut fields = command_words(line);
        let mut package = None;
        let mut target = None;
        while let Some(field) = fields.next() {
            match field {
                "-p" => package = fields.next().map(str::to_owned),
                "--test" => target = fields.next().map(str::to_owned),
                _ => {}
            }
        }
        if let (Some(package), Some(target)) = (package, target) {
            let gate = Gate { package, target };
            if !found.contains(&gate) {
                found.push(gate);
            }
        }
    }
    found
}

/// Where a package's integration test lives, given the workspace's two member directories.
fn source_of(root: &Path, gate: &Gate) -> PathBuf {
    for members in ["crates", "tools"] {
        let path = root
            .join(members)
            .join(&gate.package)
            .join("tests")
            .join(format!("{}.rs", gate.target));
        if path.is_file() {
            return path;
        }
    }
    panic!(
        "doc/todo/02 §2 names `-p {} --test {}` and neither crates/ nor tools/ holds that file — \
         either the gate moved or the sequence is stale",
        gate.package, gate.target
    );
}

/// How a gate's source answers for the sandboxed decoder.
#[derive(Debug, PartialEq, Eq)]
enum Answer {
    /// It calls [`REQUIREMENT`].
    Requires,
    /// It carries an [`EXEMPTION`] that names every filter of the worker, or none.
    Exempt,
    /// It carries an exemption that names some of the worker's filters and leaves these out.
    ExemptWithout(Vec<&'static str>),
    /// Neither.
    Silent,
}

/// Whether `line`, its comment cut off, calls `function` rather than defining it.
fn calls(line: &str, function: &str) -> bool {
    let code = line.split_once("//").map_or(line, |(code, _)| code);
    code.contains(&format!("{function}(")) && !code.contains(&format!("fn {function}("))
}

/// What a gate of `source` says of the decoder.
fn answer(source: &str) -> Answer {
    if source.lines().any(|line| calls(line, REQUIREMENT)) {
        return Answer::Requires;
    }
    // The exemption and the comment lines that continue it.
    let exemption: String = source
        .lines()
        .skip_while(|line| !line.trim_start().starts_with(EXEMPTION))
        .take_while(|line| line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join(" ");
    if exemption.is_empty() {
        return Answer::Silent;
    }
    let (named, left_out): (Vec<_>, Vec<_>) = WORKER_FILTERS
        .into_iter()
        .partition(|(_, words)| words.iter().any(|word| exemption.contains(word)));
    if named.is_empty() || left_out.is_empty() {
        return Answer::Exempt;
    }
    Answer::ExemptWithout(left_out.into_iter().map(|(filter, _)| filter).collect())
}

/// **Only a call requires the worker, and an exemption that lists its filters lists all four** (ADR
/// 9783). The second planted source is `turn_path`'s, as it passed this gate.
#[test]
fn a_mention_is_no_call_and_a_list_of_filters_is_whole() {
    let called = "fn require_the_sandbox() {}\nfn gate() {\n    require_the_sandbox();\n}\n";
    assert_eq!(answer(called), Answer::Requires);
    let mentioned = "// no sandbox worker: none of the ten documents carries a `JPXDecode`,\n\
                     // `JBIG2Decode` or `CCITTFaxDecode` stream, so every figure is drawn without the\n\
                     // worker; a page that adds one owes `require_the_sandbox()`.\n\nfn gate() {}\n";
    assert_eq!(answer(mentioned), Answer::ExemptWithout(vec!["DCTDecode"]));
    assert_eq!(
        answer("// a page that adds an image owes require_the_sandbox()\nfn gate() {}\n"),
        Answer::Silent
    );
    assert_eq!(
        answer("fn require_the_sandbox() {}\nfn gate() {}\n"),
        Answer::Silent,
        "a function nothing calls requires nothing"
    );
    assert_eq!(
        answer("// no sandbox worker: this gate interprets no page.\nfn gate() {}\n"),
        Answer::Exempt
    );
}

/// The two gates whose bands are a claim about one profile, and the walk of each.
const BANDED_WALKS: [(&str, &str); 2] = [
    (
        "crates/render-raster/tests/turn_path.rs",
        "the_turn_path_stays_inside_its_bands",
    ),
    (
        "crates/viewer-ui/tests/launch_path.rs",
        "the_launch_path_stays_inside_its_bands",
    ),
];

/// **Each banded walk refuses another profile's binary and requires the worker** (ADRs 9455, 9783):
/// the two functions have tests of their own beside the walks, and those stay green in a walk that
/// stopped calling them.
#[test]
fn the_ignored_walk_refuses_and_requires_before_it_measures() {
    for (path, walk) in BANDED_WALKS {
        let source = std::fs::read_to_string(repository_root().join(path))
            .unwrap_or_else(|why| panic!("{path} could not be read: {why}"));
        let body: Vec<&str> = source
            .lines()
            .skip_while(|line| !line.starts_with(&format!("fn {walk}(")))
            .take_while(|line| *line != "}")
            .collect();
        assert!(!body.is_empty(), "{path} has no `{walk}`");
        for function in ["refuse_another_profile", REQUIREMENT] {
            assert!(
                body.iter().any(|line| calls(line, function)),
                "{path}'s `{walk}` does not call `{function}`"
            );
        }
    }
}

/// A gate line's trailing comment says in words what the gate needs, and may name a flag while it
/// does; the flags read are the command's own. Calibrated by planting (trap 13): the comment here
/// names another package and another target, and only the command's pair may come back.
#[test]
fn a_flag_a_trailing_comment_names_is_not_the_line_s_own() {
    let planted = "cargo test  --profile gates -p pdf-model      --test corpus          -- --ignored   \
                   # its worker is -p pdf-sandbox, built beside it; compare --test oracle\n";
    assert_eq!(
        gates_in(planted),
        vec![Gate {
            package: "pdf-model".to_owned(),
            target: "corpus".to_owned(),
        }]
    );
}

#[test]
fn every_gate_in_the_sequence_answers_for_the_sandboxed_decoder() {
    let root = repository_root();
    let gates = gates(root);

    assert!(
        gates.len() > 5,
        "doc/todo/02 §2 yielded {} gate lines, which means this check is measuring nothing — \
         either the sequence moved out of that file or the parse stopped working",
        gates.len()
    );

    let mut silent = Vec::new();
    let mut stale = Vec::new();
    let mut requiring = 0_usize;
    for gate in &gates {
        let path = source_of(root, gate);
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|why| panic!("{} could not be read: {why}", path.display()));
        let named = format!("-p {} --test {}", gate.package, gate.target);
        match answer(&text) {
            Answer::Requires => requiring += 1,
            Answer::Exempt => {}
            Answer::ExemptWithout(filters) => {
                stale.push(format!("{named} leaves out {}", filters.join(" and ")));
            }
            Answer::Silent => silent.push(named),
        }
    }

    assert!(
        requiring > 0,
        "no gate in the sequence carries `{REQUIREMENT}`, so this check would pass a tree in \
         which every one of them had lost it — the marker's name has probably changed"
    );

    assert!(
        silent.is_empty(),
        "these gates neither require the sandboxed decoder nor say why they need none — a run \
         without `pdf-sandbox-worker` measures a build that decodes no JPEG, CCITT, JBIG2 or JPEG \
         2000 image, and the numbers move without failing (trap 10, trap 16, ADR 0557). Call \
         `{REQUIREMENT}()` at the top of the gate, or put a line beginning `{EXEMPTION}` in the \
         file with the reason: {silent:?}"
    );
    assert!(
        stale.is_empty(),
        "these gates say they need no sandboxed decoder and name only some of the filters it \
         decodes, so whether the rest move their numbers has not been asked: {stale:?}"
    );
}
