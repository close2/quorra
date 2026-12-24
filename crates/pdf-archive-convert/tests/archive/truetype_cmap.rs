//! A rendered TrueType font whose codes reach their glyphs by a route this reader chose is
//! converted by restating the route in the program (`doc/adr/2520`).
//!
//! ISO 32000-2 §9.6.5.4 lets a processor "supply a mapping of its choosing" for a code the
//! font's encoding and program leave open, and ISO 19005-2 section 6.2.11.6 and ISO 19005-4
//! section 6.2.10.6 withdraw that licence. The conversion therefore writes the glyph this reader
//! drew into the program's `cmap` as the symbolic route §9.6.5.4 describes, and the tests hold it
//! to the three things that make that a restatement and not a change: the glyph every code
//! reaches is the glyph it reached, the output conforms, and the content stream is the
//! producer's bytes.
use std::fmt::Write as _;

use pdf_font::{Code, LoadedFont};
use pdf_syntax::object::{Dictionary, Object};
use pdf_syntax::{Document, Limits};

use super::{
    Authorisations, Conforming, Decision, Flavour, LIBERATION_SANS, Level, Loss, Rewrite, Target,
    Verdict, conversion, convert, convert_with_plan, decision, holds, stream,
};

const DIFFERENCES: &str = "fonts/non-symbolic-truetype-differences-are-listed-names";
const NEEDS_UNICODE: &str = "fonts/non-symbolic-truetype-differences-need-the-unicode-cmap";
const MAPS_EVERY_CODE: &str = "fonts/non-symbolic-truetype-program-maps-every-code";

/// Table 121's bit position 3, the Symbolic flag, and bit position 6, the Nonsymbolic one.
const SYMBOLIC: i64 = 4;
const NONSYMBOLIC: i64 = 32;

/// The font object the fixtures draw with.
fn font_of(held: &Document) -> Dictionary {
    held.get(pdf_syntax::object::ObjectId::new(6, 0))
        .as_dict()
        .cloned()
        .expect("the font object")
}

/// The glyph each of the 256 codes reaches in the one font of `bytes`, as this reader loads it.
fn glyphs_of(bytes: &[u8]) -> Vec<Option<u16>> {
    let held = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let font = LoadedFont::load(&held, &font_of(&held), "").expect("the font loads");
    assert!(!font.is_substituted(), "the program is the document's own");
    (0..=u8::MAX)
        .map(|byte| font.glyph_index(Code::single_byte(byte)))
        .collect()
}

/// [`glyphs_of`] for the font the first page names `F1`, wherever the file numbers it: a page a
/// conversion composed around an annotation's appearance takes new numbers ahead of the font.
fn glyphs_of_f1(bytes: &[u8]) -> Vec<Option<u16>> {
    let held = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&held).get(0).expect("a page");
    let resources = held.get_key(&page.dict, "Resources");
    let fonts = held.get_key(resources.as_dict().expect("resources"), "Font");
    let font = held.get_key(fonts.as_dict().expect("a font resource"), "F1");
    let font = LoadedFont::load(&held, font.as_dict().expect("the font"), "").expect("it loads");
    assert!(!font.is_substituted(), "the program is the document's own");
    (0..=u8::MAX)
        .map(|byte| font.glyph_index(Code::single_byte(byte)))
        .collect()
}

/// The (platform, encoding) record of each subtable the program of the font in `bytes` carries.
fn cmap_records(bytes: &[u8]) -> Vec<(u16, u16)> {
    let held = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let font = font_of(&held);
    let descriptor = held
        .get_key(&font, "FontDescriptor")
        .as_dict()
        .cloned()
        .expect("the descriptor");
    let Object::Stream(program) = held.get_key(&descriptor, "FontFile2") else {
        panic!("the program is a stream");
    };
    let program = held.decoded_stream_data(&program).expect("it decodes");
    let byte = |at: usize| program[at];
    let word = |at: usize| u16::from_be_bytes([byte(at), byte(at.saturating_add(1))]);
    let long =
        |at: usize| u32::from_be_bytes([0, 1, 2, 3].map(|step| byte(at.saturating_add(step))));
    // The sfnt directory's records are sixteen bytes from the twelfth; a `cmap` table's records
    // are eight bytes from the fourth.
    let record =
        |first: usize, size: usize, index: usize| first.saturating_add(size.saturating_mul(index));
    let cmap = (0..usize::from(word(4)))
        .map(|index| record(12, 16, index))
        .find(|at| {
            (0..4)
                .map(|step| byte(at.saturating_add(step)))
                .eq(*b"cmap")
        })
        .map(|at| usize::try_from(long(at.saturating_add(8))).expect("an offset"))
        .expect("the program has a cmap");
    (0..usize::from(word(cmap.saturating_add(2))))
        .map(|index| {
            let at = record(cmap.saturating_add(4), 8, index);
            (word(at), word(at.saturating_add(2)))
        })
        .collect()
}

/// The descriptor flags and the dictionary's `/Encoding` presence, as written.
fn flags_and_encoding(bytes: &[u8]) -> (i64, bool) {
    let held = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let font = font_of(&held);
    let descriptor = held
        .get_key(&font, "FontDescriptor")
        .as_dict()
        .cloned()
        .expect("the descriptor");
    (
        held.get_key(&descriptor, "Flags")
            .as_integer()
            .expect("flags"),
        font.get("Encoding").is_some(),
    )
}

/// A page showing `AB` in one TrueType font whose dictionary states `first` to `last` widths,
/// `encoding`, and whose descriptor states `flags` and the program `program`.
fn a_page_in_a_truetype_font(
    flags: &str,
    encoding: &str,
    program: &[u8],
    codes: (u8, u8),
) -> Vec<u8> {
    let (first, last) = codes;
    let widths = vec!["667"; usize::from(last.saturating_sub(first)).saturating_add(1)].join(" ");
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (AB) Tj ET".to_vec(),
        )),
        objects: vec![
            format!(
                "<< /Type /Font /Subtype /TrueType /BaseFont /LiberationSans /FirstChar {first} \
                 /LastChar {last} /Widths [{widths}] /FontDescriptor 7 0 R {encoding} >>"
            ),
            format!(
                "<< /Type /FontDescriptor /FontName /LiberationSans /Flags {flags} /FontBBox \
                 [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 /CapHeight 716 \
                 /StemV 80 /FontFile2 8 0 R >>"
            ),
        ],
        binary_objects: vec![stream(&format!("/Length {}", program.len()), program)],
        ..Conforming::part_two()
    }
    .build()
}

/// The glyph name the fixtures give the code of `A`: the program's `post` table names a glyph so,
/// the Adobe Glyph List does not, and the reader reaches that glyph by the program's own names,
/// which ISO 19005-2 section 6.2.11.6 withdraws.
const NAME_OUTSIDE_THE_LIST: &str = "nonmarkingreturn";

/// A font whose `Differences` names, for the code of `A`, a glyph outside the Adobe Glyph List.
fn a_font_naming_a_glyph_outside_the_list() -> Vec<u8> {
    a_page_in_a_truetype_font(
        "32",
        &format!(
            "/Encoding << /Type /Encoding /BaseEncoding /WinAnsiEncoding /Differences [65 \
             /{NAME_OUTSIDE_THE_LIST}] >>"
        ),
        LIBERATION_SANS,
        (65, 66),
    )
}

