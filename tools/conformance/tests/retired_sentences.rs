//! No comment in the tree's Rust, C and C++ sources narrates its own history or its code's, beyond
//! the sites held below, whose counts may only fall.
//!
//! Not a conformance question; it lives here for `state_sections.rs`'s reason — this is the crate
//! whose gates read the repository's own files rather than a PDF.
//!
//! # What it guards
//!
//! `CLAUDE.md`'s comment rule ("Where knowledge lives") says a comment carries the current reason
//! and cites the ADR that argued it, and ADR 1023 says what it may not carry: what the comment
//! said before, which session changed it, or that an earlier reading was wrong. Such a sentence is
//! deleted, and any argument it carries moves to the ADR it belongs to. Section 5 of that ADR names
//! two classes whose counts may only fall. The session ordinal is held at zero by
//! `spelled_ordinals.rs` and `round_numbers.rs`; this is the gate of the second, the retired
//! sentence (ADR 6336).
//!
//! # What it counts
//!
//! A comment line on which one of [`SHAPES`] starts: a run of words, in any case, each at a word's
//! start and end, separated by whitespace only — which may be the break between two lines of one
//! comment, since a wrapped paragraph splits a phrase as readily as anything else. The comments are
//! `test-support/comment_text.rs`'s, so a phrase in a string literal is code, not a comment.
//!
//! The shapes are the ones whose sites read as history when every one was read. ADR 1023 section 5
//! also lists "this sentence", "was wrong" and "no longer", and in a source comment each is mostly a
//! sentence about what the program, a file or the standard is now: of twenty of each, read, four,
//! nine and ten were history. They stay a reading list and are not a ratchet.
//!
//! A line a shape starts on that is not a retired sentence is named in [`NOT_HISTORY`] by its
//! whole text, which is how a judgement made once stays checkable: edit the line and it is counted
//! again, to be read again. An entry no shape matches any more fails until it is taken off.
//!
//! # The held list
//!
//! Each file whose comments hold a site is held by its count, with `==`, so a fall is written
//! down rather than banked (ADR 1637) and a file not on the list fails at its first site. The list
//! may only shrink: an entry whose count reaches zero leaves it. This file is the one source the
//! walk leaves out, so that its own wording can never be the hit.

#![expect(
    clippy::expect_used,
    clippy::print_stdout,
    reason = "test code: a gate that cannot read its own repository has not found a defect, and \
              reporting that as one would be worse than stopping"
)]

use std::fs;
use std::path::Path;

#[path = "../test-support/comment_text.rs"]
mod comment_text;

use comment_text::{Dialect, ROOTS, comment_text, is_identifier, repository_root, sources_under};

/// This gate's own source, relative to the repository root, which the walk leaves out.
const THIS_FILE: &str = "tools/conformance/tests/retired_sentences.rs";

/// The phrases a retired sentence is written in, each a run of lower-case words.
const SHAPES: [&[&str]; 16] = [
    &["used", "to", "say"],
    &["used", "to", "read"],
    &["used", "to", "state"],
    &["used", "to", "claim"],
    &["used", "to", "be"],
    &["it", "used", "to"],
    &["this", "used", "to"],
    &["they", "used", "to"],
    &["which", "used", "to"],
    &["that", "used", "to"],
    &["earlier", "version", "of", "this"],
    &["earlier", "version", "of", "it"],
    &["this", "comment", "said"],
    &["this", "comment", "used"],
    &["once", "said"],
    &["previously", "said"],
];

