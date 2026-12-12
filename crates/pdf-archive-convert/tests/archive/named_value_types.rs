//! A structure-valued property no schema describes, given a value type this converter names
//! (`doc/questions/A2332` item 2, `doc/adr/7030`).
//!
//! ISO 19005-2 section 6.6.2.3.3 has an extension schema container describe a custom value type by
//! name, namespace, prefix and fields (Tables 5 and 6). The packet states the fields and no name;
//! the converter names the type after the property, and where a structure's fields are all a value
//! type the 2005 XMP edition predefines, the structure is of that type.

use super::*;

/// A PDF/A-2b packet that also states `sw:Swatches`, in a schema nothing describes: a sequence of
/// structures whose own fields are in a second namespace, one of which holds colorants stated in
/// the XMP Specification's `xmpG` namespace with `Colorant`'s fields.
const PACKET: &str = "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
     <x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
     <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
     <rdf:Description rdf:about=\"\" xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\" \
     xmlns:sw=\"http://example.com/ns/swatches/\" xmlns:swf=\"http://example.com/ns/swatch/\" \
     xmlns:xmpG=\"http://ns.adobe.com/xap/1.0/g/\">\n\
     <pdfaid:part>2</pdfaid:part>\n<pdfaid:conformance>B</pdfaid:conformance>\n\
     <sw:Swatches><rdf:Seq><rdf:li rdf:parseType=\"Resource\">\
     <swf:groupName>Default</swf:groupName>\
     <swf:Colorants><rdf:Seq><rdf:li rdf:parseType=\"Resource\">\
     <xmpG:swatchName>White</xmpG:swatchName><xmpG:mode>RGB</xmpG:mode>\
     </rdf:li></rdf:Seq></swf:Colorants>\
     </rdf:li></rdf:Seq></sw:Swatches>\n\
     </rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>";

#[test]
fn a_structure_no_schema_describes_is_described_under_a_name_the_converter_states() {
    let source = Conforming {
        metadata: Packet::Stated(PACKET.to_owned()),
        ..Conforming::part_two()
    }
    .build();
    let target = Target::Two(Level::B);
    let (report, output) = convert(&source, target, Authorisations::default());
    let output = output.expect("the structure is described and the file written");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);

    let json = report.to_json().render();
    for expected in ["\"SwatchesItem\"", "\"named_by\"", "\"Seq Colorant\""] {
        assert!(json.contains(expected), "{expected} in {json}");
    }
    assert!(
        !json.contains("ColorantsItem"),
        "the edition's Colorant is not renamed: {json}"
    );

    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("the output opens");
    let packet = the_packet_of(&held);
    for expected in [
        "<pdfaProperty:valueType>Seq SwatchesItem</pdfaProperty:valueType>",
        "<pdfaType:type>SwatchesItem</pdfaType:type>",
        "<pdfaType:namespaceURI>http://example.com/ns/swatch/</pdfaType:namespaceURI>",
        "named by this conversion",
    ] {
        assert!(packet.contains(expected), "{expected} in {packet}");
    }
}