#[test]
fn a_difference_naming_no_glyph_in_the_list_is_restated_in_the_program() {
    let source = a_font_naming_a_glyph_outside_the_list();
    let before = glyphs_of(&source);
    assert!(
        before[65].is_some(),
        "the name reaches a glyph by the program's post table"
    );
    assert!(before[65].is_some());
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    let failed: Vec<&str> = holds(&source, Target::Two(Level::B))
        .failures()
        .map(|failed| failed.id)
        .collect();
    assert!(failed.contains(&DIFFERENCES), "{failed:?}");
    assert!(matches!(
        decision(&report, DIFFERENCES),
        Decision::Stated {
            rewrite: Rewrite::TrueTypeCmapRestated,
            ..
        }
    ));
    let output = output.unwrap_or_else(|| {
        panic!(
            "{:?}\n{:?}\n{:?}",
            conversion(&report).achieved,
            report.report.refused,
            report.report.warnings
        )
    });
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert_eq!(
        glyphs_of(&output),
        before,
        "every code reaches the glyph it reached"
    );
    // `doc/questions/A48`'s condition: the file's own history names the clause and the font.
    let packet = String::from_utf8(super::document_packet(&output)).expect("the packet is UTF-8");
    assert!(
        packet.contains("ISO 19005-2 section 6.2.11.6")
            && packet.contains("TrueType font(s) now carries the Macintosh Roman (1, 0)")
            && packet.contains("fonts, in the source's object numbering, 6 0 R"),
        "{packet}"
    );
    let (flags, encoding) = flags_and_encoding(&output);
    assert_eq!(flags & SYMBOLIC, SYMBOLIC, "the font is the symbolic one");
    assert_eq!(flags & NONSYMBOLIC, 0);
    assert!(!encoding, "a symbolic font states no /Encoding");
    assert_eq!(
        cmap_records(&output),
        vec![(1, 0), (3, 0)],
        "the Macintosh Roman and the Microsoft Symbol subtables, in the order the Manual sorts them"
    );
}

/// A page showing `AB` (codes 65 and 66) in a non-symbolic TrueType font over `WinAnsiEncoding`
/// whose `/Differences` array is `differences`, with a `/ToUnicode` stating `stated`'s characters.
///
/// The names the fixtures use are in neither the Adobe Glyph List nor the program's `post` table,
/// so this reader reaches each such code's glyph through the `/ToUnicode` (ADR 1943) — a mapping
/// of its choosing, which is what both rows of ISO 19005-2 section 6.2.11.6 see.
fn a_font_with_differences_and_a_to_unicode(differences: &str, stated: &[(u8, u32)]) -> Vec<u8> {
    let mut chars = String::new();
    for (code, character) in stated {
        // §9.10.3's destination is UTF-16BE, so two characters are eight digits, "00660069".
        let width = format!("{character:x}").len().div_ceil(4).saturating_mul(4);
        write!(chars, "<{code:02x}> <{character:0width$x}> ").expect("writing to a String");
    }
    let cmap = format!(
        "/CIDInit /ProcSet findresource begin 12 dict begin begincmap \
         1 begincodespacerange <00> <ff> endcodespacerange \
         {} beginbfchar {chars}endbfchar endcmap CMapName currentdict /CMap defineresource pop \
         end end",
        stated.len()
    );
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (AB) Tj ET".to_vec(),
        )),
        objects: vec![
            format!(
                "<< /Type /Font /Subtype /TrueType /BaseFont /LiberationSans /FirstChar 65 \
                 /LastChar 67 /Widths [667 667 667] /FontDescriptor 7 0 R /Encoding << /Type \
                 /Encoding /BaseEncoding /WinAnsiEncoding /Differences [{differences}] >> \
                 /ToUnicode 9 0 R >>"
            ),
            "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 32 /FontBBox \
             [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 /CapHeight 716 \
             /StemV 80 /FontFile2 8 0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![
            stream(
                &format!("/Length {}", LIBERATION_SANS.len()),
                LIBERATION_SANS,
            ),
            stream(&format!("/Length {}", cmap.len()), cmap.as_bytes()),
        ],
        ..Conforming::part_two()
    }
    .build()
}

/// The `/Differences` array the one font of `bytes` states, as `(code, name)` pairs.
fn differences_of(bytes: &[u8]) -> Vec<(i64, String)> {
    let held = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let font = font_of(&held);
    let encoding = held.get_key(&font, "Encoding");
    let array = held.get_key(
        encoding.as_dict().expect("an encoding dictionary"),
        "Differences",
    );
    let mut pairs = Vec::new();
    let mut next = 0_i64;
    for item in array.as_array().expect("an array") {
        match held.resolve(item) {
            Object::Integer(code) => next = code,
            Object::Name(name) => {
                pairs.push((next, String::from_utf8_lossy(name.as_bytes()).into_owned()));
                next = next.saturating_add(1);
            }
            other => panic!("not a Differences item: {other:?}"),
        }
    }
    pairs
}

#[test]
fn a_difference_outside_the_list_is_named_by_its_stated_character() {
    // ISO 19005-2 section 6.2.11.6's third paragraph: a non-symbolic TrueType font states a
    // Differences array only where every name in it is in the Adobe Glyph List. The file's own
    // ToUnicode says code 65 is U+0041, code 66 U+0042 and the unshown code 67 U+0043, and the
    // program's (3, 1) subtable maps each to the glyph this reader drew, so the list's own names
    // put every code on ISO 32000-2 §9.6.5.4's route with the program untouched (ADR 8309,
    // ADR 1942's construction widened). Code 67 is renamed though no page shows it, because the
    // row asks of every name the array states.
    let source = a_font_with_differences_and_a_to_unicode(
        "65 /qzA /qzB /qzC",
        &[(65, 0x41), (66, 0x42), (67, 0x43)],
    );
    let failed: Vec<&str> = holds(&source, Target::Two(Level::B))
        .failures()
        .map(|failed| failed.id)
        .collect();
    assert!(failed.contains(&DIFFERENCES), "{failed:?}");
    let before = glyphs_of(&source);
    assert!(before[65].is_some() && before[66].is_some(), "{before:?}");
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    let decided = decision(&report, DIFFERENCES);
    assert!(
        matches!(
            decided,
            Decision::Stated {
                rewrite: Rewrite::StandardRouteNames,
                ..
            }
        ),
        "{decided:?}"
    );
    let output = output.unwrap_or_else(|| panic!("{:?}", report.report.refused));
    super::for_verapdf("differences-named-by-to-unicode-2b.pdf", &output);
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert_eq!(
        differences_of(&output),
        vec![
            (65, "A".to_owned()),
            (66, "B".to_owned()),
            (67, "C".to_owned())
        ],
        "each name is the list's own for the character the ToUnicode states"
    );
    assert_eq!(
        glyphs_of(&output),
        before,
        "every code reaches the glyph it reached"
    );
    let (flags, encoding) = flags_and_encoding(&output);
    assert_eq!(
        flags & NONSYMBOLIC,
        NONSYMBOLIC,
        "the font stays non-symbolic"
    );
    assert!(encoding, "and keeps its encoding");
    assert_eq!(
        cmap_records(&output),
        cmap_records(&source),
        "the program is not touched"
    );
}

