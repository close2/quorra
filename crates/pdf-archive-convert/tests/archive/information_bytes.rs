//! A document information string some of whose bytes its encoding defines no character for (ISO
//! 32000-2 §7.9.2.2, Table D.2; ADR 9857).
//!
//! `PDFDocEncoding` defines no character for the bytes 0 and 1. A zero byte at the end is a
//! program's own terminator and is left off under every profile (`doc/questions/A2691`); any other
//! such byte is written on the appended page where the profile states what it removes, and counted
//! where the profile allows it to go. So is the U+0000 a string under a Unicode prefix ends in,
//! which is a character, and one XML 1.0 lets no packet hold.
use super::{
    ArchivePlan, Decision, Target, Verdict, a_document_stating_information, conversion,
    convert_with_plan, decision, document_packet, holds, plan_from,
};
use pdf_archive_convert::CARRIED_INFORMATION_NAMESPACE;
use pdf_syntax::{Document, Limits};

const TARGET: Target = Target::Four(pdf_archive::Flavour::Plain);
const NEEDS_PIECE_INFO: &str = "file-structure/document-information-dictionary-needs-piece-info";

const STATE_EVERY_LOSS: &str = include_str!("../../../../doc/profiles/state-every-loss.toml");
const NO_DATA_LOSS: &str = include_str!("../../../../doc/profiles/no-data-loss.toml");
const AS_SHOWN: &str = include_str!("../../../../doc/profiles/as-shown.toml");
const AT_LEAST_A_SCAN: &str = include_str!("../../../../doc/profiles/at-least-a-scan.toml");
const ONLY_METADATA_LOSS: &str = include_str!("../../../../doc/profiles/only-metadata-loss.toml");
const KEEP_EVERYTHING: &str = include_str!("../../../../doc/profiles/keep-everything.toml");
const DERIVE_ATTACHMENTS: &str = include_str!("../../../../doc/profiles/derive-attachments.toml");
const FACTUR_X: &str = include_str!("../../../../doc/profiles/factur-x.toml");
const REFUSE_ANY_LOSS: &str = include_str!("../../../../doc/profiles/refuse-any-loss.toml");

fn planned(profile: &str) -> ArchivePlan {
    let config =
        pdf_archive_convert::Configuration::read(profile, TARGET).expect("the profile reads");
    ArchivePlan {
        authorised: config.everywhere(),
        stopped: config.stopped(TARGET),
        ..plan_from(profile, TARGET)
    }
}

/// The packet's `dc:title`.
fn title(output: &[u8]) -> Option<String> {
    let xmp = pdf_model::xmp::Xmp::parse(&document_packet(output)).expect("the packet parses");
    xmp.text(pdf_model::xmp::DC, "title").map(str::to_owned)
}

#[test]
fn a_zero_byte_at_the_end_is_left_off_and_counted_under_every_profile() {
    for (name, profile) in [
        ("refuse-any-loss", REFUSE_ANY_LOSS),
        ("state-every-loss", STATE_EVERY_LOSS),
        ("no-data-loss", NO_DATA_LOSS),
        ("as-shown", AS_SHOWN),
        ("at-least-a-scan", AT_LEAST_A_SCAN),
        ("only-metadata-loss", ONLY_METADATA_LOSS),
        ("keep-everything", KEEP_EVERYTHING),
        ("derive-attachments", DERIVE_ATTACHMENTS),
        ("factur-x", FACTUR_X),
    ] {
        let source = a_document_stating_information("/Title (Report\\000)");
        let (report, output) = convert_with_plan(&source, &planned(profile));
        let output = output.unwrap_or_else(|| panic!("{name}: {report:#?}"));
        assert_eq!(
            holds(&output, TARGET).verdict(),
            Verdict::Conforms,
            "{name}"
        );
        assert_eq!(title(&output).as_deref(), Some("Report"), "{name}");
        let moved = &conversion(&report).moved_information;
        let left_off = moved
            .iter()
            .find(|entry| entry.key == "Title")
            .and_then(|entry| entry.left_off.as_ref())
            .unwrap_or_else(|| panic!("{name}: the report counts them: {moved:?}"));
        assert_eq!(left_off.zeros, 1, "{name}");
        assert_eq!(left_off.undefined, [], "{name}");
        assert!(
            moved.iter().all(|entry| entry.removed.is_none()),
            "{name}: no loss is stated for bytes that hold no character"
        );
        let said = "Title: 1 zero byte(s) at its end were left off";
        let text = conversion(&report).render();
        assert!(
            text.contains(&format!("left off: {said}")),
            "{name}: {text}"
        );
        let packet = String::from_utf8_lossy(&document_packet(&output)).into_owned();
        let history = packet.split_once("History").expect("a history").1;
        assert!(history.contains(said), "{name}: {packet}");
    }
}

#[test]
fn a_date_and_a_carried_key_end_in_a_zero_byte_as_a_title_does() {
    let source = a_document_stating_information(
        "/CreationDate (D:20140314124211+01'00'\\000) /Batch (4417\\000\\000)",
    );
    let (report, output) = convert_with_plan(&source, &planned(STATE_EVERY_LOSS));
    let output = output.unwrap_or_else(|| panic!("it converts: {report:#?}"));
    let xmp = pdf_model::xmp::Xmp::parse(&document_packet(&output)).expect("the packet parses");
    assert_eq!(
        xmp.text(pdf_model::xmp::XMP, "CreateDate"),
        Some("2014-03-14T12:42:11+01:00")
    );
    assert_eq!(
        xmp.text(CARRIED_INFORMATION_NAMESPACE, "Batch"),
        Some("4417")
    );
}

