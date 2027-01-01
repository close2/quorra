//! The header an output states where its source stated no version ISO 32000-2 defines, and the
//! source's header kept.
//!
//! ISO 32000-2 §7.5.2 makes the header one line naming a version, `%PDF-1.n` or `%PDF-2.n`, and
//! asks a processor that writes a file conforming to the document to identify that file's version
//! as 2.0. A converted output is a file this program writes, so its header states the version of
//! the file written, as every output's does (`doc/adr/2558`). Three kinds of source state no
//! version the standard defines, and each still converts with the target's header, the bytes the
//! source put where its header belonged kept in the output's own `xmpMM:History` and in the
//! report:
//!
//! - a header that names no version this tree reads (`%PDF1.4`, `%PDF-1.`, no header at all), so
//!   the archive says what the producer wrote and does not pretend it named a version;
//! - a version later than any §7.5.2 defines (`%PDF-3.1`): ISO 19005-4 section 6.1.2 admits
//!   `%PDF-2.n` alone, the output holds only what this reader of ISO 32000-2 read, and Annex I's
//!   *should* that a file's version never be changed to an older one is answered by the record
//!   rather than by a refusal (`doc/adr/2692`). PDF/A-2 answers it as a PDF 2.0 source, by what
//!   the file holds ([`super::lowering`], ADR 11581);
//! - `%PDF-1.8` or `%PDF-1.9`, versions §7.5.2 does not define, converted to PDF/A-2: written
//!   `%PDF-1.7`, the highest ISO 19005-2 section 6.1.2 admits, and recorded for the same *should*
//!   (`doc/adr/3748`);
//! - PDF 2.0, converted to PDF/A-2 where nothing in the file is past ISO 32000-1 but what a PDF
//!   1.7 reader reads alike ([`super::lowering`]): written `%PDF-1.7` and recorded for the same
//!   *should* (`doc/adr/4774`). Reached only where the conversion proceeds; where the lowering is
//!   refused no file is written and the record is never read.

use std::fmt::Write as _;

use pdf_syntax::{Document, Version};

use pdf_archive::Target;

/// The requirement whose rewrite writes the header, and with it takes every loss the lowering to a
/// `%PDF-1.7` header names (ADR 6917).
pub(super) const SITE: &str = "file-structure/file-header";

/// How many bytes of the source's first line the record keeps.
///
/// A header is eight bytes and its EOL marker, so 64 holds every header a producer meant and a
/// good deal of what it did not. The bound is what stops a file whose first line is its whole body
/// from writing that body into the packet: the record says how long the line was and stops.
pub(super) const MOST_HEADER_BYTES: usize = 64;

/// The version an output's header states where the source's header and catalog state none.
///
/// The version of the standard each part is built on: ISO 19005-2 on ISO 32000-1, which is PDF
/// 1.7, and ISO 19005-4 on ISO 32000-2, whose §7.5.2 names the version of a file conforming to it
/// as 2.0. Each is what the output *is*: the validator holds a part-2 output to ISO 32000-1's
/// requirements as ISO 19005-2 states them, and a part-4 output to ISO 32000-2's.
#[must_use]
pub(super) fn target_version(target: Target) -> Version {
    match target.part() {
        pdf_archive::Part::Two => Version { major: 1, minor: 7 },
        pdf_archive::Part::Four => Version { major: 2, minor: 0 },
    }
}

/// Whether a version is later than every version ISO 32000-2 §7.5.2's header can state.
///
/// The clause's header is `%PDF-1.n` or `%PDF-2.n`, so a major version past 2 names a standard
/// this tree was not written against ([`Version::SUPPORTED`]); a `2.n` past 2.0 still has the
/// clause's shape and ISO 19005-4 section 6.1.2 admits it, so it is not counted here.
#[must_use]
pub(super) fn later_than_the_standard(stated: Version) -> bool {
    stated.major > Version::SUPPORTED.major
}