#[test]
fn a_difference_whose_glyph_no_listed_character_reaches_is_restated_in_the_program() {
    // The construction's own limit (ADR 8309, ADR 8382): U+E000 is a private-use character the
    // Adobe Glyph List names nothing for, and Liberation Sans's glyph 665, which its post table
    // names `uniF004` and ISO 32000-2 §9.6.5.4's last resort draws for that name, is mapped from
    // no character at all in the program's (3, 1) subtable. No listed name reaches it by the
    // route, so the names keep their refusal and the restated cmap (ADR 2520) answers the row.
    let source =
        a_font_with_differences_and_a_to_unicode("65 /uniF004 /qzB", &[(65, 0xE000), (66, 0x42)]);
    let before = glyphs_of(&source);
    assert_eq!(before[65], Some(665), "{before:?}");
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    let decided = decision(&report, DIFFERENCES);
    assert!(
        matches!(
            decided,
            Decision::Stated {
                rewrite: Rewrite::TrueTypeCmapRestated,
                ..
            }
        ),
        "{decided:?}"
    );
    let output = output.unwrap_or_else(|| panic!("{:?}", report.report.refused));
    assert_eq!(glyphs_of(&output), before);
}

#[test]
fn a_difference_whose_to_unicode_states_a_ligature_is_named_by_the_programs_own_character() {
    // ISO 19005-2 section 6.2.11.6's third paragraph again, where the ToUnicode states two
    // characters for code 65, "fi", so no one character names its glyph (ADR 8309's limit).
    // Liberation Sans names glyph 661 `uniFB01` in its post table, which ISO 32000-2 §9.6.5.4
    // reaches only as the route's last resort since the name is not in the list, and its own
    // (3, 1) subtable maps U+FB01 to that glyph. The list's name for U+FB01 is `fi`, and §9.6.5.4's
    // route takes `fi` through U+FB01 to glyph 661, the glyph drawn. §9.10.2's first method still
    // takes the code's text from the ToUnicode, so the text stays "fi" (ADR 8382).
    let source = a_font_with_differences_and_a_to_unicode(
        "65 /uniFB01 /qzB",
        &[(65, 0x0066_0069), (66, 0x42)],
    );
    let failed: Vec<&str> = holds(&source, Target::Two(Level::B))
        .failures()
        .map(|failed| failed.id)
        .collect();
    assert!(failed.contains(&DIFFERENCES), "{failed:?}");
    let before = glyphs_of(&source);
    assert_eq!(before[65], Some(661), "{before:?}");
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    let decided = decision(&report, DIFFERENCES);
    assert!(
        matches!(
            decided,
            Decision::Stated {
                rewrite: Rewrite::StandardRouteNames,
                ..
            }
        ),
        "{decided:?}"
    );
    let output = output.unwrap_or_else(|| panic!("{:?}", report.report.refused));
    super::for_verapdf("differences-named-by-the-program-2b.pdf", &output);
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert_eq!(
        differences_of(&output),
        vec![(65, "fi".to_owned()), (66, "B".to_owned())],
        "the ligature's code takes the list's name for the program's own character"
    );
    assert_eq!(
        glyphs_of(&output),
        before,
        "every code reaches the glyph it reached"
    );
    assert_eq!(
        cmap_records(&output),
        cmap_records(&source),
        "the program is not touched"
    );
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("output");
    let font = LoadedFont::load(&document, &font_of(&document), "").expect("loads");
    let mut text = String::new();
    font.text(Code::single_byte(65), &mut text);
    assert_eq!(text, "fi", "the code's text is the ToUnicode's still");
}

/// The program the `cmap` restatement writes is its source's with a `cmap` of the conversion's,
/// so a departure inside another table comes with it: a composite's flag bit 4, which the sfnt
/// format's answer clears in the program as written, not in the source (`doc/adr/7621`).
#[test]
fn a_restated_programs_reserved_component_bit_is_cleared_too() {
    let source = a_page_in_a_truetype_font(
        "32",
        &format!(
            "/Encoding << /Type /Encoding /BaseEncoding /WinAnsiEncoding /Differences [65 \
             /{NAME_OUTSIDE_THE_LIST}] >>"
        ),
        &super::sfnt_format_followed::with_component_bit_4(),
        (65, 66),
    );
    let before = glyphs_of(&source);
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    assert!(matches!(
        decision(&report, DIFFERENCES),
        Decision::Stated {
            rewrite: Rewrite::TrueTypeCmapRestated,
            ..
        }
    ));
    assert_eq!(
        decision(&report, "fonts/sfnt-programs-follow-their-format"),
        Decision::Mechanical(Rewrite::SfntFontFormatFollowed)
    );
    let output = output.unwrap_or_else(|| {
        panic!(
            "{:?}\n{:?}",
            conversion(&report).achieved,
            report.report.refused
        )
    });
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert_eq!(
        glyphs_of(&output),
        before,
        "every code reaches the glyph it reached"
    );
    assert_eq!(cmap_records(&output), vec![(1, 0), (3, 0)]);
}

#[test]
fn the_content_stream_is_the_producers_bytes() {
    let source = a_font_naming_a_glyph_outside_the_list();
    let (_, output) = convert(
        &source,
        Target::Four(Flavour::Plain),
        Authorisations::default(),
    );
    let output = output.expect("part 4 converts the same font");
    let text = |bytes: &[u8]| {
        String::from_utf8_lossy(bytes).contains("/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (AB) Tj ET")
    };
    assert!(
        text(&source) && text(&output),
        "the page's marks are unchanged"
    );
    assert_eq!(glyphs_of(&output), glyphs_of(&source));
}

/// The program of Liberation Sans with a `cmap` of the Macintosh Roman subtable alone, so that
/// it carries no Microsoft Unicode (3, 1) subtable, mapping `A` and `B` as the original does.
pub(super) fn liberation_without_a_unicode_subtable() -> Vec<u8> {
    let held =
        Document::open_with_limits(a_font_naming_a_glyph_outside_the_list(), Limits::DEFAULT)
            .expect("it opens");
    let font = LoadedFont::load(&held, &font_of(&held), "").expect("loads");
    let glyph = |byte: u8| {
        font.glyph_index(Code::single_byte(byte))
            .expect("the program has the glyph")
    };
    // Format 6: format, length, language, first code, count, then a glyph index each.
    let mut subtable = Vec::new();
    for word in [6u16, 14, 0, 65, 2, glyph(65), glyph(66)] {
        subtable.extend_from_slice(&word.to_be_bytes());
    }
    let mut table = Vec::new();
    for word in [0u16, 1, 1, 0] {
        table.extend_from_slice(&word.to_be_bytes());
    }
    table.extend_from_slice(&12u32.to_be_bytes());
    table.extend_from_slice(&subtable);
    pdf_font::embedding::with_tables(LIBERATION_SANS, &[(*b"cmap", table)])
        .expect("Liberation Sans is an sfnt")
}

#[test]
fn a_program_with_no_unicode_subtable_gets_the_two_subtables_too() {
    let program = liberation_without_a_unicode_subtable();
    let source = a_page_in_a_truetype_font(
        "32",
        "/Encoding << /Type /Encoding /BaseEncoding /WinAnsiEncoding /Differences [66 \
         /nonmarkingreturn] >>",
        &program,
        (65, 66),
    );
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    let failed: Vec<&str> = holds(&source, Target::Two(Level::B))
        .failures()
        .map(|failed| failed.id)
        .collect();
    assert!(
        failed.contains(&NEEDS_UNICODE) || failed.contains(&MAPS_EVERY_CODE),
        "{failed:?}"
    );
    let output = output.unwrap_or_else(|| {
        panic!(
            "{:?}\n{:?}\n{:?}",
            conversion(&report).achieved,
            report.report.refused,
            report.report.warnings
        )
    });
    assert_eq!(cmap_records(&source), vec![(1, 0)]);
    assert_eq!(cmap_records(&output), vec![(1, 0), (3, 0)]);
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert_eq!(glyphs_of(&output)[65..=66], glyphs_of(&source)[65..=66]);
}

