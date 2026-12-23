//! A document packet nothing can be written into, where the conversion has an entry for its
//! `xmpMM:History`: the entry goes into a fresh packet, and the producer's is kept or lost as the
//! packet row's own remedy says (ISO 19005-4 section 6.7.5, ADR 9854).

use super::*;

const TARGET: Target = Target::Four(Flavour::Plain);

/// A page drawing nothing of a form that states `/OPI`, whose removal is a condition of the entry
/// naming it, over a packet whose `xmpMM:History` is written `history`.
fn a_form_stating_opi(history: &str) -> Vec<u8> {
    Conforming {
        metadata: Packet::Stated(packet(history)),
        resources: "/XObject << /F0 6 0 R >>".to_owned(),
        binary_objects: vec![stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 40 40] /OPI << /2.0 << /Type /OPI \
             /Version 2.0 /F (high.tif) >> >>",
            b"0 0 m 40 40 l S",
        )],
        contents: Some((String::new(), b"/F0 Do".to_vec())),
        ..Conforming::default()
    }
    .build()
}

/// A packet identifying [`TARGET`] and stating a producer, whose `xmpMM:History` is `history`.
fn packet(history: &str) -> String {
    format!(
        "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
         <x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
         <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
         <rdf:Description rdf:about=\"\" xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\" \
         xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\" \
         xmlns:xmpMM=\"http://ns.adobe.com/xap/1.0/mm/\">\n\
         <pdfaid:part>4</pdfaid:part>\n<pdfaid:rev>2020</pdfaid:rev>\n\
         <pdf:Producer>The first press</pdf:Producer>\n{history}\n\
         </rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>"
    )
}

/// A page whose Square prints and stays off the screen (`/F` 36), over the same packet.
fn a_square_kept_off_the_screen(history: &str) -> Vec<u8> {
    Conforming {
        metadata: Packet::Stated(packet(history)),
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Square /Rect [20 30 60 70] /F 36 /AP << /N 7 0 R >> >>"
                .to_owned(),
        ],
        binary_objects: vec![stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 40 40]",
            b"0 0 m 40 40 l S",
        )],
        ..Conforming::default()
    }
    .build()
}

fn under(profile: &str) -> ArchivePlan {
    let text = pdf_archive_convert::profiles::named(profile)
        .expect("a shipped profile")
        .text;
    let config = pdf_archive_convert::Configuration::read(text, TARGET).expect("the profile reads");
    ArchivePlan {
        authorised: config.everywhere(),
        stopped: config.stopped(TARGET),
        ..plan_from(text, TARGET)
    }
}

/// A history that is not a sequence has no end an entry could be added at (ISO 16684-1 gives an
/// ordered array the `rdf:Seq` spelling); what it says is the producer's, so it is kept on a page
/// beside the packet's other property.
#[test]
fn an_entry_with_no_place_goes_into_a_fresh_packet_and_the_old_one_onto_a_page() {
    let source = a_form_stating_opi("<xmpMM:History>made by hand</xmpMM:History>");
    for profile in ["as-shown", "at-least-a-scan"] {
        let (report, output) = convert_with_plan(&source, &under(profile));
        let text = conversion(&report).render();
        let output = output.unwrap_or_else(|| panic!("{profile}: {text}"));
        let held = holds(&output, TARGET);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        let packet = String::from_utf8(document_packet(&output)).expect("UTF-8");
        assert!(
            packet.contains("postscript-for-print"),
            "{profile}: {packet}"
        );
        assert!(
            !packet.contains("<pdf:Producer>The first press"),
            "{profile}: the fresh packet states what this conversion wrote: {packet}"
        );
        let replaced = &conversion(&report).replaced_packets;
        assert_eq!(replaced.len(), 1, "{profile}: {text}");
        assert!(replaced[0].catalogs, "{profile}");
        assert!(
            replaced[0].because.contains("Producer") && replaced[0].because.contains("History"),
            "{profile}: what is not carried is named: {}",
            replaced[0].because
        );
        let read = Document::open_with_limits(output, Limits::DEFAULT).expect("the output");
        assert!(
            pdf_model::Pages::new(&read).len() > 1,
            "{profile}: the producer's packet is on pages of its own"
        );
    }
}

/// A profile that takes no metadata loss refuses, naming the loss and not the entry's want of a
/// place.
#[test]
fn a_profile_that_refuses_the_metadata_loss_refuses_by_that_loss() {
    let source = a_form_stating_opi("<xmpMM:History>made by hand</xmpMM:History>");
    let shown = ArchivePlan {
        authorised: Authorisations {
            metadata_packet: false,
            ..under("as-shown").authorised
        },
        preservations: under("as-shown")
            .preservations
            .into_iter()
            .filter(|kept| kept.site != "metadata/xmp-packets-well-formed")
            .collect(),
        ..under("as-shown")
    };
    let (report, output) = convert_with_plan(&source, &shown);
    assert!(output.is_none());
    assert!(
        matches!(
            decision(&report, "metadata/xmp-packets-well-formed"),
            Decision::Unauthorised { losses, .. } if losses == Losses::one(Loss::MetadataPacket)
        ),
        "{}",
        conversion(&report).render()
    );
}

/// A self-closing sequence, and a self-closing history, record nothing and have no inside: going
/// without one loses nothing, so the producer's packet stays and takes the entry.
#[test]
fn an_empty_history_gives_way_to_the_entry_and_the_packet_stays() {
    for history in [
        "<xmpMM:History><rdf:Seq/></xmpMM:History>",
        "<xmpMM:History/>",
    ] {
        let source = a_square_kept_off_the_screen(history);
        let (report, output) = convert_with_plan(&source, &under("as-shown"));
        let text = conversion(&report).render();
        let output = output.unwrap_or_else(|| panic!("{history}: {text}"));
        assert_eq!(holds(&output, TARGET).verdict(), Verdict::Conforms);
        let packet = String::from_utf8(document_packet(&output)).expect("UTF-8");
        assert!(packet.contains("hidden-on-screen"), "{history}: {packet}");
        assert!(packet.contains("The first press"), "{history}: {packet}");
        assert!(
            conversion(&report).replaced_packets.is_empty(),
            "{history}: {text}"
        );
    }
}
