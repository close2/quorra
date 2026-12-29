//! A document whose catalog or page tree is not stated converts behind the loss
//! `recovered-structure` (`doc/adr/2502`).
//!
//! ISO 32000-2 §7.5.5's Table 15 makes the trailer's `/Root` required and §7.7.2's Table 29 makes
//! the catalog's `/Pages` required; the standard defines no recovery when either fails. The viewer
//! finds the pages by their own `/Type /Page` declaration all the same, and the archive verb
//! writes a catalog and one page tree node listing them, each page the producer's.

use super::*;

#[path = "recovered/shared.rs"]
mod shared;
use shared::{
    TARGETS, corpus, page_count_findings, refused_under_every_profile_with_the_checker_s_sentence,
    shipped_profiles,
};

/// A whole file of the numbered objects (the first is object 1), with a classic cross-reference
/// table and the trailer entries `trailer` states beside `/Size`.
fn file(objects: &[&str], trailer: &str) -> Vec<u8> {
    let mut bytes = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(bytes.len());
        bytes.extend_from_slice(
            format!("{} 0 obj\n{object}\nendobj\n", index.saturating_add(1)).as_bytes(),
        );
    }
    let xref = bytes.len();
    let size = objects.len().saturating_add(1);
    bytes.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for offset in offsets {
        bytes.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    bytes.extend_from_slice(
        format!("trailer\n<< /Size {size} {trailer} >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    bytes
}

/// A page naming object 2 as its parent and stating its own box.
const PAGE: &str = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] >>";

/// The authorisation this loss stands for, and nothing else.
fn authorised() -> Authorisations {
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::RecoveredStructure);
    authorised
}

/// The conversion to `target`, as the caller's refusal or the report and the written file.
fn attempt(
    source: &[u8],
    target: Target,
    authorised: Authorisations,
) -> Result<(Converted, Option<Vec<u8>>), pdf_transform::Refusal> {
    let mut plan = plan_from("", target);
    plan.authorised = authorised;
    let sinks = MemorySinks::new();
    let report = pdf_archive_convert::convert(
        &plan,
        &[&Source::new(source.to_vec())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )?;
    Ok((report, sinks.into_outputs().pop().map(|(_, bytes)| bytes)))
}

/// The conversion to `target` with the loss authorised, held to the target again.
fn recovered(source: &[u8], target: Target) -> (Converted, Document, Vec<u8>) {
    let (report, output) = attempt(source, target, authorised()).expect("the conversion applies");
    let output = written(&report, output);
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "{target}: what was written is held to the target again"
    );
    let document = Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("it opens");
    (report, document, output)
}

/// The first page of a written document, found by walking its page tree.
fn first_page(document: &Document) -> pdf_syntax::object::Dictionary {
    let tree = pdf_model::Pages::new(document);
    assert!(
        tree.found_by_scanning().is_none(),
        "the output states a page tree that is walked, where the source's was scanned for"
    );
    tree.every()
        .into_iter()
        .next()
        .flatten()
        .expect("a first page")
        .dict
}

#[test]
fn a_root_naming_no_dictionary_is_written_as_a_catalog_and_a_page_tree() {
    // Table 15: `/Root` is "( Required; shall be an indirect reference )" to the catalog; here
    // object 1 is an integer, so no catalog is stated and the page is found by its own `/Type`.
    let source = file(
        &["42", "<< /Type /Pages /Kids [3 0 R] /Count 1 >>", PAGE],
        "/Root 1 0 R",
    );
    for target in TARGETS {
        let (report, document, output) = recovered(&source, target);
        let note = conversion(&report)
            .recovered_structure
            .as_ref()
            .expect("the report names what was rebuilt");
        assert_eq!(note.pages, 1, "{target}");
        assert_eq!(note.catalog, pdf_archive_convert::RecoveredCatalog::Written);
        assert_eq!(
            note.scanned,
            Some(1),
            "{target}: found by the page's own /Type"
        );
        let page = first_page(&document);
        assert!(
            page.get("MediaBox").is_some(),
            "{target}: the producer's box is carried"
        );
        assert!(
            output
                .windows(b"recovered-structure".len())
                .any(|w| w == b"recovered-structure"),
            "{target}: the file's own xmpMM:History says it"
        );
        let text = conversion(&report).render();
        assert!(text.contains("recovered-structure"), "{target}: {text}");
        let json = format!("{:?}", conversion(&report).to_json());
        assert!(json.contains("recovered_structure"), "{target}: {json}");
        assert!(json.contains("found_by_scanning"), "{target}: {json}");
    }
}

#[test]
fn a_trailer_with_no_root_is_written_with_a_catalog_and_the_page_found_by_scanning() {
    let source = file(&["<< /Type /Pages /Count 1 >>", PAGE], "");
    let (report, document, _) = recovered(&source, Target::Two(Level::B));
    let note = conversion(&report)
        .recovered_structure
        .as_ref()
        .expect("rebuilt");
    assert_eq!(note.catalog, pdf_archive_convert::RecoveredCatalog::Written);
    assert_eq!(note.pages, 1);
    first_page(&document);
}

#[test]
fn a_catalog_whose_pages_entry_dangles_keeps_its_other_entries() {
    // Table 29: `/Pages` is required of the catalog and names the root of the page tree; here it
    // names nothing, and the producer's `/Lang` is still the producer's.
    let source = file(
        &[
            "<< /Type /Catalog /Pages 9 0 R /Lang (en-US) >>",
            "<< /Type /Pages /Count 1 >>",
            PAGE,
        ],
        "/Root 1 0 R",
    );
    for target in TARGETS {
        let (report, document, _) = recovered(&source, target);
        let note = conversion(&report)
            .recovered_structure
            .as_ref()
            .expect("rebuilt");
        assert_eq!(
            note.catalog,
            pdf_archive_convert::RecoveredCatalog::Kept,
            "{target}"
        );
        let catalog = document.catalog().expect("a catalog");
        assert_eq!(
            catalog.get("Lang").and_then(pdf_syntax::Object::as_string),
            Some(&b"en-US"[..]),
            "{target}: the producer's /Lang"
        );
        first_page(&document);
    }
}

#[test]
fn a_node_with_no_kids_hands_its_inheritable_entries_to_the_pages_that_name_it() {
    // Table 30 makes `/Kids` required of an intermediate node. §7.7.3.4: an inheritable attribute
    // omitted from a page "shall be inherited from an ancestor node"; the new root states none,
    // so the page is given the value its old parent stated.
    let source = file(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /MediaBox [0 0 612 792] /Rotate 90 /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R >>",
        ],
        "/Root 1 0 R",
    );
    for target in TARGETS {
        let (_, document, _) = recovered(&source, target);
        let page = first_page(&document);
        // The values are named by an object of their own (one per ancestor, not per page), so
        // they are read through the reference.
        let media_box: Vec<f64> = document
            .get_key(&page, "MediaBox")
            .as_array()
            .expect("the box is stated for the page")
            .iter()
            .filter_map(pdf_syntax::Object::as_number)
            .collect();
        assert_eq!(media_box, [0.0, 0.0, 612.0, 792.0], "{target}");
        assert_eq!(
            document.get_key(&page, "Rotate").as_integer(),
            Some(90),
            "{target}"
        );
        let parent = page
            .get("Parent")
            .and_then(pdf_syntax::Object::as_reference);
        let root = document
            .catalog()
            .expect("a catalog")
            .get("Pages")
            .and_then(pdf_syntax::Object::as_reference);
        assert_eq!(parent, root, "{target}: /Parent names the new root");
    }
}

#[test]
fn the_loss_withheld_leaves_the_refusal_where_it_was() {
    let source = file(
        &["42", "<< /Type /Pages /Kids [3 0 R] /Count 1 >>", PAGE],
        "/Root 1 0 R",
    );
    for target in TARGETS {
        let refusal = attempt(&source, target, Authorisations::default())
            .expect_err("nothing authorised, nothing rebuilt");
        assert!(
            matches!(refusal, pdf_transform::Refusal::Reconstructed(_)),
            "{target}: {refusal}"
        );
    }
}

#[test]
fn the_shipped_profiles_authorise_it_and_the_others_do_not() {
    let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../doc/profiles/");
    for (profile, expected) in [
        ("at-least-a-scan", true),
        ("as-shown", true),
        ("refuse-any-loss", false),
        ("keep-everything", false),
    ] {
        let text = std::fs::read_to_string(format!("{directory}{profile}.toml")).expect("profile");
        for target in TARGETS {
            let configuration =
                pdf_archive_convert::Configuration::read(&text, target).expect("it reads");
            assert_eq!(
                configuration
                    .authorisations(target)
                    .grants(Loss::RecoveredStructure),
                expected,
                "{profile} {target}"
            );
        }
    }
}

/// A source whose catalog names no page tree, with one page.
const DANGLING: [&str; 3] = [
    "<< /Type /Catalog /Pages 9 0 R >>",
    "<< /Type /Pages /Count 1 >>",
    PAGE,
];

/// `bytes` written again with ISO 32000-2 §7.6's standard handler, the user password empty.
///
/// The objects keep their numbers and entries, so a catalog that named no page tree still names
/// none; only the strings and streams are ciphertext.
pub(super) fn encrypted(bytes: &[u8]) -> Vec<u8> {
    use pdf_syntax::serialize::{Assembly, Form, Options};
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
        &pdf_syntax::Protection::owner_only("owner"),
        &mut pdf_syntax::SystemEntropy,
        &mut out,
    )
    .expect("the fixture is encrypted");
    out
}

