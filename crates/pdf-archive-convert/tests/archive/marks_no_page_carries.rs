//! A forbidden annotation whose marks no page can carry takes the row's `on-failure = "discard"`,
//! one annotation at a time, and every other annotation's marks are still kept (ADR 8942); the
//! shipped `at-least-a-scan` profile answers the four rows so.
//!
//! ISO 32000-2 §12.5.5 makes the normal appearance the marks a reader draws and fixes where, so an
//! annotation stating one has marks a page can carry, and so has one this viewer draws itself. A
//! movie whose Table 306 `/Poster` is `true` has none: the picture a window shows is in the movie.
//! Keeping it is refused by name, and `discard` or `append-statement` is the answer for that case.

use super::*;
use crate::shared::shown;
use pdf_archive_convert::profiles::named;
use pdf_archive_convert::{Configuration, RemedyKind};

const ROW_TWO: &str = "annotations/subtype-defined-in-iso-32000-1";
const ROW_FOUR: &str = "annotations/subtype-defined-in-iso-32000-2";

/// Two annotations on one page: object 6 draws the producer's form, object 8; object 7 is a movie
/// whose poster is in the movie file, so no page has marks to carry for it.
fn one_with_marks_and_one_without(target: Target) -> Vec<u8> {
    let marks = b"0 0 40 40 re f\n";
    let base = match target {
        Target::Two(_) => Conforming::part_two(),
        Target::Four(_) => Conforming::default(),
    };
    Conforming {
        page: "/Annots [6 0 R 7 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Sound /Rect [20 30 60 70] /F 4 /AP << /N 8 0 R >> >>"
                .to_owned(),
            "<< /Type /Annot /Subtype /Movie /Rect [100 30 140 70] /F 4 \
             /Movie << /F (clip.avi) /Poster true >> >>"
                .to_owned(),
        ],
        binary_objects: vec![stream(
            &format!(
                "/Type /XObject /Subtype /Form /BBox [0 0 40 40] /Length {}",
                marks.len()
            ),
            marks,
        )],
        ..base
    }
    .build()
}

/// The plan `text` makes at `target`, with the losses its rows grant, which [`plan_from`] leaves
/// out: the second step grants the removal's loss for the annotation rows it shares (ADR 8942).
fn granted_plan(text: &str, target: Target) -> ArchivePlan {
    let mut plan = plan_from(text, target);
    plan.authorised = Configuration::read(text, target)
        .expect("it reads")
        .authorisations(target);
    plan
}

const fn row_for(target: Target) -> &'static str {
    match target {
        Target::Two(_) => ROW_TWO,
        Target::Four(_) => ROW_FOUR,
    }
}

/// The report's line for annotation object `number`.
fn removed(report: &Converted, number: u32) -> pdf_archive_convert::RemovedAnnotation {
    conversion(report)
        .removed_annotations
        .iter()
        .find(|removed| removed.at.number == number)
        .unwrap_or_else(|| panic!("object {number} is named among the removed annotations"))
        .clone()
}

/// The checks every conversion below owes: the row answered, the file conforming, object 6's
/// marks kept and object 7 named with the reason its marks went.
fn assert_kept_and_named(source: &[u8], plan: &ArchivePlan, target: Target, label: &str) {
    let row = row_for(target);
    let (report, output) = convert_with_plan(source, plan);
    let Decision::Configured {
        kind,
        rewrite,
        warns,
    } = decision(&report, row)
    else {
        panic!(
            "{label}: the row is answered: {:?}\n{}",
            decision(&report, row),
            conversion(&report).render()
        );
    };
    assert_eq!(kind, RemedyKind::Preserve, "{label}");
    assert_eq!(rewrite, Rewrite::ForbiddenAnnotationRemoved, "{label}");
    assert!(
        warns.contains("no page can carry it"),
        "{label}: the warning says some marks went: {warns}"
    );
    let output = output.unwrap_or_else(|| {
        panic!(
            "{label}: the document converts\n{}",
            conversion(&report).render()
        )
    });
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "{label}"
    );
    // Object 6's marks went back onto the producer's page (`doc/adr/1123`): no page is appended
    // and the report names them as preserved.
    let held = Document::open(output.clone()).expect("it opens");
    assert_eq!(
        pdf_model::Pages::new(&held).len(),
        1,
        "{label}: no page appended"
    );
    // The square object 6's appearance fills, 40 by 40 units at (20, 30), is black on the page still.
    let samples = shown(&output);
    let width = 4 * pdf_model::Pages::new(&held)
        .get(0)
        .expect("a page")
        .media_box[2] as usize;
    let height = samples.len() / width;
    let at = |x: usize, y: usize| &samples[(height - 1 - y) * width + 4 * x..][..3];
    assert_eq!(at(40, 50), [0, 0, 0], "{label}: the marks are drawn");
    assert_eq!(
        at(10, 50),
        [255, 255, 255],
        "{label}: and nothing beside them"
    );
    let preserved = &conversion(&report).preserved;
    assert_eq!(preserved.len(), 1, "{label}: {preserved:?}");
    assert!(
        preserved[0].subject.contains("object 6 0"),
        "{label}: {}",
        preserved[0].subject
    );
    assert_eq!(removed(&report, 6).marks_not_kept, None, "{label}");
    let because = removed(&report, 7)
        .marks_not_kept
        .unwrap_or_else(|| panic!("{label}: object 7 is named with why its marks went"));
    assert!(
        because.contains("states no normal appearance stream"),
        "{label}: the reason is the refusal the step replaced: {because}"
    );
    assert!(
        conversion(&report)
            .render()
            .contains("its marks were not kept, because"),
        "{label}: the text report says so on the annotation's line"
    );
}

