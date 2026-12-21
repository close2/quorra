//! A TrueType program that departs from the sfnt format only in its font directory is written with
//! the directory both texts derive from its tables, every table's bytes kept, and one that departs
//! inside a table is refused by its departure (`doc/adr/7557`); but for a composite's flag bit 4,
//! cleared (`doc/adr/7621`), and `cmap`'s record order, sorted where no glyph a code reaches
//! changes (`doc/adr/7622`).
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
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::prelude::{LocationRef, Size};
use skrifa::raw::TableProvider;
use skrifa::{FontRef, GlyphId, MetadataProvider};

use super::{
    Authorisations, Conforming, Decision, LIBERATION_SANS, LIBERATION_SANS_ADVANCES, Level, Loss,
    Losses, Rewrite, Target, Verdict, conversion, convert, decision, holds, stream,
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
/// conforms and its program holds `expected`'s tables byte for byte and draws as the source's did,
/// every glyph of it.
fn converted(source: &[u8], expected: &[u8]) {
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
            tables(expected),
            "every table keeps its bytes"
        );
        assert_eq!(
            usize::try_from(length1).expect("a length"),
            after.len(),
            "Table 125's Length1 is the program's length"
        );
        assert_eq!(drawn(&written), drawn(&font));
        assert_eq!(outlines(&after), outlines(&before), "every glyph's outline");
    }
}

/// Records a glyph's outline as the commands drawn.
#[derive(Default)]
struct Commands(Vec<String>);

impl OutlinePen for Commands {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.push(format!("M{x} {y}"));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.0.push(format!("L{x} {y}"));
    }

    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.0.push(format!("Q{cx0} {cy0} {x} {y}"));
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.0.push(format!("C{cx0} {cy0} {cx1} {cy1} {x} {y}"));
    }

    fn close(&mut self) {
        self.0.push("Z".to_owned());
    }
}

/// Every glyph of `program`, unhinted at its own units, as the commands its outline draws.
fn outlines(program: &[u8]) -> Vec<Vec<String>> {
    let font = FontRef::new(program).expect("an sfnt");
    let glyphs = font.outline_glyphs();
    (0..font.maxp().expect("maxp").num_glyphs())
        .map(|glyph| {
            let mut commands = Commands::default();
            if let Some(outline) = glyphs.get(GlyphId::new(u32::from(glyph))) {
                outline
                    .draw(
                        DrawSettings::unhinted(Size::unscaled(), LocationRef::default()),
                        &mut commands,
                    )
                    .expect("the glyph draws");
            }
            commands.0
        })
        .collect()
}

#[test]
fn the_shipped_face_follows_both_texts() {
    // The witness the departures below are made from: each test's departure is its only one.
    assert!(pdf_font::sfnt_conformance::judge(LIBERATION_SANS).conforms());
}

#[test]
fn checksums_left_at_zero_are_summed_and_every_table_keeps_its_bytes() {
    converted(&a_page(&unsummed()), &unsummed());
}

#[test]
fn records_out_of_tag_order_are_written_in_it() {
    converted(&a_page(&unsorted()), &unsorted());
}

/// The big-endian word at `at` of `bytes`.
fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([
        *bytes.get(at).expect("a field"),
        *bytes.get(at.saturating_add(1)).expect("a field"),
    ])
}

/// Where Liberation Sans's table `tag` starts.
fn table_at(tag: [u8; 4]) -> usize {
    records(LIBERATION_SANS)
        .into_iter()
        .find(|(t, ..)| *t == tag)
        .map(|(_, _, offset, _)| offset)
        .expect("the face has the table")
}

/// Liberation Sans with bit 4 set in the first component flag word of its first composite glyph,
/// as one of ADR 7429's 37 programs states it.
pub(super) fn with_component_bit_4() -> Vec<u8> {
    let (head, loca, glyf) = (table_at(*b"head"), table_at(*b"loca"), table_at(*b"glyf"));
    let long = u16_at(LIBERATION_SANS, head.saturating_add(50)) == 1;
    let start = |glyph: usize| -> usize {
        if long {
            let at = loca.saturating_add(glyph.saturating_mul(4));
            (usize::from(u16_at(LIBERATION_SANS, at)) << 16)
                | usize::from(u16_at(LIBERATION_SANS, at.saturating_add(2)))
        } else {
            usize::from(u16_at(
                LIBERATION_SANS,
                loca.saturating_add(glyph.saturating_mul(2)),
            ))
            .saturating_mul(2)
        }
    };
    let glyphs = usize::from(u16_at(
        LIBERATION_SANS,
        table_at(*b"maxp").saturating_add(4),
    ));
    let composite = (0..glyphs)
        .map(|glyph| glyf.saturating_add(start(glyph)))
        .find(|&at| u16_at(LIBERATION_SANS, at) == 0xFFFF)
        .expect("the face has a composite glyph");
    let mut program = LIBERATION_SANS.to_vec();
    // The first component's flag word is the description's byte 10, its bit 4 in the low byte.
    let low = program
        .get_mut(composite.saturating_add(11))
        .expect("the flag word");
    *low |= 0x10;
    program
}

