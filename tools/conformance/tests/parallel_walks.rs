//! No corpus walk runs its documents as the items of `rayon`'s `par_iter`, except the walks held
//! below, each with its reason.
//!
//! It lives here for the reason `test_targets.rs` does: this is the crate whose gates read the
//! repository's own files rather than a PDF.
//!
//! # What it guards
//!
//! A thread of `rayon`'s pool that waits on nested work does not block: it runs the pool's queued
//! jobs on top of its waiting frame. Where a walk's documents are a `par_iter`'s items, a document
//! whose work waits inside `rayon` — a JPEG decode, a render's strips, a transform's plan — can
//! find the next document's whole work stacked above it, and that one the next: the interpreter's
//! depth bound is argued for one interpretation per stack, and nothing bounds the stacking but the
//! population (ADR 3941). The write-side corpus walk overflowed its stack so, seventy documents
//! deep (ADR 4239). `pdf_model::own_threads::map` runs each document on a thread of its own that
//! blocks where a pool thread would stack, and `pdf-model`'s `tests/walks_on_own_threads.rs` shows
//! both halves on a two-thread pool (ADR 4251).
//!
//! # What it reads
//!
//! **The population is derived** (trap 25): every workspace member's `tests/`, `examples/`,
//! `benches/`, `src/bin/` and `test-support/` (the helpers test crates take in by `#[path]`), the
//! whole `src/` of a member under `tools/` (each is a program, and a survey is a walk), and
//! `corpus-classes`'s `src/`, the one library whose work is a walk over the corpus. In each file it
//! counts the calls that make a parallel iterator — `.par_iter(`, `.par_iter_mut(`,
//! `.into_par_iter(`, `.par_bridge(`, `.par_chunks(`, `.par_chunks_mut(` and `.par_windows(` —
//! outside `//` comments and string literals, raw strings among them.
//!
//! **The boundary, and what it costs.** A library's own `par_iter` over bands or samples is not
//! read: it is nested work, the thing a walk's thread waits on, and not a walk. Reading every
//! library's `src/` would put two dozen such files in [`HELD`] on a judgment no reading derives,
//! and a list of judgments is the thing a derived population exists to replace. The cost is that a
//! corpus walk written as a library helper — a `pub fn` in `pdf-model` that a test calls — is not
//! seen here; a walk belongs in the program that runs it, and `corpus-classes` is the one library
//! whose work is one, which is why its `src/` is read.
//!
//! A file that holds such a call and is not in [`HELD`] fails, and so does a held file with more
//! calls than its entry states — a new walk added beside a kept one. A held file with *fewer*
//! fails too, with the number to lower the entry to, so the list says what the tree holds (the
//! ratchet's rule, ADR 4252). The reading is shown to name what is planted before its answer over
//! the tree is read (trap 13).

#![expect(
    clippy::expect_used,
    reason = "test code: a gate that cannot read its own repository has not found a defect, and \
              reporting that as one would be worse than stopping"
)]

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// The calls that make a parallel iterator, each read as `.<name>(`.
const PARALLEL: [&str; 7] = [
    "par_iter",
    "par_iter_mut",
    "into_par_iter",
    "par_bridge",
    "par_chunks",
    "par_chunks_mut",
    "par_windows",
];

/// Why a census example keeps its `par_iter`: ADR 3941's rule, that each walk is converted when it
/// is next touched, with the gate here to stop a new one.
const A_CENSUS: &str = "a census run by hand and never by a gate; its documents' work is not \
                        traced here, and it moves to own_threads::map when it is next touched \
                        (ADR 3941, ADR 4252)";