/// The comment lines a shape starts on that are not a retired sentence, each by its file and its
/// whole trimmed text, read one by one when this gate was written.
const NOT_HISTORY: [(&str, &str); 23] = [
    // What a file or a run states before and after: the program reporting a change it made
    // or a page it compares, not a comment narrating its own past.
    (
        "crates/pdf-archive-convert/src/decision/colour_and_graphics.rs",
        r"/// Nothing is lost and something is all the same different: the file used to state a name whose",
    ),
    (
        "crates/pdf-archive-convert/src/report.rs",
        r"/// so the report is the only place a user can read what the file used to say — and it names",
    ),
    (
        "crates/pdf-model/tests/corpus.rs",
        r"/// It falls as features land, and a document that joins without a new *report* is one that used",
    ),
    (
        "crates/pdf-model/tests/oracle.rs",
        r"/// group with a diagnosis beside it; a page arriving in it is a page that used to agree,",
    ),
    (
        "crates/pdf-model/tests/oracle.rs",
        r"// ambiguous page is held by name, so a page that used to agree cannot arrive here in",
    ),
    (
        "crates/pdf-syntax/tests/cross_references.rs",
        r"/// stream that used to hold the page — and the entry the scan made must survive the recovery,",
    ),
    (
        "crates/pdf-transform/src/redact/painting.rs",
        r"// §8.5.4's boundary, re-stated after the marks it used to accompany. The producer's own",
    ),
    (
        "crates/pdf-transform/src/structure/write.rs",
        r"// reference depending on an entry a dropped ancestor used to state.",
    ),
    (
        "crates/pdf-vfs/tests/write_corpus.rs",
        r"/// Compares one page of an edited document with the page of the source it used to be.",
    ),
    (
        "crates/viewer-confined/src/protocol/marks.rs",
        r"/// from the render would place the page where it used to be.",
    ),
    // A standard's own retired text: an erratum struck or rewrote the sentence, and saying what
    // it read is a fact about the specification (ADR 3581).
    (
        "crates/pdf-font/src/loading/opening.rs",
        r"/// compatibility sentence beneath Table 109 that once said so outright was replaced by a",
    ),
    (
        "crates/pdf-font/src/standard.rs",
        r"//! **The clause used to say so in a `shall` and no longer does.** Errata Collection 3 (Issue #47",
    ),
    (
        "crates/pdf-model/src/annotation.rs",
        r"// A `Screen` with no appearance stream draws nothing and reports nothing. §12.5.6.18 once",
    ),
    (
        "crates/pdf-model/src/content/ext_gstate.rs",
        r"///   component. §10.6.5.6 used to say so in a sentence contrasting the two uses of a component",
    ),
    (
        "crates/pdf-model/src/type3.rs",
        r#"/// dropped (ADR 0252, ADR 0253). §9.6.4's step d) used to read "shall be looked up in the"#,
    ),
    (
        "crates/pdf-signature/src/signature.rs",
        r#"/// (§7.5.6), so the entry binds it. The sentence that used to dispose of it — "absence of this key"#,
    ),
    (
        "crates/pdf-syntax/src/crypt.rs",
        r#"// the block cipher and so needs no mode at all. The clause used to say "with an"#,
    ),
    // A checker describing the class of ledger note or erratum record it reads.
    (
        "tools/conformance/src/inapplicable.rs",
        r"//! - **A row's own correction.** A note narrating what it used to say reproduces the retired",
    ),
    (
        "tools/conformance/src/last_sentences.rs",
        r"//! first line of the note saying what the row used to be. Both sites carry the same tell, and it",
    ),
    (
        "tools/conformance/src/overstated.rs",
        r"/// Whether either side's words read as a correction narrating what the row used to say.",
    ),
    (
        "tools/conformance/src/overstated.rs",
        r"/// Whether the words read as a correction quoting what the row used to say.",
    ),
    (
        "tools/spec-errata/src/applied.rs",
        r"//!   record an erratum is to say what the sentence used to be. §9.10.3's row does exactly that,",
    ),
    (
        "tools/spec-errata/src/applied.rs",
        r#"/// both ways round: `standard.rs` says "\[t]he clause used to say so in a `shall` and no longer"#,
    ),
];

