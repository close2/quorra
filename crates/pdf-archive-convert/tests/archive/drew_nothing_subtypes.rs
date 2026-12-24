//! A removed annotation of a subtype this reader constructs no mark for is preserved as the nothing
//! the window drew (ADR 8470), under the shipped `as-shown` profile at PDF/A-2b, whose section
//! 6.3.1 admits none of `Screen`, `Movie` or `3D`.
//!
//! ISO 32000-2 §12.5.6.18 and Table 190 state no artwork for a `Screen` with no `/AP`; Table 306's
//! movie dictionary with no `/Poster` displays none; a `3D` annotation's artwork is clause 13's.
//! The window draws nothing for each, so a `preserve` that keeps what it drew appends no page.
//! Table 306's `/Poster true` is the case the window does draw and no page can hold: the annotation
//! goes, and the report says its marks went with it.

use super::*;

const SUBTYPE_ROW: &str = "annotations/subtype-defined-in-iso-32000-1";
const APPEARANCE_ROW: &str = "annotations/appearance-dictionary-present";

/// A PDF/A-2b page holding one annotation, object 6, stating `entries` and no `/AP`.
fn an_annotation(entries: &str) -> Vec<u8> {
    Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![format!(
            "<< /Type /Annot {entries} /Rect [20 30 60 70] /F 4 >>"
        )],
        ..Conforming::part_two()
    }
    .build()
}

fn as_shown() -> ArchivePlan {
    plan_from(
        pdf_archive_convert::profiles::named("as-shown")
            .expect("a shipped profile")
            .text,
        Target::Two(Level::B),
    )
}

#[test]
fn a_subtype_this_reader_draws_nothing_for_is_removed_with_no_page() {
    for entries in [
        "/Subtype /Screen",
        "/Subtype /Movie /Movie << /F (clip.avi) >>",
        "/Subtype /3D /3DD << /Type /3DRef >>",
    ] {
        let source = an_annotation(entries);
        let (report, output) = convert_with_plan(&source, &as_shown());
        for row in [SUBTYPE_ROW, APPEARANCE_ROW] {
            assert!(
                matches!(
                    decision(&report, row),
                    Decision::Configured {
                        rewrite: Rewrite::ForbiddenAnnotationRemoved,
                        ..
                    }
                ),
                "{entries}, {row}: {:?}\n{}",
                decision(&report, row),
                conversion(&report).render()
            );
        }
        let output = output.unwrap_or_else(|| panic!("{entries}: the document converts"));
        assert_eq!(
            holds(&output, Target::Two(Level::B)).verdict(),
            Verdict::Conforms,
            "{entries}"
        );
        let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
        let tree = pdf_model::Pages::new(&held);
        assert_eq!(tree.len(), 1, "{entries}: no page is appended");
        let page = tree.get(0).expect("the producer's page");
        assert!(
            held.get_key(&page.dict, "Annots").is_null(),
            "{entries}: the annotation is gone"
        );
    }
}

#[test]
fn a_movie_whose_poster_comes_from_the_movie_file_goes_and_is_named() {
    // Table 306: "If it is the boolean value true, the poster image shall be retrieved from the
    // movie file" — a window that shows video draws it (ADR 3609), so the window did draw
    // something, and none of it is anything a page of this converter's holds. The document converts
    // without it, which `as-shown` says of this annotation alone (ADR 9871).
    let source = an_annotation("/Subtype /Movie /Movie << /F (clip.avi) /Poster true >>");
    let mut plan = as_shown();
    plan.authorised.forbidden_annotation = true;
    let (report, output) = convert_with_plan(&source, &plan);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(
        holds(&output, Target::Two(Level::B)).verdict(),
        Verdict::Conforms
    );
    let because = conversion(&report)
        .removed_annotations
        .first()
        .and_then(|removed| removed.marks_not_kept.clone())
        .expect("the annotation is named with why its marks went");
    assert!(
        because.contains("states no normal appearance stream"),
        "{because}"
    );
}
