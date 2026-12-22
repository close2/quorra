//! ISO 19005-2 section 6.5.1 and ISO 19005-4 section 6.6.1 forbid a `ResetForm` action by name,
//! and ISO 32000-2 §12.7.6.3 says what one does: it sets fields of "the document's interactive
//! form" to their default values. A document whose catalog names no interactive form dictionary
//! (§12.7.3) has no field for it to set, so removing the action loses nothing and the row is
//! mechanical (ADR 6101). The shape is Isartor's `6-6-1-t01-fail-d`: a link whose `/A` is the reset.
use super::{
    Authorisations, Conforming, Decision, Flavour, Level, Loss, Losses, Rewrite, Target, Verdict,
    conversion, convert, decision, holds,
};

const ROW: &str = "actions/no-launch-multimedia-or-form-actions";

/// A page with one link whose action is `action`, and `catalog` written into the catalog.
pub(super) fn a_link_performing(action: &str, catalog: &str, target: Target) -> Vec<u8> {
    let base = if matches!(target, Target::Two(_)) {
        Conforming::part_two()
    } else {
        Conforming::default()
    };
    Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        catalog: catalog.to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Link /Rect [10 10 90 30] /F 4 /Border [0 0 0] /A 7 0 R >>"
                .to_owned(),
            action.to_owned(),
        ],
        ..base
    }
    .build()
}

#[test]
fn a_reset_in_a_document_with_no_interactive_form_goes_and_nothing_is_lost() {
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let source = a_link_performing("<< /Type /Action /S /ResetForm >>", "", target);
        let (report, output) = convert(&source, target, Authorisations::default());
        assert_eq!(
            decision(&report, ROW),
            Decision::Mechanical(Rewrite::ForbiddenActionRemoved),
            "{}",
            conversion(&report).render()
        );
        let output = output.expect("nothing is lost, so it converts unauthorised");
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        assert!(
            !String::from_utf8_lossy(&output).contains("/ResetForm"),
            "the action is gone"
        );
        let removed = &conversion(&report).removed_actions;
        assert_eq!(removed.len(), 1, "and the report names it: {removed:?}");
        // For veraPDF, the second reader of every archive fixture's output.
        if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
            let name = if matches!(target, Target::Two(_)) {
                "reset-of-no-form-2b.pdf"
            } else {
                "reset-of-no-form-4.pdf"
            };
            std::fs::write(std::path::Path::new(&directory).join(name), &output)
                .expect("the artifact is written");
        }
    }
}

#[test]
fn a_reset_with_a_form_to_reset_or_fields_named_keeps_its_loss() {
    // With a field in the form, §12.7.6.3 sets its `/V` to its `/DV`, which the removal takes
    // from the reader. With `/Fields` named, Table 241 lets an element be an indirect reference
    // to a field dictionary, which need not be the form's, so nothing is assumed of it.
    let target = Target::Two(Level::B);
    let with_a_form = Conforming {
        page: "/Annots [6 0 R 8 0 R]".to_owned(),
        catalog: "/AcroForm << /Fields [8 0 R] >>".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Link /Rect [10 10 90 30] /F 4 /Border [0 0 0] /A 7 0 R >>"
                .to_owned(),
            "<< /Type /Action /S /ResetForm >>".to_owned(),
            "<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (b) /Rect [0 40 10 50] /F 4 \
             /P 3 0 R /AP << /N 9 0 R >> >>"
                .to_owned(),
            "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Resources << >> /Length 0 >>\nstream\n\nendstream"
                .to_owned(),
        ],
        ..Conforming::part_two()
    }
    .build();
    let fields_named = a_link_performing(
        "<< /Type /Action /S /ResetForm /Fields [(a)] >>",
        "",
        target,
    );
    for source in [with_a_form, fields_named] {
        let (report, output) = convert(&source, target, Authorisations::default());
        assert!(output.is_none(), "unauthorised, so nothing is written");
        assert_eq!(
            decision(&report, ROW),
            Decision::Unauthorised {
                losses: Losses::one(Loss::InteractiveBehaviour),
                rewrite: Rewrite::ForbiddenActionRemoved,
            }
        );
    }
}