/// The files whose sites are their owners' to rewrite, with the count of comment lines each holds.
const HELD: [(&str, usize); 156] = [
    ("crates/confined-transport/src/supervision.rs", 1),
    ("crates/inherited-descriptors/src/lib.rs", 1),
    ("crates/pdf-archive-convert/src/to_unicode.rs", 1),
    (
        "crates/pdf-archive-convert/tests/archive/every_loss_stated.rs",
        1,
    ),
    ("crates/pdf-archive/examples/targets.rs", 1),
    ("crates/pdf-archive/src/coverage.rs", 1),
    ("crates/pdf-archive/src/editions.rs", 1),
    ("crates/pdf-archive/src/survey.rs", 3),
    ("crates/pdf-archive/src/survey/fonts.rs", 1),
    ("crates/pdf-archive/src/table/file_structure.rs", 3),
    ("crates/pdf-archive/src/table/fonts.rs", 3),
    ("crates/pdf-archive/src/table/graphics.rs", 1),
    ("crates/pdf-archive/src/table/interaction.rs", 1),
    ("crates/pdf-archive/src/table/metadata.rs", 2),
    ("crates/pdf-archive/tests/unwitnessed.rs", 2),
    ("crates/pdf-archive/tests/verdict.rs", 1),
    ("crates/pdf-colour/src/colour.rs", 1),
    ("crates/pdf-colour/src/colour/separation.rs", 1),
    ("crates/pdf-colour/src/function.rs", 2),
    ("crates/pdf-colour/src/shading.rs", 1),
    ("crates/pdf-font/src/loading.rs", 3),
    ("crates/pdf-font/src/loading/codes.rs", 1),
    ("crates/pdf-font/src/metrics.rs", 1),
    ("crates/pdf-font/src/name_keyed.rs", 1),
    ("crates/pdf-font/src/restate.rs", 1),
    ("crates/pdf-font/src/vertical.rs", 1),
    ("crates/pdf-fuse/src/kernel.rs", 1),
    ("crates/pdf-fuse/src/lib.rs", 1),
    ("crates/pdf-model/src/action.rs", 2),
    ("crates/pdf-model/src/annotation.rs", 1),
    ("crates/pdf-model/src/appearance.rs", 1),
    ("crates/pdf-model/src/article.rs", 1),
    ("crates/pdf-model/src/attachment.rs", 1),
    ("crates/pdf-model/src/attachment/filing.rs", 1),
    ("crates/pdf-model/src/collection.rs", 1),
    ("crates/pdf-model/src/content/annotations.rs", 1),
    ("crates/pdf-model/src/content/ext_gstate.rs", 1),
    ("crates/pdf-model/src/content/reader.rs", 1),
    ("crates/pdf-model/src/content/report.rs", 1),
    ("crates/pdf-model/src/content/run/operands.rs", 1),
    ("crates/pdf-model/src/content/text/show.rs", 1),
    ("crates/pdf-model/src/content/transparency/commands.rs", 1),
    ("crates/pdf-model/src/content/transparency/group_runs.rs", 1),
    ("crates/pdf-model/src/content/transparency/press.rs", 1),
    ("crates/pdf-model/src/content/transparency/shape.rs", 2),
    ("crates/pdf-model/src/content/transparency/transfer.rs", 1),
    ("crates/pdf-model/src/image/convert.rs", 1),
    ("crates/pdf-model/src/image/space.rs", 1),
    ("crates/pdf-model/src/page.rs", 1),
    ("crates/pdf-model/src/structure/owners.rs", 1),
    ("crates/pdf-model/src/variable_text.rs", 2),
    ("crates/pdf-model/src/viewer_preferences.rs", 1),
    ("crates/pdf-model/tests/accessibility.rs", 1),
    ("crates/pdf-model/tests/annotations.rs", 1),
    ("crates/pdf-model/tests/collections.rs", 1),
    ("crates/pdf-model/tests/colour_paths.rs", 2),
    ("crates/pdf-model/tests/contents_entry.rs", 1),
    ("crates/pdf-model/tests/damaged_char_procs.rs", 1),
    ("crates/pdf-model/tests/hostile_budgets.rs", 1),
    ("crates/pdf-model/tests/image_masks.rs", 1),
    ("crates/pdf-model/tests/jbig2.rs", 1),
    ("crates/pdf-model/tests/marked_content_scope.rs", 1),
    ("crates/pdf-model/tests/missing_resources.rs", 1),
    ("crates/pdf-model/tests/numbers_without_digits.rs", 2),
    ("crates/pdf-model/tests/oracle.rs", 11),
    ("crates/pdf-model/tests/selection_geometry.rs", 3),
    ("crates/pdf-model/tests/silent_fonts.rs", 2),
    ("crates/pdf-model/tests/transfer_functions.rs", 1),
    ("crates/pdf-model/tests/transparency_groups.rs", 2),
    ("crates/pdf-model/tests/variable_text.rs", 1),
    ("crates/pdf-render/src/geom.rs", 1),
    ("crates/pdf-render/src/paint.rs", 2),
    ("crates/pdf-render/src/shading.rs", 1),
    ("crates/pdf-render/src/sub_pixel.rs", 2),
    ("crates/pdf-sandbox/src/decode.rs", 1),
    ("crates/pdf-sandbox/src/jpeg.rs", 2),
    ("crates/pdf-sandbox/tests/reaping.rs", 1),
    ("crates/pdf-signature/src/pss.rs", 1),
    ("crates/pdf-signature/tests/signatures.rs", 2),
    ("crates/pdf-syntax/src/crypt.rs", 1),
    ("crates/pdf-syntax/src/document/sources.rs", 2),
    ("crates/pdf-syntax/src/filter.rs", 4),
    ("crates/pdf-syntax/src/parser.rs", 1),
    ("crates/pdf-syntax/src/write.rs", 1),
    ("crates/pdf-syntax/src/xref.rs", 1),
    ("crates/pdf-transform/src/structure.rs", 1),
    ("crates/pdf-vfs-ffi/tests/the_kio_worker.rs", 3),
    ("crates/pdf-vfs/src/inventory.rs", 1),
    ("crates/render-cpu/src/image.rs", 1),
    ("crates/render-cpu/src/mask_cache.rs", 2),
    ("crates/render-cpu/src/shading.rs", 1),
    ("crates/render-gpu/tests/headless_gpu.rs", 2),
    ("crates/render-raster/src/cache.rs", 1),
    ("crates/render-raster/src/scene/fills.rs", 1),
    ("crates/render-raster/tests/corpus.rs", 2),
    ("crates/render-raster/tests/headless_quorra.rs", 1),
    ("crates/render-raster/tests/sub_pixel_coverage.rs", 4),
    ("crates/test-scenes/src/lib.rs", 1),
    ("crates/viewer-confined/src/protocol/display_list.rs", 1),
    ("crates/viewer-confined/src/protocol/marks.rs", 1),
    ("crates/viewer-confined/src/worker.rs", 1),
    ("crates/viewer-core/src/accessibility.rs", 1),
    ("crates/viewer-core/src/notes.rs", 1),
    ("crates/viewer-core/src/open.rs", 1),
    ("crates/viewer-core/src/presentation.rs", 1),
    ("crates/viewer-core/src/viewer/geometry.rs", 1),
    ("crates/viewer-core/src/viewer/layout.rs", 1),
    ("crates/viewer-core/src/viewer/pointer.rs", 1),
    ("crates/viewer-core/tests/accessibility_census.rs", 1),
    ("crates/viewer-core/tests/fragments.rs", 1),
    ("crates/viewer-core/tests/headless.rs", 4),
    ("crates/viewer-core/tests/sub_page_navigation.rs", 1),
    ("crates/viewer-device/src/compose.rs", 1),
    ("crates/viewer-device/src/stale.rs", 7),
    ("crates/viewer-device/src/stale/placement.rs", 1),
    ("crates/viewer-device/src/stale/plan.rs", 1),
    ("crates/viewer-device/src/stale/tests.rs", 2),
    ("crates/viewer-gtk/src/controls.rs", 1),
    ("crates/viewer-gtk/src/page.rs", 1),
    ("crates/viewer-host/src/panel.rs", 1),
    ("crates/viewer-host/src/policy.rs", 1),
    ("crates/viewer-host/src/report.rs", 1),
    ("crates/viewer-qt/cpp/window.cpp", 1),
    ("crates/viewer-qt/src/host/forms.rs", 1),
    ("crates/viewer-qt/src/page.rs", 1),
    ("crates/viewer-ui/src/bin/quorra-confined/screen.rs", 1),
    ("crates/viewer-ui/src/bin/quorra/access.rs", 4),
    ("crates/viewer-ui/src/bin/quorra/arguments.rs", 1),
    ("crates/viewer-ui/src/bin/quorra/composer.rs", 1),
    ("crates/viewer-ui/src/bin/quorra/dispatch.rs", 1),
    ("crates/viewer-ui/src/bin/quorra/presentation.rs", 1),
    ("crates/viewer-ui/src/bin/quorra/sidebar.rs", 1),
    ("crates/viewer-ui/src/chrome.rs", 1),
    (
        "raster/crates/raster-gpu/examples/lane_placement/fixture.rs",
        2,
    ),
    (
        "raster/crates/raster-gpu/examples/lane_placement/measure.rs",
        1,
    ),
    (
        "raster/crates/raster-gpu/examples/present_thread/rate.rs",
        1,
    ),
    ("raster/crates/raster-gpu/examples/residue_clip.rs", 1),
    ("raster/crates/raster-gpu/src/device/render.rs", 1),
    ("raster/crates/raster-gpu/src/device/staging.rs", 3),
    ("raster/crates/raster-gpu/src/encode/instance.rs", 2),
    ("raster/crates/raster-gpu/src/mask.rs", 1),
    ("raster/crates/raster-gpu/src/pipeline/tests.rs", 1),
    ("raster/crates/raster-gpu/src/raster/reduce.rs", 1),
    ("raster/crates/raster-gpu/src/raster/stroke.rs", 1),
    ("raster/crates/raster-gpu/src/resources.rs", 1),
    ("raster/crates/raster-gpu/tests/coverage_lanes.rs", 1),
    ("raster/crates/raster-gpu/tests/encode_threads.rs", 2),
    ("raster/crates/raster-gpu/tests/perf_gate.rs", 2),
    ("raster/crates/raster-gpu/tests/readback_cost.rs", 1),
    ("tools/conformance/src/ledger.rs", 1),
    ("tools/conformance/src/prose.rs", 1),
    ("tools/conformance/tests/conformance.rs", 1),
    ("tools/conformance/tests/fuzz_workspace.rs", 1),
    ("tools/pdfref/src/lib.rs", 2),
    ("tools/pdfref/src/reference.rs", 1),
    ("tools/safedocs/src/main.rs", 1),
];

