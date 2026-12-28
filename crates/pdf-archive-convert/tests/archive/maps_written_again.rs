//! A `/ToUnicode` written again keeps every character this reader reads by the producer's (ISO
//! 32000-2 §9.10.3; ADRs 10278 and 10279).
//!
//! The clause defines a `beginbfrange` entry only while the last byte of its destination stays at or
//! below 255, and leaves the codes after that undefined. A reader may count on for them, and this one
//! does (ADR 10218), from the entry itself. So a map written again has to leave them undefined and still
//! hold an entry to count on from. The fonts here are embedded with a program that names no glyph,
//! as a subset in a composite font is, so nothing else in the file names a code.

use super::every_loss_stated::converted_with_statement;
use super::statement::{holds_fact, stated};
use super::*;

const FOUR: Target = Target::Four(Flavour::Plain);
const VALUES: &str = "fonts/to-unicode-values-are-usable";

/// Liberation Sans with its `cmap` and `post` tables under tags nobody reads.
pub(super) fn nameless_program() -> Vec<u8> {
    let mut program = LIBERATION_SANS.to_vec();
    let tables = usize::from(u16::from_be_bytes([program[4], program[5]]));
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

/// A page showing `codes` in an `Identity-H` font over `program`, every CID of which draws glyph 36
/// but those in `unnamed`, which draw glyph 1, the empty one no `cmap` names. The font's `/ToUnicode`
/// is the first of `maps`, each a dictionary's further entries and the map's sections, objects 11 on.
pub(super) fn a_font_mapped(
    codes: &[u16],
    unnamed: &[u16],
    program: &[u8],
    maps: &[(&str, &str)],
    base: Conforming,
) -> Vec<u8> {
    let mut glyphs = Vec::new();
    let (mut widths, mut shown) = (String::new(), String::new());
    for cid in 0..=codes.iter().copied().max().unwrap_or(0) {
        let glyph: u16 = if unnamed.contains(&cid) { 1 } else { 36 };
        glyphs.extend_from_slice(&glyph.to_be_bytes());
    }
    for code in codes {
        let width = if unnamed.contains(code) { 0 } else { 667 };
        write!(widths, "{code} [{width}] ").expect("a String takes it");
        write!(shown, "{code:04X}").expect("a String takes it");
    }
    let mut binary_objects = vec![
        stream(&format!("/Length {}", program.len()), program),
        stream(&format!("/Length {}", glyphs.len()), &glyphs),
    ];
    binary_objects.extend(maps.iter().map(|(entries, sections)| {
        let map = format!(
            "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
             /CMapName /Test def\n/CMapType 2 def\n\
             1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n{sections}\n\
             endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n"
        );
        stream(&format!("{entries} /Length {}", map.len()), map.as_bytes())
    }));
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            format!("/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td <{shown}> Tj ET").into_bytes(),
        )),
        objects: vec![
            "<< /Type /Font /Subtype /Type0 /BaseFont /Counted /Encoding /Identity-H \
             /DescendantFonts [7 0 R] /ToUnicode 11 0 R >>"
                .to_owned(),
            format!(
                "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Counted /CIDSystemInfo \
                 << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 8 0 R \
                 /DW 1000 /W [{widths}] /CIDToGIDMap 10 0 R >>"
            ),
            "<< /Type /FontDescriptor /FontName /Counted /Flags 4 \
             /FontBBox [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 \
             /CapHeight 716 /StemV 80 /FontFile2 9 0 R >>"
                .to_owned(),
        ],
        binary_objects,
        ..base
    }
    .build()
}

/// The text a reader takes from page one.
pub(super) fn text(bytes: &[u8]) -> String {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("a page");
    pdf_model::interpret(&document, &page).text
}

pub(super) fn ranges(lines: &str) -> String {
    let count = lines.lines().count();
    format!("{count} beginbfrange\n{lines}\nendbfrange")
}

fn chars(lines: &str) -> String {
    let count = lines.lines().count();
    format!("{count} beginbfchar\n{lines}\nendbfchar")
}

/// `source` converts to `target` at `authorised`, and the archive reads as the source does, `wanted`,
/// with no character said to be unknown.
fn reads_alike(source: &[u8], target: Target, authorised: Authorisations, wanted: &str) -> Vec<u8> {
    assert_eq!(text(source), wanted, "the source");
    let (report, output) = convert(source, target, authorised);
    let output = written(&report, output);
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(text(&output), wanted, "{target}: {}", derived_cmap(&output));
    assert_eq!(drawn(source), drawn(&output));
    assert_eq!(conversion(&report).unknown_characters, []);
    output
}