#[test]
fn an_encrypted_pdf_two_source_reaches_part_two_behind_the_encryption_loss() {
    // The handler this tree writes is ISO 32000-2 §7.6.4.4's, whose `/AESV3` is "(PDF 2.0)".
    // ISO 19005-2 section 6.1.3 forbids the trailer's `/Encrypt`, so no PDF/A-2 file holds the
    // encryption dictionary, and the header does not answer for what is in it; the encryption's
    // own row does (doc/adr/6853).
    let source = encrypted(&Conforming::part_two().build());
    let target = Target::Two(Level::B);
    let (report, output) =
        attempt(&source, target, authorised_with(&[Loss::Encryption])).expect("applies");
    assert_eq!(conversion(&report).past_iso_32000_1, Vec::<String>::new());
    let output = written(&report, output);
    assert!(output.starts_with(b"%PDF-1.7\n"));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
}

#[test]
fn an_encrypted_source_already_claiming_its_target_records_what_its_encryption_asserted() {
    // The source claims part 4 and fails only section 6.1.3's encryption row, so no rewrite that
    // writes the packet is asked for by a requirement; what the encryption asserted is recorded in
    // the file all the same, since the output asserts none of it (`doc/adr/1187`, ADR 8701). Part 4,
    // because the handler this tree writes is §7.6.4.4's under a 2.0 header, which a part 2 target
    // restates, and that restatement writes the packet of its own accord.
    let source = encrypted(&Conforming::default().build());
    let target = Target::Four(Flavour::Plain);
    let (report, output) =
        attempt(&source, target, authorised_with(&[Loss::Encryption])).expect("applies");
    let output = written(&report, output);
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let packet = String::from_utf8(document_packet(&output)).expect("the packet is UTF-8");
    assert!(
        packet.contains(pdf_archive_convert::PERMISSIONS_NO_LONGER_ASSERTED),
        "the history records the encryption's claim\n{packet}"
    );
}

#[test]
fn a_rebuilt_source_already_claiming_its_target_records_the_rebuilding() {
    // A file claiming part 2 whose catalog names a page tree that is not there: the structure is
    // rebuilt behind `recovered-structure`, and nothing else fails. The rebuilt structure is this
    // program's, and the file's history says so (`doc/adr/2502`, ADR 8701).
    let packet = identification(Target::Two(Level::B));
    let objects = [
        "<< /Type /Catalog /Pages 9 0 R /Metadata 4 0 R >>".to_owned(),
        "<< /Type /Pages /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] /Resources << >> >>".to_owned(),
        format!(
            "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{packet}\nendstream",
            packet.len()
        ),
    ];
    let mut bytes = b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(bytes.len());
        bytes.extend_from_slice(
            format!("{} 0 obj\n{object}\nendobj\n", index.saturating_add(1)).as_bytes(),
        );
    }
    let xref = bytes.len();
    bytes.extend_from_slice(b"xref\n0 5\n0000000000 65535 f \n");
    for offset in offsets {
        bytes.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    bytes.extend_from_slice(
        format!(
            "trailer\n<< /Size 5 /Root 1 0 R /ID [<00112233445566778899aabbccddeeff> \
             <00112233445566778899aabbccddeeff>] >>\nstartxref\n{xref}\n%%EOF\n"
        )
        .as_bytes(),
    );
    let target = Target::Two(Level::B);
    let (report, _, output) = recovered(&bytes, target);
    assert!(conversion(&report).recovered_structure.is_some());
    let packet = String::from_utf8(document_packet(&output)).expect("the packet is UTF-8");
    assert!(
        packet.contains("found by their own /Type /Page declaration"),
        "the history records the rebuilt structure\n{packet}"
    );
}

/// The loss of the structure and `more`, authorised.
fn authorised_with(more: &[Loss]) -> Authorisations {
    let mut authorised = authorised();
    for loss in more {
        authorised.authorise(*loss);
    }
    authorised
}

#[test]
fn an_encrypted_source_is_rebuilt_behind_the_encryption_loss_and_the_claim_is_the_source_s() {
    // ISO 32000-2 §7.6.4.2's Table 22 flags are the source's; the rebuilt file is unencrypted and
    // meets ISO 19005's no-encryption rule, so the loss is raised from the source
    // (`doc/adr/1187`, `doc/adr/2523`).
    let source = encrypted(&file(&DANGLING, "/Root 1 0 R"));
    assert!(
        Document::open_with_limits(source.clone(), Limits::DEFAULT)
            .expect("opens")
            .is_encrypted()
    );
    // Part 4 here; a part 2 target is `an_encrypted_pdf_two_source_reaches_part_two_behind_the_
    // encryption_loss`'s, since the handler this tree writes is §7.6.4.4's, under a 2.0 header.
    let target = Target::Four(Flavour::Plain);
    let (report, output) =
        attempt(&source, target, authorised_with(&[Loss::Encryption])).expect("applies");
    let output = written(&report, output);
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "{target}"
    );
    let written = Document::open_with_limits(output, Limits::DEFAULT).expect("opens");
    assert!(
        !written.is_encrypted(),
        "{target}: the output states no /Encrypt"
    );
    let converted = conversion(&report);
    assert!(converted.recovered_structure.is_some(), "{target}");
    assert!(
        matches!(
            decision(&report, "file-structure/no-encryption"),
            Decision::Authorised {
                rewrite: Rewrite::EncryptionRemoved,
                ..
            }
        ),
        "{target}"
    );
    assert!(
        !converted
            .conformed
            .contains(&"file-structure/no-encryption"),
        "{target}: the source did not meet it"
    );
    assert!(
        converted.protection.is_some(),
        "{target}: the claim the source's encryption made is reported"
    );
    // The loss withheld, it stops the conversion as it does for a file that is not rebuilt.
    let (report, output) = attempt(&source, target, authorised()).expect("applies");
    assert!(output.is_none(), "{target}");
    assert!(matches!(
        decision(&report, "file-structure/no-encryption"),
        Decision::Unauthorised { .. }
    ));
}

/// The widget, appearance and signature value of a signed field, as objects 4, 5 and 6, beside a
/// page that lists the widget (the layout of `a_signed_form`, without the lock and permissions).
const SIGNED: [&str; 6] = [
    "<< /Type /Catalog /Pages 9 0 R /AcroForm << /Fields [4 0 R] /SigFlags 3 >> >>",
    "<< /Type /Pages /Count 1 >>",
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] /Annots [4 0 R] >>",
    "<< /Type /Annot /Subtype /Widget /FT /Sig /T (Approval) /F 4 /Rect [10 10 90 90] \
     /AP << /N 5 0 R >> /V 6 0 R >>",
    "<< /Type /XObject /Subtype /Form /BBox [0 0 80 80] /Length 0 >>\nstream\n\nendstream",
    "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
     /ByteRange [0 100 200 100] /Contents <0102> /Name (Test Signer) /M (D:20260912120000Z) >>",
];

#[test]
fn a_signed_source_is_rebuilt_and_each_signature_is_reported_against_the_source() {
    // §12.8.1: a signature is a statement about the bytes it covered, which are the source's. The
    // rebuilt file's are others, so the report is read from the source and the value is removed
    // from what is written (`doc/adr/2523`).
    let source = file(&SIGNED, "/Root 1 0 R");
    for target in TARGETS {
        let (report, output) = attempt(
            &source,
            target,
            authorised_with(&[Loss::SignatureAssertion]),
        )
        .expect("applies");
        let output = written(&report, output);
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{target}"
        );
        let converted = conversion(&report);
        assert!(converted.recovered_structure.is_some(), "{target}");
        let signed = converted
            .signatures
            .as_ref()
            .expect("the signature is reported");
        assert!(
            matches!(signed.decision, Decision::Authorised { .. }),
            "{target}: {:?}",
            signed.decision
        );
        assert_eq!(signed.each.len(), 1, "{target}");
        assert_eq!(
            signed.each[0]
                .name
                .as_ref()
                .map(pdf_signature::signature::SignerName::text),
            Some("Test Signer"),
            "{target}"
        );
        assert!(
            signed.changed >= 1,
            "{target}: the value was removed from the file written"
        );
        assert!(
            !output.windows(11).any(|window| window == b"Test Signer"),
            "{target}: no signature value is left in the output"
        );
        // The loss withheld, the signature's question stops the conversion.
        let (report, output) = attempt(&source, target, authorised()).expect("applies");
        assert!(output.is_none(), "{target}");
        assert!(matches!(
            conversion(&report)
                .signatures
                .as_ref()
                .expect("reported")
                .decision,
            Decision::Unauthorised { .. }
        ));
    }
}