/// The lines of `text` on which a shape starts, in order and each once, with the shape.
fn retired_in(text: &[Option<(char, usize)>]) -> Vec<(usize, String)> {
    let character = |index: usize| -> Option<char> {
        text.get(index)
            .copied()
            .flatten()
            .map(|(character, _)| character.to_ascii_lowercase())
    };
    // The end of `word` if it is spelled at `from`, followed by the end of a word.
    let word_at = |from: usize, word: &str| -> Option<usize> {
        let mut cursor = from;
        for expected in word.chars() {
            (character(cursor) == Some(expected)).then_some(())?;
            cursor = cursor.saturating_add(1);
        }
        character(cursor)
            .is_none_or(|after| !is_identifier(after))
            .then_some(cursor)
    };
    let mut found: Vec<(usize, String)> = Vec::new();
    for (start, entry) in text.iter().enumerate() {
        let Some((_, line)) = entry else { continue };
        let starts_a_word = start
            .checked_sub(1)
            .and_then(character)
            .is_none_or(|previous| !is_identifier(previous));
        if !starts_a_word || found.last().is_some_and(|(last, _)| last == line) {
            continue;
        }
        let matched = SHAPES.iter().find(|shape| {
            let mut cursor = start;
            for (index, word) in shape.iter().enumerate() {
                if index > 0 {
                    let gap = cursor;
                    while character(cursor).is_some_and(char::is_whitespace) {
                        cursor = cursor.saturating_add(1);
                    }
                    if cursor == gap {
                        return false;
                    }
                }
                match word_at(cursor, word) {
                    Some(end) => cursor = end,
                    None => return false,
                }
            }
            true
        });
        if let Some(shape) = matched {
            found.push((*line, shape.join(" ")));
        }
    }
    found
}