#[test]
fn an_annotation_no_page_can_carry_goes_with_its_marks_and_the_other_keeps_its_own() {
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let row = row_for(target);
        let plan = granted_plan(
            &format!(
                "[site.\"{row}\"]\nremedy = \"preserve\"\nplacement = \"append\"\non-failure = \
                 \"discard\"\n"
            ),
            target,
        );
        assert_kept_and_named(
            &one_with_marks_and_one_without(target),
            &plan,
            target,
            &format!("on-failure at {target}"),
        );
        // `try`'s two-step form is the same row.
        let plan = granted_plan(
            &format!("[site.\"{row}\"]\ntry = [\"preserve:append\", \"discard\"]\n"),
            target,
        );
        assert_kept_and_named(
            &one_with_marks_and_one_without(target),
            &plan,
            target,
            &format!("try at {target}"),
        );
    }
}

#[test]
fn without_the_second_step_the_annotation_no_page_can_carry_still_refuses() {
    // `stop`, which a row saying nothing states, is unchanged: the step is the operator's choice.
    let target = Target::Four(Flavour::Plain);
    let plan = plan_from(
        &format!("[site.\"{ROW_FOUR}\"]\nremedy = \"preserve\"\nplacement = \"append\"\n"),
        target,
    );
    let (report, output) = convert_with_plan(&one_with_marks_and_one_without(target), &plan);
    assert!(output.is_none(), "nothing is written");
    let Decision::Refused(because) = decision(&report, ROW_FOUR) else {
        panic!("the row is refused: {:?}", decision(&report, ROW_FOUR));
    };
    assert!(
        because
            .sentence()
            .contains("states no normal appearance stream"),
        "{}",
        because.sentence()
    );
}

#[test]
fn as_if_printed_keeps_the_marks_a_page_can_carry_and_names_the_rest() {
    // ADR 1942's rule, a profile is a lower bound and picks the lossless answer inside it: the
    // annotation goes, what it drew stays, and only marks no page can carry go with it.
    let text = named("at-least-a-scan").expect("a shipped profile").text;
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        assert_kept_and_named(
            &one_with_marks_and_one_without(target),
            &granted_plan(text, target),
            target,
            &format!("at-least-a-scan at {target}"),
        );
    }
}

/// One `Sound` annotation, object 6, drawing the producer's form, object 7, in a tagged document:
/// a structure tree of one element and nothing else.
fn a_tagged_document_with_marks(target: Target) -> Vec<u8> {
    let marks = b"0 0 40 40 re f\n";
    let base = match target {
        Target::Two(_) => Conforming::part_two(),
        Target::Four(_) => Conforming::default(),
    };
    Conforming {
        catalog: "/MarkInfo << /Marked true >> /StructTreeRoot 8 0 R".to_owned(),
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Sound /Rect [20 30 60 70] /F 4 /AP << /N 7 0 R >> >>"
                .to_owned(),
        ],
        binary_objects: vec![
            stream(
                &format!(
                    "/Type /XObject /Subtype /Form /BBox [0 0 40 40] /Length {}",
                    marks.len()
                ),
                marks,
            ),
            b"<< /Type /StructTreeRoot /K [9 0 R] >>".to_vec(),
            b"<< /Type /StructElem /S /Document /P 8 0 R >>".to_vec(),
        ],
        ..base
    }
    .build()
}

#[test]
fn as_if_printed_keeps_a_tagged_documents_marks_on_an_appended_page_outside_its_tree() {
    // `doc/questions/A2596`: the profile's yardstick is a print scanned back in, which carries the
    // marks and no structure tree, so it takes `tagging-of-preserved-marks` at 2b and part 4 and the
    // marks stand on an appended page as an artifact (ISO 32000-2 §14.8.2.2.2, ADR 3509) instead of
    // going with their annotation.
    let text = named("at-least-a-scan").expect("shipped").text;
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let source = a_tagged_document_with_marks(target);
        let (report, output) = convert_with_plan(&source, &granted_plan(text, target));
        let output = output.unwrap_or_else(|| {
            panic!(
                "{target}: the document converts:\n{}",
                conversion(&report).render()
            )
        });
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{target}"
        );
        assert_eq!(
            page_contents(&output).len(),
            2,
            "{target}: one page appended"
        );
        let preserved = &conversion(&report).preserved;
        let row = preserved.first().expect("the marks are kept");
        assert_eq!(row.site, row_for(target), "{target}");
        assert!(row.outside_the_tree, "{target}: the row carries the loss");
        assert_eq!(
            removed(&report, 6).marks_not_kept,
            None,
            "{target}: the annotation goes and its marks do not"
        );
        let rendered = conversion(&report).render();
        assert!(
            rendered.contains("losing tagging-of-preserved-marks"),
            "{target}: the report names the loss:\n{rendered}"
        );
    }
}

#[test]
fn append_statement_after_the_marks_lists_the_annotation_no_page_carries_and_no_other() {
    // `doc/rfc/0014` section 4 at these rows (ADR 9871): the page names the requirement, the loss
    // and the annotation that went, and says nothing of the one whose marks stayed.
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let source = one_with_marks_and_one_without(target);
        let (report, output, statement) =
            every_loss_stated::converted_with_statement(&source, target);
        let page = statement::stated(&output, &statement);
        for fact in [
            format!("Requirement: {}", row_for(target)),
            "Loss: forbidden-annotation,".to_owned(),
            "Object: Movie annotation 7 0".to_owned(),
            "Page it was on: 1".to_owned(),
        ] {
            assert!(
                statement::holds_fact(&page, &fact),
                "{target}: {fact}: {page}"
            );
        }
        assert!(
            !statement::holds_fact(&page, "annotation 6 0"),
            "{target}: {page}"
        );
        assert_eq!(removed(&report, 6).marks_not_kept, None, "{target}");
    }
}
