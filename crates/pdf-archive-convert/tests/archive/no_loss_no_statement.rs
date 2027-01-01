//! The appended statement names the losses a conversion takes and no other (ADR 9553).
//!
//! `doc/rfc/0014` section 4 has every statement on that page computed from the file, so a page
//! saying something was lost where the decision took nothing would be a false statement the archive
//! makes about itself. Each source here fails one row whose removal takes nothing from anybody in
//! it; the profile states every loss it takes, so it appends no page.

use super::every_loss_stated::state_every_loss;
use super::reset_of_no_form::a_link_performing;
use super::states_drawn_as_normal::{RING, a_circle_drawn};
use super::triggers_that_never_fire::a_document;
use super::*;
use crate::shared::{annotation_subtypes, shown};
use pdf_archive_convert::Configuration;
use pdf_archive_convert::profiles::named;

/// Converts under `plan`, and holds the output to no statement, the source's own page count, the
/// annotations the source has and the page it shows. Returns the output.
fn assert_nothing_stated(source: &[u8], plan: &ArchivePlan, row: &str, label: &str) -> Vec<u8> {
    let (report, output) = convert_with_plan(source, plan);
    let output =
        output.unwrap_or_else(|| panic!("{label}: it converts\n{}", conversion(&report).render()));
    assert!(
        !matches!(
            decision(&report, row),
            Decision::Authorised { .. } | Decision::Unauthorised { .. } | Decision::Refused(_)
        ),
        "{label}: the row is met at no cost\n{}",
        conversion(&report).render()
    );
    assert_eq!(
        holds(&output, plan.target).verdict(),
        Verdict::Conforms,
        "{label}"
    );
    assert_eq!(conversion(&report).statement, None, "{label}");
    assert!(conversion(&report).preserved.is_empty(), "{label}");
    let document = Document::open(output.clone()).expect("it opens");
    assert_eq!(pdf_model::Pages::new(&document).len(), 1, "{label}");
    assert_eq!(
        annotation_subtypes(&output),
        annotation_subtypes(source),
        "{label}: the annotations stay"
    );
    assert!(
        shown(&output) == shown(source),
        "{label}: the page shows what it showed"
    );
    output
}

#[test]
fn a_removal_that_takes_nothing_is_not_stated_as_a_loss() {
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let plan = state_every_loss(target);
        assert_nothing_stated(
            &a_circle_drawn(RING, RING, target),
            &plan,
            "annotations/appearance-dictionary-holds-only-normal",
            &format!("the normal appearance again, {target}"),
        );
        assert_nothing_stated(
            &a_link_performing("<< /Type /Action /S /ResetForm >>", "", target),
            &plan,
            "actions/no-launch-multimedia-or-form-actions",
            &format!("a reset of no form, {target}"),
        );
    }
    let target = Target::Two(Level::B);
    assert_nothing_stated(
        &a_document("", "/AA << /X 6 0 R >>", &[], target),
        &state_every_loss(target),
        "actions/no-additional-actions-dictionary",
        "a trigger that never fires",
    );
}

#[test]
fn an_annotation_that_stays_is_not_stated_as_removed() {
    // Table 167's `Invisible` applies only to a subtype outside Table 171, so on a `Square` the bit
    // that fails section 6.3.2 hides nothing and the annotation stays (ADR 8621).
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let base = match target {
            Target::Two(_) => Conforming::part_two(),
            Target::Four(_) => Conforming::default(),
        };
        let source = Conforming {
            page: "/Annots [6 0 R]".to_owned(),
            objects: vec![
                "<< /Type /Annot /Subtype /Square /Rect [10 10 50 50] /F 5 /AP << /N 7 0 R >> >>"
                    .to_owned(),
                "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Resources << >> /Length 0 >>\n\
                 stream\n\nendstream"
                    .to_owned(),
            ],
            ..base
        }
        .build();
        assert_nothing_stated(
            &source,
            &state_every_loss(target),
            "annotations/printable-and-visible",
            &format!("a bit that means nothing, {target}"),
        );
    }
}

#[test]
fn a_packet_nothing_is_cut_from_is_not_laid_out() {
    // ADR 4610: one creator in the unordered array the producer wrote becomes the ordered array the
    // Dublin Core schema defines, and no property goes, so no page is owed for the packet.
    let target = Target::Two(Level::B);
    let packet = identification(target).replace(
        "</rdf:Description>",
        "<dc:creator xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><rdf:Bag><rdf:li>Ada Writer\
         </rdf:li></rdf:Bag></dc:creator>\n</rdf:Description>",
    );
    let source = Conforming {
        metadata: Packet::Stated(packet),
        ..Conforming::part_two()
    }
    .build();
    for profile in ["no-data-loss", "keep-everything"] {
        let text = named(profile).expect("a shipped profile").text;
        let config = Configuration::read(text, target).expect("it reads");
        let plan = ArchivePlan {
            authorised: config.everywhere(),
            stopped: config.stopped(target),
            ..plan_from(text, target)
        };
        let output = assert_nothing_stated(
            &source,
            &plan,
            "metadata/properties-use-known-schemas",
            profile,
        );
        let packet = document_packet(&output);
        assert!(
            String::from_utf8_lossy(&packet).contains("Ada Writer"),
            "{profile}: the creator is still named"
        );
    }
}