/// The `xmpMM:History` parameters recording the header `source` was written with, what the lowering
/// did read from `document`, the reading of it that is converted, where the output's header states
/// a version the source did not.
///
/// `Some` where the source's header and catalogs state no version ([`Document::version`]); where
/// they state one later than ISO 32000-2's; and where they state `1.8` or `1.9` and the target is PDF/A-2, which writes
/// `%PDF-1.7` — an older version than the source's, which Annex I.2 says a writer "should not"
/// write, so the choice is recorded where the 3.x one is (ADR 3748); and where they state `2.n` or
/// later and the target is PDF/A-2, which writes `%PDF-1.7` for the same reason where
/// [`super::lowering`] finds nothing past ISO 32000-1 a PDF 1.7 reader reads otherwise (ADR
/// 4774). `None` otherwise, since then
/// the output's header follows what the producer said, or raises it, and nothing was lowered.
#[must_use]
pub(super) fn history(
    (document, source): (&Document, &Document),
    target: Target,
) -> Option<String> {
    let because = match source.version() {
        None => "the source's header states no version ISO 32000-2 \u{a7}7.5.2 defines".to_owned(),
        Some(stated)
            if later_than_the_standard(stated)
                && matches!(target.part(), pdf_archive::Part::Four) =>
        {
            format!(
                "the source states PDF {stated}, a version later than any ISO 32000-2 \u{a7}7.5.2 \
                 defines, and ISO 19005-4 section 6.1.2 admits only %PDF-2.n"
            )
        }
        Some(stated)
            if super::lowering::answers(stated)
                && matches!(target.part(), pdf_archive::Part::Two) =>
        {
            let lowering = super::lowering::of(document);
            let past = if later_than_the_standard(stated) {
                ", a version later than any ISO 32000-2 \u{a7}7.5.2 defines (doc/adr/11581)"
            } else {
                ""
            };
            let reading = if lowering
                .losses()
                .contains(super::Loss::UnmappedStructureType)
            {
                "but what a PDF 1.7 reader reads alike and structure elements whose namespace's \
                 type it reads as no standard type, kept at the loss unmapped-structure-type \
                 (doc/adr/4774, doc/adr/4815)"
            } else {
                "but what a PDF 1.7 reader reads alike (doc/adr/4774)"
            };
            // What the lowering moved or took off is named, as every remedy that writes
            // something is (doc/adr/6869, doc/adr/6870).
            let intents = lowering.lifted_intents().map_or("", |_| {
                "; the output intents every page stated are stated by the catalog, which stated \
                 none, and taken off the pages (doc/adr/6869)"
            });
            let blends = lowering.normal_blends().map_or("", |_| {
                "; an annotation's /BM /Normal, the blend mode it is painted in without one, is \
                 taken off (doc/adr/6870)"
            });
            let carried = if lowering.carried_blends().is_empty() {
                ""
            } else {
                "; an annotation's /BM naming another blend mode than Normal is written into its \
                 appearance, which a PDF 1.7 reader composites the same (doc/adr/11613)"
            };
            let removals: String = lowering
                .removals()
                .iter()
                .map(|removal| removal.removed.history())
                .collect();
            let associated = if lowering
                .losses()
                .contains(super::Loss::AssociatedFileRelationship)
            {
                "; past it too are the associated files' /AF, /AFRelationship and /Thumb, kept \
                 byte for byte, whose relationship and thumbnail a PDF 1.7 reader does not read, the loss \
                 associated-file-relationship (doc/adr/7029)"
            } else {
                ""
            };
            let destinations = lowering.destinations().map_or("", |_| {
                "; a destination naming a structure element names the page that element identifies \
                 (doc/adr/11583)"
            });
            let later = if lowering.losses().contains(super::Loss::LaterConstruct) {
                "; past it too are keys PDF 2.0 added, kept as they are, which a PDF 1.7 reader does \
                 not read, the loss later-construct (doc/adr/11581)"
            } else {
                ""
            };
            format!(
                "the source states PDF {stated}{past}, and ISO 19005-2 section 6.1.2 admits only \
                 %PDF-1.0 to %PDF-1.7; nothing in it is past ISO 32000-1 \
                 {reading}{intents}{blends}{carried}{removals}{destinations}{associated}{later}"
            )
        }
        Some(stated)
            if stated.major == 1
                && stated.minor > 7
                && matches!(target.part(), pdf_archive::Part::Two) =>
        {
            format!(
                "the source states PDF {stated}, a version ISO 32000-2 \u{a7}7.5.2 does not \
                 define, and ISO 19005-2 section 6.1.2 admits only %PDF-1.0 to %PDF-1.7"
            )
        }
        Some(_) => return None,
    };
    let written = target_version(target);
    let bytes = source.bytes();
    let window = bytes.read(0..MOST_HEADER_BYTES.saturating_add(1));
    Some(format!(
        "the header %PDF-{written} written for {target}, because {because}; the source's first \
         line was {}",
        first_line(&window)
    ))
}