/// A range that is split around a placeholder counts on to the producer's own end, wherever the
/// placeholder stands before the last code the clause defines, and beside other statements.
#[test]
fn a_range_split_around_a_placeholder_counts_on_to_the_producers_end() {
    let nameless = nameless_program();
    for (codes, sections, wanted) in [
        // The placeholder at the start: the identity map of a text layer.
        (
            &[0x41, 0x101, 0xAC00][..],
            ranges("<0000> <FFFF> <0000>"),
            "A\u{101}\u{AC00}",
        ),
        // In the middle, U+FFFE at code 0x000E, the last defined code after it.
        (
            &[0x01, 0x10],
            ranges("<0000> <01FF> <FFF0>"),
            "\u{FFF1}\u{10000}",
        ),
        // Beside a character of its own for a code of the count, which comes first.
        (
            &[0x41, 0x101, 0x102],
            format!(
                "{}\n{}",
                chars("<0102> <0058>"),
                ranges("<0000> <FFFF> <0000>")
            ),
            "A\u{101}X",
        ),
        // Beside an array that holds a placeholder of its own.
        (
            &[0x01, 0x03, 0x210],
            ranges("<0001> <0003> [<0041> <FEFF> <0043>]\n<0010> <07FF> <AC00>"),
            "AC\u{AE00}",
        ),
    ] {
        let source = a_font_mapped(
            codes,
            &[],
            &nameless,
            &[("", &sections)],
            Conforming::default(),
        );
        reads_alike(&source, FOUR, Authorisations::default(), wanted);
    }
}

/// A map written as one with the map it is based on counts on as the two did, the map on top first.
#[test]
fn a_map_written_as_one_with_its_base_counts_on_as_the_two_did() {
    let nameless = nameless_program();
    let own = ranges("<0200> <04FF> <AC00>");
    let base = ranges("<0000> <FFFF> <0000>");
    let source = a_font_mapped(
        &[0x41, 0x101, 0x310],
        &[],
        &nameless,
        &[("/UseCMap 12 0 R", &own), ("", &base)],
        Conforming::default(),
    );
    reads_alike(&source, FOUR, Authorisations::default(), "A\u{101}\u{AD10}");
}

/// A damaged map is written as this reader read it, and the count is part of what it read: of a range
/// to one character and of one to a sequence.
#[test]
fn a_damaged_map_written_as_read_counts_on() {
    let nameless = nameless_program();
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::FontMapsAsRead);
    let sections = format!(
        "{}\n{}",
        chars("<0005> <D800>"),
        ranges("<0010> <02FF> <0041>\n<0300> <04FF> <00660041>")
    );
    for (target, base) in [
        (Target::Two(Level::B), Conforming::part_two()),
        (FOUR, Conforming::default()),
    ] {
        let source = a_font_mapped(
            &[0x10, 0x110, 0x300, 0x410],
            &[],
            &nameless,
            &[("", &sections)],
            base,
        );
        reads_alike(&source, target, authorised, "A\u{141}fAf\u{151}");
    }
}

/// ISO 32000-2 §9.10.3 bounds no chain of maps based on one another, and this reader follows one to a
/// depth of its own. What a map past that depth says of a code is the producer's statement of its
/// character, so a map written again for another code of the font, one with a placeholder, says it too and
/// does not say that it is unknown.
#[test]
fn a_character_named_past_the_depth_of_the_chain_is_written() {
    let nameless = nameless_program();
    let first = chars("<0041> <0041>\n<0006> <0000>");
    let last = chars("<0005> <0042>");
    let bases: Vec<String> = (12..19)
        .map(|next| format!("/UseCMap {next} 0 R"))
        .collect();
    let mut maps: Vec<(&str, &str)> = bases
        .iter()
        .map(|base| (base.as_str(), first.as_str()))
        .collect();
    maps.push(("", &last));
    let source = a_font_mapped(
        &[0x41, 0x05, 0x06],
        &[],
        &nameless,
        &maps,
        Conforming::part_two(),
    );
    assert!(!text(&source).contains('B'), "the reader stops before it");
    let target = Target::Two(Level::U);
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::UnknownCharacter);
    let (report, output) = convert(&source, target, authorised);
    let output = written(&report, output);
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(text(&output), "AB\u{FFFD}", "{}", derived_cmap(&output));
    assert_eq!(drawn(&source), drawn(&output));
    let [font] = conversion(&report).unknown_characters.as_slice() else {
        panic!("one font: {}", conversion(&report).render());
    };
    assert_eq!((font.unknown, font.codes), (1, 3));
}