/// A page whose dictionary stops being readable is written as the entries this reader drew it
/// from, and the report and the file's own history name the page, the count and the byte
/// (`doc/adr/2551`).
///
/// ISO 32000-2 §7.3.7 bounds a dictionary only by its closing `>>`, so what follows the damage is
/// not known to be entries at all; the page the reader draws is the one the prefix states, and
/// that is what the archive states.
#[test]
fn a_page_whose_dictionary_stops_being_readable_is_written_as_the_entries_the_reader_drew() {
    let content = "0 0 m 10 10 l S";
    let stream = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    // The page's last entry opens a string it never closes, so the parser reads four entries
    // whole and stops; `/Rotate 90` after the damage is not one of them.
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] /Contents 4 0 R \
                /Broken [1 2 (unclosed /Rotate 90 >>";
    let source = file(
        &["42", "<< /Type /Pages /Count 1 >>", page, &stream],
        "/Root 1 0 R",
    );
    let drawn = Document::open_with_limits(source.clone(), Limits::DEFAULT).expect("opens");
    let damage = pdf_model::Pages::new(&drawn)
        .get(0)
        .and_then(|page| page.damaged_dictionary)
        .expect("the reader reads the page in part");
    assert_eq!(damage.entries, 4, "{damage:?}");
    for target in TARGETS {
        let (report, document, output) = recovered(&source, target);
        let note = conversion(&report)
            .recovered_structure
            .as_ref()
            .expect("the report names what was rebuilt");
        assert_eq!(
            note.read_in_part,
            vec![pdf_archive_convert::PartlyRead {
                page: 1,
                entries: 4,
                stopped_at: damage.stopped_at,
            }],
            "{target}"
        );
        let page = first_page(&document);
        let mut keys: Vec<&[u8]> = page.iter().map(|(key, _)| key.as_bytes()).collect();
        keys.sort_unstable();
        // `/Resources` is the empty dictionary Table 31 names for a page needing none, which a
        // page stating none is written with (ADR 3543); nothing after the damage is carried.
        assert_eq!(
            keys,
            [
                &b"Contents"[..],
                b"MediaBox",
                b"Parent",
                b"Resources",
                b"Type"
            ],
            "{target}: the entries the reader read, and nothing after the damage"
        );
        let carried = document.get_key(&page, "Contents");
        let carried = carried.as_stream().expect("the content stream");
        assert_eq!(
            document
                .decoded_stream_data(carried)
                .expect("decodes")
                .as_ref(),
            content.as_bytes(),
            "{target}: the producer's content stream, byte for byte"
        );
        let sentence = format!("stops being readable at byte {}", damage.stopped_at);
        assert!(
            note.sentence().contains(&sentence),
            "{target}: {}",
            note.sentence()
        );
        assert!(
            output
                .windows(sentence.len())
                .any(|w| w == sentence.as_bytes()),
            "{target}: the file's own xmpMM:History says it"
        );
        let json = format!("{:?}", conversion(&report).to_json());
        assert!(json.contains("read_in_part"), "{target}: {json}");
    }
}

/// `poppler-742-0-fuzzed`'s only page stops being readable inside its `/TrimBox`; it is rebuilt
/// from the seven entries the reader drew it from, and what still refuses it is a row of the table
/// and not the rebuild.
#[test]
fn poppler_742_is_rebuilt_from_the_entries_its_page_states_readably() {
    let Some(source) = corpus("doc/pdf.js/test/pdfs/poppler-742-0-fuzzed.pdf") else {
        return;
    };
    let (report, _) =
        attempt(&source, Target::Two(Level::B), authorised()).expect("the rebuild applies");
    let note = conversion(&report)
        .recovered_structure
        .as_ref()
        .expect("rebuilt");
    assert_eq!(note.pages, 1);
    assert_eq!(note.read_in_part.len(), 1, "{note:?}");
    assert_eq!(note.read_in_part[0].entries, 7, "{note:?}");
}

#[test]
fn a_page_written_directly_in_its_kids_is_given_an_object_and_inherits_from_its_parent() {
    // Table 30 makes /Kids "[a]n array of indirect references", so a page written inside it is
    // the producer's departure; the rebuild gives it the object the table asks for and reads
    // §7.7.3.4's inheritable entries from the node its /Parent names.
    let source = file(
        &[
            "<< /Kids [<< /Type /Page /Parent 1 0 R /Contents 2 0 R >>] \
             /MediaBox [0 0 200 300] /Resources << >> >>",
            "<< /Length 12 >>\nstream\n0 0 10 10 re f\nendstream",
        ],
        "/Root << /Pages 1 0 R >>",
    );
    for target in TARGETS {
        let (report, document, _) = recovered(&source, target);
        assert!(
            conversion(&report).recovered_structure.is_some(),
            "{target}"
        );
        let page = first_page(&document);
        let media = document.get_key(&page, "MediaBox");
        assert!(
            media.as_array().is_some_and(|boxes| boxes.len() == 4),
            "{target}: the page states the /MediaBox it inherited"
        );
        let pages = pdf_model::Pages::new(&document);
        assert_eq!(pages.len(), 1, "{target}");
        assert!(
            pages.get(0).and_then(|page| page.id).is_some(),
            "{target}: the page is an object of its own"
        );
    }
}

#[test]
fn a_direct_page_naming_no_parent_states_the_values_the_reader_resolved_for_it() {
    // The nodes above the page are not named by the page, but the `/Kids` that holds it is the way
    // the reader reached it, and §7.7.3.4's inheritable entries it applied (`/MediaBox`, `/Rotate`)
    // are stated on the page the rebuild writes.
    let source = file(
        &[
            "<< /Kids [<< /Type /Page /Contents 2 0 R >>] /MediaBox [0 0 200 300] /Rotate 90 \
             /Resources << >> >>",
            "<< /Length 12 >>\nstream\n0 0 10 10 re f\nendstream",
        ],
        "/Root << /Pages 1 0 R >>",
    );
    for target in TARGETS {
        let (report, document, _) = recovered(&source, target);
        assert!(
            conversion(&report).recovered_structure.is_some(),
            "{target}"
        );
        let page = first_page(&document);
        let media = document.get_key(&page, "MediaBox");
        assert_eq!(
            media.as_array().map(<[_]>::len),
            Some(4),
            "{target}: the page states the /MediaBox the reader applied"
        );
        assert_eq!(
            document.get_key(&page, "Rotate").as_integer(),
            Some(90),
            "{target}"
        );
        let pages = pdf_model::Pages::new(&document);
        let drawn = pages.get(0).expect("the page");
        assert!(
            (drawn.media_box[2] - 200.0).abs() < f32::EPSILON
                && (drawn.media_box[3] - 300.0).abs() < f32::EPSILON,
            "{target}: {:?}",
            drawn.media_box
        );
    }
}

/// §7.7.3.4 hands an omitted entry down, and §7.3.10 makes a reference to an undefined object the
/// null object, which §7.3.9 makes an omitted entry; a `/CropBox` enclosing no area is passed over
/// by the page reader the same way. A direct page that states such an entry is drawn with its
/// node's, so the rebuilt page states its node's.
#[test]
fn a_direct_page_whose_own_entry_states_nothing_is_written_with_its_nodes() {
    let source = file(
        &[
            "<< /Kids [<< /Type /Page /Parent 1 0 R /Contents 2 0 R /Rotate 99 0 R \
             /Resources 98 0 R /CropBox [0 0 0 0] >>] /MediaBox [0 0 200 300] /Rotate 90 \
             /CropBox [10 10 110 210] /Resources << /ExtGState << /GS0 << /LW 3 >> >> >> >>",
            "<< /Length 20 >>\nstream\n/GS0 gs 0 0 9 9 re S\nendstream",
        ],
        "/Root << /Pages 1 0 R >>",
    );
    for target in TARGETS {
        let (_, document, _) = recovered(&source, target);
        let page = first_page(&document);
        assert_eq!(
            document.get_key(&page, "Rotate").as_integer(),
            Some(90),
            "{target}: turned as the reader turns it"
        );
        let drawn = pdf_model::Pages::new(&document).get(0).expect("the page");
        assert_eq!(drawn.crop_box, [10.0, 10.0, 110.0, 210.0], "{target}");
        let states = document.get_key(&drawn.resources, "ExtGState");
        assert!(
            states
                .as_dict()
                .is_some_and(|states| states.get("GS0").is_some()),
            "{target}: the resources its content names"
        );
    }
}

/// The page reader climbs [`pdf_model::page_tree_edit::MAX_PAGE_DEPTH`] nodes for an inherited
/// entry (§7.7.3.4), and the rebuild asks as far: a page seventy nodes down is turned as it was.
#[test]
fn a_page_far_below_the_node_stating_its_entries_is_written_with_them() {
    let nodes = 70;
    let mut objects = vec![
        "42".to_owned(),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] /MediaBox [0 0 200 300] /Rotate 90 >>".to_owned(),
    ];
    for index in 0..nodes {
        let number = 3 + index;
        objects.push(format!(
            "<< /Type /Pages /Count 1 /Parent {} 0 R /Kids [{} 0 R] >>",
            number - 1,
            number + 1
        ));
    }
    objects.push(format!("<< /Type /Page /Parent {} 0 R >>", 2 + nodes));
    let objects: Vec<&str> = objects.iter().map(String::as_str).collect();
    let source = file(&objects, "/Root << /Pages 2 0 R >>");
    for target in TARGETS {
        let (_, document, _) = recovered(&source, target);
        let drawn = pdf_model::Pages::new(&document).get(0).expect("the page");
        assert_eq!(drawn.rotate, 90, "{target}");
        assert_eq!(drawn.media_box, [0.0, 0.0, 200.0, 300.0], "{target}");
    }
}

#[test]
fn a_source_the_reader_draws_no_page_of_is_refused_by_name() {
    let source = file(
        &["42", "<< /Type /Pages /Kids [] /Count 0 >>"],
        "/Root 1 0 R",
    );
    let refusal = attempt(&source, Target::Two(Level::B), authorised())
        .expect_err("no page, nothing to write");
    let pdf_transform::Refusal::HoldsNoPage {
        sentence,
        list_read: false,
        ..
    } = refusal
    else {
        panic!("another variant: {refusal}");
    };
    assert!(sentence.contains("no page was found"), "{sentence}");
}

