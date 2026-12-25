//! A `/ToUnicode` range that counts past the last byte 255 of its destination, read back from a
//! page (ISO 32000-2 §9.10.3, §9.10.2; ADR 10218).
//!
//! Producers of Korean documents write such ranges: `<2338> <23FC> <B204>` in a subset of Gulim.
//! The words a reader of the file searches for lie on both sides of the bound. The fixtures here
//! have the shape of two corpus files whose words this tree once lost, `bug1627427_reduced.pdf`
//! and `PDFBOX-5350`, and stand in the ordinary suite because the corpora do not.
#![expect(
    clippy::expect_used,
    reason = "a fixture that does not build or open fails its test"
)]

use pdf_syntax::Document;
use std::fmt::Write as _;

/// A face with an outline for each code shown.
const PROGRAM: &[u8] = include_bytes!("../../../data/standard-fonts/LiberationSans-Regular.ttf");

/// The one range of the fixtures: code 1 is U+AC00, the first Hangul syllable, and each code
/// after it the next. The destination's last byte is 0, so §9.10.3 defines codes 0x0001 to 0x0100.
const RANGE: &str = "1 beginbfrange <0001> <08FF> <AC00> endbfrange";

/// U+AC00, U+B354 and U+B4EF by [`RANGE`]: the second and the third past what the clause defines.
const SHOWN: &str = "<0001075508F0>";

/// [`PROGRAM`] with its `cmap` and `post` tables under tags nobody reads, as a subset in a
/// composite font is written: it draws, and it names no glyph.
fn program_without_names() -> Vec<u8> {
    let mut program = PROGRAM.to_vec();
    let tables = usize::from(u16::from_be_bytes([PROGRAM[4], PROGRAM[5]]));
    for record in program[12..]
        .as_chunks_mut::<16>()
        .0
        .iter_mut()
        .take(tables)
    {
        match &record[..4] {
            b"cmap" => record[..4].copy_from_slice(b"cmaq"),
            b"post" => record[..4].copy_from_slice(b"posu"),
            _ => {}
        }
    }
    program
}

/// One stream object's body.
fn stream(dictionary: &str, bytes: &[u8]) -> Vec<u8> {
    let mut body = format!("<< {dictionary} /Length {} >>\nstream\n", bytes.len()).into_bytes();
    body.extend_from_slice(bytes);
    body.extend_from_slice(b"\nendstream");
    body
}

/// [`read_back_of`] the codes of [`SHOWN`].
fn read_back(ranges: &str, program: Option<&[u8]>) -> String {
    read_back_of(SHOWN, ranges, program)
}

/// The text of a page that shows `codes` in an `Identity-H` font whose map is `ranges`, over
/// `program`, or over none at all.
fn read_back_of(codes: &str, ranges: &str, program: Option<&[u8]>) -> String {
    let map = format!(
        "/CIDInit /ProcSet findresource begin 12 dict begin begincmap\n\
         /CMapName /Counted def /CMapType 2 def\n\
         1 begincodespacerange <0000> <FFFF> endcodespacerange\n{ranges}\n\
         endcmap CMapName currentdict /CMap defineresource pop end end"
    );
    let file = program.map_or("", |_| "/FontFile2 9 0 R");
    let descriptor = format!(
        "<< /Type /FontDescriptor /FontName /Counted /Flags 4 /FontBBox [-203 -303 1050 910] \
         /ItalicAngle 0 /Ascent 728 /Descent -210 /CapHeight 688 /StemV 80 {file} >>"
    );
    let content = format!("BT /F1 12 Tf 20 60 Td {codes} Tj ET");
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
          /Resources << /Font << /F1 4 0 R >> >> /Contents 8 0 R >>"
            .to_vec(),
        b"<< /Type /Font /Subtype /Type0 /BaseFont /Counted /Encoding /Identity-H \
          /DescendantFonts [5 0 R] /ToUnicode 7 0 R >>"
            .to_vec(),
        b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Counted /CIDToGIDMap /Identity \
          /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> \
          /FontDescriptor 6 0 R /DW 1000 >>"
            .to_vec(),
        descriptor.into_bytes(),
        stream("", map.as_bytes()),
        stream("", content.as_bytes()),
    ];
    objects.extend(program.map(|program| stream(&format!("/Length1 {}", program.len()), program)));

    text_of(&objects)
}

