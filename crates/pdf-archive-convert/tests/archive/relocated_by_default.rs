//! ISO 19005-2 section 6.3.1 forbids an annotation's subtype and offers nothing in its place, and
//! where all such an annotation gives a reader is its normal appearance, ADR 1123's relocation
//! keeps everything it gave: the producer's own stream, drawn where ISO 32000-2 §12.5.5 puts it,
//! on the page it was on. That is the default where the operator answered nothing (ADR 6149).
//! The shapes are the corpus's: a Screen with no action and nothing but `/AP`, `/F 4` and
//! `/Border` (veraPDF `6-3-1-t01-fail-d`), and a private subtype with nothing but `/AP` and
//! `/F 4` (Isartor `6-5-2-t01-fail-c`).
use super::{
    Authorisations, Conforming, Decision, Level, Loss, Losses, Rewrite, Target, Verdict,
    conversion, convert, decision, holds,
};

const SITE: &str = "annotations/subtype-defined-in-iso-32000-1";

/// A one-page part 2 document whose one annotation, object 6, is `annotation` with an appearance,
/// object 7, and `more` after it.
fn a_document(annotation: &str, more: &[&str]) -> Vec<u8> {
    let mut objects = vec![
        format!("<< /Type /Annot {annotation} /AP << /N 7 0 R >> >>"),
        "<< /Type /XObject /Subtype /Form /BBox [0 0 40 40] /Resources << >> /Length 15 >>\n\
         stream\n0 0 40 40 re f\n\nendstream"
            .to_owned(),
    ];
    objects.extend(more.iter().map(|object| (*object).to_owned()));
    let annots = if more.is_empty() {
        "/Annots [6 0 R]"
    } else {
        "/Annots [6 0 R 8 0 R]"
    };
    Conforming {
        page: annots.to_owned(),
        objects,
        ..Conforming::part_two()
    }
    .build()
}

/// `bytes` with its page listing the annotation that stays before the one that goes.
fn listed_after_what_stays(mut bytes: Vec<u8>) -> Vec<u8> {
    let written: &[u8] = b"/Annots [6 0 R 8 0 R]";
    let at = bytes
        .windows(written.len())
        .position(|window| window == written)
        .expect("the page's array");
    bytes[at..][..written.len()].copy_from_slice(b"/Annots [8 0 R 6 0 R]");
    bytes
}

const SCREEN: &str = "/Subtype /Screen /Rect [20 30 60 70] /F 4 /Border [0 0 0]";
const PRIVATE: &str = "/Subtype /SomePrivateCustomAnnotationType /Rect [20 30 60 70] /F 4";

#[test]
fn an_annotation_whose_only_effect_is_its_appearance_is_relocated_by_default() {
    let two = Target::Two(Level::B);
    for (annotation, name) in [
        (SCREEN, "relocated-by-default-screen-2b.pdf"),
        (PRIVATE, "relocated-by-default-private-2b.pdf"),
    ] {
        let (report, output) =
            convert(&a_document(annotation, &[]), two, Authorisations::default());
        assert_eq!(
            decision(&report, SITE),
            Decision::Mechanical(Rewrite::ForbiddenAnnotationRemoved),
            "{name}: {}",
            conversion(&report).render()
        );
        let output = output.expect("nothing a reader had is lost, so it converts unauthorised");
        assert_eq!(holds(&output, two).verdict(), Verdict::Conforms, "{name}");
        let preserved = &conversion(&report).preserved;
        assert_eq!(preserved.len(), 1, "{name}: {preserved:?}");
        let kept = preserved.first().expect("the relocated row");
        assert_eq!(kept.pages, vec![0], "{name}: on the producer's own page");
        assert_eq!(
            kept.placement,
            pdf_archive_convert::PLACEMENT_ON_PAGE,
            "{name}: relocated, not appended"
        );
        // For veraPDF, the second reader of every archive fixture's output.
        if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
            std::fs::write(std::path::Path::new(&directory).join(name), &output)
                .expect("the artifact is written");
        }
    }
}

#[test]
fn an_annotation_that_gives_a_reader_more_than_its_appearance_keeps_its_loss() {
    let two = Target::Two(Level::B);
    let loses = Decision::Unauthorised {
        losses: Losses::one(Loss::ForbiddenAnnotation),
        rewrite: Rewrite::ForbiddenAnnotationRemoved,
    };
    let remaining = "<< /Type /Annot /Subtype /Square /Rect [40 50 90 90] /F 4 >>";
    for (source, why) in [
        // §12.5.6.18's Table 190: a Screen's title, and the action it is activated by.
        (a_document(&format!("{SCREEN} /T (clip)"), &[]), "a title"),
        (
            a_document(&format!("{SCREEN} /A << /S /GoTo /D [3 0 R /Fit] >>"), &[]),
            "an action",
        ),
        // Table 166's `/Contents`: text a reader shows for the annotation.
        (
            a_document(&format!("{PRIVATE} /Contents (a note)"), &[]),
            "contents",
        ),
        // Table 172's `/Popup`, a window the reader opens.
        (
            a_document(&format!("{PRIVATE} /Popup 8 0 R"), &[remaining]),
            "a popup",
        ),
        // §12.5.3's Table 167: NoZoom draws at a size relocation cannot reproduce.
        (a_document(&SCREEN.replace("/F 4", "/F 12"), &[]), "NoZoom"),
        // §8.11: optional content a reader can switch off.
        (
            a_document(&format!("{PRIVATE} /OC << /Type /OCG /Name (l) >>"), &[]),
            "optional content",
        ),
        // Marks painted over an annotation that stays go to an appended page (ADR 9871), which a
        // default does not take: the loss stands instead.
        (
            listed_after_what_stays(a_document(SCREEN, &[remaining])),
            "a remaining annotation under it",
        ),
    ] {
        let (report, output) = convert(&source, two, Authorisations::default());
        assert!(
            output.is_none(),
            "{why}: unauthorised, so nothing is written"
        );
        assert_eq!(
            decision(&report, SITE),
            loses,
            "{why}: {}",
            conversion(&report).render()
        );
    }
}

#[test]
fn an_operator_who_authorised_the_loss_gets_the_removal() {
    // `--authorise forbidden-annotation` is an answer, and the default is for a site nobody
    // answered: the removal it authorised is what it gets.
    let two = Target::Two(Level::B);
    let authorised = Authorisations {
        forbidden_annotation: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&a_document(SCREEN, &[]), two, authorised);
    assert_eq!(
        decision(&report, SITE),
        Decision::Authorised {
            losses: Losses::one(Loss::ForbiddenAnnotation),
            rewrite: Rewrite::ForbiddenAnnotationRemoved,
        },
        "{}",
        conversion(&report).render()
    );
    assert!(
        output.is_some(),
        "the loss is authorised, so the file is written"
    );
    assert!(
        conversion(&report).preserved.is_empty(),
        "and nothing was relocated"
    );
}
