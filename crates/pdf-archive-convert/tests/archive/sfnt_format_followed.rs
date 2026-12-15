//! A TrueType program that departs from the sfnt format only in its font directory is written with
//! the directory both texts derive from its tables, every table's bytes kept, and one that departs
//! inside a table is refused by its departure (`doc/adr/7557`).
//!
//! ISO 32000-2 §9.9's Table 124 holds a `/FontFile2` program to the TrueType Reference Manual, and
//! ISO 19005-2 section 6.2.11.2 and ISO 19005-4 section 6.2.10.2 hold the file to it. The Manual's
//! chapter 6 (*Font files*) and the OpenType specification (*OpenType font file*, *Calculating
//! checksums*) derive the search fields from the table count, sort the records by tag, start each
//! table on a four-byte boundary padded with zeros, and define each checksum and
//! `checkSumAdjustment` as sums of the program's words.

use pdf_font::{Code, LoadedFont};
use pdf_syntax::object::ObjectId;
use pdf_syntax::{Document, Limits, Object};

use super::{
    Authorisations, Conforming, Decision, LIBERATION_SANS, LIBERATION_SANS_ADVANCES, Level,
    Rewrite, Target, Verdict, conversion, convert, decision, holds, stream,
};

const ROW: &str = "fonts/sfnt-programs-follow-their-format";

/// A page showing "Hi" in Liberation Sans, its `/FontFile2` the program given, unfiltered.
fn a_page(program: &[u8]) -> Vec<u8> {
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 48 Tf 10 100 Td (Hi) Tj ET".to_vec(),
        )),
        objects: vec![
            format!(
                "<< /Type /Font /Subtype /TrueType /BaseFont /LiberationSans /FirstChar 32 \
                 /LastChar 126 /Widths [{LIBERATION_SANS_ADVANCES}] /FontDescriptor 7 0 R \
                 /Encoding /WinAnsiEncoding >>"
            ),
            "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 32 \
             /FontBBox [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 \
             /CapHeight 716 /StemV 80 /FontFile2 8 0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![stream(
            &format!("/Length {0} /Length1 {0}", program.len()),
            program,
        )],
        ..Conforming::part_two()
    }
    .build()
}

/// The table directory's records of `program`: each tag, checksum, offset and length.
fn records(program: &[u8]) -> Vec<([u8; 4], u32, usize, usize)> {
    let word = |at: usize| {
        u32::from_be_bytes(
            program
                .get(at..at.saturating_add(4))
                .expect("a field")
                .try_into()
                .expect("four bytes"),
        )
    };
    let count = usize::from(u16::from_be_bytes([
        *program.get(4).expect("numTables"),
        *program.get(5).expect("numTables"),
    ]));
    (0..count)
        .map(|index| {
            let entry = 12usize.saturating_add(index.saturating_mul(16));
            (
                word(entry).to_be_bytes(),
                word(entry.saturating_add(4)),
                usize::try_from(word(entry.saturating_add(8))).expect("an offset"),
                usize::try_from(word(entry.saturating_add(12))).expect("a length"),
            )
        })
        .collect()
}

/// Liberation Sans as a producer that left every checksum and `checkSumAdjustment` at 0 writes
/// it: the commonest departure ADR 7429's census found.
fn unsummed() -> Vec<u8> {
    let mut program = LIBERATION_SANS.to_vec();
    for (index, (tag, _, offset, _)) in records(LIBERATION_SANS).into_iter().enumerate() {
        let entry = 12usize.saturating_add(index.saturating_mul(16));
        program
            .get_mut(entry.saturating_add(4)..entry.saturating_add(8))
            .expect("a checksum")
            .copy_from_slice(&[0; 4]);
        if &tag == b"head" {
            program
                .get_mut(offset.saturating_add(8)..offset.saturating_add(12))
                .expect("checkSumAdjustment")
                .copy_from_slice(&[0; 4]);
        }
    }
    program
}

/// Liberation Sans with its first two records swapped, which both texts sort by tag.
fn unsorted() -> Vec<u8> {
    let mut program = LIBERATION_SANS.to_vec();
    let first: Vec<u8> = program.get(12..28).expect("a record").to_vec();
    let second: Vec<u8> = program.get(28..44).expect("a record").to_vec();
    program
        .get_mut(12..28)
        .expect("a record")
        .copy_from_slice(&second);
    program
        .get_mut(28..44)
        .expect("a record")
        .copy_from_slice(&first);
    program
}