#[test]
fn a_parent_cycle_ends_and_an_ancestor_past_the_bound_is_not_reached() {
    // The walk up a page's `/Parent` chain is bounded, and a cycle ends it at once: the page's
    // own box is the one carried, and the value 500 x 700 stated past the bound is not. The second
    // page's ancestry states no box this reader reaches, so it is drawn on this reader's own
    // (`Page::DEFAULT_MEDIA_BOX`, ADR 0389), and the output states that box, the one the window
    // showed (ADR 3559), rather than leaving Table 31's required entry out.
    let mut objects = vec![
        "<< /Type /Catalog /Pages 9 0 R >>".to_owned(),
        "<< /Type /Page /Parent 3 0 R /MediaBox [0 0 200 300] >>".to_owned(),
        "<< /Parent 4 0 R >>".to_owned(),
        "<< /Parent 3 0 R >>".to_owned(),
    ];
    // A second page under a chain of more nodes than the page reader climbs, the box stated by the
    // last.
    let last = pdf_model::page_tree_edit::MAX_PAGE_DEPTH + 10;
    objects.push("<< /Type /Page /Parent 6 0 R >>".to_owned());
    for index in 0..=last {
        let parent = if index == last {
            String::new()
        } else {
            format!("/Parent {} 0 R", 7 + index)
        };
        let boxed = if index == last {
            "/MediaBox [0 0 500 700]"
        } else {
            ""
        };
        objects.push(format!("<< /Type /Pages {parent} {boxed} >>"));
    }
    let objects: Vec<&str> = objects.iter().map(String::as_str).collect();
    let source = file(&objects, "/Root 1 0 R");
    let target = Target::Two(Level::B);
    let (report, output) = attempt(&source, target, authorised()).expect("the conversion applies");
    let note = conversion(&report)
        .recovered_structure
        .as_ref()
        .expect("rebuilt");
    assert_eq!(note.pages, 2);
    let output = output.expect("the page is written with the box it was drawn on");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let pages = pdf_model::Pages::new(&document);
    let first = pages.get(0).expect("the first page");
    let second = pages.get(1).expect("the second page");
    assert_eq!(first.media_box, [0.0, 0.0, 200.0, 300.0]);
    assert_eq!(
        second.media_box,
        pdf_model::Page::DEFAULT_MEDIA_BOX,
        "the box past the bound is not reached, and the box drawn is the one written"
    );
}

/// A source whose only page carries an entry of `depth` arrays nested in one another.
fn nested_entry(depth: usize) -> Vec<u8> {
    let deep = format!("{}{}", "[".repeat(depth), "]".repeat(depth));
    let page = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] /Deep {deep} >>");
    file(&["42", "<< /Type /Pages /Count 1 >>", &page], "/Root 1 0 R")
}

#[test]
fn a_value_nested_to_the_parsers_last_depth_is_carried_and_one_deeper_is_refused() {
    // The parser admits a value nested to 255 arrays inside a page dictionary and no deeper; the
    // value at 255 is carried, and at 256 the page's dictionary stops being readable at the
    // value, which is written as the entries before it and not followed (`doc/adr/2551`).
    // (`carry`'s own bound is the walk's backstop for a value no parser built.)
    let (report, output) =
        attempt(&nested_entry(255), Target::Two(Level::B), authorised()).expect("it applies");
    let output = written(&report, output);
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("opens");
    assert!(
        first_page(&document).get("Deep").is_some(),
        "the deep entry is carried"
    );
    let (report, output) =
        attempt(&nested_entry(256), Target::Two(Level::B), authorised()).expect("it applies");
    let output = written(&report, output);
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("opens");
    assert!(
        first_page(&document).get("Deep").is_none(),
        "a value past the parser's depth is not read, and so not written"
    );
    let note = conversion(&report)
        .recovered_structure
        .as_ref()
        .expect("rebuilt");
    assert_eq!(
        note.read_in_part.len(),
        1,
        "the page is named as read in part"
    );
}

#[test]
fn a_direct_value_every_page_inherits_is_written_once_and_named_by_each() {
    // §7.7.3.4: inheritable values are inherited "as-is". One hundred pages under a node with a
    // direct `/Resources` of two thousand entries would be one hundred copies of it if each page
    // were given its own; the rebuild places the value once and each page names that object.
    let mut entries = String::new();
    for index in 0..2000 {
        write!(entries, "/G{index} << /CA 1 >> ").expect("a string takes the text");
    }
    let node = format!("<< /Type /Pages /Resources << /ExtGState << {entries}>> >> /Count 100 >>");
    let mut objects = vec!["<< /Type /Catalog /Pages 99999 0 R >>".to_owned(), node];
    objects.extend(
        (0..100).map(|_| "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] >>".to_owned()),
    );
    let objects: Vec<&str> = objects.iter().map(String::as_str).collect();
    let source = file(&objects, "/Root 1 0 R");
    let (_, document, output) = recovered(&source, Target::Two(Level::B));
    assert!(
        output.len() < source.len() * 3,
        "{} bytes written from {}: the value was copied per page",
        output.len(),
        source.len()
    );
    let tree = pdf_model::Pages::new(&document);
    let named: BTreeSet<_> = tree
        .every()
        .into_iter()
        .flatten()
        .map(|page| {
            page.dict
                .get("Resources")
                .and_then(pdf_syntax::Object::as_reference)
        })
        .collect();
    assert_eq!(
        named.len(),
        1,
        "one object is every page's resources: {named:?}"
    );
    assert!(
        named.iter().all(Option::is_some),
        "named, not stated inline"
    );
}

#[test]
fn a_source_stating_more_pages_than_the_reader_reaches_is_refused_by_name() {
    // Annex F.3.3's Table F.1 makes `/N` of a linearization parameter dictionary the number of
    // pages in the document, and Table 30 makes a page tree node's `/Count` the number of leaves.
    // A source stating more than the reader drew would be written as the pages drawn and nothing
    // said of the rest. Table F.1's `/L` is the file's own length, written as ten digits so that
    // the length does not move with it: a mismatch would make the file ordinary and its `/N`
    // information to ignore.
    let linearized_with = |length: usize| {
        file(
            &[
                &format!("<< /Linearized 1 /N 3 /L {length:010} >>"),
                "<< /Type /Pages /Count 1 >>",
                PAGE,
            ],
            "",
        )
    };
    let linearized = linearized_with(linearized_with(0).len());
    let counted = file(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Count 5 >>",
            PAGE,
        ],
        "/Root 1 0 R",
    );
    for (source, whose) in [
        (linearized, "linearization parameter dictionary's /N"),
        (counted, "page tree root's /Count"),
    ] {
        let refusal = attempt(&source, Target::Two(Level::B), authorised())
            .expect_err("pages the reader did not reach are not dropped silently");
        let pdf_transform::Refusal::Reconstructed(sentence) = refusal else {
            panic!("another variant: {refusal}");
        };
        assert!(sentence.contains(whose), "{sentence}");
    }
}

#[test]
fn a_root_naming_a_parent_or_a_child_naming_no_object_is_restated_in_the_producers_tree() {
    // §7.7.3.2's Table 30 does not permit /Parent in the root node, and makes /Kids the node's
    // children, which "shall only be page objects or other page tree nodes"; a reference to an
    // object the file does not define is §7.3.10's null, which is neither. Both are restated in
    // the producer's own tree with no loss asked for: the root without the entry, the array
    // without the reference, and the one page beneath the root the same (ADR 3905). The source
    // is not declined, so nothing is rebuilt from the pages the reader drew.
    let catalog = "<< /Type /Catalog /Pages 2 0 R >>";
    for (root, failed) in [
        (
            "<< /Type /Pages /Parent 2 0 R /Kids [3 0 R] /Count 1 >>",
            "file-structure/page-tree-root-states-no-parent",
        ),
        (
            "<< /Type /Pages /Kids [9 0 R 3 0 R] /Count 1 >>",
            "file-structure/page-tree-kids-name-dictionaries",
        ),
        (
            "<< /Type /Pages /Kids [null 3 0 R 7] /Count 1 >>",
            "file-structure/page-tree-kids-name-dictionaries",
        ),
    ] {
        let source = file(&[catalog, root, PAGE], "/Root 1 0 R");
        for target in TARGETS {
            let (report, output) = attempt(&source, target, Authorisations::default())
                .unwrap_or_else(|refusal| panic!("{root}: {refusal}"));
            assert_eq!(
                decision(&report, failed),
                Decision::Mechanical(Rewrite::PageTreeRestated),
                "{target}: {root}"
            );
            assert!(
                conversion(&report).recovered_structure.is_none(),
                "{target}: {root}: the producer's tree is kept, not rebuilt"
            );
            let output = written(&report, output);
            assert_eq!(
                holds(&output, target).verdict(),
                Verdict::Conforms,
                "{target}: {root}"
            );
            let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
            let catalog = document.catalog().expect("a catalog");
            let tree = document.get_key(&catalog, "Pages");
            let tree = tree.as_dict().expect("the root is a dictionary");
            assert!(
                tree.get("Parent").is_none(),
                "{target}: the root names no parent"
            );
            let kids = document.get_key(tree, "Kids");
            let kids = kids.as_array().expect("a /Kids array");
            assert_eq!(kids.len(), 1, "{target}: the one page the tree holds");
            let page = document.resolve(&kids[0]);
            let page = page.as_dict().expect("the kid is a dictionary");
            assert_eq!(
                document
                    .get_key(page, "Type")
                    .as_name()
                    .map(|name| name.as_bytes().to_vec()),
                Some(b"Page".to_vec()),
                "{target}"
            );
            assert_eq!(pdf_model::Pages::new(&document).len(), 1, "{target}");
        }
    }
}