/// Both `glyf` pages have component flag bit 4 set to zero and give it no meaning: cleared, every
/// other byte of the face kept and every glyph drawn as before.
#[test]
fn a_component_flag_with_bit_4_set_is_cleared_and_every_glyph_draws_as_before() {
    converted(&a_page(&with_component_bit_4()), LIBERATION_SANS);
}

/// Liberation Sans with two of its `cmap` encoding records exchanged.
fn records_exchanged(one: usize, other: usize) -> Vec<u8> {
    let cmap = table_at(*b"cmap");
    let record = |index: usize| {
        let at = cmap
            .saturating_add(4)
            .saturating_add(index.saturating_mul(8));
        at..at.saturating_add(8)
    };
    let mut program = LIBERATION_SANS.to_vec();
    let first = program.get(record(one)).expect("a record").to_vec();
    let second = program.get(record(other)).expect("a record").to_vec();
    program
        .get_mut(record(one))
        .expect("a record")
        .copy_from_slice(&second);
    program
        .get_mut(record(other))
        .expect("a record")
        .copy_from_slice(&first);
    program
}

/// Liberation Sans lists (0, 3), (1, 0) and (3, 1), the first and last naming one format 4
/// subtable. With those two exchanged the records are out of the order both `cmap` pages give
/// them, and sorted the face is the shipped one again: the shared subtable is the first asked in
/// turn either way, so no code reaches another glyph.
#[test]
fn cmap_records_out_of_order_are_sorted_and_every_glyph_draws_as_before() {
    converted(&a_page(&records_exchanged(0, 2)), LIBERATION_SANS);
}

/// With (1, 0) listed first, a code asked of every subtable in turn reaches the Mac Roman
/// subtable before the Unicode one, and sorted it would reach the Unicode one first: code 0xC4 is
/// `ƒ` to one and `Ä` to the other. The order is kept as the program's, and the file refused by
/// the code.
#[test]
fn cmap_records_whose_sort_changes_a_glyph_asked_in_turn_are_refused() {
    let (report, output) = convert(
        &a_page(&records_exchanged(0, 1)),
        Target::Two(Level::B),
        Authorisations::default(),
    );
    assert!(output.is_none(), "refused");
    let Decision::Refused(because) = decision(&report, ROW) else {
        panic!("{:?}", decision(&report, ROW));
    };
    let cause = because
        .cause()
        .map_or_else(String::new, ToString::to_string);
    assert!(cause.contains("would change the glyph code"), "{cause}");
}

