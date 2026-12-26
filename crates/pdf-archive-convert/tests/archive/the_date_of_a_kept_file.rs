//! Whose date a file made of a document's bytes carries, and what is said of it (ADR 10286).
//!
//! ISO 32000-2 Table 45 requires a `/ModDate` of an associated file and §14.13.2 makes it "the
//! latest modification date of the source file", which here is the document.

use std::time::{Duration, UNIX_EPOCH};

use super::*;

/// What the file system says in each of these tests: 2023-11-14 at 22:13:20, Greenwich time.
const WRITTEN: Duration = Duration::from_secs(1_700_000_000);

/// The answer that lets a document whose own `/ModDate` is no date convert.
const UNREADABLE_DATES_DROPPED: &str = "[site.\"file-structure/document-information-dictionary-needs-piece-info\"]\nremedy = \
     \"preserve\"\nunreadable = \"discard\"\n";

/// The date of the one file kept out of a document stating `info` as its information dictionary's
/// entries and `packet` as its metadata, and the archive's own packet.
fn kept(info: Option<&str>, packet: String) -> (pdf_syntax::Date, String) {
    let target = Target::Four(Flavour::F);
    let source = Conforming {
        resources: "/ExtGState << /G0 6 0 R >>".to_owned(),
        objects: vec!["<< /Type /ExtGState /HTO [0 1] >>".to_owned()],
        contents: Some((String::new(), b"/G0 gs 0.5 g 10 10 50 50 re f".to_vec())),
        metadata: Packet::Stated(packet),
        info: info.map(str::to_owned),
        ..Conforming::default()
    }
    .build();
    let profile = format!("{THE_HALFTONE_ORIGINS_KEPT_AS_A_FILE}{UNREADABLE_DATES_DROPPED}");
    let config =
        pdf_archive_convert::Configuration::read(&profile, target).expect("the profile reads");
    let plan = ArchivePlan {
        source_modified: UNIX_EPOCH.checked_add(WRITTEN),
        authorised: config.everywhere(),
        ..plan_from(&profile, target)
    };
    let (report, output) = convert_with_plan(&source, &plan);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let date = the_one_embedded_files_modification_date(&output).expect("Table 45 requires it");
    let packet = String::from_utf8_lossy(&document_packet(&output)).into_owned();
    let row = &conversion(&report).attached[0];
    if let Some(note) = &row.date_note {
        assert!(conversion(&report).render().contains(note), "{note}");
    }
    (date, packet)
}

/// A date §7.9.4's form cannot hold whole is still the document's, and nearer to it than when its
/// copy was written: what was left behind is said, and the file system is not asked.
#[test]
fn a_date_the_entry_cannot_hold_whole_is_taken_for_what_it_says() {
    let zone = "it names no time zone";
    for (info, packet, date, said) in [
        // ISO 16684-1's dates may state a fraction of a second; §7.9.4's have no field for one.
        (
            None,
            "2024-05-01T10:00:00.5Z",
            "D:20240501100000Z",
            &["without its fraction of a second"][..],
        ),
        // ISO 16684-1 leaves a missing zone unknown, and §7.9.4 reads one as Greenwich time.
        (
            None,
            "2024-05-01T10:00:00",
            "D:20240501100000",
            &[zone, "2024-05-01T10:00:00"],
        ),
        (None, "2024-05-01", "D:20240501", &[zone]),
        // A /ModDate nobody can read does not hide the packet's date.
        (
            Some("/ModDate (yesterday)"),
            "2024-05-01T10:00:00Z",
            "D:20240501100000Z",
            &["its /ModDate \"yesterday\" is no date"],
        ),
        // Nor does one in the packet's form: what a malformed date meant is not decided (A48).
        (
            Some("/ModDate (2019-01-01T00:00:00Z)"),
            "2024-05-01T10:00:00Z",
            "D:20240501100000Z",
            &["its /ModDate \"2019-01-01T00:00:00Z\" is no date"],
        ),
    ] {
        let (written, history) = kept(info, a_packet_modified_at(packet));
        assert_eq!(
            Some(written),
            pdf_syntax::Date::parse(date),
            "{info:?} {packet}"
        );
        assert!(!history.contains("file system"), "{info:?} {packet}");
        for said in said {
            assert!(
                history.replace("&quot;", "\"").contains(said),
                "{said}: {history}"
            );
        }
    }
}

/// "The source states no modification date" is written of a source that states none, and of no other.
#[test]
fn a_date_nobody_can_read_is_not_said_to_be_missing() {
    let none = "source states no modification date";
    for (info, packet, said) in [
        (None, a_packet_modified_at(""), &[][..]),
        (
            Some("/ModDate (yesterday)"),
            a_packet_modified_at("the day before"),
            &[
                "that can be read: its /ModDate \"yesterday\" is no date",
                "its xmp:ModifyDate \"the day before\" is no date",
            ],
        ),
        // The thirty-first of February is in every field's range and is no day.
        (
            None,
            a_packet_modified_at("2024-02-31T10:00:00Z"),
            &["its xmp:ModifyDate \"2024-02-31T10:00:00Z\" is no date"],
        ),
        (
            Some("/ModDate 20240501"),
            a_packet_modified_at(""),
            &["its /ModDate is no string"],
        ),
    ] {
        let (written, history) = kept(info, packet);
        assert_eq!(
            Some(written),
            pdf_syntax::Date::parse("D:20231114221320Z"),
            "{info:?}"
        );
        let history = history.replace("&quot;", "\"");
        assert!(history.contains(none), "{info:?}: {history}");
        assert_eq!(history.contains("that can be read"), !said.is_empty());
        for said in said {
            assert!(history.contains(said), "{said}: {history}");
        }
    }
}