#[test]
fn a_root_naming_a_parent_beside_a_child_the_file_does_not_hold_is_still_rebuilt() {
    // PDFBOX-6040-nodeloop's shape: the root names itself as /Parent and lists a reference to an
    // object the cross-reference table places where no object begins. That child is a page the
    // producer wrote and the file does not hold (ADR 2596), which no restatement of the
    // producer's tree answers, so the source is declined and, behind the loss, rebuilt; the
    // rebuilt root names no parent either (ADR 2558, ADR 3905).
    let catalog = "<< /Type /Catalog /Pages 2 0 R >>";
    let root = "<< /Type /Pages /Parent 2 0 R /Kids [3 0 R 4 0 R] /Count 1 >>";
    let source = file(&[catalog, root, PAGE, "(no page)"], "/Root 1 0 R");
    let refused = attempt(
        &source,
        Target::Four(Flavour::Plain),
        Authorisations::default(),
    );
    let declined = match refused {
        Err(refusal) => refusal.to_string(),
        Ok((report, output)) => {
            assert!(output.is_none(), "nothing is written unauthorised");
            format!("{:?}", report.report.refused)
        }
    };
    assert!(declined.contains("names no dictionary"), "{declined}");
    for target in TARGETS {
        let (report, document, _) = recovered(&source, target);
        assert!(
            conversion(&report).recovered_structure.is_some(),
            "{target}"
        );
        let catalog = document.catalog().expect("a catalog");
        let tree = document.get_key(&catalog, "Pages");
        let tree = tree.as_dict().expect("the root is a dictionary");
        assert!(
            tree.get("Parent").is_none(),
            "{target}: the root names no parent"
        );
        assert_eq!(pdf_model::Pages::new(&document).len(), 1, "{target}");
    }
}

#[test]
fn a_page_the_reader_reaches_at_two_indices_is_carried_once_and_a_kid_naming_no_object_is_no_page()
{
    // Table 30 makes a node's /Count the number of leaves beneath it. Node 3 states two and holds
    // one page, its other kid a reference to an object the file does not define, which §7.3.10
    // makes a reference to the null object, so a lookup by index skips node 3 by the two it states
    // and lands on node 5's page again, while the walk of the /Kids arrays, which Table 30 makes
    // the count's definition, finds it once (ADR 5847). Node 5's second kid is an object
    // the file holds that is no dictionary, which declines the source (ADR 2558, ADR 3905); node
    // 5's /Count of one did not count it. The rebuild carries page 6 once, and the root's /Count of three against the two pages written is no page lost,
    // because the third leaf it counted is a kid naming no object, which Table 30's /Kids arrays
    // do not make a page (A727, ADR 2596).
    let source = file(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 3 >>",
            "<< /Type /Pages /Parent 2 0 R /Kids [9 0 R 4 0 R] /Count 2 >>",
            "<< /Type /Page /Parent 3 0 R /MediaBox [0 0 200 300] >>",
            "<< /Type /Pages /Parent 2 0 R /Kids [6 0 R 7 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 5 0 R /MediaBox [0 0 200 300] >>",
            "(no page)",
        ],
        "/Root 1 0 R",
    );
    let reader = Document::open_with_limits(source.clone(), Limits::DEFAULT).expect("it opens");
    let pages = pdf_model::Pages::new(&reader);
    let walked: Vec<Option<ObjectId>> = pages
        .every()
        .into_iter()
        .map(|page| page.and_then(|page| page.id))
        .collect();
    let six = Some(ObjectId::new(6, 0));
    assert_eq!(
        walked,
        [Some(ObjectId::new(4, 0)), six],
        "the walk finds object 6 once"
    );
    assert_eq!(
        pages.get(2).and_then(|page| page.id),
        six,
        "the shape under test: a lookup by index reaches object 6 a second time"
    );
    for target in TARGETS {
        let (report, document, _) = recovered(&source, target);
        let note = conversion(&report)
            .recovered_structure
            .as_ref()
            .expect("the report names what was rebuilt");
        assert_eq!(
            (note.pages, note.naming_nothing, note.not_held),
            (2, 1, None),
            "{target}"
        );
        assert!(
            note.sentence().contains("1 /Kids entry named no object"),
            "{target}: {}",
            note.sentence()
        );
        assert_eq!(pdf_model::Pages::new(&document).len(), 2, "{target}");
    }
}

/// A file of a catalog, a root stating `stated` pages, `held` pages under it and one kid whose
/// cross-reference entry places it inside the first page's content stream, where no object
/// begins: the shape of `A Defence of the New Tenseless Theory of Time`'s thirteenth page.
fn a_tree_with_a_page_not_held(stated: usize, held: usize) -> Vec<u8> {
    a_tree_with_a_page_not_held_and(stated, held, "")
}

/// The same tree, with `more` written into the catalog.
fn a_tree_with_a_page_not_held_and(stated: usize, held: usize, more: &str) -> Vec<u8> {
    a_tree_with_a_page_not_held_and_objects(stated, held, more, &[])
}

/// The same tree, with `more` written into the catalog and `extra` as the objects after the
/// page not held, numbered from `held + 5`.
fn a_tree_with_a_page_not_held_and_objects(
    stated: usize,
    held: usize,
    more: &str,
    extra: &[&str],
) -> Vec<u8> {
    let content = "BT ET";
    let mut objects = vec![
        format!("<< /Type /Catalog /Pages 2 0 R {more}>>"),
        String::new(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
    ];
    let mut kids = Vec::new();
    for _ in 0..held {
        kids.push(format!("{} 0 R", objects.len().saturating_add(1)));
        objects.push(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] /Contents 3 0 R >>".to_owned(),
        );
    }
    let missing = objects.len().saturating_add(1);
    kids.push(format!("{missing} 0 R"));
    objects.push("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] >>".to_owned());
    objects[1] = format!(
        "<< /Type /Pages /Kids [{}] /Count {stated} >>",
        kids.join(" ")
    );
    objects.extend(extra.iter().map(|object| (*object).to_owned()));
    let borrowed: Vec<&str> = objects.iter().map(String::as_str).collect();
    let mut bytes = file(&borrowed, "/Root 1 0 R");
    // The last page's cross-reference entry is moved into object 3's stream data, so the table
    // places object `missing` where the file holds no object of that number.
    let into_stream = bytes
        .windows(content.len())
        .position(|window| window == content.as_bytes())
        .expect("the content stream's data");
    let xref = bytes
        .windows(6)
        .rposition(|window| window == b"\nxref\n")
        .expect("the table");
    let line = xref
        .saturating_add("\nxref\n0 ".len())
        .saturating_add(format!("{}\n", missing.saturating_add(1)).len())
        .saturating_add(missing.saturating_mul(20));
    let replacement = format!("{into_stream:010} 00000 n \n");
    bytes[line..line.saturating_add(20)].copy_from_slice(replacement.as_bytes());
    // And the object itself is blanked, offsets kept, so no scan of the file finds it either.
    let header = format!("{missing} 0 obj");
    let at = bytes
        .windows(header.len())
        .position(|window| window == header.as_bytes())
        .expect("the object");
    let end = at
        .saturating_add(
            bytes[at..]
                .windows(6)
                .position(|window| window == b"endobj")
                .expect("its end"),
        )
        .saturating_add(6);
    bytes[at..end].fill(b' ');
    bytes
}

#[test]
fn a_page_the_file_does_not_hold_is_refused_unless_page_not_held_is_authorised_and_then_stated() {
    // A727: a page the tree counts and the file does not hold where its cross-reference
    // information places it is the named loss page-not-held. Table 30's root /Count of 13, twelve
    // pages the reader draws and a thirteenth whose entry places it inside a content stream: the
    // two counts are read back from the report, its JSON and the file's own history.
    let source = a_tree_with_a_page_not_held(13, 12);
    let reader = Document::open_with_limits(source.clone(), Limits::DEFAULT).expect("it opens");
    assert!(
        reader.xref().location(16).is_some()
            && reader.get(ObjectId::new(16, 0)).as_dict().is_none(),
        "the shape under test: object 16 is placed and is no dictionary there"
    );
    for target in TARGETS {
        let refusal = attempt(&source, target, authorised())
            .expect_err("a page not held is not dropped without the loss");
        assert!(
            refusal
                .to_string()
                .contains("states 13 pages where this reader reaches 12")
                && refusal.to_string().contains("authorise page-not-held"),
            "{target}: {refusal}"
        );
        let (report, output) = attempt(&source, target, authorised_with(&[Loss::PageNotHeld]))
            .expect("the conversion applies");
        let output = written(&report, output);
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{target}: what was written is held to the target again"
        );
        let note = conversion(&report)
            .recovered_structure
            .as_ref()
            .expect("the report names what was rebuilt");
        assert_eq!(
            note.not_held,
            Some(pdf_archive_convert::NotHeld {
                stated_by: "its page tree root's /Count",
                stated: 13,
                carried: 12,
            }),
            "{target}"
        );
        let said =
            "page-not-held: its page tree root's /Count states 13 pages and the archive holds 12";
        assert!(
            note.sentence().contains(said),
            "{target}: {}",
            note.sentence()
        );
        assert!(
            output.windows(said.len()).any(|w| w == said.as_bytes()),
            "{target}: the file's own xmpMM:History says it"
        );
        let json = format!("{:?}", conversion(&report).to_json());
        assert!(
            json.contains("page_not_held") && json.contains("Integer(13)"),
            "{target}: {json}"
        );
        let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
        assert_eq!(pdf_model::Pages::new(&document).len(), 12, "{target}");
    }
}

