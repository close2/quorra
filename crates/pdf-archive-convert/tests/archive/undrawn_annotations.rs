//! An annotation that states no appearance, and whose kind the standard describes no artwork for, is
//! kept with an appearance that draws nothing (ADR 11579).
//!
//! ISO 19005-2 section 6.3.3 asks an appearance dictionary of it. ISO 32000-2 §12.5.6.23's Table 195
//! describes a `Redact` annotation's overlay for the page after its content was removed, §12.5.6.12
//! states no artwork for a stamp's legend and §12.5.6.11 none for a caret, so the window draws nothing.

use super::annotation_flags::shipped;
use super::the_picture_is_always_had::drawn_at;
use super::*;

const B: Target = Target::Two(Level::B);
const ROW: &str = "annotations/appearance-dictionary-present";

/// A PDF/A-2b page whose one annotation, object 6, states `entries` and no `/AP`.
fn an_annotation(entries: &str) -> Vec<u8> {
    Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![format!(
            "<< /Type /Annot {entries} /Rect [20 30 60 70] /F 4 /Contents (kept words) >>"
        )],
        ..Conforming::part_two()
    }
    .build()
}

const KINDS: [&str; 3] = [
    "/Subtype /Redact /IC [0 0 0] /OverlayText (gone)",
    "/Subtype /Stamp /Name /Approved",
    "/Subtype /Caret",
];

#[test]
fn an_annotation_nothing_says_a_mark_for_stays_and_draws_nothing() {
    for profile in [
        "as-shown",
        "at-least-a-scan",
        "state-every-loss",
        "no-data-loss",
    ] {
        for entries in KINDS {
            let source = an_annotation(entries);
            let (report, output) = convert_with_plan(&source, &shipped(profile, B));
            let said = conversion(&report);
            let output =
                output.unwrap_or_else(|| panic!("{profile}, {entries}: {}", said.render()));
            assert_eq!(holds(&output, B).verdict(), Verdict::Conforms, "{profile}");
            assert!(
                said.losses().contains(Loss::UndrawnAnnotation),
                "{profile}, {entries}: {}",
                said.render()
            );
            assert!(
                !said.losses().contains(Loss::DocumentAsImages),
                "{profile}, {entries}: the document is kept"
            );
            let held =
                Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("it opens");
            let page = pdf_model::Pages::new(&held).get(0).expect("the page");
            let annotations = held.get_key(&page.dict, "Annots");
            let annotation = held.resolve(&annotations.as_array().expect("the annotations")[0]);
            let annotation = annotation.as_dict().expect("the annotation");
            assert_eq!(
                held.get_key(annotation, "Contents").as_string(),
                Some(&b"kept words"[..]),
                "{profile}, {entries}"
            );
            assert_eq!(
                drawn_at(&source, 72.0).data,
                drawn_at(&output, 72.0).data,
                "{profile}, {entries}: the page looks as it did"
            );
        }
    }
}

#[test]
fn a_profile_that_does_not_take_the_loss_stops_and_says_why() {
    let source = an_annotation(KINDS[0]);
    for profile in ["refuse-any-loss", "only-metadata-loss", "keep-everything"] {
        let (report, output) = convert_with_plan(&source, &shipped(profile, B));
        assert!(output.is_none(), "{profile}");
        assert!(!decision(&report, ROW).proceeds(), "{profile}");
    }
}