/// Liberation Sans with its format 4 subtable's `searchRange`, `entrySelector` and
/// `rangeShift` written as zeros. Both `cmap` pages derive the three from `segCountX2`, so the
/// restatement writes them so and the face is the shipped one again, every glyph drawn as before.
#[test]
fn format_4_search_fields_other_than_derived_are_derived_and_every_glyph_draws_as_before() {
    let cmap = table_at(*b"cmap");
    let records = usize::from(u16_at(LIBERATION_SANS, cmap.saturating_add(2)));
    let subtable = (0..records)
        .map(|index| {
            cmap.saturating_add(4)
                .saturating_add(index.saturating_mul(8))
        })
        .find(|&record| u16_at(LIBERATION_SANS, record) == 3)
        .map(|record| {
            let offset = u16_at(LIBERATION_SANS, record.saturating_add(6));
            cmap.saturating_add(usize::from(offset))
        })
        .expect("a (3, 1) record");
    assert_eq!(u16_at(LIBERATION_SANS, subtable), 4, "a format 4 subtable");
    let mut program = LIBERATION_SANS.to_vec();
    program
        .get_mut(subtable.saturating_add(8)..subtable.saturating_add(14))
        .expect("the search fields")
        .copy_from_slice(&[0; 6]);
    converted(&a_page(&program), LIBERATION_SANS);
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

#[test]
fn a_program_decoded_only_in_part_that_no_face_replaces_is_refused_as_that() {
    // ISO 32000-2 §9.9 embeds a program "as data contained in a PDF stream object", and a stream
    // cut inside a stored block hands over the front of one (ADR 2619). The page selects the font
    // and shows nothing in it, so no face is embedded in its place, and the directory the judge
    // finds broken is where the bytes stop rather than one the producer wrote: the refusal says
    // so, never naming the byte the data ran out at as the producer's departure.
    let whole = super::cut_program::zlib_stored(LIBERATION_SANS);
    let cut = whole.get(..4096).expect("the face is far longer");
    let source = Conforming {
        resources: "/Font << /F1 6 0 R >>".to_owned(),
        contents: Some((String::new(), b"BT /F1 48 Tf ET".to_vec())),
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
            &format!(
                "/Filter /FlateDecode /Length {} /Length1 {}",
                cut.len(),
                LIBERATION_SANS.len()
            ),
            cut,
        )],
        ..Conforming::part_two()
    }
    .build();
    let target = Target::Two(Level::B);
    assert!(
        holds(&source, target)
            .failures()
            .any(|judgement| judgement.id == ROW)
    );
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(output.is_none(), "refused");
    let Decision::Refused(because) = decision(&report, ROW) else {
        panic!("{:?}", decision(&report, ROW));
    };
    assert!(
        because.sentence().contains("decodes only in part"),
        "{because:?}"
    );
    assert!(because.cause().is_none(), "{because:?}");
}

/// Where Liberation Sans's (1, 0) format 6 `cmap` subtable starts, and the `entryCount` it states.
fn macintosh_roman(program: &[u8]) -> (usize, u16) {
    let (_, _, cmap, _) = records(program)
        .into_iter()
        .find(|(tag, ..)| tag == b"cmap")
        .expect("a cmap table");
    let count = usize::from(u16_at(program, cmap.saturating_add(2)));
    (0..count)
        .map(|index| {
            cmap.saturating_add(4)
                .saturating_add(index.saturating_mul(8))
        })
        .find(|&record| {
            (
                u16_at(program, record),
                u16_at(program, record.saturating_add(2)),
            ) == (1, 0)
        })
        .map(|record| {
            let offset = program
                .get(record.saturating_add(4)..record.saturating_add(8))
                .and_then(|bytes| bytes.try_into().ok())
                .map(u32::from_be_bytes)
                .expect("the record's offset");
            let at = cmap.saturating_add(usize::try_from(offset).expect("small"));
            assert_eq!(
                u16_at(program, at),
                6,
                "Liberation Sans's (1, 0) subtable is format 6"
            );
            (at, u16_at(program, at.saturating_add(8)))
        })
        .expect("a (1, 0) record")
}

/// Liberation Sans with its (1, 0) format 6 subtable stating 100 entries past the ones its
/// `length` holds, `issue7544.pdf`'s shape (ADR 8159).
fn format_six_past_its_bytes() -> Vec<u8> {
    let mut program = LIBERATION_SANS.to_vec();
    let (at, held) = macintosh_roman(LIBERATION_SANS);
    program
        .get_mut(at.saturating_add(8)..at.saturating_add(10))
        .expect("entryCount")
        .copy_from_slice(&held.saturating_add(100).to_be_bytes());
    program
}

/// A page showing CID 36 in an `Identity-H` font over a `CIDFontType2` whose `/CIDToGIDMap`
/// stream sends it to glyph 36, Liberation Sans's `A`, and whose `/FontFile2` is `program`.
fn a_page_mapped_by_stream(program: &[u8]) -> Vec<u8> {
    let entries: Vec<u8> = (0..=36_u16)
        .flat_map(|cid| if cid == 36 { 36_u16 } else { 0 }.to_be_bytes())
        .collect();
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td <0024> Tj ET".to_vec(),
        )),
        objects: vec![
            "<< /Type /Font /Subtype /Type0 /BaseFont /LiberationSans /Encoding /Identity-H \
             /DescendantFonts [7 0 R] >>"
                .to_owned(),
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /LiberationSans /CIDSystemInfo << \
             /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 8 0 R \
             /DW 1000 /W [36 [667]] /CIDToGIDMap 10 0 R >>"
                .to_owned(),
            "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 4 /FontBBox [-543 -303 \
             1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 /CapHeight 716 /StemV 80 \
             /FontFile2 9 0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![
            stream(&format!("/Length {0} /Length1 {0}", program.len()), program),
            stream(&format!("/Length {}", entries.len()), &entries),
        ],
        ..Conforming::part_two()
    }
    .build()
}

