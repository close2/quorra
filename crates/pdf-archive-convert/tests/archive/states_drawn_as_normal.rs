//! ISO 19005-2 and ISO 19005-4 section 6.3.3: an appearance dictionary holds `/N` alone. ISO
//! 32000-2 §12.5.5's Table 170 gives `/R` and `/D` the default "the value of the N entry", so where
//! the producer's down or rollover appearance is the normal one, written again byte for byte, the
//! removal leaves a reader drawing in that state exactly what it drew before: nothing is lost and
//! the row is mechanical (ADR 6103). The shape is veraPDF's `6-3-3-t02-fail-a`.
use super::{
    Authorisations, Conforming, Decision, Flavour, Level, Loss, Losses, Rewrite, Target, Verdict,
    conversion, convert, decision, holds, stream,
};

const ROW: &str = "annotations/appearance-dictionary-holds-only-normal";

/// A circle whose normal appearance paints `normal` and whose down appearance paints `down`.
pub(super) fn a_circle_drawn(normal: &[u8], down: &[u8], target: Target) -> Vec<u8> {
    let base = if matches!(target, Target::Two(_)) {
        Conforming::part_two()
    } else {
        Conforming::default()
    };
    let form = "/Type /XObject /Subtype /Form /BBox [0 0 100 100] /Resources << >>";
    Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Circle /Rect [10 10 110 110] /F 4 \
             /AP << /N 7 0 R /D 8 0 R >> >>"
                .to_owned(),
        ],
        binary_objects: vec![stream(form, normal), stream(form, down)],
        ..base
    }
    .build()
}

pub(super) const RING: &[u8] = b"0 0 1 RG 50 50 m 90 50 l S\n";

#[test]
fn a_down_appearance_that_is_the_normal_one_goes_and_nothing_is_lost() {
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let source = a_circle_drawn(RING, RING, target);
        let (report, output) = convert(&source, target, Authorisations::default());
        assert_eq!(
            decision(&report, ROW),
            Decision::Mechanical(Rewrite::ExtraAppearanceStatesRemoved),
            "{}",
            conversion(&report).render()
        );
        let output = output.expect("nothing is lost, so it converts unauthorised");
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        // For veraPDF, the second reader of every archive fixture's output.
        if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
            let name = if matches!(target, Target::Two(_)) {
                "states-drawn-as-normal-2b.pdf"
            } else {
                "states-drawn-as-normal-4.pdf"
            };
            std::fs::write(std::path::Path::new(&directory).join(name), &output)
                .expect("the artifact is written");
        }
    }
}

#[test]
fn a_down_appearance_that_draws_otherwise_keeps_its_loss() {
    let target = Target::Two(Level::B);
    let source = a_circle_drawn(RING, b"1 0 0 RG 50 50 m 90 50 l S\n", target);
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(output.is_none(), "unauthorised, so nothing is written");
    assert_eq!(
        decision(&report, ROW),
        Decision::Unauthorised {
            losses: Losses::one(Loss::AppearanceStates),
            rewrite: Rewrite::ExtraAppearanceStatesRemoved,
        }
    );
}