/// How many places of one requirement `pdf_archive::Findings` keeps before it counts instead.
const MOST_PLACES_THE_CHECKER_KEEPS: usize = 32;

/// `count` fonts of one page, each with a descriptor of its own and every descriptor naming one
/// program, which is the document a hostile producer writes to have the program copied once for
/// each font.
fn fonts_sharing_one_program(count: usize) -> Vec<u8> {
    fonts_sharing(count, LIBERATION_SANS, false)
}

/// [`fonts_sharing_one_program`] with a program of the caller's choosing.
fn fonts_sharing(count: usize, program_bytes: &[u8], refused_font: bool) -> Vec<u8> {
    let mut objects = Vec::new();
    let mut resources = String::from("/Font << ");
    let mut marks = String::from("/CS0 cs 0 sc BT ");
    // Objects 6 onward: a font and its descriptor for each, then the one program.
    let program = count
        .saturating_mul(2)
        .saturating_add(6)
        .saturating_add(usize::from(refused_font));
    for index in 0..count {
        let font = index.saturating_mul(2).saturating_add(6);
        write!(resources, "/F{index} {font} 0 R ").expect("a string takes it");
        write!(marks, "/F{index} 12 Tf 10 100 Td (AB) Tj ").expect("a string takes it");
        objects.push(format!(
            "<< /Type /Font /Subtype /TrueType /BaseFont /LiberationSans /FirstChar 65 \
             /LastChar 66 /Widths [667 667] /FontDescriptor {} 0 R /Encoding << /Type /Encoding \
             /BaseEncoding /WinAnsiEncoding /Differences [65 /nonmarkingreturn] >> >>",
            font.saturating_add(1)
        ));
        objects.push(format!(
            "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 32 /FontBBox [-543 -303 \
             1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 /CapHeight 716 /StemV 80 \
             /FontFile2 {program} 0 R >>"
        ));
    }
    if refused_font {
        let font = count.saturating_mul(2).saturating_add(6);
        write!(resources, "/FN {font} 0 R ").expect("a string takes it");
        write!(marks, "/FN 12 Tf 10 100 Td (AB) Tj ").expect("a string takes it");
        // A composite font over a `CMap` neither embedded nor one of Table 116's fails a row the
        // table refuses by name (`fonts/cmap-embedded-or-predefined`), so the file is refused
        // whatever the TrueType fonts say.
        objects.push(
            "<< /Type /Font /Subtype /Type0 /BaseFont /LiberationSans /Encoding /NoSuchCMap \
             /DescendantFonts [null] >>"
                .to_owned(),
        );
    }
    resources.push_str(">> /ColorSpace << /CS0 [/CalGray << /WhitePoint [0.9505 1.0 1.089] >>] >>");
    marks.push_str("ET");
    Conforming {
        resources,
        contents: Some((String::new(), marks.into_bytes())),
        objects,
        binary_objects: vec![stream(
            &format!("/Length {}", program_bytes.len()),
            program_bytes,
        )],
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn fonts_past_the_places_the_checker_keeps_are_restated_too() {
    // The fonts restated are every object the requirement named, not the places a report keeps
    // (`doc/adr/2602`): one font past those places converts like the rest.
    let target = Target::Two(Level::B);
    for count in [
        MOST_PLACES_THE_CHECKER_KEEPS,
        MOST_PLACES_THE_CHECKER_KEEPS.saturating_add(1),
    ] {
        let source = fonts_sharing_one_program(count);
        let (report, output) = convert(&source, target, Authorisations::default());
        let output =
            output.unwrap_or_else(|| panic!("{count}: {:?}", conversion(&report).achieved));
        let held = holds(&output, target);
        assert_eq!(
            held.verdict(),
            Verdict::Conforms,
            "{count}: {}",
            held.render()
        );
    }
}

#[test]
fn programs_past_the_byte_budget_are_refused_with_their_own_sentence() {
    // The Liberation program without its (3, 1) subtable followed by 1.2 MiB of zeros (trailing
    // bytes no table names), shared by every font: the count of fonts is far under the checker's
    // 32 places, and the programs a conversion would copy are 1.2 MiB each, so 30 of them pass
    // the 32 MiB budget and 20 do not (`MAX_COPIED_BYTES`, ADR 2520 section 5). Without the
    // subtable the fonts fail a row only the restatement answers, which is where its sentence
    // stands; the Differences row is answered by names first, and where both refuse the names'
    // sentence is its reason (ADR 2590, ADR 8309).
    let mut padded = liberation_without_a_unicode_subtable();
    padded.resize(padded.len().saturating_add(1_258_291), 0);
    let target = Target::Two(Level::B);
    let within = fonts_sharing(20, &padded, false);
    let (report, output) = convert(&within, target, Authorisations::default());
    let output = output.unwrap_or_else(|| panic!("{:?}", conversion(&report).achieved));
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());

    let past = fonts_sharing(30, &padded, false);
    let (report, output) = convert(&past, target, Authorisations::default());
    let Decision::Refused(because) = decision(&report, NEEDS_UNICODE) else {
        panic!("programs past the budget keep the refusal");
    };
    assert!(
        because.sentence().contains("32 MiB of font program"),
        "{because:?}"
    );
    assert!(matches!(
        decision(&report, DIFFERENCES),
        Decision::Refused(_)
    ));
    assert!(output.is_none());
}

#[test]
fn a_font_row_that_names_no_picture_keeps_its_page_beside_an_annotation_a_picture_may_hold() {
    // `as-shown` names the picture at the forbidden annotations and at no font row (ADR 9870), so a
    // font fault in a page's own content keeps its refusal though the page before it, or the same
    // one, shows a Sound the picture could take.
    let mut padded = liberation_without_a_unicode_subtable();
    padded.resize(padded.len().saturating_add(1_258_291), 0);
    let target = Target::Two(Level::B);
    let alone = fonts_sharing(30, &padded, false);
    let page = String::from_utf8_lossy(&alone)
        .split_once("3 0 obj\n")
        .and_then(|(_, rest)| rest.split_once(">>\nendobj"))
        .map(|(page, _)| page.to_owned())
        .expect("the page is object 3");
    let sound = with_object_updated(
        &alone,
        3,
        &format!(
            "{page} /Annots [<< /Type /Annot /Subtype /Sound /Rect [100 30 140 70] /F 4 >>] >>"
        ),
    );
    for source in [alone, sound] {
        let mut plan = super::annotation_flags::shipped("as-shown", target);
        plan.authorised.program_redrawn = false;
        let (report, output) = convert_with_plan(&source, &plan);
        let text = conversion(&report).render();
        assert!(output.is_none(), "{text}");
        assert!(
            matches!(decision(&report, NEEDS_UNICODE), Decision::Refused(_)),
            "{text}"
        );
        assert_eq!(conversion(&report).photographed, [], "{text}");
    }
}

/// The row the composite font of [`fonts_sharing`]'s `refused_font` fails, which the table refuses
/// by name.
const CMAP_NAMED: &str = "fonts/cmap-embedded-or-predefined";

#[test]
fn a_font_rows_answer_does_not_wait_on_another_rows_refusal() {
    // A row's answer is its own clause read against the file. A file failing a row the table
    // refuses by name is refused all the same, and its TrueType font rows still say what this
    // conversion does for them, as they say it for the same fonts without that row (ADR 6597).
    let target = Target::Two(Level::B);
    let control = fonts_sharing(4, LIBERATION_SANS, false);
    let (report, _) = convert(&control, target, Authorisations::default());
    let answered = decision(&report, DIFFERENCES);
    assert!(
        matches!(
            answered,
            Decision::Stated {
                rewrite: Rewrite::TrueTypeCmapRestated,
                ..
            }
        ),
        "{answered:?}"
    );
    let refused_anyway = fonts_sharing(4, LIBERATION_SANS, true);
    let (report, output) = convert(&refused_anyway, target, Authorisations::default());
    assert_eq!(
        decision(&report, DIFFERENCES),
        answered,
        "{}",
        conversion(&report).render()
    );
    assert!(matches!(
        decision(&report, CMAP_NAMED),
        Decision::Refused(_)
    ));
    assert!(output.is_none(), "the named row still refuses the file");
}

/// [`a_font_naming_a_glyph_outside_the_list`] on a part 4 page, and with `clip` a Screen
/// annotation on it playing an embedded clip, the file `keep-media = "attach"` files (ADR 6574).
fn a_part_four_page_naming_a_glyph_outside_the_list(clip: bool) -> Vec<u8> {
    // Objects 6 and 7 are the font and its descriptor, 8 and 9 the annotation and the clip's file
    // specification; the binary objects follow: the program, then the clip and the appearance.
    let program = if clip { 10 } else { 8 };
    let mut objects = vec![
        format!(
            "<< /Type /Font /Subtype /TrueType /BaseFont /LiberationSans /FirstChar 65 \
             /LastChar 66 /Widths [667 667] /FontDescriptor 7 0 R /Encoding << /Type /Encoding \
             /BaseEncoding /WinAnsiEncoding /Differences [65 /{NAME_OUTSIDE_THE_LIST}] >> >>"
        ),
        format!(
            "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 32 /FontBBox [-543 -303 \
             1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 /CapHeight 716 /StemV 80 \
             /FontFile2 {program} 0 R >>"
        ),
    ];
    let mut binary_objects = vec![stream(
        &format!("/Length {}", LIBERATION_SANS.len()),
        LIBERATION_SANS,
    )];
    let mut page = String::new();
    if clip {
        page.push_str("/Annots [8 0 R]");
        objects.push(
            "<< /Type /Annot /Subtype /Screen /Rect [20 30 40 60] /F 4 /AP << /N 12 0 R >> \
             /A << /S /Rendition /OP 0 /AN 8 0 R /R << /S /MR /C << /S /MCD /CT (video/mp4) \
             /D 9 0 R >> >> >> >>"
                .to_owned(),
        );
        objects.push(
            "<< /Type /Filespec /F (clip.mp4) /UF (clip.mp4) /EF << /F 11 0 R /UF 11 0 R >> \
             /AFRelationship /Unspecified >>"
                .to_owned(),
        );
        binary_objects.push(stream(
            "/Type /EmbeddedFile /Subtype /video#2Fmp4 /Params << /ModDate \
             (D:20260101000000Z) >> /Length 8",
            b"\0\0\0\x18ftyp",
        ));
        binary_objects.push(stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 20 30] /Length 15",
            b"0 0 20 30 re f\n",
        ));
    }
    Conforming {
        page,
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (AB) Tj ET".to_vec(),
        )),
        objects,
        binary_objects,
        ..Conforming::default()
    }
    .build()
}