#[test]
fn a_page_not_held_asked_as_append_statement_is_stated_with_both_counts_on_the_appended_page() {
    // A727's statement-page half: `page-not-held = "append-statement"` takes the loss as `discard`
    // does and lists it on the page `append-statement` composes, with Table 30's /Count of 13 and
    // the 12 pages carried read from the rebuild (`doc/adr/2596`).
    let profile =
        "[profile]\nrecovered-structure = \"discard\"\npage-not-held = \"append-statement\"\n";
    let source = a_tree_with_a_page_not_held(13, 12);
    for target in TARGETS {
        let configuration =
            pdf_archive_convert::Configuration::read(profile, target).expect("it reads");
        let authorised = configuration.authorisations(target);
        assert!(
            authorised.grants(Loss::PageNotHeld) && authorised.page_not_held_stated,
            "{target}: append-statement takes the loss and states it"
        );
        let (report, output) =
            attempt(&source, target, authorised).expect("the conversion applies");
        let output = written(&report, output);
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{target}: the archive with its statement page is held to the target again"
        );
        let statement = conversion(&report)
            .statement
            .as_ref()
            .expect("the report names the statement page");
        assert_eq!(statement.sites, vec!["page-not-held"], "{target}");
        assert_eq!(
            statement.pages,
            vec![12],
            "{target}: after the twelve carried"
        );
        let document =
            Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("it opens");
        let pages = pdf_model::Pages::new(&document);
        assert_eq!(
            pages.len(),
            13,
            "{target}: twelve carried and the statement"
        );
        let page = pages.get(12).expect("the statement page");
        let text: String = pdf_model::interpret(&document, &page)
            .text
            .split_whitespace()
            .collect();
        for fact in [
            "Loss:page-not-held",
            "Pagesthesourcestates:13,initspagetreeroot's/Count(ISO32000-27.7.3.2,Table30)",
            "Pagesthisdocumentholds:12,eachtheproducer's",
        ] {
            assert!(text.contains(fact), "{target}: {fact} in {text}");
        }
        let said = "listing 1 recovery record(s) under page-not-held";
        assert!(
            output.windows(said.len()).any(|w| w == said.as_bytes()),
            "{target}: the file's own xmpMM:History names the page"
        );
    }
    // A page that cannot be composed refuses the source with the composition's reason: ADR
    // 2671 does not take a range at the page not held out of a producer's leaf under /Kids.
    let labelled = a_tree_with_a_page_not_held_and_objects(
        13,
        12,
        "/PageLabels << /Kids [17 0 R] >> ",
        &["<< /Limits [0 12] /Nums [0 << /S /D >> 12 << /S /r >>] >>"],
    );
    let configuration =
        pdf_archive_convert::Configuration::read(profile, TARGETS[0]).expect("it reads");
    let refusal = attempt(
        &labelled,
        TARGETS[0],
        configuration.authorisations(TARGETS[0]),
    )
    .expect_err("the loss is not taken unstated");
    assert!(
        refusal
            .to_string()
            .contains("page-not-held is to be stated on an appended page")
            && refusal.to_string().contains("/Kids"),
        "{refusal}"
    );
    // `discard` takes the loss and composes no page for it.
    let (report, _) = attempt(&source, TARGETS[0], authorised_with(&[Loss::PageNotHeld]))
        .expect("the conversion applies");
    assert!(conversion(&report).statement.is_none());
}

#[test]
fn every_profile_that_takes_a_rebuilt_structure_takes_a_page_not_held() {
    // A page the file states and does not hold is one no window showed, so refusing the pages it
    // does hold shows less than converting them (A727, A757, ADR 9849). The profiles that rebuild
    // nothing keep the refusal.
    let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../doc/profiles/");
    for (profile, expected) in [
        ("at-least-a-scan", true),
        ("state-every-loss", true),
        ("no-data-loss", true),
        ("as-shown", true),
        ("refuse-any-loss", false),
        ("keep-everything", false),
    ] {
        let text = std::fs::read_to_string(format!("{directory}{profile}.toml")).expect("profile");
        for target in TARGETS {
            let configuration =
                pdf_archive_convert::Configuration::read(&text, target).expect("it reads");
            assert_eq!(
                configuration
                    .authorisations(target)
                    .grants(Loss::PageNotHeld),
                expected,
                "{profile} {target}"
            );
        }
    }
}

#[test]
fn a_document_holding_none_of_the_pages_it_states_is_refused_by_name_under_every_profile() {
    // A775 (Reading 2): the root's /Count of 1 and a kid the cross-reference information places
    // where no object of its number is, so the file holds none of the one page it states. Not a
    // zero-page archive, nor a statement page alone: a refusal naming page-not-held with both
    // counts, in the sentence the checker's row says too.
    let source = a_tree_with_a_page_not_held(1, 0);
    let sentence = refused_under_every_profile_with_the_checker_s_sentence(&source);
    assert_eq!(
        sentence,
        "page-not-held: its page tree root's /Count states 1 page and the file holds 0 of them \
         (ISO 32000-2 7.7.3.2, Table 30), so it holds nothing a reader sees to archive \
         (doc/questions/A775)"
    );
}

#[test]
fn a_document_holding_some_of_the_pages_it_states_is_not_refused_for_holding_none() {
    // The other side of A775's line: twelve of thirteen held is the loss page-not-held a profile
    // may take (A727), and the checker's page-count row passes it.
    let source = a_tree_with_a_page_not_held(13, 12);
    let document = Document::open_with_limits(source.clone(), Limits::DEFAULT).expect("it opens");
    assert_eq!(pdf_archive::NoPageHeld::of(&document), None);
    for target in TARGETS {
        assert!(page_count_findings(&source, target).is_empty(), "{target}");
        let (report, output) = attempt(&source, target, authorised_with(&[Loss::PageNotHeld]))
            .expect("the conversion applies");
        let output = written(&report, output);
        let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
        assert_eq!(pdf_model::Pages::new(&document).len(), 12, "{target}");
    }
}

/// The conversion of `source` to `target` under the profile `text`, with the authorisations it
/// states: the report and the file written.
fn converted_under(text: &str, target: Target, source: &[u8]) -> (Converted, Vec<u8>) {
    let mut plan = plan_from(text, target);
    plan.authorised = pdf_archive_convert::Configuration::read(text, target)
        .expect("it reads")
        .authorisations(target);
    let sinks = MemorySinks::new();
    let report = pdf_archive_convert::convert(
        &plan,
        &[&Source::new(source.to_vec())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the conversion applies");
    let output = written(&report, sinks.into_outputs().pop().map(|(_, bytes)| bytes));
    (report, output)
}

/// The text of every page the report names as the statement, its white space removed.
fn statement_text(report: &Converted, output: &[u8]) -> String {
    let statement = conversion(report).statement.as_ref().expect("a statement");
    let document = Document::open_with_limits(output.to_vec(), Limits::DEFAULT).expect("it opens");
    let pages = pdf_model::Pages::new(&document);
    statement
        .pages
        .iter()
        .map(|at| {
            let page = pages.get(*at).expect("a statement page");
            pdf_model::interpret(&document, &page).text
        })
        .collect::<String>()
        .split_whitespace()
        .collect()
}

#[test]
fn the_stating_profiles_state_the_recovered_structure_and_both_counts_on_the_appended_page() {
    // A757 (Reading 1): state-every-loss and no-data-loss take recovered-structure and
    // page-not-held, each as append-statement, so the appended page lists the structure this
    // reader recovered with the root's /Count against the pages carried, and the page not held.
    let source = a_tree_with_a_page_not_held(13, 12);
    for (profile, text) in shipped_profiles()
        .into_iter()
        .filter(|(name, _)| name == "state-every-loss" || name == "no-data-loss")
    {
        for target in TARGETS {
            let configuration =
                pdf_archive_convert::Configuration::read(&text, target).expect("it reads");
            let authorised = configuration.authorisations(target);
            assert!(
                authorised.grants(Loss::RecoveredStructure)
                    && authorised.recovered_structure_stated
                    && authorised.grants(Loss::PageNotHeld)
                    && authorised.page_not_held_stated,
                "{profile} {target}: both losses taken, and both stated"
            );
            let (report, output) = converted_under(&text, target, &source);
            assert_eq!(
                holds(&output, target).verdict(),
                Verdict::Conforms,
                "{profile} {target}: the archive with its statement page is held to the target"
            );
            let statement = conversion(&report)
                .statement
                .as_ref()
                .expect("the report names the statement page");
            assert_eq!(
                statement.sites,
                vec!["recovered-structure", "page-not-held"],
                "{profile} {target}"
            );
            assert_eq!(statement.listed.total(), 2, "{profile} {target}");
            let document =
                Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("it opens");
            assert_eq!(
                statement.pages.first(),
                Some(&12),
                "{profile} {target}: after the twelve carried"
            );
            assert_eq!(
                pdf_model::Pages::new(&document).len(),
                12_usize.saturating_add(statement.pages.len()),
                "{profile} {target}: twelve and the statement"
            );
            let text = statement_text(&report, &output);
            for fact in [
                "1.Loss:recovered-structure",
                "Pagesthesourcestates:13,initspagetreeroot's/Count(ISO32000-27.7.3.2,Table30)",
                "Pagesthisdocumentholds:12,eachtheproducer's",
                "Catalog:theproducer's",
                "2.Loss:page-not-held",
            ] {
                assert!(text.contains(fact), "{profile} {target}: {fact} in {text}");
            }
        }
    }
    // A source stating no count: the entry says so rather than inventing one.
    let dangling = file(&DANGLING, "/Root 1 0 R");
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../doc/profiles/state-every-loss.toml"
    ))
    .expect("profile");
    let (report, output) = converted_under(&text, TARGETS[0], &dangling);
    let statement = conversion(&report).statement.as_ref().expect("a statement");
    assert_eq!(statement.sites, vec!["recovered-structure"]);
    let text = statement_text(&report, &output);
    assert!(
        text.contains("Pagesthesourcestates:nocountisstated")
            && text.contains("Catalog:theproducer's"),
        "{text}"
    );
}

