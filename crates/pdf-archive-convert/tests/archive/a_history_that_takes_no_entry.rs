//! A packet that takes no `xmpMM:History` entry does not cost its document the conversion.
//!
//! Where the history says nothing, it gives way to one holding the entry (`doc/adr/9854`). Where it
//! says something in a form no entry can be added to, the producer's packet stays, the rewrite is
//! made, and the report says which rewrites the file's own history does not name (`doc/adr/9818`).
//!
//! Each packet states the identification its target asks for, so that nothing but the entry asks for
//! the packet to change.

use super::*;
use pdf_archive_convert::ArchivePlan;

/// Three statements of a history that records nothing. A part 2 document states the first alone: the
/// others are a value the property's schema does not give it (ISO 19005-2 section 6.6.2.3.1) and one
/// property stated twice (section 6.6.2.1), each a requirement of its own.
const EMPTY: [&str; 3] = [
    "<xmpMM:History><rdf:Seq/></xmpMM:History>",
    "<xmpMM:History/>",
    "<xmpMM:History><rdf:Seq></rdf:Seq></xmpMM:History>\
     <xmpMM:History><rdf:Seq></rdf:Seq></xmpMM:History>",
];

/// Two that record something and are no one sequence, which part 4 alone lets a packet state.
const NO_SEQUENCE: [&str; 2] = [
    "<xmpMM:History>made by hand</xmpMM:History>",
    "<xmpMM:History><rdf:Seq><rdf:li xmlns:stEvt=\"http://ns.adobe.com/xap/1.0/sType/ResourceEvent#\" \
     rdf:parseType=\"Resource\"><stEvt:action>made</stEvt:action>\
     <stEvt:when>2016-04-05T13:19:21+01:00</stEvt:when></rdf:li></rdf:Seq></xmpMM:History>\
     <xmpMM:History><rdf:Seq></rdf:Seq></xmpMM:History>",
];

/// A packet identifying `target` and stating `history`.
fn packet(target: Target, history: &str) -> Packet {
    let identified = match target {
        Target::Two(Level::A) => {
            "<pdfaid:part>2</pdfaid:part>\n<pdfaid:conformance>A</pdfaid:conformance>"
        }
        Target::Two(_) => {
            "<pdfaid:part>2</pdfaid:part>\n<pdfaid:conformance>B</pdfaid:conformance>"
        }
        Target::Four(Flavour::F) => {
            "<pdfaid:part>4</pdfaid:part>\n<pdfaid:rev>2020</pdfaid:rev>\n\
             <pdfaid:conformance>F</pdfaid:conformance>"
        }
        Target::Four(_) => "<pdfaid:part>4</pdfaid:part>\n<pdfaid:rev>2020</pdfaid:rev>",
    };
    Packet::Stated(format!(
        "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
         <x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
         <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
         <rdf:Description rdf:about=\"\" xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\" \
         xmlns:xmpMM=\"http://ns.adobe.com/xap/1.0/mm/\">\n{identified}\n{history}\n\
         </rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>"
    ))
}

