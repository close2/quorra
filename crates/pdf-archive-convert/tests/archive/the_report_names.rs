//! What a decision's sentence says the report names, the report names (ADR 9594).
//!
//! Each fixture is the smallest file taking one rewrite whose sentence promises the objects it
//! was written in, and the assertion is that the text a person reads and the JSON both hold the
//! object's number.

use super::*;

/// The row `requirement` got, converted at PDF/A-2b, holds `rewrite` and names `object`.
#[track_caller]
fn names_the_object(source: &Conforming, requirement: &str, rewrite: Rewrite, object: &str) {
    let target = Target::Two(Level::B);
    let (report, output) = convert(&source.build(), target, Authorisations::default());
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(decision(&report, requirement).rewrite(), Some(rewrite));
    let text = conversion(&report).render();
    let row = text
        .split_once(&format!("  {requirement} ("))
        .map(|(_, after)| after.lines().take(4).collect::<Vec<_>>().join("\n"))
        .expect("the requirement's row");
    assert!(
        row.contains(&format!("in object(s) {object}")),
        "the row names no object: {row}"
    );
    let json = conversion(&report).to_json().render();
    let named = format!("\"objects\": [\"{object}\"]");
    let flat: String = json.split_whitespace().collect::<Vec<_>>().join(" ");
    let flat = flat.replace("[ ", "[").replace(" ]", "]");
    assert!(flat.contains(&named), "the JSON names no object");
}

/// A conforming page setting the graphics state object 6, which states `entries`.
fn a_state_with(entries: &str) -> Conforming {
    Conforming {
        resources: "/ExtGState << /G0 6 0 R >>".to_owned(),
        contents: Some((String::new(), b"/G0 gs\n".to_vec())),
        objects: vec![format!("<< /Type /ExtGState {entries} >>")],
        ..Conforming::part_two()
    }
}

#[test]
fn a_stream_whose_filter_name_is_spelled_out_is_named() {
    let source = Conforming {
        contents: Some(("/Filter /AHx".to_owned(), b"71 0A 51 0A>".to_vec())),
        ..Conforming::part_two()
    };
    names_the_object(
        &source,
        "file-structure/stream-filters-are-standard",
        Rewrite::FilterNamesSpelledOut,
        "4 0",
    );
}

#[test]
fn a_graphics_state_whose_rendering_intent_is_restated_is_named() {
    names_the_object(
        &a_state_with("/RI /Vivid"),
        "graphics/rendering-intent-entries-name-one-of-four",
        Rewrite::RenderingIntent,
        "6 0",
    );
}

#[test]
fn a_graphics_state_that_loses_an_identity_transfer_function_is_named() {
    names_the_object(
        &a_state_with("/TR /Identity"),
        "graphics/no-transfer-function-in-a-graphics-state",
        Rewrite::IdentityTransferFunctionRemoved,
        "6 0",
    );
}

#[test]
fn a_halftone_that_loses_an_identity_transfer_function_is_named() {
    let source = Conforming {
        objects: vec![
            "<< /Type /ExtGState /HT 7 0 R >>".to_owned(),
            "<< /Type /Halftone /HalftoneType 1 /Frequency 60 /Angle 45 /SpotFunction /Round \
             /TransferFunction /Identity >>"
                .to_owned(),
        ],
        ..a_state_with("")
    };
    names_the_object(
        &source,
        "graphics/halftone-transfer-function-only-where-required",
        Rewrite::IdentityTransferFunctionRemoved,
        "7 0",
    );
}

#[test]
fn an_annotation_whose_appearance_states_are_collapsed_is_named() {
    let form = "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Length 0 >>\nstream\n\n\
                endstream";
    let source = Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /F 4 /AS /On \
             /AP << /N << /On 7 0 R /Off 8 0 R >> >> >>"
                .to_owned(),
            form.to_owned(),
            form.to_owned(),
        ],
        ..Conforming::part_two()
    };
    names_the_object(
        &source,
        "annotations/normal-appearance-shape",
        Rewrite::NormalAppearanceFromState,
        "6 0",
    );
}

/// Every `.rs` file under `at`, with its text.
fn sources_under(at: &std::path::Path, into: &mut Vec<(std::path::PathBuf, String)>) {
    for entry in std::fs::read_dir(at).expect("the source directory") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            sources_under(&path, into);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            let text = std::fs::read_to_string(&path).expect("a source file");
            into.push((path, text));
        }
    }
}

/// A sentence whose lines were joined without its indentation being taken out reads with a run of
/// spaces in the middle of it. No table holds every sentence this crate can say, so the sources
/// are what is asked.
#[test]
fn no_sentence_holds_a_run_of_spaces() {
    let mut sources = Vec::new();
    sources_under(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut sources,
    );
    let mut found = Vec::new();
    for (path, text) in &sources {
        for (at, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.starts_with("//") {
                continue;
            }
            // The indentation of a report's own line follows an escaped newline.
            let line = line.replace("\\n", "\n");
            let run = line.split('\n').any(|part| {
                part.match_indices("    ").any(|(at, _)| {
                    let (before, after) = part.split_at(at);
                    before.ends_with(|c: char| c.is_alphanumeric() || ",.;—".contains(c))
                        && after.trim_start().starts_with(char::is_alphanumeric)
                })
            });
            if run {
                found.push(format!("{}:{}", path.display(), at.saturating_add(1)));
            }
        }
    }
    assert!(
        found.is_empty(),
        "sentences holding a run of spaces: {found:#?}"
    );
}
