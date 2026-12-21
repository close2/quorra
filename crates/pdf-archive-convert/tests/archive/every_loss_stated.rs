//! Every loss `state-every-loss` takes reaches the page it appends (`doc/adr/3995`, review 2320
//! finding L06, the owner's answer A1177).
//!
//! The profile's sentence is *keep what can be kept, and state every loss taken on an appended
//! page*, and `doc/scope-ratifications.md`'s first amendment admits that page where it states what
//! an archival conversion removed in facts computed from the file and a fixed vocabulary naming
//! the requirement and the loss. So each test converts a source, reads the output back, holds it
//! to the target again, and reads the statement's text off the page the report names: the
//! requirement, the loss word and each place the source's own verdict names, every one computed
//! here from the source rather than copied from the converter.

use super::statement::{holds_fact, stated};
use super::*;
use pdf_archive_convert::{Configuration, StatementPage};

/// The plan the shipped `state-every-loss` makes at `target`, with the authorisations its
/// `discard` steps stand for.
pub(super) fn state_every_loss(target: Target) -> ArchivePlan {
    let text = pdf_archive_convert::profiles::named("state-every-loss")
        .expect("a shipped profile")
        .text;
    let config = Configuration::read(text, target).expect("it reads");
    ArchivePlan {
        authorised: config.authorisations(target),
        ..plan_from(text, target)
    }
}

/// A part 2 page whose widget runs a script when it is activated: ISO 19005-2 section 6.4.1 forbids
/// the widget's `/A` and section 6.5.1 the JavaScript action it names.
fn a_widget_running_a_script() -> Vec<u8> {
    Conforming {
        page: "/Annots [7 0 R]".to_owned(),
        catalog: "/AcroForm << /Fields [7 0 R] >>".to_owned(),
        objects: vec![
            "<< /Type /Action /S /JavaScript /JS (app.alert\\(1\\)) >>".to_owned(),
            "<< /Type /Annot /Subtype /Widget /FT /Btn /T (b) /Rect [0 0 10 10] /F 4 \
             /A 6 0 R /AP << /N << /Off 8 0 R >> >> /AS /Off >>"
                .to_owned(),
            "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Resources << >> /Length 0 >>\
             \nstream\n\nendstream"
                .to_owned(),
        ],
        contents: Some((String::new(), PAINTS_IN_DEVICE_RGB.to_vec())),
        ..Conforming::part_two()
    }
    .build()
}

/// A page painting in `DeviceRGB`, so that the conversion gives the file the output intent the
/// statement page's text needs (Table 51's initial `DeviceGray`, ISO 19005-2 section 6.2.4.3).
pub(super) const PAINTS_IN_DEVICE_RGB: &[u8] = b"1 0 0 rg 10 10 50 50 re f";

/// The statement the report names, and the output it is a page of.
pub(super) fn converted_with_statement(
    source: &[u8],
    target: Target,
) -> (Converted, Vec<u8>, StatementPage) {
    let (report, output) = convert_with_plan(source, &state_every_loss(target));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "{target}: {}",
        conversion(&report).render()
    );
    let statement = conversion(&report)
        .statement
        .clone()
        .unwrap_or_else(|| panic!("{target}: no statement: {}", conversion(&report).render()));
    (report, output, statement)
}

/// Every fact the page owes one requirement the source fails, computed from the source's own
/// verdict: the identifier, the loss word, and each place the verdict names.
pub(super) fn assert_requirement_stated(
    page: &str,
    source: &[u8],
    target: Target,
    id: &str,
    loss: &str,
) {
    assert!(
        holds_fact(page, &format!("Requirement: {id}")),
        "{target}: {id} is not on the page: {page}"
    );
    assert!(
        holds_fact(page, &format!("Loss: {loss},")),
        "{target}: {loss} is not on the page: {page}"
    );
    let verdict = holds(source, target);
    let judgement = verdict
        .failures()
        .find(|judgement| judgement.id == id)
        .unwrap_or_else(|| panic!("{target}: the source does not fail {id}"));
    let Outcome::Failed { places, .. } = &judgement.outcome else {
        panic!("{target}: {id} did not fail");
    };
    for finding in places {
        let object = finding
            .place
            .object
            .map(|object| format!("object {} {}", object.number, object.generation));
        if let Some(object) = object {
            assert!(
                holds_fact(page, &format!("Failed at: {object}")),
                "{target}: {id} at {object} is not on the page: {page}"
            );
        }
    }
}

