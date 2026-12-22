//! ISO 19005-2 section 6.5.2 forbids an `/AA` entry on the catalog, a page, a widget and a field,
//! and ISO 19005-4 section 6.6.3 lets the catalog, a page and a non-widget annotation keep only
//! Table 197's mouse and focus triggers. ISO 32000-2 §12.6.3 says which keys of an `/AA` name a
//! trigger at all, and the answer depends on the holder: Table 197 an annotation's, Table 198 a
//! page's (`/O`, `/C`), Table 199 a field's (`/K`, `/F`, `/V`, `/C`) and Table 200 the catalog's.
//! An entry under a key its holder's table does not define names no event, so no conforming
//! reader ever performs it, and removing it loses nothing (ADR 6125). The shapes are veraPDF's:
//! a page's `/X` (`6-6-3-t01-pass-c`), a catalog's annotation keys (`6-6-3-t01-pass-d`) and a
//! non-widget field's `/E` (`6-4-1-t01-pass-b`).
use super::{
    Authorisations, Conforming, Decision, Flavour, Level, Loss, Losses, Rewrite, Target, Verdict,
    conversion, convert, decision, holds,
};

const FORBIDDEN: &str = "actions/no-additional-actions-dictionary";
const RESTRICTED: &str = "actions/additional-actions-outside-widgets-hold-only-annotation-triggers";

/// The one action every fixture's `/AA` names: a go-to the page itself, object 6.
const GO_TO: &str = "<< /Type /Action /S /GoTo /D [3 0 R /Fit] >>";

/// A one-page document whose catalog carries `catalog` and whose page carries `page`, with the
/// go-to as object 6 and `more` after it.
pub(super) fn a_document(catalog: &str, page: &str, more: &[&str], target: Target) -> Vec<u8> {
    let base = if matches!(target, Target::Two(_)) {
        Conforming::part_two()
    } else {
        Conforming::default()
    };
    let mut objects = vec![GO_TO.to_owned()];
    objects.extend(more.iter().map(|object| (*object).to_owned()));
    Conforming {
        catalog: catalog.to_owned(),
        page: page.to_owned(),
        objects,
        ..base
    }
    .build()
}

/// A pushbutton whose parent field, object 7, states `field_aa` and whose widget, object 8, is
/// on the page with an empty normal appearance, object 9.
fn a_button(field_aa: &str, target: Target) -> Vec<u8> {
    a_document(
        "/AcroForm << /Fields [7 0 R] >>",
        "/Annots [8 0 R]",
        &[
            &format!("<< /FT /Btn /Ff 65536 /T (b) /Kids [8 0 R] {field_aa} >>"),
            "<< /Type /Annot /Subtype /Widget /Parent 7 0 R /Rect [0 40 10 50] /F 4 /P 3 0 R \
             /AP << /N 9 0 R >> >>",
            "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Resources << >> /Length 0 >>\n\
             stream\n\nendstream",
        ],
        target,
    )
}

/// Converts `source` with nothing authorised, asserts `row` was met at no cost and the output
/// conforms without an `/AA`, and writes it for veraPDF under `name`.
fn met_at_no_cost(source: &[u8], target: Target, row: &str, name: &str) {
    let (report, output) = convert(source, target, Authorisations::default());
    assert_eq!(
        decision(&report, row),
        Decision::Mechanical(Rewrite::AdditionalActionsRemoved),
        "{name}: {}",
        conversion(&report).render()
    );
    let output = output.expect("nothing is lost, so it converts unauthorised");
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "{name}"
    );
    assert!(
        !conversion(&report).removed_actions.is_empty(),
        "{name}: the report still names what went"
    );
    // For veraPDF, the second reader of every archive fixture's output.
    if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
        std::fs::write(std::path::Path::new(&directory).join(name), &output)
            .expect("the artifact is written");
    }
}

#[test]
fn an_additional_action_under_a_key_its_holder_does_not_define_goes_at_no_cost() {
    let two = Target::Two(Level::B);
    // Table 198 defines `/O` and `/C` for a page; `/X` is an annotation's.
    met_at_no_cost(
        &a_document("", "/AA << /X 6 0 R >>", &[], two),
        two,
        FORBIDDEN,
        "trigger-never-fires-page-2b.pdf",
    );
    // Table 200 defines `/WC`, `/WS`, `/DS`, `/WP` and `/DP` for the catalog.
    met_at_no_cost(
        &a_document("/AA << /E 6 0 R /U 6 0 R /Fo 6 0 R >>", "", &[], two),
        two,
        FORBIDDEN,
        "trigger-never-fires-catalog-2b.pdf",
    );
    // Table 199 defines `/K`, `/F`, `/V` and `/C` for a field, and Table 197's `/E` is an
    // annotation's: a field that is not also its widget has no area for a cursor to enter.
    met_at_no_cost(
        &a_button("/AA << /E 6 0 R >>", two),
        two,
        FORBIDDEN,
        "trigger-never-fires-field-2b.pdf",
    );
    // Part 4 keeps Table 197's mouse and focus keys on a page and trims the rest; a page's `/PO`
    // is an annotation's page-open trigger, which Table 198 does not define for the page itself.
    let four = Target::Four(Flavour::Plain);
    met_at_no_cost(
        &a_document("", "/AA << /PO 6 0 R >>", &[], four),
        four,
        RESTRICTED,
        "trigger-never-fires-page-4.pdf",
    );
}

#[test]
fn an_additional_action_under_a_trigger_its_holder_defines_keeps_its_loss() {
    let two = Target::Two(Level::B);
    let four = Target::Four(Flavour::Plain);
    let loses = Decision::Unauthorised {
        losses: Losses::one(Loss::InteractiveBehaviour),
        rewrite: Rewrite::AdditionalActionsRemoved,
    };
    for (source, target, row) in [
        // A page's own open trigger, beside one that never fires: the one that fires is lost.
        (
            a_document("", "/AA << /O 6 0 R /X 6 0 R >>", &[], two),
            two,
            FORBIDDEN,
        ),
        (
            a_document("/AA << /WC 6 0 R >>", "", &[], two),
            two,
            FORBIDDEN,
        ),
        (a_button("/AA << /V 6 0 R >>", two), two, FORBIDDEN),
        (
            a_document("", "/AA << /C 6 0 R >>", &[], four),
            four,
            RESTRICTED,
        ),
        // An `/AA` that is not a dictionary is a shape the tables do not read, so nothing is
        // assumed of it.
        (a_document("", "/AA [6 0 R]", &[], two), two, FORBIDDEN),
    ] {
        let (report, output) = convert(&source, target, Authorisations::default());
        assert!(output.is_none(), "unauthorised, so nothing is written");
        assert_eq!(
            decision(&report, row),
            loses,
            "{}",
            conversion(&report).render()
        );
    }
}