/// Each table of `program` by its tag, `head`'s `checkSumAdjustment` cut out: what a reader takes
/// a glyph, a metric or a mapping from.
fn tables(program: &[u8]) -> Vec<([u8; 4], Vec<u8>)> {
    let mut tables: Vec<([u8; 4], Vec<u8>)> = records(program)
        .into_iter()
        .map(|(tag, _, offset, length)| {
            let mut bytes = program
                .get(offset..offset.saturating_add(length))
                .expect("a table inside the program")
                .to_vec();
            if &tag == b"head" {
                bytes.drain(8..12);
            }
            (tag, bytes)
        })
        .collect();
    tables.sort_by_key(|(tag, _)| *tag);
    tables
}

/// The program font 6 of `bytes` embeds, decoded, and the font, loaded.
fn program_and_font(bytes: &[u8]) -> (Vec<u8>, i64, LoadedFont) {
    let held = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let dict = held
        .get(ObjectId::new(6, 0))
        .as_dict()
        .cloned()
        .expect("the font object");
    let descriptor = held
        .get_key(&dict, "FontDescriptor")
        .as_dict()
        .cloned()
        .expect("a descriptor");
    let Object::Stream(program) = held.get_key(&descriptor, "FontFile2") else {
        panic!("a FontFile2 stream");
    };
    let length1 = held
        .get_key(&program.dict, "Length1")
        .as_integer()
        .expect("Length1 is stated");
    let decoded = held
        .decoded_stream_data(&program)
        .expect("the program decodes")
        .to_vec();
    let font = LoadedFont::load(&held, &dict, "").expect("the font loads");
    assert!(!font.is_substituted(), "the program is the file's own");
    (decoded, length1, font)
}

/// Each shown code's outline and advance, as the loaded font draws it.
fn drawn(font: &LoadedFont) -> Vec<(Option<String>, Option<f32>)> {
    b"Hi"
        .map(Code::single_byte)
        .into_iter()
        .map(|code| {
            (
                font.outline(code)
                    .map(|outline| format!("{:?}", outline.commands())),
                font.program_advance(code),
            )
        })
        .collect()
}

/// Converts `source` to both parts, asserting the row is answered by the restatement, the output
/// conforms and its program holds the source's tables byte for byte and draws as it did.
fn converted(source: &[u8]) {
    let failed: Vec<&str> = holds(source, Target::Two(Level::B))
        .failures()
        .map(|failed| failed.id)
        .collect();
    assert!(failed.contains(&ROW), "{failed:?}");
    let (before, _, font) = program_and_font(source);
    for target in [
        Target::Two(Level::B),
        Target::Four(pdf_archive::Flavour::Plain),
    ] {
        let (report, output) = convert(source, target, Authorisations::default());
        assert_eq!(
            decision(&report, ROW),
            Decision::Mechanical(Rewrite::SfntFontFormatFollowed)
        );
        let output = output.unwrap_or_else(|| {
            panic!(
                "{:?}\n{:?}",
                conversion(&report).achieved,
                report.report.refused
            )
        });
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        let (after, length1, written) = program_and_font(&output);
        assert!(pdf_font::sfnt_conformance::judge(&after).conforms());
        assert_eq!(
            tables(&after),
            tables(&before),
            "every table keeps its bytes"
        );
        assert_eq!(
            usize::try_from(length1).expect("a length"),
            after.len(),
            "Table 125's Length1 is the program's length"
        );
        assert_eq!(drawn(&written), drawn(&font));
    }
}

#[test]
fn the_shipped_face_follows_both_texts() {
    // The witness the departures below are made from: each test's departure is its only one.
    assert!(pdf_font::sfnt_conformance::judge(LIBERATION_SANS).conforms());
}

#[test]
fn checksums_left_at_zero_are_summed_and_every_table_keeps_its_bytes() {
    converted(&a_page(&unsummed()));
}

#[test]
fn records_out_of_tag_order_are_written_in_it() {
    converted(&a_page(&unsorted()));
}

#[test]
fn a_departure_inside_a_table_is_refused_by_its_page() {
    // The `head` page of both texts fixes `magicNumber` at 0x5F0F3CF5, and which value the
    // producer meant instead is not in the file.
    let mut program = unsummed();
    let (_, _, head, _) = records(LIBERATION_SANS)
        .into_iter()
        .find(|(tag, ..)| tag == b"head")
        .expect("a head table");
    program
        .get_mut(head.saturating_add(12)..head.saturating_add(16))
        .expect("magicNumber")
        .copy_from_slice(&[0; 4]);
    let (report, output) = convert(
        &a_page(&program),
        Target::Two(Level::B),
        Authorisations::default(),
    );
    assert!(output.is_none(), "refused");
    let Decision::Refused(because) = decision(&report, ROW) else {
        panic!("{:?}", decision(&report, ROW));
    };
    assert!(
        because.sentence().contains("TrueType Reference Manual"),
        "{because:?}"
    );
    let cause = because
        .cause()
        .map_or_else(String::new, ToString::to_string);
    assert!(cause.contains("'head' table"), "{cause}");
}