#[test]
fn a_widgets_script_is_removed_and_both_requirements_it_failed_are_stated_on_the_page() {
    // 2320-L06 and L07: the profile discards a widget's action as `as-if-printed` does, and states
    // it, where it used to stop at the widget row and pass the statement over at the action row.
    let source = a_widget_running_a_script();
    let target = Target::Two(Level::B);
    let (report, output, statement) = converted_with_statement(&source, target);
    for site in [
        "forms/no-action-on-widget-or-field",
        "actions/no-javascript-action",
    ] {
        assert!(
            statement.sites.contains(&site),
            "{site} is listed: {:?}",
            statement.sites
        );
    }
    let page = stated(&output, &statement);
    assert_requirement_stated(
        &page,
        &source,
        target,
        "forms/no-action-on-widget-or-field",
        "interactive-behaviour",
    );
    assert_requirement_stated(
        &page,
        &source,
        target,
        "actions/no-javascript-action",
        "interactive-behaviour",
    );
    assert!(
        !String::from_utf8_lossy(&output).contains("/JavaScript"),
        "the script is gone"
    );
    assert!(
        conversion(&report).unstated.is_empty(),
        "nothing was handed on unstated: {:?}",
        conversion(&report).unstated
    );
}

#[test]
fn an_encrypted_source_states_the_encryption_it_lost_on_the_page() {
    // 2320-L06: `file-structure/no-encryption` keeps `/Encrypt` out of the output, and the loss
    // `encryption` reaches the page beside the report. Part 4 alone, as `recovered.rs`'s own
    // encrypted source is: the handler this tree writes is a PDF 2.0 construct.
    let source = recovered::encrypted(
        &Conforming {
            contents: Some((String::new(), PAINTS_IN_DEVICE_RGB.to_vec())),
            ..Conforming::default()
        }
        .build(),
    );
    let target = Target::Four(Flavour::Plain);
    let (_, output, statement) = converted_with_statement(&source, target);
    assert!(
        statement.sites.contains(&"file-structure/no-encryption"),
        "{:?}",
        statement.sites
    );
    // The source is opened decrypted, so its own verdict names no place; the page states the
    // requirement and the loss, and the count of the place the source's trailer held.
    let page = stated(&output, &statement);
    assert!(
        holds_fact(&page, "Requirement: file-structure/no-encryption"),
        "{page}"
    );
    assert!(holds_fact(&page, "Loss: encryption,"), "{page}");
}

/// `bytes` written again with ISO 32000-2 §7.6's standard handler, the user password empty and
/// Table 22's bit 5 — copying or extracting text and graphics — withheld.
fn encrypted_withholding_copy(bytes: &[u8]) -> Vec<u8> {
    use pdf_syntax::serialize::{Access, Assembly, Form, Options, Protection};
    let source = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let mut assembly = Assembly::new(vec![&source]);
    for number in 1..=64 {
        let id = ObjectId::new(number, 0);
        if matches!(source.get(id), pdf_syntax::Object::Null) {
            break;
        }
        assembly.copy(0, id).expect("the assembly takes it");
    }
    assembly.set_root(ObjectId::new(1, 0));
    let mut out = Vec::new();
    pdf_syntax::serialize_encrypted(
        &assembly,
        pdf_syntax::Version { major: 1, minor: 7 },
        Options::new(Form::of(&source)),
        &Protection {
            access: Access {
                copy: false,
                ..Access::ALL
            },
            ..Protection::owner_only("owner")
        },
        &mut pdf_syntax::SystemEntropy,
        &mut out,
    )
    .expect("the fixture is encrypted");
    out
}