/// The lines `path` holds a retired sentence on, read as the language its extension names.
fn sites(path: &Path, source: &str) -> Vec<(usize, String)> {
    let dialect = match path.extension().and_then(|extension| extension.to_str()) {
        Some("c" | "h") => Dialect::C,
        Some("cpp") => Dialect::Cpp,
        _ => Dialect::Rust,
    };
    retired_in(&comment_text(source, dialect))
}

/// The reader finds what it states and nothing else (trap 13): a retired sentence in a line, a doc
/// and a block comment is a site, on the line it starts, and so is one wrapped onto the comment's
/// next line; the same words in a string or an identifier are not, and neither is "used to" naming
/// a purpose.
#[test]
fn the_reader_is_the_shape_it_states() {
    let planted = concat!(
        "// This used to be a cache.\n",
        "/// An earlier version of this kept two.\n",
        "let said = \"this comment said so\";\n",
        "fn it_used_to_be() {}\n",
        "// The table is used to decode the stream.\n",
        "/* It used\n",
        "   to draw twice. */\n",
        "// Both lines say what it used\n",
        "// to read.\n",
    );
    let lines: Vec<usize> = sites(Path::new("planted.rs"), planted)
        .into_iter()
        .map(|(line, _)| line)
        .collect();
    assert_eq!(
        lines,
        [1, 2, 6, 8],
        "the reader does not read what it states"
    );
}

