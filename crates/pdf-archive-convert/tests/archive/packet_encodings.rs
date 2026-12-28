//! A producer's XMP packet serialised in UTF-16 or UTF-32, restated in UTF-8 and then edited.
//!
//! ISO 16684-1 section 7.1 names UTF-8, UTF-16 and UTF-32 as the encodings a packet is serialised
//! in, so a packet in any of them holds one text, and ISO 32000-2 §14.3.2 — as Errata Collection
//! 3's Issue #296 corrects it — asks a PDF's producer to encode all XMP metadata as UTF-8
//! (paraphrased; `doc/adr/1004` has the erratum's words). A conversion is the producer of the file
//! it writes, and the editors in `pdf_model::xmp` take UTF-8 only.

use super::*;

/// The producer's own property, with a character from each of UTF-16's two widths and one from
/// beyond the basic multilingual plane, which UTF-16 spells as a surrogate pair.
const PRODUCER: &str = "Somebody's exporter \u{e9}\u{4e2d}\u{1f600}";

/// A packet claiming PDF/A-1b, as text, with [`PRODUCER`] beside the claim.
fn a_part_one_claim() -> String {
    format!(
        "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
         <x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
         <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
         <rdf:Description rdf:about=\"\" xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\" \
         xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\">\n\
         <pdf:Producer>{PRODUCER}</pdf:Producer>\n\
         <pdfaid:part>1</pdfaid:part>\n\
         <pdfaid:conformance>B</pdfaid:conformance>\n\
         </rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>"
    )
}

/// The four serialisations besides UTF-8, each behind the byte-order mark that names it.
#[derive(Debug, Clone, Copy)]
enum Serialisation {
    LittleEndianUtf16,
    BigEndianUtf16,
    LittleEndianUtf32,
    BigEndianUtf32,
}

impl Serialisation {
    const ALL: [Self; 4] = [
        Self::LittleEndianUtf16,
        Self::BigEndianUtf16,
        Self::LittleEndianUtf32,
        Self::BigEndianUtf32,
    ];

    /// `text` in this serialisation, its mark first.
    fn of(self, text: &str) -> Vec<u8> {
        match self {
            Self::LittleEndianUtf16 => [0xFF, 0xFE]
                .into_iter()
                .chain(text.encode_utf16().flat_map(u16::to_le_bytes))
                .collect(),
            Self::BigEndianUtf16 => [0xFE, 0xFF]
                .into_iter()
                .chain(text.encode_utf16().flat_map(u16::to_be_bytes))
                .collect(),
            Self::LittleEndianUtf32 => [0xFF, 0xFE, 0x00, 0x00]
                .into_iter()
                .chain(text.chars().flat_map(|c| u32::from(c).to_le_bytes()))
                .collect(),
            Self::BigEndianUtf32 => [0x00, 0x00, 0xFE, 0xFF]
                .into_iter()
                .chain(text.chars().flat_map(|c| u32::from(c).to_be_bytes()))
                .collect(),
        }
    }
}

