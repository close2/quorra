//! The losses and appearance-changing restatements named in the output's own `xmpMM:History`
//! from the validator's places, each a condition of its rewrite (ADR 9278).
//!
//! ISO 19005-2 section 6.6.6 and ISO 19005-4 section 6.7.5 ask a converter to describe what it
//! altered; `doc/adr/2693` section 2 makes the entry a condition of the loss. The expected entries
//! are the clause each requirement cites, the rewrite's word, the loss the decision table names
//! and the object the fixture states the failing entry on — so each is derived from the fixture
//! and the table, never from another converter's output.

use super::{
    Authorisations, Because, Conforming, Decision, Flavour, Loss, Losses, Rewrite, Target, Verdict,
    a_jpx_image_with, convert, convert_at, decision, document_packet, holds, jp2_colour,
    jp2_enumerated, stream,
};

/// The `stEvt:parameters` of the one entry naming `word`, or a panic showing the packet.
fn entry_naming(output: &[u8], word: &str) -> String {
    let packet = String::from_utf8(document_packet(output)).expect("the packet is UTF-8");
    let entries: Vec<&str> = packet
        .split("stEvt:parameters")
        .skip(1)
        .filter(|part| part.contains(word))
        .collect();
    assert_eq!(entries.len(), 1, "one entry names {word}\n{packet}");
    entries.first().map_or_default(|entry| (*entry).to_owned())
}

/// An image stating `/OPI` and `/Alternates`, both forbidden on an image by ISO 19005-4 section
/// 6.2.7.1, as object 6.
fn an_image_with_alternates_and_opi() -> Vec<u8> {
    Conforming {
        objects: vec![
            String::from_utf8_lossy(&stream(
                "/Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray \
                 /BitsPerComponent 8 /OPI << >> /Alternates [] /Length 1",
                b"\x00",
            ))
            .into_owned(),
        ],
        resources: "/XObject << /Im0 6 0 R >>".to_owned(),
        ..Conforming::default()
    }
    .build()
}

#[test]
fn a_jpeg2000_colour_box_removed_is_named_in_the_history_with_its_image() {
    // The audit's first test: ISO 19005-4 section 6.2.7.3 admits a METH of 1, 2 or 3, so the
    // vendor method's box goes at the loss jpeg2000-colour-fallback, on image 6.
    let source = a_jpx_image_with(&[
        jp2_enumerated(1, 16),
        jp2_colour(4, 2, b"a vendor colour method"),
    ]);
    let target = Target::Four(Flavour::Plain);
    let authorised = Authorisations {
        jpeg2000_colour_fallback: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, target, authorised);
    assert_eq!(
        decision(&report, "graphics/jpeg2000-colour-specification-method"),
        Decision::Authorised {
            losses: Losses::one(Loss::Jpeg2000ColourFallback),
            rewrite: Rewrite::Jpeg2000ColourSpecifications,
        }
    );
    let output = output.expect("authorised, so it converts");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let entry = entry_naming(&output, "jpeg2000-colour-specifications");
    assert!(
        entry.contains(
            "jpeg2000-colour-specifications at 1 place(s); loss jpeg2000-colour-fallback: 6 0 R"
        ),
        "{entry}"
    );
    assert!(entry.contains("6.2.7.3"), "the clause is named: {entry}");
}

#[test]
fn an_images_alternates_and_opi_removed_are_named_in_the_history() {
    let target = Target::Four(Flavour::Plain);
    let (report, output) = convert(
        &an_image_with_alternates_and_opi(),
        target,
        super::print_statements_go(),
    );
    assert_eq!(
        decision(&report, "graphics/no-image-alternates-or-opi"),
        Decision::Authorised {
            losses: Losses::one(Loss::PostscriptForPrint),
            rewrite: Rewrite::ImageAlternatesAndOpi,
        }
    );
    let output = output.expect("the document converts");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let entry = entry_naming(&output, "image-alternates-and-opi");
    assert!(
        entry.contains("an image's /Alternates and /OPI are removed")
            && entry.contains("image-alternates-and-opi at 2 place(s): 6 0 R")
            && !entry.contains("6 0 R, 6 0 R"),
        "{entry}"
    );
}

#[test]
fn an_annotation_made_printable_is_named_in_the_history_with_its_loss() {
    // ISO 19005-4 section 6.3.2 requires /F, and Table 167's clear Print bit meant the annotation
    // was never printed, so the entry names the loss annotation-printing and annotation 6.
    let source = Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /AP << /N 7 0 R >> >>".to_owned(),
            "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Length 0 >>\nstream\n\nendstream"
                .to_owned(),
        ],
        ..Conforming::default()
    }
    .build();
    let authorised = Authorisations {
        annotation_printing: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, Target::Four(Flavour::Plain), authorised);
    assert_eq!(
        decision(&report, "annotations/flags-entry-present"),
        Decision::Authorised {
            losses: Losses::one(Loss::AnnotationPrinting),
            rewrite: Rewrite::AnnotationFlags,
        }
    );
    let output = output.expect("authorised, so it converts");
    let entry = entry_naming(&output, "annotation-flags");
    assert!(
        entry.contains("annotation-flags at 1 place(s); loss annotation-printing: 6 0 R"),
        "{entry}"
    );
}

#[test]
fn a_rewrite_whose_entry_has_no_place_is_withdrawn_and_nothing_is_written() {
    // A clock before 1970 gives no instant, so the history takes no entry (`xmp::instant`); the
    // removal is then not taken, by the same rule as smoothing's (ADR 9278).
    let before_1970 = pdf_archive_convert::Clock::At(
        std::time::UNIX_EPOCH
            .checked_sub(std::time::Duration::from_secs(1))
            .expect("a second before 1970 is one this machine's clock represents"),
    );
    let (report, output) = convert_at(
        &an_image_with_alternates_and_opi(),
        Target::Four(Flavour::Plain),
        super::print_statements_go(),
        before_1970,
    );
    let decided = decision(&report, "graphics/no-image-alternates-or-opi");
    let Decision::Refused(Because::NotBuiltYet(why)) = &decided else {
        panic!("withdrawn: {decided:?}");
    };
    assert!(why.contains("ADR 9278"), "{why}");
    assert!(output.is_none(), "nothing is written");
}