/// The bytes before the first EOL marker, escaped so that every byte the line held is legible.
///
/// A printable ASCII byte stands for itself, a backslash is doubled, and every other byte is
/// written `\xHH`, so the record reads back to the bytes byte for byte. Past
/// [`MOST_HEADER_BYTES`] the line is cut and the record says so.
fn first_line(window: &[u8]) -> String {
    let line_end = window
        .iter()
        .position(|byte| matches!(byte, b'\r' | b'\n'))
        .unwrap_or(window.len());
    let cut = line_end > MOST_HEADER_BYTES;
    let line = window.get(..line_end.min(MOST_HEADER_BYTES)).unwrap_or(&[]);
    let mut out = String::with_capacity(line.len().saturating_add(32));
    out.push('"');
    for &byte in line {
        match byte {
            b'\\' => out.push_str("\\\\"),
            b'"' => out.push_str("\\\""),
            0x20..=0x7e => out.push(char::from(byte)),
            _ => {
                let _ = write!(out, "\\x{byte:02X}");
            }
        }
    }
    out.push('"');
    if line.is_empty() {
        out.push_str(" (empty)");
    }
    if cut {
        let _ = write!(out, " (its first {MOST_HEADER_BYTES} bytes; it runs on)");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{MOST_HEADER_BYTES, first_line, history, later_than_the_standard, target_version};
    use pdf_archive::{Flavour, Level, Target};
    use pdf_syntax::{Document, Version};

    /// A one-page file behind `header`, the rest of it well formed.
    /// [`history`] of a source converted as it is.
    fn history_of(source: &Document, target: Target) -> Option<String> {
        history((source, source), target)
    }

    fn with_header(header: &[u8]) -> Document {
        let mut bytes = header.to_vec();
        let objects: [&[u8]; 3] = [
            b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n",
            b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n",
            b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>\nendobj\n",
        ];
        let mut offsets = Vec::new();
        for object in objects {
            offsets.push(bytes.len());
            bytes.extend_from_slice(object);
        }
        let xref_at = bytes.len();
        bytes.extend_from_slice(b"xref\n0 4\n0000000000 65535 f \n");
        for offset in offsets {
            bytes.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        bytes.extend_from_slice(
            format!("trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n").as_bytes(),
        );
        Document::open(bytes).expect("the fixture is a well-formed file")
    }

    #[test]
    fn each_part_writes_the_version_of_the_standard_it_is_built_on() {
        assert_eq!(
            target_version(Target::Two(Level::B)),
            Version { major: 1, minor: 7 }
        );
        assert_eq!(
            target_version(Target::Four(Flavour::Plain)),
            Version { major: 2, minor: 0 }
        );
    }

    #[test]
    fn a_source_that_states_a_version_records_nothing() {
        let document = with_header(b"%PDF-1.4\n");
        assert_eq!(history_of(&document, Target::Four(Flavour::Plain)), None);
    }

    #[test]
    fn a_version_later_than_the_standard_is_recorded_at_both_parts() {
        // §7.5.2's header is `%PDF-1.n` or `%PDF-2.n`; a `2.n` past 2.0 keeps the clause's shape
        // and is not counted, a `3.n` is (`doc/adr/2692`).
        assert!(!later_than_the_standard(Version { major: 2, minor: 9 }));
        assert!(later_than_the_standard(Version { major: 3, minor: 0 }));
        let document = with_header(b"%PDF-3.4\n");
        let recorded =
            history_of(&document, Target::Four(Flavour::Plain)).expect("3.4 is later than 2.0");
        assert!(
            recorded.starts_with(
                "the header %PDF-2.0 written for PDF/A-4, because the source states PDF 3.4,"
            ),
            "{recorded}"
        );
        assert!(
            recorded.ends_with(r#"the source's first line was "%PDF-3.4""#),
            "{recorded}"
        );
        // Part 2 writes 1.7 over it by what the file holds, and keeps the line too (ADR 11581).
        let recorded = history_of(&document, Target::Two(Level::B)).expect("later than 1.7");
        assert!(
            recorded.starts_with("the header %PDF-1.7 written for PDF/A-2b")
                && recorded.contains("a version later than any ISO 32000-2")
                && recorded.ends_with(r#""%PDF-3.4""#),
            "{recorded}"
        );
        assert_eq!(
            history_of(&with_header(b"%PDF-2.4\n"), Target::Four(Flavour::Plain)),
            None
        );
    }

    #[test]
    fn a_one_point_eight_source_written_as_one_point_seven_is_recorded() {
        // §7.5.2 defines 1.0 to 1.7 and 2.0; ISO 19005-2 section 6.1.2 admits 1.0 to 1.7, so a
        // `%PDF-1.8` is written `%PDF-1.7` at part 2 — lower than its own — and Annex I.2's
        // "should never be changed to an older version" is answered by the record (ADR 3748).
        // At part 4 it is raised to 2.0, which Annex I.2 does not speak against.
        let document = with_header(b"%PDF-1.8\n");
        let recorded =
            history_of(&document, Target::Two(Level::B)).expect("1.8 is lowered at part 2");
        assert!(
            recorded.starts_with(
                "the header %PDF-1.7 written for PDF/A-2b, because the source states PDF 1.8,"
            ),
            "{recorded}"
        );
        assert!(
            recorded.ends_with(r#"the source's first line was "%PDF-1.8""#),
            "{recorded}"
        );
        assert_eq!(history_of(&document, Target::Four(Flavour::Plain)), None);
        assert_eq!(
            history_of(&with_header(b"%PDF-1.7\n"), Target::Two(Level::B)),
            None
        );
    }

    #[test]
    fn a_header_with_a_stray_byte_reads_back_byte_for_byte() {
        // PDFBOX-6040-nodeloop's shape: the `D` of `%PDF-` replaced by one byte above 7Fh.
        let document = with_header(b"%P\xB5F-1.4\n");
        let recorded =
            history_of(&document, Target::Four(Flavour::Plain)).expect("no version is stated");
        assert!(
            recorded.ends_with(r#"the source's first line was "%P\xB5F-1.4""#),
            "{recorded}"
        );
        assert!(
            recorded.contains("%PDF-2.0 written for PDF/A-4"),
            "{recorded}"
        );
    }

    #[test]
    fn a_file_with_no_header_records_its_first_line() {
        let document = with_header(b"%\xE2\xE3\xCF\xD3\n");
        let recorded = history_of(&document, Target::Two(Level::B)).expect("no version is stated");
        assert!(recorded.contains("%PDF-1.7 written"), "{recorded}");
        assert!(recorded.ends_with(r#""%\xE2\xE3\xCF\xD3""#), "{recorded}");
    }

    #[test]
    fn the_line_is_cut_at_the_bound_and_says_so() {
        let at_the_bound = vec![b'a'; MOST_HEADER_BYTES];
        assert_eq!(
            first_line(&at_the_bound),
            format!("\"{}\"", "a".repeat(MOST_HEADER_BYTES))
        );
        let past = vec![b'a'; MOST_HEADER_BYTES + 1];
        assert_eq!(
            first_line(&past),
            format!(
                "\"{}\" (its first {MOST_HEADER_BYTES} bytes; it runs on)",
                "a".repeat(MOST_HEADER_BYTES)
            )
        );
    }

    #[test]
    fn a_backslash_and_a_quote_are_escaped_so_the_record_is_unambiguous() {
        assert_eq!(first_line(b"%\\x41\"\r\n"), r#""%\\x41\"""#);
        assert_eq!(first_line(b"\n%PDF-1.4"), r#""" (empty)"#);
    }
}