/// The answer is about the end of the string: a zero byte inside it is any other undefined byte.
#[test]
fn refuse_any_loss_leaves_off_no_byte_but_the_zeros_at_the_end() {
    for entry in [
        "/Title (Re\\000port)",
        "/Title (Re\\001port\\000)",
        "/Title <FEFF005200650070006F007200740000>",
    ] {
        let source = a_document_stating_information(entry);
        let (report, output) = convert_with_plan(&source, &planned(REFUSE_ANY_LOSS));
        assert!(output.is_none(), "{entry}: nothing is written");
        assert!(
            matches!(decision(&report, NEEDS_PIECE_INFO), Decision::Refused(_)),
            "{entry}: {:?}",
            decision(&report, NEEDS_PIECE_INFO)
        );
    }
}

/// A date no reader can read and a title that is a number have no form in the packet. They leave
/// with the dictionary and the page states them, rather than the document being refused for them.
#[test]
fn a_value_not_of_its_keys_form_is_stated_and_the_document_kept() {
    for (entry, key, because) in [
        ("/CreationDate (yesterday)", "/CreationDate", "not a date"),
        ("/Title 42", "/Title", "not of the type"),
    ] {
        let source = a_document_stating_information(entry);
        let (report, output) = convert_with_plan(&source, &planned(STATE_EVERY_LOSS));
        let output = output.unwrap_or_else(|| panic!("{entry}: it converts: {report:#?}"));
        assert_eq!(
            holds(&output, TARGET).verdict(),
            Verdict::Conforms,
            "{entry}"
        );
        let text = the_appended_text(output);
        assert!(text.contains(key), "{entry}: {text}");
        let removed = conversion(&report)
            .moved_information
            .iter()
            .find_map(|entry| entry.removed.as_ref())
            .unwrap_or_else(|| panic!("{entry}: the removal is reported"));
        assert_eq!(removed.key, key);
        assert!(removed.because.contains(because), "{}", removed.because);

        // A profile that states no loss and allows none here refuses.
        let (_, output) = convert_with_plan(&source, &planned(NO_DATA_LOSS));
        assert!(output.is_none(), "{entry}: no-data-loss");
    }
}

/// The text of what a conversion appended behind the fixture's one page. The statement's pages are
/// as small as that page, so its text may run over more than one of them.
fn the_appended_text(output: Vec<u8>) -> String {
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let pages = pdf_model::Pages::new(&document);
    assert!(pages.len() > 1, "the statement is appended");
    (1..pages.len())
        .filter_map(|index| pages.get(index))
        .map(|page| pdf_model::interpret(&document, &page).text.clone())
        .collect()
}

#[test]
fn another_undefined_byte_is_stated_in_hexadecimal_or_counted_or_refused_by_profile() {
    for (entries, bytes) in [
        ("/Title (Re\\001port)", "01 at 2"),
        ("/Title (A title) /Batch (Re\\001port)", "01 at 2"),
        (
            "/Title <FEFF005200650070006F007200740000>",
            "00 at 14, 00 at 15",
        ),
    ] {
        let source = a_document_stating_information(entries);

        // Stated behind the document's pages, in hexadecimal with its offset; the rest of the value moves.
        let (report, output) = convert_with_plan(&source, &planned(STATE_EVERY_LOSS));
        let output = output.unwrap_or_else(|| panic!("{entries}: it converts: {report:#?}"));
        assert_eq!(
            holds(&output, TARGET).verdict(),
            Verdict::Conforms,
            "{entries}"
        );
        assert!(
            String::from_utf8_lossy(&document_packet(&output)).contains(">Report<"),
            "{entries}: the defined text moves"
        );
        // The page breaks a line where its measure ends, so the words are compared.
        let text = the_appended_text(output);
        let words = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(words(&text).contains(bytes), "{entries}: {text}");
        let removed = conversion(&report)
            .moved_information
            .iter()
            .find_map(|entry| entry.removed.as_ref())
            .unwrap_or_else(|| panic!("{entries}: the removal is reported"));
        assert_eq!(removed.undefined.as_deref(), Some(bytes), "{entries}");

        // A profile that states no loss and allows none here refuses.
        let (_, output) = convert_with_plan(&source, &planned(NO_DATA_LOSS));
        assert!(output.is_none(), "{entries}: no-data-loss");
    }

    // Counted where the profile allows it to go.
    let source = a_document_stating_information("/Title (Re\\001port)");
    for (name, profile) in [
        ("as-shown", AS_SHOWN),
        ("at-least-a-scan", AT_LEAST_A_SCAN),
        ("only-metadata-loss", ONLY_METADATA_LOSS),
    ] {
        let (report, output) = convert_with_plan(&source, &planned(profile));
        let output = output.unwrap_or_else(|| panic!("{name}: it converts: {report:#?}"));
        assert_eq!(title(&output).as_deref(), Some("Report"), "{name}");
        let text = conversion(&report).render();
        assert!(
            text.contains("1 byte(s) no packet can hold a character for were left out"),
            "{name}: {text}"
        );
    }
}