/// A part 2 fixture whose catalog names [`a_part_one_claim`] serialised as `serialisation`.
///
/// The builder's own packet is text, so the catalog names a stream of these bytes instead: object
/// 6, the first after the builder's five when the fixture states no other objects.
fn a_part_one_claim_serialised_as(serialisation: Serialisation) -> Vec<u8> {
    let packet = serialisation.of(&a_part_one_claim());
    Conforming {
        metadata: Packet::Unnamed,
        catalog: "/Metadata 6 0 R".to_owned(),
        binary_objects: vec![stream(
            &format!("/Type /Metadata /Subtype /XML /Length {}", packet.len()),
            &packet,
        )],
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn a_packet_in_utf_16_or_utf_32_is_restated_in_utf_8_and_its_claim_edited() {
    let target = Target::Two(Level::B);
    let row = "metadata/identification-part-number";
    for serialisation in Serialisation::ALL {
        let source = a_part_one_claim_serialised_as(serialisation);
        assert!(
            holds(&source, target)
                .failures()
                .any(|failed| failed.id == row),
            "{serialisation:?}: the validator reads the part 1 claim through the mark"
        );

        let (report, output) = to_part_two(&source);
        assert_eq!(
            decision(&report, row),
            Decision::Mechanical(Rewrite::IdentificationSchema),
            "{serialisation:?}"
        );
        let output = output.expect("the document converts");
        let held = holds(&output, target);
        assert_eq!(
            held.verdict(),
            Verdict::Conforms,
            "{serialisation:?}: {}",
            held.render()
        );

        let packet = document_packet(&output);
        let text = std::str::from_utf8(&packet).expect("the written packet is UTF-8");
        assert!(
            text.starts_with("<?xpacket begin=\"\u{feff}\""),
            "{serialisation:?}: the stream's own mark is gone and the header's begin attribute \
             carries U+FEFF in UTF-8, the signal ISO 16684-1 section 7.1 reads: {text}"
        );
        let read = pdf_model::xmp::Xmp::parse(&packet).expect("the written packet parses");
        assert_eq!(
            read.text("http://ns.adobe.com/pdf/1.3/", "Producer"),
            Some(PRODUCER),
            "{serialisation:?}: every character of the producer's property crosses"
        );
        assert_eq!(
            read.text("http://www.aiim.org/pdfa/ns/id/", "part"),
            Some("2")
        );
    }
}

/// A part 4 fixture whose catalog names the part 4 claim [`identification`] writes, serialised as
/// `serialisation`: a file that is PDF/A-4 in everything but its packet's encoding.
fn a_part_four_claim_serialised_as(serialisation: Serialisation) -> Vec<u8> {
    a_part_four_file_whose_packet_is(
        &serialisation.of(&identification(Target::Four(Flavour::Plain))),
    )
}

/// The part 4 fixture with `packet` as the bytes of the stream its catalog names, object 6.
fn a_part_four_file_whose_packet_is(packet: &[u8]) -> Vec<u8> {
    Conforming {
        metadata: Packet::Unnamed,
        catalog: "/Metadata 6 0 R".to_owned(),
        binary_objects: vec![stream(
            &format!("/Type /Metadata /Subtype /XML /Length {}", packet.len()),
            packet,
        )],
        ..Conforming::default()
    }
    .build()
}

#[test]
fn a_part_four_packet_in_utf_16_or_utf_32_is_restated_in_utf_8_though_nothing_else_edits_it() {
    // ISO 19005-4 section 6.7.2.1 holds every metadata stream to ISO 32000-2 §14.3.2, which Issue
    // #296 corrects to ask for UTF-8 (ADR 3581). The packet already claims part 4, so no row
    // edits it for its properties, and the restatement is the whole of what is written.
    let target = Target::Four(Flavour::Plain);
    let row = "metadata/xmp-packets-encoded-as-utf-8";
    for serialisation in Serialisation::ALL {
        let source = a_part_four_claim_serialised_as(serialisation);
        let failed: Vec<&str> = holds(&source, target)
            .failures()
            .map(|failed| failed.id)
            .collect();
        assert_eq!(
            failed,
            [row],
            "{serialisation:?}: the encoding is the one fault"
        );

        let (report, output) = to_part_four(&source);
        assert_eq!(
            decision(&report, row),
            Decision::Mechanical(Rewrite::PacketRestatedInUtf8),
            "{serialisation:?}"
        );
        let output = output.expect("the document converts");
        let held = holds(&output, target);
        assert_eq!(
            held.verdict(),
            Verdict::Conforms,
            "{serialisation:?}: {}",
            held.render()
        );
        let packet = document_packet(&output);
        assert_eq!(
            std::str::from_utf8(&packet),
            Ok(identification(target).as_str()),
            "{serialisation:?}: the same text in UTF-8, every character of it and nothing else"
        );
    }
}

#[test]
fn a_packet_whose_xml_declaration_names_its_encoding_is_restated_naming_utf_8() {
    // XML 1.0 section 4.3.3 has an encoding declaration name the encoding a document is in, so
    // the restatement respells the name with the bytes and the declaration stays true of them.
    // The declaration is no part of the XMP data model, and every character of the packet's text
    // is kept (ADR 6407).
    let target = Target::Four(Flavour::Plain);
    let row = "metadata/xmp-packets-encoded-as-utf-8";
    for serialisation in Serialisation::ALL {
        let family = match serialisation {
            Serialisation::LittleEndianUtf16 | Serialisation::BigEndianUtf16 => "utf-16",
            Serialisation::LittleEndianUtf32 | Serialisation::BigEndianUtf32 => "UTF-32",
        };
        let claim = identification(target);
        let text = format!("<?xml version=\"1.0\" encoding='{family}' ?>{claim}");
        let source = a_part_four_file_whose_packet_is(&serialisation.of(&text));
        let (report, output) = to_part_four(&source);
        assert_eq!(
            decision(&report, row),
            Decision::Mechanical(Rewrite::PacketRestatedInUtf8),
            "{serialisation:?}"
        );
        let output = output.expect("the document converts");
        let held = holds(&output, target);
        assert_eq!(
            held.verdict(),
            Verdict::Conforms,
            "{serialisation:?}: {}",
            held.render()
        );
        let packet = document_packet(&output);
        assert_eq!(
            std::str::from_utf8(&packet),
            Ok(format!("<?xml version=\"1.0\" encoding='UTF-8' ?>{claim}").as_str()),
            "{serialisation:?}: the same text in UTF-8, its declaration naming UTF-8"
        );
    }
}

#[test]
fn a_packet_whose_xml_declaration_names_another_encoding_than_its_mark_is_refused() {
    // A UTF-16 mark leads bytes whose declaration names ISO-8859-1: XML 1.0 section 4.3.3 makes
    // that a fatal error in the source already, so respelling the name would repair the packet
    // rather than restate it (ADR 6407).
    let row = "metadata/xmp-packets-encoded-as-utf-8";
    let text = format!(
        "<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>{}",
        identification(Target::Four(Flavour::Plain))
    );
    let source = a_part_four_file_whose_packet_is(&Serialisation::BigEndianUtf16.of(&text));
    let (report, output) = to_part_four(&source);
    assert!(output.is_none(), "nothing answered the site");
    let Decision::Refused(Because::NotBuiltYet(sentence)) = decision(&report, row) else {
        panic!("{:?}", decision(&report, row));
    };
    assert!(sentence.contains("XML declaration"), "{sentence}");
}

#[test]
fn a_cmap_stating_two_write_modes_is_refused_naming_the_operators_answer() {
    let row = "fonts/embedded-cmap-states-its-own-write-mode";
    let (report, output) = to_part_two(&a_cmap_whose_two_write_modes_disagree());
    assert!(output.is_none(), "nothing answered the site");
    let Decision::Refused(Because::NotBuiltYet(sentence)) = decision(&report, row) else {
        panic!("{:?}", decision(&report, row));
    };
    assert!(
        sentence.contains("write-mode = \"program\" or \"stream\""),
        "the refusal names the answer a configuration gives: {sentence}"
    );
    assert!(!sentence.contains("no interface"), "{sentence}");
}