/// The font rows `source` fails at `target`.
fn font_rows_failed(source: &[u8], target: Target) -> Vec<&'static str> {
    holds(source, target)
        .failures()
        .map(|failed| failed.id)
        .filter(|id| id.starts_with("fonts/"))
        .collect()
}

#[test]
fn a_font_rows_answer_is_the_same_at_the_three_flavours() {
    // ISO 19005-4 sections 6.2.10.4.1, 6.2.10.6 and 6.2.10.9 bind every conforming file, and Annex
    // A.2 asks of a 4f file only an EmbeddedFiles key, so no font row's answer turns on the
    // flavour. This page embeds no file: at 4f Annex A.2's row refuses it, and its font rows say
    // what they say at 4 and 4e (ADR 6597).
    let source = a_part_four_page_naming_a_glyph_outside_the_list(false);
    let plain = Target::Four(Flavour::Plain);
    let rows = font_rows_failed(&source, plain);
    assert!(rows.contains(&DIFFERENCES), "{rows:?}");
    let (at_four, output) = convert(&source, plain, Authorisations::default());
    assert!(output.is_some(), "{}", conversion(&at_four).render());
    for target in [Target::Four(Flavour::E), Target::Four(Flavour::F)] {
        assert_eq!(font_rows_failed(&source, target), rows, "{target}");
        let (report, _) = convert(&source, target, Authorisations::default());
        for row in &rows {
            assert_eq!(
                decision(&report, row),
                decision(&at_four, row),
                "{target}: {row}\n{}",
                conversion(&report).render()
            );
        }
    }
}

#[test]
fn a_kept_clip_converts_a_restated_font_at_four_f() {
    // `keep-media = "attach"` answers Annex A.2's row with the clip the Screen annotation played,
    // so no row refuses this file at 4f, and its font is restated as it is at 4.
    let target = Target::Four(Flavour::F);
    let source = a_part_four_page_naming_a_glyph_outside_the_list(true);
    let before = glyphs_of_f1(&source);
    let (report, output) =
        convert_with_plan(&source, &super::media_clips::keeping_the_clip(target));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
        let path = std::path::Path::new(&directory).join("restated-font-kept-clip-4f.pdf");
        std::fs::write(path, &output).expect("the artifact is written");
    }
    assert!(matches!(
        decision(&report, DIFFERENCES),
        Decision::Stated {
            rewrite: Rewrite::TrueTypeCmapRestated,
            ..
        }
    ));
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert_eq!(
        glyphs_of_f1(&output),
        before,
        "every code reaches the glyph it reached"
    );
}

/// The row's whole case, in one place: its decision is the restatement, the output conforms, and
/// every code reaches the glyph it reached.
fn restated_and_unmoved(source: &[u8], row: &str) {
    let before = glyphs_of(source);
    let (report, output) = convert(source, Target::Two(Level::B), Authorisations::default());
    let decided = decision(&report, row);
    assert!(
        matches!(
            decided,
            Decision::Stated {
                rewrite: Rewrite::TrueTypeCmapRestated,
                ..
            }
        ),
        "{decided:?}"
    );
    let output = output
        .unwrap_or_else(|| panic!("{:?}\n{:?}", report.report.refused, report.report.warnings));
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    for (code, (after, before)) in glyphs_of(&output).iter().zip(&before).enumerate() {
        // A code on glyph 0 is left out of the table and held only to not reaching another glyph.
        if before.is_some_and(|glyph| glyph != 0) {
            assert_eq!(after, before, "code {code} keeps its glyph");
        } else {
            assert!(
                after.is_none() || *after == Some(0),
                "code {code} reached no glyph and reaches none now: {after:?}"
            );
        }
    }
}

#[test]
fn a_code_whose_standard_name_would_move_it_is_restated_where_the_narrow_rewrite_refuses() {
    // Code 0xE9 is `eacute` under `WinAnsiEncoding` and `Oslash` under `StandardEncoding` (Table
    // D.2, octal 351), so writing either admitted name over this file's encoding would move the
    // mark and the narrow rewrite refuses; the restated `cmap` states the glyph this reader drew
    // instead
    // (`Answer::OrStated`).
    let source = super::a_truetype_font("32", "/Encoding /StandardEncoding", Some("\\351"));
    restated_and_unmoved(
        &source,
        "fonts/non-symbolic-truetype-uses-a-standard-encoding",
    );
}

