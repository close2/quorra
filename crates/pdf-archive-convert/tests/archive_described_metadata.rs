//! What the converter does where a metadata stream leaves out an entry its table requires, where an
//! extension schema's description or a property it types is written in another form than its type's,
//! and where a signature field's widget stands on no page (ADRs 9653, 9654 and 9655).
#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a fixture that cannot be converted, and a requirement the converter was \
              expected to decide about and did not, must both fail loudly"
)]

#[path = "archive/shared.rs"]
#[expect(
    dead_code,
    reason = "the archive suite's fixture builder, of which these tests use the document and the \
              verdict alone"
)]
mod shared;
use shared::{Conforming, holds, plan_from, stream};

use pdf_archive::{Level, Target, Verdict};
use pdf_archive_convert::{ArchivePlan, Converted, Decision, Loss, Rewrite};
use pdf_syntax::{Document, Limits};
use pdf_transform::{Budget, MemorySinks, Policy, Source};

/// The target every fixture here claims and is converted to: ISO 19005-2 alone has the extension
/// schema of section 6.6.2.3.
const TARGET: Target = Target::Two(Level::B);

/// Converts `bytes` to [`TARGET`] with nothing authorised: the report, and the output where there
/// is one.
fn convert(bytes: &[u8]) -> (Converted, Option<Vec<u8>>) {
    convert_by(&plan_from("", TARGET), bytes)
}