/// Each file kept on `par_iter`, the number of calls it holds, and why.
const HELD: &[(&str, usize, &str)] = &[
    (
        "crates/corpus-classes/src/lib.rs",
        1,
        "classify opens each document, counts its pages and reads its filters' names: pdf-syntax \
         and the page tree, nothing that waits inside rayon",
    ),
    (
        "crates/pdf-formcalc/examples/xfa_script_census.rs",
        1,
        A_CENSUS,
    ),
    ("crates/pdf-model/examples/absence_audit.rs", 1, A_CENSUS),
    (
        "crates/pdf-model/examples/appearance_transparency_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/associated_file_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/black_generation_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/border_overhang_census.rs",
        2,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/border_precedence_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/cloudy_border_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/colour_transform_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/content_budget_census.rs",
        1,
        A_CENSUS,
    ),
    ("crates/pdf-model/examples/crop_box_census.rs", 1, A_CENSUS),
    (
        "crates/pdf-model/examples/damaged_dictionary_consumers.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/display_list_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/geospatial_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/hollow_glyph_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/integer_entry_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/javascript_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/list_continuation_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/long_mitre_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/mcid_stream_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/mesh_triangle_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/name_dictionary_and_file_spec_census.rs",
        1,
        A_CENSUS,
    ),
    ("crates/pdf-model/examples/nchannel_census.rs", 1, A_CENSUS),
    ("crates/pdf-model/examples/nesting_census.rs", 1, A_CENSUS),
    (
        "crates/pdf-model/examples/non_isolated_group_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/object_metadata_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/operator_shape_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/orphan_field_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/overprint_ink_group_census.rs",
        1,
        A_CENSUS,
    ),
    ("crates/pdf-model/examples/parallel_sweep.rs", 2, A_CENSUS),
    (
        "crates/pdf-model/examples/pattern_state_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/print_preference_census.rs",
        1,
        A_CENSUS,
    ),
    ("crates/pdf-model/examples/rebuild_census.rs", 1, A_CENSUS),
    (
        "crates/pdf-model/examples/refused_action_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/refused_segment_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/standing_count_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/stroke_adjustment_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/stroke_cut_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/token_window_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/transfer_function_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/type4_comment_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/type4_operator_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/type4_type_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/unknown_subtype_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/unreached_content_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-model/examples/vertical_form_census.rs",
        1,
        A_CENSUS,
    ),
    ("crates/pdf-model/examples/witness_census.rs", 1, A_CENSUS),
    (
        "crates/pdf-model/tests/oracle.rs",
        3,
        "three walks that do not wait inside rayon: two page counts over the corpus (open and \
         Pages only) and the references' renders of one page, nested in a page's work and each a \
         child process of poppler, mupdf or ghostscript",
    ),
    (
        "crates/pdf-model/tests/save_round_trip.rs",
        1,
        "each document is opened, edited through ViewState and saved, then read by child \
         processes; it interprets no page and decodes no image, so nothing waits inside rayon",
    ),
    (
        "crates/pdf-model/tests/script_corpus.rs",
        1,
        "each document is opened and its fields' scripts run; no page is interpreted and no image \
         decoded, so nothing waits inside rayon",
    ),
    (
        "crates/pdf-model/tests/walks_on_own_threads.rs",
        1,
        "the control: the par_iter walk that must stack documents, which shows the witness can see \
         the hazard (trap 13)",
    ),
    (
        "crates/pdf-script-worker/tests/script_column.rs",
        1,
        "each document's scripts run in a confined worker process with a pool of its own; this \
         process only waits on its pipe",
    ),
    (
        "crates/pdf-script/tests/script_corpus.rs",
        1,
        "each document is opened and its widgets' scripts run; no page is interpreted and no image \
         decoded, so nothing waits inside rayon",
    ),
    (
        "crates/pdf-signature/examples/signature_algorithm_census.rs",
        1,
        A_CENSUS,
    ),
    (
        "crates/pdf-transform/tests/writer_corpus.rs",
        1,
        "each document is written by an attachments plan, which neither renders, splits nor \
         re-encodes images, so nothing waits inside rayon",
    ),
    (
        "crates/viewer-confined/tests/awkward_classes.rs",
        1,
        "each document is drawn by a confined pdf-view-worker process with a pool of its own; this \
         process only waits on its pipe",
    ),
];

/// The repository root, two levels above this crate's manifest.
fn repository_root() -> &'static Path {
    // `CARGO_MANIFEST_DIR` is `<root>/tools/conformance`; a workspace member always has two
    // ancestors, which is the only way this test runs.
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("the manifest directory of a workspace member has two ancestors")
}

/// How many parallel iterators `source` makes, outside `//` comments and string literals.
fn parallel_calls(source: &str) -> usize {
    let code = code_of(source);
    PARALLEL
        .iter()
        .map(|name| code.matches(&format!(".{name}(")).count())
        .sum()
}