#[test]
fn no_comment_narrates_its_own_history() {
    let root = repository_root();
    let mut sources = Vec::new();
    for directory in ROOTS {
        sources_under(&root.join(directory), &mut sources);
    }
    sources.sort();
    let mut owed = Vec::new();
    let mut counted: Vec<(String, usize)> = Vec::new();
    let mut exempted = [0_usize; NOT_HISTORY.len()];
    let mut total = 0_usize;
    for path in &sources {
        let relative = path
            .strip_prefix(root)
            .unwrap_or(path)
            .display()
            .to_string();
        if relative == THIS_FILE {
            continue;
        }
        let text = fs::read_to_string(path).expect("a source file of the tree is readable");
        let held = HELD.iter().any(|(file, _)| *file == relative);
        let mut count = 0_usize;
        for (number, shape) in sites(path, &text) {
            let line = text
                .lines()
                .nth(number.saturating_sub(1))
                .unwrap_or_default()
                .trim();
            if let Some(index) = NOT_HISTORY
                .iter()
                .position(|(file, exempt)| *file == relative && *exempt == line)
                && let Some(uses) = exempted.get_mut(index)
            {
                *uses = uses.saturating_add(1);
                continue;
            }
            count = count.saturating_add(1);
            let located = format!("{relative}:{number}: [{shape}] {line}");
            if held {
                println!("  held  {located}");
            } else {
                owed.push(located);
            }
        }
        if count > 0 {
            total = total.saturating_add(count);
            counted.push((relative, count));
        }
    }
    println!(
        "{} source(s) read, Rust, C and C++ under {ROOTS:?}; {total} comment line(s) narrate \
         their history, {} of them in {} held file(s); {} line(s) a shape starts on read as not \
         history",
        sources.len(),
        total.saturating_sub(owed.len()),
        HELD.len(),
        exempted.iter().sum::<usize>()
    );
    assert!(
        sources.len() > 1000,
        "{} source(s) read: the population is not the tree",
        sources.len()
    );
    assert!(
        owed.is_empty(),
        "a comment carries the current reason and the ADR that argued it, never its own history \
         (ADR 1023); rewrite these as what is, moving any argument into its ADR, or, where one is \
         not history at all, name its line in NOT_HISTORY:\n{}",
        owed.join("\n")
    );
    let unmatched: Vec<String> = NOT_HISTORY
        .iter()
        .zip(exempted)
        .filter(|(_, uses)| *uses == 0)
        .map(|((file, line), _)| format!("{file}: {line}"))
        .collect();
    assert!(
        unmatched.is_empty(),
        "an entry of NOT_HISTORY names a line no shape starts on now; take it off the list:\n{}",
        unmatched.join("\n")
    );
    let moved: Vec<String> = HELD
        .iter()
        .filter_map(|(file, held)| {
            let now = counted
                .iter()
                .find(|(path, _)| path == file)
                .map_or(0, |(_, count)| *count);
            (now != *held).then(|| format!("{file}: held at {held}, counted {now}"))
        })
        .collect();
    assert!(
        moved.is_empty(),
        "a held file's count moved; write the new count down, and take a file at zero off the \
         list (ADR 1637):\n{}",
        moved.join("\n")
    );
}