#[test]
fn the_statement_page_extends_a_label_tree_of_any_shape_with_a_range_of_its_own() {
    // ADR 2671 over ADR 1025 section 4: the page `append-statement` composes takes a range of its
    // own with an empty dictionary, whose label Table 159 makes the empty string, and each of the
    // producer's twelve pages keeps the label it had. Read back through the reader's own
    // §12.4.2 lookup, `pdf_model::page_label::PageLabels`, over a flat tree with a range at the page not held
    // (the Defence document's shape), a root over one leaf, and a root over an intermediate node
    // over two leaves.
    let profile =
        "[profile]\nrecovered-structure = \"discard\"\npage-not-held = \"append-statement\"\n";
    let shapes: [(&str, &[&str]); 3] = [
        (
            "/PageLabels << /Nums [0 << /S /D >> 10 << /P (A-) /S /D >> 12 << /S /r >>] >> ",
            &[],
        ),
        (
            "/PageLabels 17 0 R ",
            &[
                "<< /Kids [18 0 R] >>",
                "<< /Limits [0 10] /Nums [0 << /S /D >> 10 << /P (A-) /S /D >>] >>",
            ],
        ),
        (
            "/PageLabels << /Kids [17 0 R] >> ",
            &[
                "<< /Limits [0 10] /Kids [18 0 R 19 0 R] >>",
                "<< /Limits [0 0] /Nums [0 << /S /D >>] >>",
                "<< /Limits [10 10] /Nums [10 << /P (A-) /S /D >>] >>",
            ],
        ),
    ];
    let mut expected: Vec<Option<String>> = (1..=10).map(|n| Some(n.to_string())).collect();
    expected.extend(["A-1", "A-2", ""].map(|label| Some(label.to_owned())));
    for (more, extra) in shapes {
        let source = a_tree_with_a_page_not_held_and_objects(13, 12, more, extra);
        for target in TARGETS {
            let configuration =
                pdf_archive_convert::Configuration::read(profile, target).expect("it reads");
            let (report, output) = attempt(&source, target, configuration.authorisations(target))
                .unwrap_or_else(|refusal| panic!("{more}{target}: {refusal}"));
            let output = written(&report, output);
            assert_eq!(
                holds(&output, target).verdict(),
                Verdict::Conforms,
                "{more}{target}: the extended tree is held to the target again"
            );
            let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
            let labels = pdf_model::page_label::PageLabels::read(&document);
            let read: Vec<Option<String>> = (0..13).map(|index| labels.label(index)).collect();
            assert_eq!(read, expected, "{more}{target}");
        }
    }
}

#[test]
fn a_page_tree_whose_kids_name_their_own_root_is_written_from_the_page_drawn() {
    // ISO 32000-2 §7.7.3.1: the page tree "defines the ordering of pages in the document", and a
    // root whose only child is itself reaches no page object, so the reader draws the page it
    // finds by its own /Type. Copied as it stood, the archive's closure from the catalog held no
    // page and failed the count row the source met; it is now declined and, with
    // `recovered-structure` granted, written with a new root over the page drawn (ADR 2803).
    let source = file(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [2 0 R] /Count 1 >>",
            PAGE,
        ],
        "/Root 1 0 R",
    );
    for target in TARGETS {
        let (report, document, _) = recovered(&source, target);
        assert_eq!(pdf_model::Pages::new(&document).len(), 1, "{target}");
        assert!(
            conversion(&report).settled.is_empty(),
            "{target}: a first-pass construction"
        );
        let refusal = attempt(&source, target, Authorisations::default())
            .expect_err("nothing authorised, nothing rebuilt");
        assert!(
            refusal
                .to_string()
                .contains("reaches none of the 1 page object(s)"),
            "{target}: {refusal}"
        );
    }
}

#[test]
fn an_embedded_file_the_file_s_own_encryption_withholds_is_decided_in_the_first_pass() {
    // The attachment's crypt filter states /AuthEvent /EFOpen (ISO 32000-2 §7.6.6) and the file
    // supplies no password for it, so no reader of the file alone holds its bytes: the check
    // fails ISO 19005-4 section 6.9 there rather than passing it unread, and the first pass
    // answers it by the profile's embedded-file answer instead of copying the stream still
    // encrypted, or refuses it by name where the profile keeps every file (ADR 2803).
    let Some(source) = corpus("doc/pdf.js/test/pdfs/auth-event-ef-open.pdf") else {
        return;
    };
    let target = Target::Four(Flavour::Plain);
    let source_report = holds(&source, target);
    assert!(
        source_report.failures().any(|judgement| judgement.id
            == "embedded-files/embedded-file-is-itself-pdfa-in-the-plain-profile"),
        "{}",
        source_report.render()
    );
    let profile = |name: &str| {
        let text = pdf_archive_convert::profiles::named(name)
            .expect("a shipped profile")
            .text;
        let mut plan = plan_from(text, target);
        plan.authorised = pdf_archive_convert::Configuration::read(text, target)
            .expect("the shipped profile reads")
            .authorisations(target);
        plan
    };
    let (report, output) = convert_with_plan(&source, &profile("as-shown"));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert!(
        conversion(&report).settled.is_empty(),
        "a first-pass construction"
    );
    let (report, output) = convert_with_plan(&source, &profile("no-data-loss"));
    assert!(output.is_none());
    assert!(
        matches!(
            decision(
                &report,
                "embedded-files/embedded-file-is-itself-pdfa-in-the-plain-profile"
            ),
            Decision::Refused(_)
        ),
        "{}",
        conversion(&report).render()
    );
}

#[test]
fn an_embedded_file_the_file_s_own_encryption_withholds_is_refused_by_name_where_it_is_carried() {
    // At part 4's `f` an embedded file need not itself be PDF/A (ISO 19005-4 section 6.9), so
    // the attachment stays and the output would carry its stream. The reader holds that stream
    // empty, §7.6.6's `/AuthEvent /EFOpen` having withheld the key, so the conversion refuses the
    // document by name and says which credential decrypts it, rather than failing to write
    // (ADR 9102).
    let Some(source) = corpus("doc/pdf.js/test/pdfs/auth-event-ef-open.pdf") else {
        return;
    };
    let target = Target::Four(Flavour::F);
    let text = pdf_archive_convert::profiles::named("as-shown")
        .expect("a shipped profile")
        .text;
    let mut plan = plan_from(text, target);
    plan.authorised = pdf_archive_convert::Configuration::read(text, target)
        .expect("the shipped profile reads")
        .authorisations(target);
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(output.is_none());
    let [declined] = report.report.refused.as_slice() else {
        panic!("one refusal: {:?}", report.report.refused);
    };
    assert!(
        declined.subject.starts_with("the source's object 8 0,")
            && declined.detail.contains("/AuthEvent /EFOpen")
            && declined.detail.contains("password"),
        "{declined:?}"
    );
}

fn encrypted_with_access(bytes: &[u8], access: pdf_syntax::Access) -> Vec<u8> {
    use pdf_syntax::serialize::{Assembly, Form, Options};
    let source = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("source opens");
    let mut assembly = Assembly::new(vec![&source]);
    for number in 1..=64 {
        let id = ObjectId::new(number, 0);
        if matches!(source.get(id), pdf_syntax::Object::Null) {
            break;
        }
        assembly.copy(0, id).expect("object copies");
    }
    assembly.set_root(ObjectId::new(1, 0));
    let mut out = Vec::new();
    pdf_syntax::serialize_encrypted(
        &assembly,
        pdf_syntax::Version { major: 1, minor: 7 },
        Options::new(Form::of(&source)),
        &pdf_syntax::Protection {
            user_password: "",
            owner_password: "owner",
            access,
            encrypt_metadata: true,
        },
        &mut pdf_syntax::SystemEntropy,
        &mut out,
    )
    .expect("fixture encryption succeeds");
    out
}

#[test]
fn encrypted_archive_records_exact_source_claim_in_report_and_xmp() {
    let access = pdf_syntax::Access {
        print: false,
        copy: false,
        ..pdf_syntax::Access::ALL
    };
    let clear = file(&DANGLING, "/Root 1 0 R");
    let source = encrypted_with_access(&clear, access);
    let input = Document::open_with_password(source.clone(), Limits::DEFAULT, "")
        .expect("the empty user password opens the source");
    let input_flags = input.permissions().expect("Table 22 flags are present");
    assert!(
        !input_flags.print && !input_flags.copy,
        "literal fixture flags are restricted"
    );

    let target = Target::Four(Flavour::Plain);
    let (report, output) = attempt(&source, target, authorised_with(&[Loss::Encryption]))
        .expect("the approved archive conversion runs");
    let output = written(&report, output);
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let written_pdf =
        Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("output opens");
    assert!(!written_pdf.is_encrypted(), "PDF/A output has no /Encrypt");

    let converted = conversion(&report);
    let protection = converted
        .protection
        .as_ref()
        .expect("source claim is reported");
    assert_eq!(protection.handler, "Standard");
    assert_eq!(protection.revision, 6);
    assert_eq!(
        protection.withheld(),
        vec![
            "print the document (bit 3)",
            "copy or extract text and graphics (bit 5)"
        ]
    );
    let report_text = converted.render();
    for statement in [
        "Standard handler",
        "print the document (bit 3)",
        "copy or extract text and graphics (bit 5)",
    ] {
        assert!(
            report_text.contains(statement),
            "report carries {statement:?}: {report_text}"
        );
    }

    let packet = String::from_utf8(document_packet(&output)).expect("XMP is UTF-8");
    for statement in [
        "this document's permission flags are recorded, not enforced",
        "print the document (bit 3)",
        "copy or extract text and graphics (bit 5)",
    ] {
        assert!(
            packet.contains(statement),
            "output history carries {statement:?}: {packet}"
        );
    }

    // Independent no-Encrypt-source control: recovered-structure may still add unrelated history.
    let (control_report, control_output) =
        attempt(&clear, target, authorised()).expect("clear source converts");
    let control_output = written(&control_report, control_output);
    let control = conversion(&control_report);
    assert!(
        control.protection.is_none(),
        "clear source has no encryption claim"
    );
    assert!(
        !String::from_utf8_lossy(&document_packet(&control_output))
            .contains("permission flags are recorded, not enforced"),
        "no encryption claim is invented for a clear source"
    );
}