/// `source` with each `//` comment and the inside of each `"…"` literal taken out, so that a
/// fixture or a message that names a call is data rather than a walk. A literal may span lines,
/// and a comment ends at its line's end. A raw string (`r"…"`, `r#"…"#`, `br"…"`) is taken out
/// whole and its escapes are not read, since a `"` or a `\` inside it would otherwise leave the
/// reading in or out of a string from there on and hide the calls after it.
fn code_of(source: &str) -> String {
    let mut code = String::with_capacity(source.len());
    let mut in_string = false;
    let mut in_comment = false;
    // The two characters before this one, to tell a raw string's `r` or `br` from the end of a
    // name such as `bar`.
    let mut previous: Option<char> = None;
    let mut earlier: Option<char> = None;
    let mut characters = source.chars().peekable();
    while let Some(character) = characters.next() {
        let before = previous.replace(character);
        let before_that = std::mem::replace(&mut earlier, before);
        let in_name = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
        let opens_raw = character == 'r'
            && (!in_name(before) || (before == Some('b') && !in_name(before_that)));
        if !in_comment && !in_string && opens_raw && skip_raw_string(&mut characters) {
            code.push_str("r\"\"");
            previous = Some('"');
            continue;
        }
        if in_comment {
            if character == '\n' {
                in_comment = false;
                code.push(character);
            }
            continue;
        }
        if in_string {
            match character {
                '\\' => {
                    characters.next();
                }
                '"' => {
                    in_string = false;
                    code.push(character);
                }
                _ => {}
            }
            continue;
        }
        match character {
            '/' if characters.peek() == Some(&'/') => in_comment = true,
            '"' => {
                in_string = true;
                code.push(character);
            }
            // A character literal holding a quote is not a string's start.
            '\'' if characters.peek() == Some(&'"') => {
                code.push(character);
                code.push('"');
                characters.next();
            }
            _ => code.push(character),
        }
    }
    code
}

/// After an `r` that may open a raw string: if `#`s and a `"` follow, takes the string through its
/// closing `"` and as many `#`s, and says so; otherwise takes nothing (a raw identifier such as
/// `r#type`, or any other `r`). A `b` before the `r` was already read as code, which is harmless.
fn skip_raw_string(characters: &mut std::iter::Peekable<std::str::Chars<'_>>) -> bool {
    let mut ahead = characters.clone();
    let mut hashes = 0_usize;
    while ahead.peek() == Some(&'#') {
        ahead.next();
        hashes = hashes.saturating_add(1);
    }
    if ahead.next() != Some('"') {
        return false;
    }
    while let Some(character) = ahead.next() {
        if character == '"' {
            let mut closing = ahead.clone();
            let closed = (0..hashes).all(|_| closing.next() == Some('#'));
            if closed {
                ahead = closing;
                break;
            }
        }
    }
    *characters = ahead;
    true
}

/// Every `.rs` file under `directory`, at any depth.
fn rust_files(directory: &Path, into: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, into);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            into.push(path);
        }
    }
}

/// The directories of `member` whose files are read (see the module comment).
fn read_directories(member: &str) -> Vec<String> {
    let mut directories: Vec<String> = ["tests", "examples", "benches", "src/bin", "test-support"]
        .iter()
        .map(|directory| format!("{member}/{directory}"))
        .collect();
    if member.starts_with("tools/") || member == "crates/corpus-classes" {
        // `src/bin` is inside `src`, and is read once: the paths are deduplicated below.
        directories.push(format!("{member}/src"));
    }
    directories
}

/// Each file of the tree that makes a parallel iterator, as a path from the root, with its count.
fn the_tree() -> BTreeMap<String, usize> {
    let root = repository_root();
    let members = conformance::roots::members(root).expect("the workspace manifest states members");
    let mut found = BTreeMap::new();
    for member in members {
        let mut files = Vec::new();
        for directory in read_directories(&member) {
            rust_files(&root.join(directory), &mut files);
        }
        for file in files {
            let source = fs::read_to_string(&file).expect("a source file of the tree reads");
            let calls = parallel_calls(&source);
            if calls > 0 {
                let relative = file
                    .strip_prefix(root)
                    .expect("a file under the root")
                    .to_string_lossy()
                    .into_owned();
                found.insert(relative, calls);
            }
        }
    }
    found
}

/// What is wrong with `found` against `held`, one sentence a finding.
fn findings(found: &BTreeMap<String, usize>, held: &[(&str, usize, &str)]) -> Vec<String> {
    let mut wrong = Vec::new();
    for (file, &calls) in found {
        match held.iter().find(|(path, _, _)| path == file) {
            None => wrong.push(format!(
                "{file}: {calls} parallel iterator(s) in a file no entry holds — run its \
                 documents on pdf_model::own_threads::map (ADR 3941), or hold it here with why"
            )),
            Some(&(_, allowed, _)) if calls > allowed => wrong.push(format!(
                "{file}: {calls} parallel iterator(s) where its entry holds {allowed} — a new \
                 walk beside a kept one"
            )),
            Some(&(_, allowed, _)) if calls < allowed => wrong.push(format!(
                "{file}: {calls} parallel iterator(s) where its entry holds {allowed} — lower \
                 the entry to {calls}"
            )),
            Some(_) => {}
        }
    }
    for (file, _, _) in held {
        if !found.contains_key(*file) {
            wrong.push(format!(
                "{file}: held, and holds no parallel iterator now — remove the entry"
            ));
        }
    }
    wrong
}

