//! A glyph whose description nothing reads is said on the page whatever its code reads back as
//! (ISO 32000-2 §9.10.2 for the reading, Table 124 for the description; ADR 10223).
//!
//! The glyph is a composite that contains itself. Its code reads as a space in one fixture, which
//! is what a `ToUnicode` map that answers every code with a space makes of a letter, and stands in
//! a Type 3 glyph description in the other, where no code is read back at all.
#![expect(
    clippy::expect_used,
    reason = "a fixture that does not build or open fails its test"
)]
#![expect(
    clippy::arithmetic_side_effects,
    reason = "places in one font of the tree and in files these tests build"
)]

use pdf_syntax::Document;
use std::fmt::Write as _;

/// A face with a readable `A`, glyph 36, and `B`, glyph 37.
const PROGRAM: &[u8] = include_bytes!("../../../data/standard-fonts/LiberationSans-Regular.ttf");

/// The number `bytes` states, its first byte the highest.
fn number(bytes: &[u8]) -> usize {
    bytes
        .iter()
        .fold(0, |sum, byte| (sum << 8) | usize::from(*byte))
}

/// [`PROGRAM`] with glyph 37 described as a composite of itself: a negative `numberOfContours`, and
/// one component with offsets of a byte each.
fn program_with_a_glyph_made_of_itself() -> Vec<u8> {
    let table = |tag: &[u8]| {
        PROGRAM[12..]
            .as_chunks::<16>()
            .0
            .iter()
            .take(number(&PROGRAM[4..6]))
            .find(|record| &record[..4] == tag)
            .map(|record| number(&record[8..12]))
            .expect("the table")
    };
    // `head`'s `indexToLocFormat`: 0 counts words in two bytes, 1 counts bytes in four.
    let place = if number(&PROGRAM[table(b"head") + 50..][..2]) == 1 {
        number(&PROGRAM[table(b"loca") + 37 * 4..][..4])
    } else {
        number(&PROGRAM[table(b"loca") + 37 * 2..][..2]) * 2
    };
    let mut program = PROGRAM.to_vec();
    let described = &mut program[table(b"glyf") + place..];
    described[..2].fill(0xFF);
    described[10..16].copy_from_slice(&[0, 2, 0, 37, 0, 0]);
    program
}

/// One stream object's body.
fn stream(dictionary: &str, bytes: &[u8]) -> Vec<u8> {
    let mut body = format!("<< {dictionary} /Length {} >>\nstream\n", bytes.len()).into_bytes();
    body.extend_from_slice(bytes);
    body.extend_from_slice(b"\nendstream");
    body
}

/// What the page says it did not draw, where its content is `content` and its fonts are `/F1`, over
/// [`program_with_a_glyph_made_of_itself`], and `/T3`, whose glyph `a` is described by `described`.
fn said_of(content: &str, described: &str) -> String {
    let map = b"/CIDInit /ProcSet findresource begin 12 dict begin begincmap\n\
        /CMapName /Spaces def /CMapType 2 def\n\
        1 begincodespacerange <0000> <FFFF> endcodespacerange\n\
        2 beginbfchar <0024> <0041> <0025> <0020> endbfchar\n\
        endcmap CMapName currentdict /CMap defineresource pop end end";
    let program = program_with_a_glyph_made_of_itself();
    let objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 8 0 R \
          /Resources << /Font << /F1 4 0 R /T3 10 0 R >> >> >>"
            .to_vec(),
        b"<< /Type /Font /Subtype /Type0 /BaseFont /Spaces /Encoding /Identity-H \
          /DescendantFonts [5 0 R] /ToUnicode 7 0 R >>"
            .to_vec(),
        b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Spaces /CIDToGIDMap /Identity \
          /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> \
          /FontDescriptor 6 0 R /DW 667 >>"
            .to_vec(),
        b"<< /Type /FontDescriptor /FontName /Spaces /Flags 4 /FontBBox [-203 -303 1050 910] \
          /ItalicAngle 0 /Ascent 728 /Descent -210 /CapHeight 688 /StemV 80 /FontFile2 9 0 R >>"
            .to_vec(),
        stream("", map),
        stream("", content.as_bytes()),
        stream(&format!("/Length1 {}", program.len()), &program),
        b"<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1000 1000] /FontMatrix [0.001 0 0 0.001 0 \
          0] /CharProcs << /a 11 0 R >> /Encoding << /Type /Encoding /Differences [97 /a] >> \
          /FirstChar 97 /LastChar 97 /Widths [1000] /Resources << /Font << /F1 4 0 R >> >> >>"
            .to_vec(),
        stream("", described.as_bytes()),
    ];
    let mut file = b"%PDF-1.7\n".to_vec();
    let size = objects.len() + 1;
    let mut table = format!("0 {size}\n0000000000 65535 f \n");
    for (number, object) in (1..).zip(&objects) {
        let _ = writeln!(table, "{:010} 00000 n ", file.len());
        file.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        file.extend_from_slice(object);
        file.extend_from_slice(b"\nendobj\n");
    }
    let at = file.len();
    file.extend_from_slice(
        format!("xref\n{table}trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n")
            .as_bytes(),
    );
    let document = Document::open(file).expect("the fixture opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    pdf_model::interpret(&document, &page)
        .unsupported
        .iter()
        .fold(String::new(), |mut said, report| {
            let _ = writeln!(said, "{report:?}");
            said
        })
}

/// A letter whose code the file's map calls a space, beside a letter that draws.
#[test]
fn a_glyph_nothing_reads_is_said_where_its_code_reads_as_a_space() {
    let said = said_of("BT /F1 12 Tf 20 60 Td <00240025> Tj ET", "1000 0 d0");
    assert!(said.contains("glyph 37 is a composite glyph"), "{said}");
    assert!(said.contains("and 1 of the code(s)"), "{said}");
}

/// The same letter shown by a Type 3 glyph description.
#[test]
fn a_glyph_nothing_reads_is_said_where_a_glyph_description_shows_it() {
    let said = said_of(
        "BT /T3 12 Tf 20 60 Td (a) Tj ET",
        "1000 0 d0 BT /F1 1000 Tf <00240025> Tj ET",
    );
    assert!(said.contains("glyph 37 is a composite glyph"), "{said}");
}

/// A page that shows only what the program draws says nothing of its font.
#[test]
fn a_page_whose_glyphs_are_read_says_nothing() {
    let said = said_of("BT /F1 12 Tf 20 60 Td <0024> Tj ET", "1000 0 d0");
    assert_eq!(said, "");
}
