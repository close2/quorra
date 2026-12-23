//! A named loss a written archive took is a warning of the seam's report, so that the conversion's
//! status is RFC 0002 section 4.4's 3 (`doc/questions/A2666`, `doc/adr/9813`).
//!
//! ADR 3969 gives `split`, `merge`, `pages` and `optimize` a warning for every signature the output
//! no longer states; the converter gives one for every loss it names, a signature's among them. A
//! PDF/A-4 target has no requirement that asks about a signature, so that loss is answered beside
//! the decision table and is the one a reading of the table alone would miss.

use super::*;

/// A signed source a PDF/A-4 conversion rewrites for the catalog's `/Requirements` alone.
fn a_signed_source_part_four_rewrites() -> Vec<u8> {
    a_signed_form(
        Conforming {
            catalog: "/Requirements [<< /Type /Requirement /S /EnableJavaScripts >>]".to_owned(),
            ..Conforming::default()
        },
        DOC_MDP_REFERENCE,
    )
}

#[test]
fn a_removed_signature_is_a_warning_at_a_target_whose_rows_ask_nothing_of_it() {
    let source = a_signed_source_part_four_rewrites();
    let authorised = Authorisations {
        signature_assertion: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, Target::Four(Flavour::Plain), authorised);
    assert!(output.is_some(), "{:?}", report.report.refused);
    assert_eq!(
        conversion(&report).losses(),
        Losses::one(Loss::SignatureAssertion)
    );
    assert_eq!(report.report.exit(false, false), Exit::Warnings);
    assert_eq!(report.report.exit(true, false), Exit::Error);
    assert_eq!(report.report.exit(false, true), Exit::Success);
    let [warning] = report.report.warnings.as_slice() else {
        panic!("one loss, one warning: {:?}", report.report.warnings);
    };
    assert!(
        warning.detail.contains("signature-assertion"),
        "{}",
        warning.detail
    );
}

#[test]
fn a_loss_nobody_authorised_is_a_refusal_and_not_a_warning() {
    let (report, output) = to_part_four(&a_signed_source_part_four_rewrites());
    assert!(output.is_none());
    assert!(
        report.report.warnings.is_empty(),
        "{:?}",
        report.report.warnings
    );
    assert_eq!(report.report.exit(false, false), Exit::Refused);
}
