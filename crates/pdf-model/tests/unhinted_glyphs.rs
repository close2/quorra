//! A glyph of a hint-reliant TrueType program whose own instructions fail is drawn from its stated
//! outline and named in the page's report, with the font, the glyph and the interpreter's reason;
//! a glyph whose instructions run says nothing (ADR 3894).
//!
//! The program is the hint-reliant construction of ADR 0727's witness reduced to one glyph, a
//! 300-unit square under the family name `DFKai-SB`, which `skrifa`'s `require_interpreter` reads.
//! Its own instructions either move one corner up a tenth of an em or are `SHPIX` alone, which the
//! TrueType instruction set has pop a count and a point from what is here an empty stack.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "test code: a malformed fixture should fail loudly, and its sums are offsets inside a \
              program of a few hundred bytes"
)]

use std::fmt::Write as _;

use pdf_syntax::Document;

/// A minimal `sfnt` whose glyph 1, reached by code `0x41` through a (1, 0) `cmap`, carries
/// `instructions` as its own program; `fpgm` is prepended verbatim when given.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "a fixture builder over a font of two glyphs: every quantity is a few hundred"
)]
fn instructed_sfnt_running(family: &str, fpgm: &[u8], instructions: &[u8]) -> Vec<u8> {
    let be16 = |v: i32| (v as i16).to_be_bytes();

    let mut head = Vec::new();
    head.extend_from_slice(&0x0001_0000_u32.to_be_bytes()); // version
    head.extend_from_slice(&[0; 8]); // fontRevision, checkSumAdjustment
    head.extend_from_slice(&0x5F0F_3CF5_u32.to_be_bytes()); // magic
    head.extend_from_slice(&be16(0)); // flags
    head.extend_from_slice(&be16(1000)); // unitsPerEm
    head.extend_from_slice(&[0; 16]); // created, modified
    for v in [100, 100, 400, 500] {
        head.extend_from_slice(&be16(v)); // xMin, yMin, xMax, yMax
    }
    head.extend_from_slice(&be16(0)); // macStyle
    head.extend_from_slice(&be16(8)); // lowestRecPPEM
    head.extend_from_slice(&be16(2)); // fontDirectionHint
    head.extend_from_slice(&be16(1)); // indexToLocFormat: long
    head.extend_from_slice(&be16(0)); // glyphDataFormat

    let mut maxp = Vec::new();
    maxp.extend_from_slice(&0x0001_0000_u32.to_be_bytes());
    for v in [2, 8, 1, 0, 0, 2, 4, 8, 8, 0, 32, 32, 0, 0] {
        maxp.extend_from_slice(&be16(v));
    }

    let mut hhea = Vec::new();
    hhea.extend_from_slice(&0x0001_0000_u32.to_be_bytes());
    for v in [800, -200, 0, 500, 0, 0, 500, 1, 0, 0, 0, 0, 0, 0, 0, 2] {
        hhea.extend_from_slice(&be16(v));
    }

    let mut hmtx = Vec::new();
    for _ in 0..2 {
        hmtx.extend_from_slice(&be16(500));
        hmtx.extend_from_slice(&be16(0));
    }

    // One (1, 0) format 0 subtable mapping code 0x41 to glyph 1.
    let mut cmap = Vec::new();
    cmap.extend_from_slice(&be16(0)); // version
    cmap.extend_from_slice(&be16(1)); // one subtable
    cmap.extend_from_slice(&be16(1)); // platform: Macintosh
    cmap.extend_from_slice(&be16(0)); // encoding: Roman
    cmap.extend_from_slice(&12_u32.to_be_bytes()); // offset
    cmap.extend_from_slice(&be16(0)); // format 0
    cmap.extend_from_slice(&be16(262)); // length
    cmap.extend_from_slice(&be16(0)); // language
    let mut codes = [0_u8; 256];
    codes[0x41] = 1;
    cmap.extend_from_slice(&codes);

    let mut glyph = Vec::new();
    glyph.extend_from_slice(&be16(1)); // one contour
    for v in [100, 100, 400, 400] {
        glyph.extend_from_slice(&be16(v)); // bounds
    }
    glyph.extend_from_slice(&be16(3)); // endPtsOfContours
    glyph.extend_from_slice(&be16(instructions.len() as i32));
    glyph.extend_from_slice(instructions);
    glyph.extend_from_slice(&[0x01; 4]); // four on-curve points, long deltas
    for delta in [100, 300, 0, -300] {
        glyph.extend_from_slice(&be16(delta)); // x
    }
    for delta in [100, 0, 300, 0] {
        glyph.extend_from_slice(&be16(delta)); // y
    }

    let mut loca = Vec::new();
    for offset in [0_u32, 0, glyph.len() as u32] {
        loca.extend_from_slice(&offset.to_be_bytes()); // glyph 0 is empty
    }

    // Format 0, one record: the family name, Macintosh Roman, English.
    let name_bytes = family.as_bytes();
    let mut name = Vec::new();
    for v in [0, 1, 18, 1, 0, 0, 1, name_bytes.len() as i32, 0] {
        name.extend_from_slice(&be16(v));
    }
    name.extend_from_slice(name_bytes);

    let mut tables: Vec<([u8; 4], Vec<u8>)> = vec![
        (*b"cmap", cmap),
        (*b"glyf", glyph),
        (*b"head", head),
        (*b"hhea", hhea),
        (*b"hmtx", hmtx),
        (*b"loca", loca),
        (*b"maxp", maxp),
        (*b"name", name),
    ];
    if !fpgm.is_empty() {
        tables.insert(1, (*b"fpgm", fpgm.to_vec()));
    }

    let mut out = Vec::new();
    out.extend_from_slice(&0x0001_0000_u32.to_be_bytes());
    out.extend_from_slice(&(tables.len() as u16).to_be_bytes());
    out.extend_from_slice(&[0; 6]); // binary-search hints, which nothing reads
    let directory = 12 + 16 * tables.len();
    let mut body = Vec::new();
    for (tag, data) in &tables {
        out.extend_from_slice(tag);
        out.extend_from_slice(&0_u32.to_be_bytes());
        out.extend_from_slice(&((directory + body.len()) as u32).to_be_bytes());
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        body.extend_from_slice(data);
        while body.len() % 4 != 0 {
            body.push(0);
        }
    }
    out.extend_from_slice(&body);
    out
}