#[test]
fn a_code_the_file_names_no_character_for_is_restated_where_the_names_cannot_be_written() {
    // With no `/ToUnicode` the file does not say which character code 0 is, so no name can be
    // written for it and the standard-route row's own rewrite refuses; the restated `cmap` needs
    // no name.
    let source = super::a_truetype_code_no_step_reaches(false);
    restated_and_unmoved(
        &source,
        "fonts/truetype-codes-reach-glyphs-by-the-standard-route",
    );
}

/// A page showing `text` in one TrueType font the file does not embed: `/BaseFont` `base`,
/// descriptor flags `flags`, `encoding`, and the one width `width` for every code from `first`.
fn a_page_in_an_unembedded_truetype_font(
    (base, flags, encoding): (&str, &str, &str),
    (first, last, width): (u8, u8, &str),
    text: &str,
) -> Vec<u8> {
    let widths = vec![width; usize::from(last.saturating_sub(first)).saturating_add(1)].join(" ");
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            format!("/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td ({text}) Tj ET").into_bytes(),
        )),
        objects: vec![
            format!(
                "<< /Type /Font /Subtype /TrueType /BaseFont /{base} /FirstChar {first} \
                 /LastChar {last} /Widths [{widths}] /FontDescriptor 7 0 R {encoding} >>"
            ),
            format!(
                "<< /Type /FontDescriptor /FontName /{base} /Flags {flags} /FontBBox \
                 [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 /CapHeight 716 \
                 /StemV 80 >>"
            ),
        ],
        ..Conforming::part_two()
    }
    .build()
}

/// The losses embedding a face this program ships may incur, authorised as `at-least-a-scan`
/// authorises them.
fn faces_authorised() -> Authorisations {
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::MachineFace);
    authorised.authorise(Loss::SubstituteStretch);
    authorised
}

#[test]
fn a_font_the_file_did_not_embed_is_restated_over_the_face_the_conversion_embeds() {
    // ISO 32000-2 §9.6.5.4: a font whose Nonsymbolic flag is set reads a code through a table of
    // glyph names, and with no `/Encoding` entry code 0o361 is the base encoding's `ae`. The
    // conversion embeds the face this program ships for `Arial`, and ISO 19005-2 section
    // 6.2.11.6 then holds that program to the encoding rows the source failed: a non-symbolic
    // TrueType font states `MacRomanEncoding` or `WinAnsiEncoding`, and neither names `ae` at
    // 0o361. The restatement makes the font symbolic, its program's (1, 0) and (3, 0) subtables
    // sending the code to the glyph the shipped face's own code table gives it
    // (`doc/adr/2744`).
    let source =
        a_page_in_an_unembedded_truetype_font(("Arial", "32", ""), (241, 241, "889"), "\\361");
    let held = Document::open_with_limits(source.clone(), Limits::DEFAULT).expect("it opens");
    let shipped = pdf_font::standard::shipped_face(&held, &font_of(&held), "")
        .expect("this program ships a face for Arial");
    let drawn = shipped.glyph(241).expect("the face has the code's glyph");
    let row = "fonts/non-symbolic-truetype-uses-a-standard-encoding";
    let (report, output) = convert(&source, Target::Two(Level::B), faces_authorised());
    let decided = decision(&report, row);
    assert!(
        matches!(
            decided,
            Decision::Stated {
                rewrite: Rewrite::TrueTypeCmapRestated,
                ..
            }
        ),
        "{decided:?}"
    );
    let output = output
        .unwrap_or_else(|| panic!("{:?}\n{:?}", report.report.refused, report.report.warnings));
    let checked = holds(&output, Target::Two(Level::B));
    assert_eq!(checked.verdict(), Verdict::Conforms, "{}", checked.render());
    assert_eq!(
        conversion(&report).photographed,
        [] as [pdf_archive_convert::PhotographedPage; 0]
    );
    let (flags, encoding) = flags_and_encoding(&output);
    assert_eq!(flags & (SYMBOLIC | NONSYMBOLIC), SYMBOLIC);
    assert!(!encoding);
    assert_eq!(cmap_records(&output), vec![(1, 0), (3, 0)]);
    let glyphs = glyphs_of(&output);
    assert_eq!(
        glyphs[241],
        Some(drawn),
        "the code reaches the face's glyph"
    );
}

/// The same restatement over the face with the viewer's fitting written into it, which is what
/// a profile withholding `substitute-stretch` embeds (`doc/adr/2769`): the proof holds each glyph
/// of the embedded program to the shipped face's glyph scaled by the same writer, and the code
/// still reaches the face's glyph.
#[test]
fn a_font_the_file_did_not_embed_is_restated_over_the_face_carrying_its_fitting() {
    let source =
        a_page_in_an_unembedded_truetype_font(("Arial", "32", ""), (241, 241, "889"), "\\361");
    let held = Document::open_with_limits(source.clone(), Limits::DEFAULT).expect("it opens");
    let shipped = pdf_font::standard::shipped_face(&held, &font_of(&held), "")
        .expect("this program ships a face for Arial");
    let drawn = shipped.glyph(241).expect("the face has the code's glyph");
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::MachineFace);
    let (report, output) = convert(&source, Target::Two(Level::B), authorised);
    let decided = decision(
        &report,
        "fonts/non-symbolic-truetype-uses-a-standard-encoding",
    );
    assert!(
        matches!(
            decided,
            Decision::Stated {
                rewrite: Rewrite::TrueTypeCmapRestated,
                ..
            }
        ),
        "{decided:?}"
    );
    let output = output
        .unwrap_or_else(|| panic!("{:?}\n{:?}", report.report.refused, report.report.warnings));
    let checked = holds(&output, Target::Two(Level::B));
    assert_eq!(checked.verdict(), Verdict::Conforms, "{}", checked.render());
    assert!(matches!(
        conversion(&report)
            .substituted
            .first()
            .and_then(|font| font.fitting),
        Some(pdf_archive_convert::Fitting::Written(_))
    ));
    assert_eq!(glyphs_of(&output)[241], Some(drawn));
}

#[test]
fn a_font_the_substitution_makes_a_type1_one_has_no_truetype_route_left_to_state() {
    // The face this program ships for `TimesNewRoman` is a CFF one, so the substitution writes
    // the dictionary as a `Type1` one (ISO 32000-2 §9.9's Table 124 files the program under
    // `/FontFile3`), and §9.6.5.4's TrueType route is no longer how any code is read. The
    // encoding row the source failed is answered with no program copied for the font
    // (`doc/adr/2744`); the control is that the source's font is a TrueType one.
    let source =
        a_page_in_an_unembedded_truetype_font(("TimesNewRoman", "32", ""), (65, 66, "667"), "AB");
    let held = Document::open_with_limits(source.clone(), Limits::DEFAULT).expect("it opens");
    assert_eq!(
        held.get_key(&font_of(&held), "Subtype")
            .as_name()
            .map(|name| name.as_bytes().to_vec()),
        Some(b"TrueType".to_vec())
    );
    let row = "fonts/non-symbolic-truetype-uses-a-standard-encoding";
    let (report, output) = convert(&source, Target::Two(Level::B), faces_authorised());
    let decided = decision(&report, row);
    assert!(
        matches!(
            decided,
            Decision::Stated {
                rewrite: Rewrite::TrueTypeCmapRestated,
                ..
            }
        ),
        "{decided:?}"
    );
    let output = output
        .unwrap_or_else(|| panic!("{:?}\n{:?}", report.report.refused, report.report.warnings));
    let checked = holds(&output, Target::Two(Level::B));
    assert_eq!(checked.verdict(), Verdict::Conforms, "{}", checked.render());
    let written = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let font = font_of(&written);
    assert_eq!(
        written
            .get_key(&font, "Subtype")
            .as_name()
            .map(|name| name.as_bytes().to_vec()),
        Some(b"Type1".to_vec())
    );
    let descriptor = written
        .get_key(&font, "FontDescriptor")
        .as_dict()
        .cloned()
        .expect("the descriptor");
    assert!(descriptor.get("FontFile3").is_some() && descriptor.get("FontFile2").is_none());
}

