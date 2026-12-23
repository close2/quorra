//! A recorded action of the catalog's `xmpMM:History` stating no action or no time is removed under
//! the shipped profiles at PDF/A-4, the loss `metadata-property` (ADRs 7471 and 8501).
//!
//! ISO 19005-4 section 6.7.5 requires every action the history records to state what was done and
//! when. Completing an entry would write down a provenance nobody has (`doc/questions/A48`), so the
//! entry goes, named in the report and in the conversion's own history entry; a complete entry
//! beside it stays. A profile that stops at the site keeps the refusal.

use super::*;

const ROW: &str = "metadata/provenance-recorded-action-fields-four";

/// A PDF/A-4 packet whose history records a complete action and then `incomplete`.
fn a_history(incomplete: &str) -> Vec<u8> {
    let packet = format!(
        "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
         <x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
         <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
         <rdf:Description rdf:about=\"\" xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\" \
         xmlns:xmpMM=\"http://ns.adobe.com/xap/1.0/mm/\" \
         xmlns:stEvt=\"http://ns.adobe.com/xap/1.0/sType/ResourceEvent#\">\n\
         <pdfaid:part>4</pdfaid:part>\n<pdfaid:rev>2020</pdfaid:rev>\n\
         <xmpMM:History><rdf:Seq>\
         <rdf:li rdf:parseType=\"Resource\"><stEvt:action>created</stEvt:action>\
         <stEvt:when>2016-04-05T13:19:21+01:00</stEvt:when></rdf:li>\
         <rdf:li rdf:parseType=\"Resource\">{incomplete}</rdf:li>\
         </rdf:Seq></xmpMM:History>\n\
         </rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>"
    );
    Conforming {
        metadata: Packet::Stated(packet),
        ..Conforming::default()
    }
    .build()
}

/// The two shapes veraPDF's `6-7-5-t01-pass-b` and `-c` hold: a time spelled `stEvt:When`, which
/// is no field of the `ResourceEvent` type, and no action at all.
const INCOMPLETE: [&str; 2] = [
    "<stEvt:action>saved</stEvt:action><stEvt:When>2016-04-06T10:00:00Z</stEvt:When>",
    "<stEvt:parameters>saved by hand</stEvt:parameters><stEvt:when>2016-04-06T10:00:00Z</stEvt:when>",
];

/// The plan a profile makes at PDF/A-4, its `discard` remedies taken as the authorisations they
/// stand for, as `quorra-transform archive --profile` takes them.
fn under(profile: &str) -> ArchivePlan {
    let target = Target::Four(Flavour::Plain);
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

/// The catalog's packet of a converted file, as text.
fn catalog_packet(output: &[u8]) -> String {
    let held = Document::open_with_limits(output.to_vec(), Limits::DEFAULT).expect("it opens");
    let catalog = held.catalog().expect("a catalog");
    let stream = held.get_key(&catalog, "Metadata");
    let bytes = held
        .decoded_stream_data(stream.as_stream().expect("a metadata stream"))
        .expect("it decodes");
    String::from_utf8(bytes.to_vec()).expect("UTF-8")
}

#[test]
fn the_incomplete_entry_is_removed_and_the_complete_one_stays() {
    for profile in ["as-shown", "at-least-a-scan"] {
        for incomplete in INCOMPLETE {
            let source = a_history(incomplete);
            assert!(
                holds(&source, Target::Four(Flavour::Plain))
                    .judgements
                    .iter()
                    .any(|judgement| judgement.id == ROW
                        && matches!(judgement.outcome, Outcome::Failed { .. })),
                "{profile}, {incomplete}: the source fails the row"
            );
            let (report, output) = convert_with_plan(&source, &under(profile));
            assert!(
                matches!(
                    decision(&report, ROW),
                    Decision::Authorised {
                        rewrite: Rewrite::HistoryEntryRemoved,
                        ..
                    }
                ),
                "{profile}, {incomplete}: {:?}\n{}",
                decision(&report, ROW),
                conversion(&report).render()
            );
            let output =
                output.unwrap_or_else(|| panic!("{profile}, {incomplete}: the document converts"));
            assert_eq!(
                holds(&output, Target::Four(Flavour::Plain)).verdict(),
                Verdict::Conforms,
                "{profile}, {incomplete}"
            );
            let packet = catalog_packet(&output);
            assert!(
                packet.contains("<stEvt:action>created</stEvt:action>"),
                "{profile}, {incomplete}: the complete entry stays: {packet}"
            );
            assert!(
                !packet.contains("<stEvt:When>")
                    && !packet.contains("<stEvt:action>saved</stEvt:action>")
                    && !packet.contains("<stEvt:parameters>saved by hand</stEvt:parameters>"),
                "{profile}, {incomplete}: the incomplete entry is gone: {packet}"
            );
            assert!(
                packet.contains("removed from xmpMM:History 1 entry"),
                "{profile}, {incomplete}: the removal is this conversion's recorded action: \
                 {packet}"
            );
            assert_eq!(
                conversion(&report).removed.len(),
                1,
                "{profile}, {incomplete}: the report names the entry"
            );
        }
    }
}

#[test]
fn a_profile_that_stops_at_the_site_keeps_the_refusal() {
    // `only-metadata-loss` answers this site `stop`, against its own sentence (its comment says
    // why), so the removal is prepared and never taken.
    let source = a_history(INCOMPLETE[0]);
    let (report, output) = convert_with_plan(&source, &under("only-metadata-loss"));
    assert!(
        !matches!(
            decision(&report, ROW),
            Decision::Authorised { .. } | Decision::Configured { .. } | Decision::Mechanical(_)
        ),
        "{:?}",
        decision(&report, ROW)
    );
    assert!(output.is_none(), "no file is written");
}