#[test]
fn keep_everythings_preserve_writes_the_encryptions_claim_on_the_page() {
    // doc/adr/9062: the shipped `keep-everything` answers `file-structure/no-encryption` with a
    // `preserve` whose `record` names the report, the history and the page. The removal is ADR
    // 1187's; the page states the loss and, under it, what the source's encryption dictionary
    // asserted — each Table 22 operation the flag word permitted or withheld. Part 4 alone, as
    // above: the handler this tree writes is a PDF 2.0 construct.
    let source = encrypted_withholding_copy(
        &Conforming {
            contents: Some((String::new(), PAINTS_IN_DEVICE_RGB.to_vec())),
            ..Conforming::default()
        }
        .build(),
    );
    let target = Target::Four(Flavour::Plain);
    let text = pdf_archive_convert::profiles::named("keep-everything")
        .expect("a shipped profile")
        .text;
    let config = Configuration::read(text, target).expect("it reads");
    let plan = ArchivePlan {
        authorised: config.authorisations(target),
        ..plan_from(text, target)
    };
    let (report, output) = convert_with_plan(&source, &plan);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let converted = conversion(&report);
    let statement = converted
        .statement
        .clone()
        .unwrap_or_else(|| panic!("no statement: {}", converted.render()));
    assert!(
        statement.sites.contains(&"file-structure/no-encryption"),
        "{:?}",
        statement.sites
    );
    let page = stated(&output, &statement);
    assert!(holds_fact(&page, "Loss: encryption,"), "{page}");
    assert!(
        holds_fact(&page, "Encrypted under: the Standard handler, V 5, R 6"),
        "{page}"
    );
    assert!(
        holds_fact(&page, "Withheld: copy or extract text and graphics (bit 5)"),
        "{page}"
    );
    assert!(
        holds_fact(&page, "Permitted: print the document (bit 3)"),
        "{page}"
    );
    assert!(
        holds_fact(&page, "Opened with the owner password: no"),
        "{page}"
    );
    assert!(holds_fact(&page, "Tried before: no step"), "{page}");
    // The report and the file's own history carry the same claim (doc/adr/1187).
    let protection = converted.protection.as_ref().expect("the report names it");
    assert_eq!(
        protection.withheld(),
        ["copy or extract text and graphics (bit 5)"]
    );
    let packet = String::from_utf8(document_packet(&output)).expect("the packet is UTF-8");
    assert!(
        packet.contains(pdf_archive_convert::PERMISSIONS_NO_LONGER_ASSERTED),
        "{packet}"
    );
}

#[test]
fn an_append_statement_at_the_encryption_states_the_loss_without_the_claim() {
    // The claim goes on the page only where the row keeping it asked for the page; a plain
    // `append-statement` lists the requirement, the loss and its places, as it did.
    let source = encrypted_withholding_copy(
        &Conforming {
            contents: Some((String::new(), PAINTS_IN_DEVICE_RGB.to_vec())),
            ..Conforming::default()
        }
        .build(),
    );
    let target = Target::Four(Flavour::Plain);
    let (_, output, statement) = converted_with_statement(&source, target);
    let page = stated(&output, &statement);
    assert!(holds_fact(&page, "Loss: encryption,"), "{page}");
    assert!(!page.contains("Withheld:"), "{page}");
}

/// The plan `text` makes at `target`, with the authorisations its rows stand for.
fn plan_of(text: &str, target: Target) -> ArchivePlan {
    let config = Configuration::read(text, target).expect("it reads");
    ArchivePlan {
        authorised: config.authorisations(target),
        ..plan_from(text, target)
    }
}