/// The program the `CIDFontType2` under font 6 embeds, decoded.
fn descendant_program(bytes: &[u8]) -> Vec<u8> {
    let held = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let font = held
        .get(ObjectId::new(6, 0))
        .as_dict()
        .cloned()
        .expect("the font object");
    let descendant = held
        .get_key(&font, "DescendantFonts")
        .as_array()
        .and_then(|fonts| fonts.first().cloned())
        .map(|first| held.resolve(&first))
        .and_then(|first| first.as_dict().cloned())
        .expect("a descendant");
    let descriptor = held
        .get_key(&descendant, "FontDescriptor")
        .as_dict()
        .cloned()
        .expect("a descriptor");
    let Object::Stream(program) = held.get_key(&descriptor, "FontFile2") else {
        panic!("a FontFile2 stream");
    };
    held.decoded_stream_data(&program)
        .expect("the program decodes")
        .to_vec()
}

/// A2501: a (1, 0) format 6 subtable stating entries its bytes do not hold, in a program only a
/// `CIDFontType2` with a `/CIDToGIDMap` stream embeds, is written with `entryCount` as the entries
/// held at the loss `unheld-cmap-entries`, which an unauthorised conversion is refused over;
/// authorised, the output conforms at both parts, the subtable states the count its bytes hold,
/// and every other table keeps its bytes (ADR 8333).
#[test]
fn a_format_6_past_its_bytes_no_reader_consults_is_held_at_the_loss_unheld_cmap_entries() {
    let source = a_page_mapped_by_stream(&format_six_past_its_bytes());
    let failed: Vec<&str> = holds(&source, Target::Two(Level::B))
        .failures()
        .map(|failed| failed.id)
        .collect();
    assert!(failed.contains(&ROW), "{failed:?}");
    let lost = Losses::one(Loss::UnheldCmapEntries);
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    assert!(
        output.is_none(),
        "an unauthorised loss stops the conversion"
    );
    assert_eq!(
        decision(&report, ROW),
        Decision::Unauthorised {
            losses: lost,
            rewrite: Rewrite::SfntFontFormatFollowed
        }
    );
    let authorised = Authorisations {
        unheld_cmap_entries: true,
        ..Authorisations::default()
    };
    let (_, held) = macintosh_roman(LIBERATION_SANS);
    for target in [
        Target::Two(Level::B),
        Target::Four(pdf_archive::Flavour::Plain),
    ] {
        let (report, output) = convert(&source, target, authorised);
        assert_eq!(
            decision(&report, ROW),
            Decision::Authorised {
                losses: lost,
                rewrite: Rewrite::SfntFontFormatFollowed
            }
        );
        let output = output.expect("written");
        let verdict = holds(&output, target);
        assert_eq!(verdict.verdict(), Verdict::Conforms, "{}", verdict.render());
        let after = descendant_program(&output);
        assert!(pdf_font::sfnt_conformance::judge(&after).conforms());
        let (at, stated) = macintosh_roman(&after);
        assert_eq!(stated, held, "entryCount is the entries the bytes hold");
        assert_eq!(
            usize::from(u16_at(&after, at.saturating_add(2))),
            10 + 2 * usize::from(held),
            "length is the bytes those entries take"
        );
        assert_eq!(
            tables(&after),
            tables(LIBERATION_SANS),
            "every table keeps its bytes"
        );
    }
}

/// The same program under a simple TrueType font, whose glyphs §9.6.5.4 reaches through the
/// program's `cmap`, is refused as before: A2501 restates only a subtable no reader consults.
#[test]
fn a_format_6_past_its_bytes_a_simple_font_reads_stays_refused() {
    let (report, output) = convert(
        &a_page(&format_six_past_its_bytes()),
        Target::Two(Level::B),
        Authorisations {
            unheld_cmap_entries: true,
            ..Authorisations::default()
        },
    );
    assert!(output.is_none(), "refused");
    let Decision::Refused(because) = decision(&report, ROW) else {
        panic!("{:?}", decision(&report, ROW));
    };
    let cause = because
        .cause()
        .map_or_else(String::new, ToString::to_string);
    assert!(cause.contains("format 6"), "{cause}");
}