/// One page showing `A` through `/F1`, a symbolic TrueType font embedding the program whose glyph
/// runs `instructions`.
fn page(instructions: &[u8]) -> Document {
    let program = instructed_sfnt_running("DFKai-SB", &[], instructions);
    let content = "BT /F1 48 Tf 100 100 Td (AA) Tj ET";
    let objects: Vec<Vec<u8>> = vec![
        b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_vec(),
        b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".to_vec(),
        b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
          /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>\nendobj\n"
            .to_vec(),
        format!(
            "4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n",
            content.len()
        )
        .into_bytes(),
        b"5 0 obj\n<< /Type /Font /Subtype /TrueType /BaseFont /DFKai-SB /FirstChar 65 \
          /LastChar 65 /Widths [500] /FontDescriptor 6 0 R >>\nendobj\n"
            .to_vec(),
        b"6 0 obj\n<< /Type /FontDescriptor /FontName /DFKai-SB /Flags 4 \
          /FontBBox [0 0 1000 1000] /ItalicAngle 0 /Ascent 800 /Descent -200 \
          /CapHeight 700 /StemV 80 /FontFile2 7 0 R >>\nendobj\n"
            .to_vec(),
        [
            format!("7 0 obj\n<< /Length {} >>\nstream\n", program.len()).into_bytes(),
            program,
            b"\nendstream\nendobj\n".to_vec(),
        ]
        .concat(),
    ];
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for object in &objects {
        offsets.push(out.len());
        out.extend_from_slice(object);
    }
    let xref_at = out.len();
    let size = offsets.len() + 1;
    let mut trailer = format!("xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(trailer, "{offset:010} 00000 n ");
    }
    let _ = write!(
        trailer,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.extend_from_slice(trailer.as_bytes());
    Document::open(out).expect("the fixture opens")
}

/// Page one's reports, as the corpus gate prints them, and how many commands it drew.
fn interpreted(document: &Document) -> (String, usize) {
    let page = pdf_model::Pages::new(document)
        .get(0)
        .expect("the fixture has a page");
    let interpretation = pdf_model::interpret(document, &page);
    (
        format!("{:?}", interpretation.unsupported),
        interpretation.display_list.commands().len(),
    )
}

/// SVTCA\[y]; PUSHB\[0] 0 (the point); PUSHW\[0] 6400 (100 units in `F26Dot6`); SHPIX.
const MOVES_A_CORNER: [u8; 7] = [0x00, 0xB0, 0x03, 0xB8, 0x19, 0x00, 0x38];

/// `SHPIX` with nothing on the stack.
const FAILS: [u8; 1] = [0x38];

#[test]
fn a_glyph_whose_instructions_fail_is_drawn_from_its_outline_and_named() {
    let document = page(&FAILS);
    let (reported, drawn) = interpreted(&document);
    assert!(
        reported.contains("font 5 0 R: the instructions of glyph 1 do not run ("),
        "the report names the font and the glyph: {reported}"
    );
    assert!(
        reported.contains("so it is drawn from its outline unhinted; 1 glyph(s) of the program"),
        "and counts the glyphs drawn so: {reported}"
    );
    // Both glyphs are drawn, from the outline `glyf` states (`pdf_font`'s own test measures it).
    assert_eq!(drawn, interpreted(&page(&MOVES_A_CORNER)).1);
    assert!(drawn > 0);
    let logged: Vec<&str> = document
        .repairs()
        .into_iter()
        .map(|repair| repair.class.name)
        .collect();
    assert_eq!(logged, ["font/truetype-glyph-instructions-failed"]);
    // It is drawn, so the report is a remark: the ledger holds nothing the page lacks.
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("the fixture has a page");
    let (_, ledger) = pdf_model::content::interpret_ledgered(&document, &page);
    assert!(ledger.undrawn().is_empty(), "{:?}", ledger.undrawn());
}

#[test]
fn a_glyph_whose_instructions_run_says_nothing() {
    let document = page(&MOVES_A_CORNER);
    let (reported, _) = interpreted(&document);
    assert!(
        !reported.contains("instructions of glyph"),
        "the page says nothing about its font's instructions: {reported}"
    );
    assert!(document.repairs().is_empty(), "{:?}", document.repairs());
}