/// A signed part 4 source the conversion rewrites: the catalog's `/Requirements` fails ISO 19005-4
/// section 6.12, and no row of part 4 names the signature.
fn a_signed_part_four_source() -> Vec<u8> {
    a_signed_form(
        Conforming {
            catalog: "/Requirements [<< /Type /Requirement /S /EnableJavaScripts >>]".to_owned(),
            ..Conforming::default()
        },
        DOC_MDP_REFERENCE,
    )
}

#[test]
fn keep_everythings_preserve_writes_each_signature_on_the_page_and_into_the_history() {
    // ADR 9134: the shipped `keep-everything` answers
    // `file-structure/document-signature-states-no-digest` with a `preserve` whose `record` names
    // the report, the history and the page. ISO 32000-2 §12.8.1: a rewrite leaves no signature
    // that verifies, and the conversion asks the loss at every target (ADR 2542), so at part 4,
    // where no requirement names the signature, the preserve takes the loss and the page lists the
    // signature in an entry of its own, from the source's own entries: `/Name`, `/M`, `/Reason` and
    // the DocMDP transform's `/P 1` (Table 257, "no changes to the document shall be permitted").
    let source = a_signed_part_four_source();
    let target = Target::Four(Flavour::Plain);
    let text = pdf_archive_convert::profiles::named("keep-everything")
        .expect("a shipped profile")
        .text;
    let (report, output) = convert_with_plan(&source, &plan_of(text, target));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let converted = conversion(&report);
    let statement = converted
        .statement
        .clone()
        .unwrap_or_else(|| panic!("no statement: {}", converted.render()));
    assert!(
        statement
            .sites
            .contains(&"file-structure/document-signature-states-no-digest"),
        "{:?}",
        statement.sites
    );
    assert_eq!(statement.listed.signature_records, 1);
    let page = stated(&output, &statement);
    assert!(holds_fact(&page, "Loss: signature-assertion,"), "{page}");
    assert!(holds_fact(&page, "Held by: Approval"), "{page}");
    assert!(
        holds_fact(
            &page,
            "Kind: a certification signature (ISO 32000-2 12.8.2.2)"
        ),
        "{page}"
    );
    assert!(holds_fact(&page, "Name: Test Signer"), "{page}");
    assert!(
        holds_fact(&page, "Time of signing: D:20260912120000Z"),
        "{page}"
    );
    assert!(holds_fact(&page, "Reason: approval"), "{page}");
    assert!(
        holds_fact(&page, "DocMDP permitted: no change at all and nothing else"),
        "{page}"
    );
    // The file's own history names the same signature (`record`'s `history`).
    let packet = String::from_utf8(document_packet(&output)).expect("the packet is UTF-8");
    assert!(
        packet.contains("signatures are recorded, not carried") && packet.contains("Test Signer"),
        "{packet}"
    );
}

#[test]
fn the_signatures_record_writes_only_where_it_names() {
    // `record = ["report"]`: the loss is taken and the report names the signature (ADR 1007), and
    // neither the page nor the history is written; `["report", "history"]` adds the history alone.
    let source = a_signed_part_four_source();
    let target = Target::Four(Flavour::Plain);
    for (record, history) in [("\"report\"", false), ("\"report\", \"history\"", true)] {
        let text = format!(
            "[site.\"file-structure/document-signature-states-no-digest\"]\nremedy = \
             \"preserve\"\nrecord = [{record}]\n"
        );
        let (report, output) = convert_with_plan(&source, &plan_of(&text, target));
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        let converted = conversion(&report);
        assert!(
            converted
                .statement
                .as_ref()
                .is_none_or(|statement| statement.listed.signature_records == 0),
            "{record}: no page lists the signature"
        );
        assert_eq!(
            converted
                .signatures
                .as_ref()
                .map(|signed| signed.each.len()),
            Some(1),
            "{record}: the report names it"
        );
        let packet = String::from_utf8(document_packet(&output)).expect("the packet is UTF-8");
        assert_eq!(
            packet.contains("Test Signer"),
            history,
            "{record}: {packet}"
        );
    }
}
