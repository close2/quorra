//! A metadata value stated with qualifiers is the value it qualifies, so a packet stating one meets
//! ISO 19005-2 section 6.6.2.1's data model and converts with nothing replaced (ADR 8581).
//!
//! ISO 16684-1 section 6.4 attaches a qualifier without changing the form of the value, and its
//! section 7.8 serialises a value with qualifiers other than `xml:lang` as a description whose
//! `rdf:value` holds the value beside the qualifiers, so that `rdf:value` is no structure field
//! borrowing the RDF namespace. veraPDF's `6-6-2-3-1-t07-pass-j` and `-fail-j` state this shape.

use super::*;

const DATA_MODEL: &str = "metadata/xmp-packets-meet-the-xmp-data-model";
const KNOWN_SCHEMAS: &str = "metadata/properties-use-known-schemas";

/// A part 2 packet stating `xmp:Identifier` as `container` of two values, each qualified with an
/// `xmpidq:Scheme`, the shape of veraPDF's two witnesses.
fn identifiers(container: &str) -> Vec<u8> {
    let packet = format!(
        "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
         <x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
         <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
         <rdf:Description rdf:about=\"\" xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\" \
         xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" \
         xmlns:xmpidq=\"http://ns.adobe.com/xmp/Identifier/qual/1.0/\">\n\
         <pdfaid:part>2</pdfaid:part>\n<pdfaid:conformance>B</pdfaid:conformance>\n\
         <xmp:Identifier><rdf:{container}>\
         <rdf:li><rdf:Description><rdf:value>First value</rdf:value>\
         <xmpidq:Scheme>First name</xmpidq:Scheme></rdf:Description></rdf:li>\
         <rdf:li rdf:parseType=\"Resource\"><rdf:value>Second value</rdf:value>\
         <xmpidq:Scheme>Second name</xmpidq:Scheme></rdf:li>\
         </rdf:{container}></xmp:Identifier>\n\
         </rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>"
    );
    Conforming {
        metadata: Packet::Stated(packet),
        ..Conforming::part_two()
    }
    .build()
}

/// Whether a file fails one row at PDF/A-2b.
fn fails(file: &[u8], row: &str) -> bool {
    holds(file, Target::Two(Level::B))
        .judgements
        .iter()
        .any(|judgement| judgement.id == row && matches!(judgement.outcome, Outcome::Failed { .. }))
}

/// The plan a shipped profile makes at PDF/A-2b, as `quorra-transform archive --profile` makes it.
fn under(profile: &str) -> ArchivePlan {
    let target = Target::Two(Level::B);
    let text = pdf_archive_convert::profiles::named(profile)
        .expect("a shipped profile")
        .text;
    let config = pdf_archive_convert::Configuration::read(text, target).expect("the profile reads");
    ArchivePlan {
        authorised: config.everywhere(),
        stopped: config.stopped(target),
        ..plan_from(text, target)
    }
}

#[test]
fn an_unordered_array_of_qualified_identifiers_meets_the_data_model_and_the_schema() {
    // `xmp:Identifier` is an unordered array of text in the September 2005 XMP Specification's
    // basic schema, which ISO 19005-2 section 6.6.2.3.1 admits; qualifying each text changes
    // nothing about its form (ISO 16684-1 section 6.4). veraPDF names the same shape a pass.
    let source = identifiers("Bag");
    assert!(!fails(&source, DATA_MODEL));
    assert!(!fails(&source, KNOWN_SCHEMAS));
    assert_eq!(
        holds(&source, Target::Two(Level::B)).verdict(),
        Verdict::Conforms
    );
    for_verapdf("qualified-identifiers-bag.pdf", &source);
}

#[test]
fn an_ordered_array_of_them_fails_the_schema_alone_and_converts_by_removing_the_property() {
    // The same values in an `rdf:Seq`: the schema's unordered array is not what the packet states,
    // which section 6.6.2.3.1 refuses, and nothing breaks the data model.
    let source = identifiers("Seq");
    assert!(!fails(&source, DATA_MODEL));
    assert!(fails(&source, KNOWN_SCHEMAS));
    for profile in ["as-shown", "at-least-a-scan"] {
        let (report, output) = convert_with_plan(&source, &under(profile));
        let output = output.unwrap_or_else(|| {
            panic!(
                "{profile}: the document converts\n{}",
                conversion(&report).render()
            )
        });
        assert_eq!(
            holds(&output, Target::Two(Level::B)).verdict(),
            Verdict::Conforms,
            "{profile}"
        );
        for_verapdf(&format!("qualified-identifiers-seq-{profile}.pdf"), &output);
        let removed = &conversion(&report).removed;
        assert_eq!(removed.len(), 1, "{profile}: {removed:?}");
    }
}