#[test]
fn no_corpus_walk_runs_its_documents_on_the_pool_unheld() {
    let found = the_tree();
    // Shown to read something before its silence is believed: the walks held here are real files.
    assert!(
        found.len() >= HELD.len(),
        "the sweep found {} file(s) for {} entries",
        found.len(),
        HELD.len()
    );
    for (file, _, why) in HELD {
        assert!(!why.trim().is_empty(), "{file}: an entry with no reason");
    }
    let wrong = findings(&found, HELD);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The reading and the verdicts, on planted sources and a planted tree (trap 13).
#[test]
fn the_sweep_names_what_is_planted() {
    assert_eq!(
        parallel_calls("files.par_iter().for_each(|path| walk(path));"),
        1
    );
    assert_eq!(
        parallel_calls("files\n    .into_par_iter()\n    .map(walk)\n    .par_bridge();"),
        2
    );
    assert_eq!(parallel_calls("// files.par_iter() is how this was"), 0);
    assert_eq!(parallel_calls("walk(&files); // not files.par_iter()"), 0);
    assert_eq!(
        parallel_calls("use rayon::prelude::IntoParallelRefIterator;"),
        0
    );
    assert_eq!(
        parallel_calls("let said = \"files.par_iter() is data\"; files.par_iter();"),
        1
    );
    assert_eq!(parallel_calls("let quote = '\"'; files.par_iter();"), 1);
    assert_eq!(parallel_calls("let path = \"a//b\"; files.par_iter();"), 1);
    assert_eq!(
        parallel_calls("let said = \"one line \\\n    and .par_iter() on the next\";"),
        0
    );
    // A raw string holding one `"`, or ending in a `\`, does not leave the reading inside a
    // string: the call after it is counted, and a call inside it is not.
    assert_eq!(parallel_calls("let s = r#\"a\"b\"#; v.par_iter();"), 1);
    assert_eq!(parallel_calls("let s = r\"a\\\"; v.par_iter();"), 1);
    assert_eq!(
        parallel_calls("let s = br##\"x.par_iter()\"#\"##; v.par_iter();"),
        1
    );
    assert_eq!(parallel_calls("let r#type = 1; v.par_iter();"), 1);
    assert_eq!(parallel_calls("let bar = \"x\"; v.par_iter();"), 1);
    // The helpers test crates take in by `#[path]` are read: `tools/conformance/test-support/`
    // is neither `tests/` nor `src/`.
    assert!(
        read_directories("tools/conformance")
            .iter()
            .any(|directory| directory == "tools/conformance/test-support"),
        "{:?}",
        read_directories("tools/conformance")
    );
    assert!(
        read_directories("crates/pdf-model")
            .iter()
            .any(|directory| directory == "crates/pdf-model/test-support")
    );

    let held: &[(&str, usize, &str)] = &[
        ("a/kept.rs", 1, "kept"),
        ("a/lowered.rs", 3, "kept"),
        ("a/gone.rs", 1, "kept"),
    ];
    let mut found = BTreeMap::new();
    found.insert("a/kept.rs".to_owned(), 1);
    assert_eq!(findings(&found, &held[..1]), Vec::<String>::new());
    found.insert("a/kept.rs".to_owned(), 2);
    found.insert("a/lowered.rs".to_owned(), 2);
    found.insert("a/new.rs".to_owned(), 1);
    let wrong = findings(&found, held);
    for planted in [
        "a/kept.rs: 2 parallel iterator(s) where its entry holds 1",
        "a/lowered.rs: 2 parallel iterator(s) where its entry holds 3 — lower the entry to 2",
        "a/new.rs: 1 parallel iterator(s) in a file no entry holds",
        "a/gone.rs: held, and holds no parallel iterator now",
    ] {
        assert!(
            wrong.iter().any(|finding| finding.starts_with(planted)),
            "the sweep did not name {planted:?}: {wrong:#?}"
        );
    }
    assert_eq!(wrong.len(), 4, "{wrong:#?}");
}
