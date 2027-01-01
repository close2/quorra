//! `doc/pdf-a-mitigations.md`'s `actions/no-optional-content-or-view-action` and
//! `actions/optional-content-or-view-action-only-in-engineering-files`, built as `discard`
//! (ADR 1175), held to a source that performs a `SetOCGState` action.
//!
//! ISO 19005-2 section 6.5.1 lists the `SetOCGState` and `GoTo3DView` actions among those not
//! permitted at any part 2 level, and ISO 19005-4 section 6.6.1 permits them only in a PDF/A-4e
//! file. Removing
//! the action costs the interactive-behaviour loss: the layers stay as the default configuration
//! shows them, which is what both parts have a reader render.

use super::*;
use crate::shared::annotation_subtypes;

/// The row the action fails at part 2.
const PART_TWO: &str = "actions/no-optional-content-or-view-action";

/// The row the action fails at part 4 outside 4e.
const PART_FOUR: &str = "actions/optional-content-or-view-action-only-in-engineering-files";

/// A page whose Link annotation (object 6) performs §12.6.4.13's `SetOCGState`, turning off the
/// optional content group in object 7, which the catalog's `/OCProperties` declares with a
/// default configuration naming itself, as ISO 19005-2 section 6.9 asks of every configuration.
fn a_link_setting_a_layer(base: Conforming) -> Vec<u8> {
    Conforming {
        catalog: "/OCProperties << /OCGs [7 0 R] /D << /Name (Default) /Order [7 0 R] >> >>"
            .to_owned(),
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Link /Rect [60 30 80 60] /F 4 /Border [0 0 0] \
             /A << /S /SetOCGState /State [/OFF 7 0 R] >> >>"
                .to_owned(),
            "<< /Type /OCG /Name (Layer) >>".to_owned(),
        ],
        ..base
    }
    .build()
}

#[test]
fn a_set_ocg_state_action_is_discarded_at_part_two_under_the_interactive_loss() {
    let target = Target::Two(Level::B);
    let source = a_link_setting_a_layer(Conforming::part_two());
    assert!(
        holds(&source, target)
            .failures()
            .any(|failed| failed.id == PART_TWO),
        "the source fails the action row"
    );
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(output.is_none(), "the loss nobody authorised stops it");
    assert!(
        matches!(
            decision(&report, PART_TWO),
            Decision::Unauthorised {
                rewrite: Rewrite::ForbiddenActionRemoved,
                ..
            }
        ),
        "{:?}",
        decision(&report, PART_TWO)
    );
    let authorised = Authorisations {
        interactive_behaviour: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, target, authorised);
    let conversion = conversion(&report);
    let output = output.unwrap_or_else(|| panic!("{}", conversion.render()));
    assert_eq!(
        decision(&report, PART_TWO).rewrite(),
        Some(Rewrite::ForbiddenActionRemoved)
    );
    assert_eq!(
        conversion.removed_actions.len(),
        1,
        "{:?}",
        conversion.removed_actions
    );
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
}

#[test]
fn a_set_ocg_state_action_is_discarded_at_part_four_and_kept_at_4e() {
    let plain = Target::Four(Flavour::Plain);
    let source = a_link_setting_a_layer(Conforming::default());
    let authorised = Authorisations {
        interactive_behaviour: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, plain, authorised);
    let conversion = conversion(&report);
    let output = output.unwrap_or_else(|| panic!("{}", conversion.render()));
    assert_eq!(
        decision(&report, PART_FOUR).rewrite(),
        Some(Rewrite::ForbiddenActionRemoved)
    );
    let held = holds(&output, plain);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    // Annex B's 4e permits the action, so its row does not fail and nothing is taken out.
    let engineering = Target::Four(Flavour::E);
    assert!(
        holds(&source, engineering)
            .failures()
            .all(|failed| failed.id != PART_FOUR),
        "4e admits the action"
    );
    let (report, output) = convert(&source, engineering, Authorisations::default());
    let output = output.unwrap_or_else(|| panic!("{:?}", decision(&report, PART_FOUR)));
    assert_eq!(holds(&output, engineering).verdict(), Verdict::Conforms);
    assert_eq!(annotation_subtypes(&output), ["Link"]);
    let document = Document::open(output).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("a page");
    let listed = pdf_model::page_annots(&document, &page.dict);
    let link = document.resolve(&listed.as_array().expect("an array")[0]);
    let action = document.get_key(link.as_dict().expect("the link"), "A");
    let action = action.as_dict().expect("the action is kept");
    assert_eq!(
        document
            .get_key(action, "S")
            .as_name()
            .and_then(|name| name.as_str()),
        Some("SetOCGState")
    );
    let state = document.get_key(action, "State");
    let layer = document.resolve(&state.as_array().expect("its state")[1]);
    assert_eq!(
        document
            .get_key(layer.as_dict().expect("a group"), "Type")
            .as_name()
            .and_then(|name| name.as_str()),
        Some("OCG"),
        "and it names the layer it named"
    );
}