/// Objects 9 and 10: a symbolic TrueType font the file does not embed, stating
/// `/WinAnsiEncoding`, which ISO 19005-2 section 6.2.11.6 does not admit for a symbolic font.
const SYMBOLIC_WITH_AN_ENCODING: [&str; 2] = [
    "<< /Type /Font /Subtype /TrueType /BaseFont /SymbolicStatingAnEncoding /FirstChar 32 \
     /LastChar 32 /Widths [500] /FontDescriptor 10 0 R /Encoding /WinAnsiEncoding >>",
    "<< /Type /FontDescriptor /FontName /SymbolicStatingAnEncoding /Flags 4 /FontBBox \
     [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 /CapHeight 716 /StemV 80 >>",
];

/// The row the fixture's TrueType font fails.
const STATES_AN_ENCODING: &str = "fonts/symbolic-truetype-states-no-encoding";

/// A page photographed for the `Adobe-Identity` font no reader can name, which also shows a
/// space in the font of [`SYMBOLIC_WITH_AN_ENCODING`].
fn a_photographed_page_showing_the_symbolic_font() -> Vec<u8> {
    super::photographed::a_page_no_reader_can_read(
        "/F2 9 0 R",
        b"BT /F2 12 Tf 10 150 Td ( ) Tj ET",
        "",
        &SYMBOLIC_WITH_AN_ENCODING,
    )
}

/// What `at-least-a-scan` authorises for the fixture: the photograph, and the faces' losses.
fn photographs_authorised() -> Authorisations {
    let mut authorised = faces_authorised();
    authorised.authorise(Loss::TextAsImage);
    authorised
}

/// `source` with object `number` restated by an incremental update (ISO 32000-2 §7.5.6): the
/// body appended, a cross-reference section listing it, and a trailer whose `/Prev` is the
/// original section.
fn with_object_updated(source: &[u8], number: u32, body: &str) -> Vec<u8> {
    let text = String::from_utf8_lossy(source).into_owned();
    let after = |key: &str| -> String {
        let (_, rest) = text
            .rsplit_once(key)
            .unwrap_or_else(|| panic!("{key} is stated"));
        rest.split(|c: char| c.is_whitespace() || c == '>')
            .find(|word| !word.is_empty())
            .unwrap_or_default()
            .to_owned()
    };
    let previous = after("startxref");
    let size = after("/Size");
    let identifier = text
        .rsplit_once("/ID [")
        .and_then(|(_, rest)| rest.split_once(']'))
        .map(|(id, _)| id.to_owned())
        .expect("the fixture states an /ID");
    let mut file = source.to_vec();
    let at = file.len();
    file.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
    let section = file.len();
    file.extend_from_slice(
        format!(
            "xref\n{number} 1\n{at:010} 00000 n \ntrailer\n<< /Size {size} /Root 1 0 R \
             /Prev {previous} /ID [{identifier}] >>\nstartxref\n{section}\n%%EOF\n"
        )
        .as_bytes(),
    );
    file
}

/// Asserts the photograph answered the encoding row, the output conforms, and no object of it
/// names the font; returns the output.
fn answered_by_the_photograph(source: &[u8]) -> Vec<u8> {
    let (report, output) = convert(source, Target::Two(Level::B), photographs_authorised());
    let decided = decision(&report, STATES_AN_ENCODING);
    assert!(
        matches!(
            decided,
            Decision::Authorised {
                rewrite: Rewrite::SubstituteFontProgram,
                ..
            }
        ),
        "{decided:?}"
    );
    let output = output
        .unwrap_or_else(|| panic!("{:?}\n{:?}", report.report.refused, report.report.warnings));
    let checked = holds(&output, Target::Two(Level::B));
    assert_eq!(checked.verdict(), Verdict::Conforms, "{}", checked.render());
    assert_eq!(conversion(&report).photographed.len(), 1);
    assert!(
        !String::from_utf8_lossy(&output).contains("SymbolicStatingAnEncoding"),
        "the font went with the page's resources"
    );
    output
}

#[test]
fn a_truetype_font_only_a_photographed_page_showed_needs_no_route() {
    // ISO 19005-2 section 6.2.11.6 judges the TrueType fonts the file holds. The page is
    // photographed for its `Adobe-Identity` font (ADR 2394), its resources go with its content,
    // and the symbolic font stating an encoding is in no object of the output: the photograph
    // answers the row, at the losses it already takes, and no program is restated for a font
    // nothing writes (ADR 3193).
    let source = a_photographed_page_showing_the_symbolic_font();
    let failed: Vec<&str> = holds(&source, Target::Two(Level::B))
        .failures()
        .map(|failed| failed.id)
        .collect();
    assert!(failed.contains(&STATES_AN_ENCODING), "{failed:?}");
    answered_by_the_photograph(&source);
}

#[test]
fn a_page_tree_node_whose_every_page_is_photographed_loses_the_resources_none_inherits() {
    // ISO 32000-2 §7.7.3.4: a page's `/Resources` is inherited from the page tree only where the
    // page states none. Here the node states the font as well, and the one page under it is
    // photographed and states the photograph's own resources, so no page inherits the node's: the
    // output writes the node without them, and the font is in no object of it (ADR 3193).
    let source = with_object_updated(
        &a_photographed_page_showing_the_symbolic_font(),
        2,
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /Resources << /Font << /F2 9 0 R >> >> >>",
    );
    let output = answered_by_the_photograph(&source);
    let written = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let root = written.catalog().expect("a catalog");
    let pages = written
        .get_key(&root, "Pages")
        .as_dict()
        .cloned()
        .expect("a page tree");
    assert!(pages.get("Resources").is_none(), "{pages:?}");
}