/// Converts `bytes` as `plan` says.
fn convert_by(plan: &ArchivePlan, bytes: &[u8]) -> (Converted, Option<Vec<u8>>) {
    let sinks = MemorySinks::new();
    let report = pdf_archive_convert::convert(
        plan,
        &[&Source::new(bytes.to_vec())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the source is read");
    let output = sinks
        .into_outputs()
        .into_iter()
        .next()
        .map(|(_, bytes)| bytes);
    (report, output)
}

/// Converts `bytes` with nothing authorised and answers the output, which conforms.
fn converted(bytes: &[u8]) -> (Converted, Document) {
    let (report, output) = convert(bytes);
    let output = output.unwrap_or_else(|| panic!("no output: {report:?}"));
    let held = holds(&output, TARGET);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("the output opens");
    (report, document)
}

/// What the converter decided about the row `id`.
fn decided(report: &Converted, id: &str) -> Decision {
    report
        .conversion
        .decided
        .iter()
        .find(|decided| decided.requirement == id)
        .unwrap_or_else(|| panic!("nothing was decided about {id}: {report:?}"))
        .decision
        .clone()
}

/// A conforming file whose page's own metadata stream, object 6, states `entries` and `packet`.
fn page_metadata(entries: &str, packet: &str) -> Vec<u8> {
    Conforming {
        page: "/Metadata 6 0 R".to_owned(),
        objects: vec![format!(
            "<< {entries} /Length {} >>\nstream\n{packet}\nendstream",
            packet.len()
        )],
        ..Conforming::part_two()
    }
    .build()
}

/// The packet of the page's metadata stream in a converted file.
fn page_packet(document: &Document) -> String {
    let page = pdf_model::Pages::new(document)
        .every()
        .into_iter()
        .next()
        .flatten()
        .expect("the output has its page");
    let stream = document.get_key(&page.dict, "Metadata");
    let stream = stream.as_stream().expect("the page keeps its metadata");
    for (key, value) in [("Type", "Metadata"), ("Subtype", "XML")] {
        let stated = document.get_key(&stream.dict, key);
        assert_eq!(
            stated.as_name().map(|name| name.as_bytes().to_vec()),
            Some(value.as_bytes().to_vec()),
            "ISO 32000-2 Table 347's /{key}"
        );
    }
    let data = document.decoded_stream_data(stream).expect("it decodes");
    String::from_utf8(data.to_vec()).expect("the packet is UTF-8")
}

/// A packet describing `http://example.test/ex/`'s property `p` as `value_type` in a `list` of the
/// array form `form`, and stating `value` for it.
fn describing(form: &str, value_type: &str, value: &str) -> String {
    format!(
        "<?xpacket begin=\"\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\
         <x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\
         <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
         <rdf:Description rdf:about=\"\" xmlns:ex=\"http://example.test/ex/\" \
         xmlns:pdfaExtension=\"http://www.aiim.org/pdfa/ns/extension/\" \
         xmlns:pdfaSchema=\"http://www.aiim.org/pdfa/ns/schema#\" \
         xmlns:pdfaProperty=\"http://www.aiim.org/pdfa/ns/property#\">\
         <pdfaExtension:schemas><rdf:Bag><rdf:li rdf:parseType=\"Resource\">\
         <pdfaSchema:schema>Ex</pdfaSchema:schema>\
         <pdfaSchema:namespaceURI>http://example.test/ex/</pdfaSchema:namespaceURI>\
         <pdfaSchema:prefix>ex</pdfaSchema:prefix>\
         <pdfaSchema:property><rdf:{form}><rdf:li rdf:parseType=\"Resource\">\
         <pdfaProperty:name>p</pdfaProperty:name>\
         <pdfaProperty:valueType>{value_type}</pdfaProperty:valueType>\
         <pdfaProperty:category>external</pdfaProperty:category>\
         <pdfaProperty:description>p</pdfaProperty:description>\
         </rdf:li></rdf:{form}></pdfaSchema:property>\
         </rdf:li></rdf:Bag></pdfaExtension:schemas><ex:p>{value}</ex:p>\
         </rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end=\"w\"?>"
    )
}

/// ISO 32000-2 Table 347 requires `/Subtype /XML` beside `/Type /Metadata`, and gives it the one
/// value, so a stream leaving either out is given both.
#[test]
fn a_metadata_stream_is_given_the_two_entries_its_table_requires() {
    let packet = describing("Seq", "Text", "a");
    for entries in ["/Type /Metadata", "/Subtype /XML", ""] {
        let (report, document) = converted(&page_metadata(entries, &packet));
        assert_eq!(
            decided(&report, "metadata/metadata-streams-state-their-type"),
            Decision::Mechanical(Rewrite::MetadataStreamType),
            "{entries}"
        );
        assert_eq!(page_packet(&document), packet, "{entries}");
    }
}

/// ISO 19005-2 section 6.6.2.3.3's Table 3 types `pdfaSchema:property` an ordered array. A bag
/// holds the same descriptions, so it is restated as one and nothing is discarded.
#[test]
fn a_descriptions_bag_is_restated_as_the_ordered_array_it_is() {
    let bag = describing("Bag", "Text", "a");
    let (_, document) = converted(&page_metadata("/Type /Metadata /Subtype /XML", &bag));
    assert_eq!(page_packet(&document), describing("Seq", "Text", "a"));
}

/// A described property written in another spelling of its type is restated in the type's own, as a
/// predefined schema's is (ISO 19005-2 section 6.6.2.3.1); one that is no value of the type is
/// removed only where the loss is authorised.
#[test]
fn a_described_property_is_restated_in_its_types_own_spelling() {
    let stated = |value_type: &str, value: &str| {
        page_metadata(
            "/Type /Metadata /Subtype /XML",
            &describing("Seq", value_type, value),
        )
    };
    for (value_type, value, own) in [
        ("Boolean", "true", "True"),
        ("Integer", "12.0", "12"),
        ("Integer", "12", "12"),
    ] {
        let (_, document) = converted(&stated(value_type, value));
        assert_eq!(
            page_packet(&document),
            describing("Seq", value_type, own),
            "{value_type} {value}"
        );
    }
    let (report, output) = convert(&stated("Integer", "twelve"));
    assert!(output.is_none(), "{report:?}");
}

/// A specification whose related file (ISO 32000-2 §7.11.4.2) is no PDF/A file fails ISO 19005-2
/// section 6.8 as one whose own file is none does, and its removal is asked the same way.
#[test]
fn a_related_file_that_does_not_conform_leaves_only_where_that_is_authorised() {
    let conforming = Conforming {
        ..Conforming::part_two()
    }
    .build();
    let source = Conforming {
        catalog: "/Names << /EmbeddedFiles << /Names [(a) 6 0 R] >> >>".to_owned(),
        objects: vec![
            "<< /Type /Filespec /F (a) /UF (a) /AFRelationship /Data \
             /EF << /F 7 0 R >> /RF << /F [(b) 8 0 R] >> >>"
                .to_owned(),
        ],
        binary_objects: vec![
            stream(
                &format!("/Type /EmbeddedFile /Length {}", conforming.len()),
                &conforming,
            ),
            stream("/Type /EmbeddedFile /Length 9", b"Test text"),
        ],
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = convert(&source);
    let decision = decided(&report, "embedded-files/embedded-file-is-itself-pdfa");
    assert!(
        matches!(
            decision,
            Decision::Unauthorised {
                rewrite: Rewrite::EmbeddedFileRemoved,
                ..
            }
        ),
        "{decision:?}"
    );
    assert!(output.is_none(), "{report:?}");
    let mut plan = plan_from("", TARGET);
    plan.authorised.authorise(Loss::EmbeddedFile);
    let (authorised, output) = convert_by(&plan, &source);
    let output = output.unwrap_or_else(|| panic!("no output: {authorised:?}"));
    let held = holds(&output, TARGET);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
}

/// ISO 19005-2 section 6.4.3 holds a signature field's widget to section 6.3.3 whether or not a
/// page lists it, and this conversion rewrites no annotation the pages do not reach: it refuses the
/// file by name.
#[test]
fn a_signature_widget_on_no_page_is_not_passed_without_an_appearance() {
    let source = Conforming {
        catalog: "/AcroForm << /Fields [6 0 R] >>".to_owned(),
        objects: vec![
            "<< /FT /Sig /T (s) /Type /Annot /Subtype /Widget /F 4 /Rect [0 0 100 50] >>"
                .to_owned(),
        ],
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = convert(&source);
    let decision = decided(
        &report,
        "signatures/signature-widgets-meet-the-annotation-rules",
    );
    assert!(matches!(decision, Decision::Refused(_)), "{decision:?}");
    assert!(output.is_none(), "{report:?}");
}