#[test]
fn an_intermediate_node_with_no_kids_is_declined_in_the_census_and_rebuilt_under_state_every_loss()
{
    // ISO 32000-2 §7.7.3.2's Table 30 makes `/Kids` required of every page tree node. The verb
    // declines such a source, and `recovered-structure` lifts it (`doc/adr/2502`), so the census
    // calls the row declined rather than the fence, which no profile lifts (ADR 7294).
    const ROW: &str = "file-structure/page-tree-node-kids-is-an-array";
    for target in TARGETS {
        let standing = pdf_archive_convert::census(target)
            .find(|(requirement, _)| requirement.id == ROW)
            .map(|(_, standing)| standing);
        assert!(
            matches!(
                standing,
                Some(pdf_archive_convert::Standing::Refused(Because::Declined(_)))
            ),
            "{target}: {standing:?}"
        );
        let site = pdf_archive_convert::sites(target)
            .into_iter()
            .find(|site| site.requirement == ROW)
            .expect("the row is a site");
        assert!(
            site.answered_by_profile
                .is_some_and(|answer| answer.contains("recovered-structure")),
            "{target}: the listing names the profile key that answers it"
        );
    }
    let source = file(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Pages /Parent 2 0 R /Count 1 >>",
            "<< /Type /Page /Parent 3 0 R /MediaBox [0 0 200 300] >>",
        ],
        "/Root 1 0 R",
    );
    for target in TARGETS {
        let text = pdf_archive_convert::profiles::named("state-every-loss")
            .expect("a shipped profile")
            .text;
        let mut plan = plan_from(text, target);
        plan.authorised = pdf_archive_convert::Configuration::read(text, target)
            .expect("it reads")
            .authorisations(target);
        let sinks = MemorySinks::new();
        let report = pdf_archive_convert::convert(
            &plan,
            &[&Source::new(source.clone())],
            &sinks,
            &Policy::default(),
            &Budget::default(),
        )
        .unwrap_or_else(|refused| panic!("{target}: {refused}"));
        assert!(
            conversion(&report).recovered_structure.is_some(),
            "{target}: the structure this viewer recovered is what was written"
        );
        let output = written(&report, sinks.into_outputs().pop().map(|(_, bytes)| bytes));
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{target}"
        );
    }
}

#[test]
fn a_rebuilt_structure_reaching_a_stream_whose_decryption_failed_is_refused_by_name() {
    // Object 1 is no catalog (Table 15), so the source is rebuilt; the page's content stream
    // names a crypt filter Table 14's `/Name` says "shall correspond to an entry in the CF entry
    // of the encryption dictionary", and the file has none, so the reader holds it empty. The
    // rebuild answers that stream as stage 3 does: the document refused by name, nothing written,
    // and not a failure to write (ADR 9102).
    let data = "BT /F1 12 Tf 10 10 Td (x) Tj ET";
    let stream = format!(
        "<< /Filter [/Crypt] /DecodeParms [<< /Name /Secret >>] /Length {} >>\nstream\n{data}\n\
         endstream",
        data.len()
    );
    let source = file(
        &[
            "42",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] /Contents 4 0 R >>",
            &stream,
        ],
        "/Root 1 0 R",
    );
    for target in TARGETS {
        let (report, output) = attempt(&source, target, authorised())
            .unwrap_or_else(|refusal| panic!("{target}: the document's refusal, not {refusal}"));
        assert!(output.is_none(), "{target}: nothing is written");
        let [declined] = report.report.refused.as_slice() else {
            panic!("{target}: one refusal: {:?}", report.report.refused);
        };
        assert!(
            declined.subject.starts_with("the source's object 4 0,")
                && declined.subject.contains("decryption refused"),
            "{target}: the refusal names the stream: {declined:?}"
        );
        assert!(
            declined.detail.contains("no file is written"),
            "{target}: {declined:?}"
        );
        assert!(
            conversion(&report).recovered_structure.is_none()
                && conversion(&report).decided.is_empty(),
            "{target}: nothing was rebuilt, so nothing was decided"
        );
    }
}

/// A tree with one node lacking `/Kids`, so that the source is rebuilt, and one page object under
/// a node whose font and box it inherits, the page's own `/Parent` as `parent` states it.
fn a_page_whose_parent_entry_is(parent: &str) -> Vec<u8> {
    let page = format!("<< /Type /Page {parent} /Contents 6 0 R >>");
    file(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 1 >>",
            "<< /Type /Pages /Parent 2 0 R /Kids [4 0 R] /Count 1 /MediaBox [0 0 123 456] \
             /Rotate 90 /Resources << /Properties << /Held 7 0 R >> >> >>",
            &page,
            "<< /Type /Pages /Parent 2 0 R /Count 0 /MediaBox [0 0 9 9] >>",
            "<< /Length 0 >>\nstream\n\nendstream",
            "<< /Kept true >>",
        ],
        "/Root 1 0 R",
    )
}

#[test]
fn a_page_inherits_from_the_node_that_holds_it_whatever_its_parent_entry_names() {
    // §7.7.3.4: an attribute omitted from a page "shall be inherited from an ancestor node". The
    // reader comes down through `/Kids`, so a page naming no `/Parent`, or the node beside its
    // own, was drawn with its holder's entries, and those are what the rebuilt page states.
    for parent in ["", "/Parent 5 0 R", "/Parent 3 0 R"] {
        let source = a_page_whose_parent_entry_is(parent);
        for target in TARGETS {
            let (_, document, _) = recovered(&source, target);
            let page = pdf_model::Pages::new(&document).get(0).expect("the page");
            assert_eq!(
                page.media_box,
                [0.0, 0.0, 123.0, 456.0],
                "{parent} {target}"
            );
            assert_eq!(page.rotate, 90, "{parent} {target}");
            assert!(
                page.resources.get("Properties").is_some(),
                "{parent} {target}: {:?}",
                page.resources
            );
        }
    }
}

/// Page one of `source`, rebuilt for each target: its box, its rotation, and whether its
/// resources hold the entry the first node hands down.
fn page_one_of(source: &[u8]) -> Vec<([f32; 4], i32, bool)> {
    TARGETS
        .into_iter()
        .map(|target| {
            let (report, document, _) = recovered(source, target);
            assert!(
                conversion(&report).recovered_structure.is_some(),
                "{target}"
            );
            let page = pdf_model::Pages::new(&document).get(0).expect("the page");
            let held = page.resources.get("Properties").is_some();
            (page.media_box, i32::from(page.rotate), held)
        })
        .collect()
}

#[test]
fn a_page_two_nodes_hold_inherits_from_the_one_it_is_reached_through_first() {
    // §7.7.3.4 gives a page the entries of "an ancestor node in the page tree". The root lists the
    // page after the node that lists it too, so the reader comes to it below that node first, and
    // draws it with that node's box, rotation and resources.
    let source = file(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 1 /MediaBox [0 0 50 50] >>",
            "<< /Type /Pages /Parent 2 0 R /Kids [4 0 R] /Count 1 /MediaBox [0 0 123 456] \
             /Rotate 90 /Resources << /Properties << /Held 7 0 R >> >> >>",
            "<< /Type /Page /Parent 3 0 R /Contents 6 0 R >>",
            "<< /Type /Pages /Parent 2 0 R /Count 0 >>",
            "<< /Length 0 >>\nstream\n\nendstream",
            "<< /Kept true >>",
        ],
        "/Root 1 0 R",
    );
    for page in page_one_of(&source) {
        assert_eq!(page, ([0.0, 0.0, 123.0, 456.0], 90, true));
    }
}

#[test]
fn a_direct_page_inherits_from_the_node_it_is_written_in_and_not_another_that_holds_one() {
    // The first page is written in object 3's `/Kids` and names object 5, which holds a direct
    // page of its own. The reader came down through object 3, so its entries are the page's. The
    // node with no `/Kids` is what has the source rebuilt.
    let source = file(
        &[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 5 0 R 4 0 R] /Count 2 >>",
            "<< /Type /Pages /Parent 2 0 R /Kids [<< /Type /Page /Parent 5 0 R \
             /Contents 6 0 R >>] /Count 1 /MediaBox [0 0 123 456] /Rotate 90 \
             /Resources << /Properties << /Held 7 0 R >> >> >>",
            "<< /Type /Pages /Parent 2 0 R /Count 0 >>",
            "<< /Type /Pages /Parent 2 0 R /Kids [<< /Type /Page /Parent 5 0 R \
             /Contents 6 0 R >>] /Count 1 /MediaBox [0 0 9 9] /Resources << >> >>",
            "<< /Length 0 >>\nstream\n\nendstream",
            "<< /Kept true >>",
        ],
        "/Root 1 0 R",
    );
    for page in page_one_of(&source) {
        assert_eq!(page, ([0.0, 0.0, 123.0, 456.0], 90, true));
    }
}