/// `source` converts under `plan` with each of [`EMPTY`], its history naming `said`, and with each of
/// [`NO_SEQUENCE`], the report naming `rewrite` as one the file's history does not.
fn assert_made_and_said(
    source: impl Fn(Packet) -> Vec<u8>,
    plan: &ArchivePlan,
    (rewrite, said): (Rewrite, &str),
) {
    let (empty, stated) = match plan.target {
        Target::Two(_) => (&EMPTY[..1], &NO_SEQUENCE[..0]),
        Target::Four(_) => (&EMPTY[..], &NO_SEQUENCE[..]),
    };
    let converted = |history: &str| {
        let (report, output) = convert_with_plan(&source(packet(plan.target, history)), plan);
        let text = conversion(&report).render();
        let output = output.unwrap_or_else(|| panic!("{history}: {text}"));
        let held = holds(&output, plan.target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        let replaced = &conversion(&report).replaced_packets;
        assert!(replaced.is_empty(), "the producer's packet stays: {text}");
        let packet = String::from_utf8(document_packet(&output)).expect("UTF-8");
        (
            conversion(&report).absent_from_the_history.clone(),
            text,
            packet,
        )
    };
    for history in empty {
        let (absent, text, packet) = converted(history);
        assert_eq!(absent, BTreeSet::new(), "{history}: {text}");
        assert!(packet.contains(said), "{history}: {packet}");
    }
    for history in stated {
        let (absent, text, packet) = converted(history);
        assert_eq!(absent, BTreeSet::from([rewrite]), "{history}: {text}");
        assert!(
            text.contains("its own history does not name 1 rewrite(s)"),
            "{text}"
        );
        assert!(packet.contains("made"), "{history}: {packet}");
    }
}

/// `target` with `authorised` and no configured row.
fn plan(target: Target, authorised: Authorisations) -> ArchivePlan {
    ArchivePlan {
        authorised,
        ..plan_from("", target)
    }
}

#[test]
fn a_producers_language_tag_is_written() {
    assert_made_and_said(
        |metadata| {
            Conforming {
                catalog: "/MarkInfo << /Marked true >> /StructTreeRoot 6 0 R /Lang (EN-GB\\000)"
                    .to_owned(),
                objects: vec!["<< /Type /StructTreeRoot >>".to_owned()],
                metadata,
                ..Conforming::part_two()
            }
            .build()
        },
        &plan(Target::Two(Level::A), Authorisations::default()),
        (Rewrite::CatalogLanguageRestated, "6.7.4"),
    );
}

#[test]
fn a_damaged_program_no_page_shows_is_removed() {
    assert_made_and_said(
        |metadata| an_unshown_damaged_program::a_page_with(b"BT /F1 48 Tf ET", "", "", metadata),
        &plan(
            Target::Two(Level::B),
            Authorisations {
                unshown_damaged_program: true,
                ..Authorisations::default()
            },
        ),
        (Rewrite::UnshownProgramRemoved, "unshown-damaged-program"),
    );
}

#[test]
fn a_destination_profile_is_moved_to_the_default_colour_space() {
    assert_made_and_said(
        |metadata| {
            a_destination_profile_drawn_through::an_intent_over(
                &a_destination_profile_drawn_through::exchanged(*b"scnr"),
                metadata,
            )
        },
        &plan(Target::Two(Level::B), Authorisations::default()),
        (Rewrite::DestinationProfileReplaced, "destination"),
    );
}

/// The function the removal takes is in the archive as a file, so the history is not its one trace.
#[test]
fn a_transfer_function_kept_as_a_file_is_removed() {
    let target = Target::Four(Flavour::F);
    let row = "[site.\"graphics/no-transfer-function-in-a-graphics-state\"]\nremedy = \
               \"preserve\"\nkeep = \"attach\"\nevidence = \"always\"\n";
    assert_made_and_said(
        |metadata| a_transfer_function_drawn_both_ways::three_pages_with("TR", metadata),
        &plan_from(row, target),
        (Rewrite::TransferFunctionRemoved, "transfer"),
    );
}

/// An annotation drawn at rest whose `ToggleNoView` is written clear stays where it was drawn.
#[test]
fn an_annotation_hidden_on_hover_alone_stays() {
    let target = Target::Four(Flavour::Plain);
    let shape = "[site.\"annotations/printable-and-visible\".shape.\"hidden-on-hover\"]\n\
                 remedy = \"preserve\"\n";
    let rows =
        format!("[site.\"annotations/printable-and-visible\"]\nremedy = \"discard\"\n{shape}");
    let config = pdf_archive_convert::Configuration::read(&rows, target).expect("it reads");
    assert_made_and_said(
        |metadata| {
            Conforming {
                page: "/Annots [6 0 R]".to_owned(),
                objects: vec![
                    "<< /Type /Annot /Subtype /Square /Rect [20 30 60 70] /F 260 /AP << /N 7 0 R \
                     >> >>"
                        .to_owned(),
                ],
                binary_objects: vec![stream(
                    "/Type /XObject /Subtype /Form /BBox [0 0 40 40]",
                    b"0 0 m 40 40 l S",
                )],
                metadata,
                ..Conforming::default()
            }
            .build()
        },
        &ArchivePlan {
            authorised: config.everywhere(),
            stopped: config.stopped(target),
            ..plan_from(&rows, target)
        },
        (Rewrite::AnnotationFlagsByShape, "hidden-on-hover"),
    );
}