/// Where one of the codes left without a character by the producer's map is named by the program, the
/// map is written from every source, and what no source names counts on in it as well.
#[test]
fn a_map_written_from_every_source_counts_on_for_the_codes_none_names() {
    let source = a_font_mapped(
        &[0x10, 0x11, 0x210],
        &[0x210],
        LIBERATION_SANS,
        &[("", &ranges("<0010> <07FF> <0000>"))],
        Conforming::default(),
    );
    assert_eq!(text(&source), "\0\u{1}\u{200}");
    let (report, output) = convert(&source, FOUR, Authorisations::default());
    let output = written(&report, output);
    assert_eq!(holds(&output, FOUR).verdict(), Verdict::Conforms);
    assert_eq!(text(&output), "A\u{1}\u{200}", "{}", derived_cmap(&output));
    assert_eq!(conversion(&report).unknown_characters, []);
}

/// U+FEFF ends in 255, so a range that reaches it at the last code it defines has no code left to
/// count on from: an entry begun later would define what the producer's leaves undefined. The codes
/// after it lose the character this reader counted on to. That is the loss `unknown-character` at part
/// 4 as it is at part 2, asked of the profile and said with the font and the count.
#[test]
fn a_count_with_no_code_left_to_begin_from_is_a_loss_that_is_said() {
    let nameless = nameless_program();
    let font = |program: &[u8], base| {
        a_font_mapped(
            &[0x01, 0x30, 0x31],
            &[],
            program,
            &[("", &ranges("<0000> <01FF> <FEF0>"))],
            base,
        )
    };
    let source = font(&nameless, Conforming::default());
    assert_eq!(text(&source), "\u{FEF1}\u{FF20}\u{FF21}");
    let losses = Losses::one(Loss::UnknownCharacter);
    let rewrite = Rewrite::ToUnicode;
    // Nothing accepted: the loss asked for is the one that keeps the character (ADR 10626).
    let (report, output) = convert(&source, FOUR, Authorisations::default());
    assert_eq!(
        decision(&report, VALUES),
        Decision::Unauthorised {
            losses: Losses::one(Loss::CountedCharacter),
            rewrite
        }
    );
    assert!(output.is_none());

    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::UnknownCharacter);
    let (report, output) = convert(&source, FOUR, authorised);
    assert_eq!(
        decision(&report, VALUES),
        Decision::Authorised { losses, rewrite }
    );
    let output = written(&report, output);
    assert_eq!(holds(&output, FOUR).verdict(), Verdict::Conforms);
    assert_eq!(drawn(&source), drawn(&output));
    assert_eq!(mapped(&output, &[0x30, 0x31]), [None, None]);
    let said = conversion(&report);
    let [font_said] = said.unknown_characters.as_slice() else {
        panic!("one font: {}", said.render());
    };
    assert_eq!(
        (font_said.font.as_str(), font_said.unknown, font_said.codes),
        ("Counted", 2, 3)
    );
    assert!(font_said.left_out);
    assert!(
        said.render().contains(&font_said.describe()),
        "{}",
        said.render()
    );
    assert!(
        !said.render().contains("each mapped to U+FFFD"),
        "{}",
        said.render()
    );
    let packet = String::from_utf8(document_packet(&output)).expect("UTF-8");
    assert!(
        packet.contains(&font_said.describe()) && packet.contains("loss unknown-character"),
        "{packet}"
    );

    let (report, output, statement) = converted_with_statement(&source, FOUR);
    let page = stated(&output, &statement);
    assert!(
        holds_fact(
            &page,
            "Character counted on to: Counted: 2 of the 3 codes shown in it"
        ),
        "{page}"
    );
    assert_eq!(conversion(&report).unknown_characters.len(), 1);

    // The program names the glyph: a reader has the character by it, before and after.
    let named = font(LIBERATION_SANS, Conforming::default());
    reads_alike(&named, FOUR, Authorisations::default(), "\u{FEF1}AA");
}