#[test]
fn a_symbolic_truetype_font_no_operator_shows_loses_its_encoding_without_a_program() {
    // ISO 19005-2 section 6.2.11.6 does not admit an /Encoding on a symbolic TrueType font, and
    // the font here embeds no program: the form's /DR names it, as a face for fields nobody has
    // typed in, and no content stream shows a code in it. ISO 32000-2
    // §9.6.5.4 decides which glyph a *shown* code selects, so where no code is shown the entry
    // selects nothing and its removal moves no mark (ADR 4854) — the proof needs no program to
    // load. Nothing is authorised, and the output states no /Encoding.
    let source = Conforming {
        catalog: "/AcroForm << /Fields [] /DR << /Font << /F2 6 0 R >> >> >>".to_owned(),
        objects: vec![
            SYMBOLIC_WITH_AN_ENCODING[0].replace("10 0 R", "7 0 R"),
            SYMBOLIC_WITH_AN_ENCODING[1].to_owned(),
        ],
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    assert_eq!(
        decision(&report, STATES_AN_ENCODING),
        Decision::Mechanical(Rewrite::SymbolicTrueTypeEncodingRemoved)
    );
    let output = output.unwrap_or_else(|| panic!("{:?}", report.report.refused));
    let checked = holds(&output, Target::Two(Level::B));
    assert_eq!(checked.verdict(), Verdict::Conforms, "{}", checked.render());
    // For veraPDF, the second reader of every archive fixture's output.
    if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
        let path = std::path::Path::new(&directory).join("symbolic-font-showing-nothing.pdf");
        std::fs::write(path, &output).expect("the artifact is written");
    }
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("output");
    let font = font_of(&document);
    assert!(font.get("Encoding").is_none(), "{font:?}");

    // At level U, ISO 19005-2 section 6.2.11.7.2 exempts this font from /ToUnicode only because its
    // /Encoding is WinAnsiEncoding, so removing the entry makes it owe a map covering the glyphs
    // the file references — of which there are none. The map written is the one the removed
    // encoding states by §9.10.2's second method (ADR 4917): code 0x41 is WinAnsiEncoding's `A`
    // (Annex D.2), and 0x80 its `Euro`, U+20AC.
    let (report, output) = convert(&source, Target::Two(Level::U), Authorisations::default());
    assert_eq!(
        decision(&report, STATES_AN_ENCODING),
        Decision::Mechanical(Rewrite::SymbolicTrueTypeEncodingRemoved)
    );
    let output = output.unwrap_or_else(|| panic!("{:?}", report.report.refused));
    let checked = holds(&output, Target::Two(Level::U));
    assert_eq!(checked.verdict(), Verdict::Conforms, "{}", checked.render());
    if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
        let path = std::path::Path::new(&directory).join("symbolic-font-showing-nothing-2u.pdf");
        std::fs::write(path, &output).expect("the artifact is written");
    }
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("output");
    // The written map is a new object, so the output is numbered afresh: the font is reached by
    // the name the form's /DR gives it rather than by its source number.
    let catalog = document.catalog().expect("the catalog");
    let form = document.get_key(&catalog, "AcroForm");
    let resources = document.get_key(form.as_dict().expect("the form"), "DR");
    let fonts = document.get_key(resources.as_dict().expect("/DR"), "Font");
    let font = document
        .get_key(fonts.as_dict().expect("/DR's fonts"), "F2")
        .as_dict()
        .cloned()
        .expect("the font");
    assert!(font.get("Encoding").is_none(), "{font:?}");
    let map = pdf_font::to_unicode(&document, &font);
    assert_eq!(map.char_for(0x41_u32), Some('A'));
    assert_eq!(map.char_for(0x80_u32), Some('\u{20AC}'));
}

/// The font the page of [`a_page_in_a_truetype_font`] shows `AB` in, reached by the name the
/// page's resources give it: a conversion that writes a new object numbers the output afresh.
fn the_page_font(document: &Document) -> Dictionary {
    let dict = |object: Object| object.as_dict().cloned().expect("a dictionary");
    let catalog = document.catalog().expect("the catalog");
    let pages = dict(document.get_key(&catalog, "Pages"));
    let kids = document.get_key(&pages, "Kids");
    let first = kids
        .as_array()
        .and_then(|kids| kids.first().cloned())
        .expect("one page");
    let page = dict(document.resolve(&first));
    let resources = dict(document.get_key(&page, "Resources"));
    let fonts = dict(document.get_key(&resources, "Font"));
    dict(document.get_key(&fonts, "F1"))
}

/// The output at level U of a source whose shown TrueType font is exempt from ISO 19005-2
/// section 6.2.11.7.2's `/ToUnicode` through its encoding, which the conversion removes; held to
/// the level, written for veraPDF as `name`, and its font's map read back.
fn converted_at_level_u(source: &[u8], name: &str) -> (super::Converted, Dictionary, Document) {
    let held = holds(source, Target::Two(Level::U));
    assert!(
        held.failures()
            .all(|failed| failed.id != "fonts/to-unicode-present"),
        "the source is exempt: {}",
        held.render()
    );
    let (report, output) = convert(source, Target::Two(Level::U), Authorisations::default());
    let output = output.unwrap_or_else(|| {
        panic!(
            "{:?}\n{:?}\n{:?}",
            conversion(&report).achieved,
            report.report.refused,
            report.report.warnings
        )
    });
    let checked = holds(&output, Target::Two(Level::U));
    assert_eq!(checked.verdict(), Verdict::Conforms, "{}", checked.render());
    if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
        let path = std::path::Path::new(&directory).join(name);
        std::fs::write(path, &output).expect("the artifact is written");
    }
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("output");
    let font = the_page_font(&document);
    (report, font, document)
}

#[test]
fn a_shown_font_made_symbolic_takes_the_map_its_removed_encoding_states() {
    // A non-symbolic TrueType font is exempt from ISO 19005-2 section 6.2.11.7.2's `/ToUnicode`
    // (the clause's TrueType exemption). Its `Differences` array needs the Microsoft Unicode
    // subtable its program does not carry (ISO 19005-2 section 6.2.11.6), so the restatement
    // makes it the symbolic font ISO 32000-2 §9.6.5.4 describes and removes its `/Encoding`, and
    // at level U it owes the map the exemption excused. The map is the one the source's encoding
    // states by §9.10.2's second method (ADR 5038): its `Differences` name 0x41 `A` and 0x42 `B`,
    // over no base encoding, which the names the reader selects the glyphs by are read from.
    let source = a_page_in_a_truetype_font(
        "32",
        "/Encoding << /Type /Encoding /Differences [65 /A /B] >>",
        &liberation_without_a_unicode_subtable(),
        (65, 66),
    );
    let (report, font, document) = converted_at_level_u(&source, "made-symbolic-shown-2u.pdf");
    assert!(matches!(
        decision(&report, NEEDS_UNICODE),
        Decision::Stated {
            rewrite: Rewrite::TrueTypeCmapRestated,
            ..
        }
    ));
    assert!(font.get("Encoding").is_none(), "{font:?}");
    let map = pdf_font::to_unicode(&document, &font);
    assert_eq!(map.char_for(0x41_u32), Some('A'));
    assert_eq!(map.char_for(0x42_u32), Some('B'));
}

#[test]
fn a_shown_symbolic_font_losing_its_encoding_takes_the_map_the_encoding_states() {
    // A symbolic TrueType font stating `/WinAnsiEncoding`, which ISO 19005-2 section 6.2.11.6
    // does not admit, is exempt from section 6.2.11.7.2's `/ToUnicode` by that same encoding. Its
    // codes are shown, so the removal is proved by the glyph comparison (ADR 4854), and at level
    // U the font then owes the map the encoding stated: 0x41 `A`, 0x42 `B` (Annex D.2; ADR 5038).
    let source = a_page_in_a_truetype_font(
        "4",
        "/Encoding /WinAnsiEncoding",
        &liberation_without_a_unicode_subtable(),
        (65, 66),
    );
    let (report, font, document) = converted_at_level_u(&source, "symbolic-shown-2u.pdf");
    assert_eq!(
        decision(&report, STATES_AN_ENCODING),
        Decision::Mechanical(Rewrite::SymbolicTrueTypeEncodingRemoved)
    );
    assert!(font.get("Encoding").is_none(), "{font:?}");
    let map = pdf_font::to_unicode(&document, &font);
    assert_eq!(map.char_for(0x41_u32), Some('A'));
    assert_eq!(map.char_for(0x42_u32), Some('B'));
}