/// The text of page one of a file of `objects`, numbered from 1, the catalogue first.
fn text_of(objects: &[Vec<u8>]) -> String {
    let mut file = b"%PDF-1.7\n".to_vec();
    let mut table = format!(
        "0 {}\n0000000000 65535 f \n",
        objects.len().saturating_add(1)
    );
    for (number, object) in (1..).zip(objects) {
        let _ = writeln!(table, "{:010} 00000 n ", file.len());
        file.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        file.extend_from_slice(object);
        file.extend_from_slice(b"\nendobj\n");
    }
    let at = file.len();
    file.extend_from_slice(
        format!(
            "xref\n{table}trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n",
            objects.len().saturating_add(1)
        )
        .as_bytes(),
    );
    let document = Document::open(file).expect("the fixture opens");
    assert!(!document.was_recovered(), "every offset is exact");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    pdf_model::interpret(&document, &page).text
}

/// ISO 32000-2 §9.10.3 calls the codes past the bound undefined and §9.10.2 ends by letting a
/// processor choose where its methods fail. This one chooses the character the range counts on
/// to, so that the word is whole.
#[test]
fn a_word_past_the_bound_of_its_range_is_read_whole() {
    assert_eq!(
        read_back(RANGE, Some(&program_without_names())),
        "\u{AC00}\u{B354}\u{B4EF}"
    );
}

/// The same where the file embeds no program, and the characters are what a stand-in face is
/// asked for.
#[test]
fn a_word_past_the_bound_is_read_whole_without_a_program() {
    assert_eq!(read_back(RANGE, None), "\u{AC00}\u{B354}\u{B4EF}");
}

/// What the file does state of a code comes before the count: a second range that defines it, and
/// the name its program gives the glyph.
#[test]
fn what_the_file_states_of_a_code_comes_before_the_count() {
    let stated = "2 beginbfrange <0001> <08FF> <AC00> <0755> <0755> <0041> endbfrange";
    assert_eq!(
        read_back(stated, Some(&program_without_names())),
        "\u{AC00}A\u{B4EF}"
    );
    // U+ACFF ends in 255, so the clause defines code 1 alone. Code 0x24 is glyph 36, which the
    // program calls `A`.
    assert_eq!(
        read_back_of(
            "<00010024>",
            "1 beginbfrange <0001> <08FF> <ACFF> endbfrange",
            Some(PROGRAM)
        ),
        "\u{ACFF}A"
    );
}

/// A Type 3 font takes the same choice, before the code read as a character: its glyph is called
/// `/shape`, which no list names, and code 0x42 is counted on to U+0100.
#[test]
fn a_type_3_font_reads_the_count_too() {
    let text = text_of(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
          /Resources << /Font << /F1 4 0 R >> >> /Contents 7 0 R >>"
            .to_vec(),
        b"<< /Type /Font /Subtype /Type3 /FontBBox [0 0 750 750] /FontMatrix [0.001 0 0 0.001 0 0] \
          /CharProcs << /shape 5 0 R >> /Encoding << /Differences [65 /shape /shape] >> \
          /FirstChar 65 /LastChar 66 /Widths [750 750] /ToUnicode 6 0 R >>"
            .to_vec(),
        stream("", b"750 0 d0 0 0 700 700 re f"),
        stream("", b"1 beginbfrange <41> <42> <00FF> endbfrange"),
        stream("", b"BT /F1 12 Tf 20 60 Td (AB) Tj ET"),
    ]);
    assert_eq!(text, "\u{FF}\u{100}");
}
