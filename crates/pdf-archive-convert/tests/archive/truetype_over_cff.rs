//! A simple `TrueType` dictionary over a CFF-flavoured OpenType program becomes the `Type1` font
//! that selects the same glyphs by name (`doc/adr/3078`).
//!
//! ISO 32000-2 §9.9's Table 124 admits an OpenType program whose `CFF ` table uses no `CIDFont`
//! operators under a `Type1` dictionary and under no `TrueType` one, and §9.9.1 selects its glyphs
//! under `Type1` by §9.6.5.2's glyph names. The expected glyphs come from §9.6.5.4: under the
//! source's nonsymbolic `TrueType` dictionary and `WinAnsiEncoding`, codes 50, 65 and 66 are
//! `two`, `A` and `B`, looked up through the program's (3, 1) `cmap` by their Unicode values, which
//! is glyphs 1, 3 and 4 of the fixture's glyph order `.notdef two two.sups A B`.

use super::annotation_flags::shipped;
use super::redrawn::interpreted;
use super::*;
use pdf_font::LoadedFont;
use pdf_model::Pages;
use pdf_syntax::object::{Dictionary, Object};

const FILED: &str = "fonts/font-programs-filed-by-their-format";

/// The synthetic CFF-flavoured OpenType face `pdf-model`'s selection audit is built on: five
/// glyphs of distinct rectangles, a (3, 1) `cmap` for `two`, `two.sups`, `A` and `B`, and a
/// `post` table naming no glyph.
const CFF_OTF: &[u8] =
    include_bytes!("../../../pdf-model/tests/fixtures/opentype-selection/cff.otf");

/// A page showing codes 50, 65 and 66 in a nonsymbolic `TrueType` font over [`CFF_OTF`] whose
/// encoding is `WinAnsiEncoding`, filed under `/FontFile2` as its producer filed it.
fn a_truetype_font_over_cff() -> Vec<u8> {
    a_truetype_font_over_cff_encoded("/WinAnsiEncoding")
}

/// The same, its `/Encoding` entry `encoding`.
fn a_truetype_font_over_cff_encoded(encoding: &str) -> Vec<u8> {
    a_truetype_font_over(CFF_OTF, encoding)
}

/// The same over `program`.
fn a_truetype_font_over(program: &[u8], encoding: &str) -> Vec<u8> {
    a_truetype_font_over_beside(program, encoding, Vec::new())
}

/// The same with the streams `further` in the file, from object 9 on.
fn a_truetype_font_over_beside(program: &[u8], encoding: &str, further: Vec<Vec<u8>>) -> Vec<u8> {
    let mut binary_objects = vec![stream(
        &format!("/Length {0} /Length1 {0}", program.len()),
        program,
    )];
    binary_objects.extend(further);
    let widths = vec!["500"; 17].join(" ");
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (2AB) Tj ET".to_vec(),
        )),
        objects: vec![
            format!(
                "<< /Type /Font /Subtype /TrueType /BaseFont /AuditCFF /FirstChar 50 /LastChar \
                 66 /Widths [{widths}] /Encoding {encoding} /FontDescriptor 7 0 R >>"
            ),
            "<< /Type /FontDescriptor /FontName /AuditCFF /Flags 32 /FontBBox [0 0 350 460] \
             /ItalicAngle 0 /Ascent 800 /Descent -200 /CapHeight 700 /StemV 80 /FontFile2 8 0 R >>"
                .to_owned(),
        ],
        binary_objects,
        ..Conforming::part_two()
    }
    .build()
}

/// [`CFF_OTF`] with the table `tag` put in the place of its own.
fn with_table(tag: [u8; 4], table: Vec<u8>) -> Vec<u8> {
    pdf_font::embedding::with_tables(CFF_OTF, &[(tag, table)]).expect("the fixture is an sfnt")
}

/// The fixture's program with the glyph the charset calls `A` called `Black` there: a standard string
/// of the CFF format, and no name of the Adobe Glyph List.
fn a_charset_naming_no_character() -> Vec<u8> {
    let table = CFF_OTF.get(952..952 + 139).expect("the CFF table");
    // Format 0, then the string identifiers of `two`, `two.sups`, `A` and `B`.
    let charset = [0_u8, 0, 19, 1, 135, 0, 34, 0, 35];
    let at = table
        .windows(charset.len())
        .position(|window| window == charset)
        .expect("the charset");
    let mut table = table.to_vec();
    table
        .get_mut(at..)
        .and_then(|charset| charset.get_mut(5..7))
        .expect("the third identifier")
        .copy_from_slice(&383_u16.to_be_bytes());
    with_table(*b"CFF ", table)
}

/// The fixture's program with a (3, 1) `cmap` that sends U+0391, the Greek capital, to the glyph the
/// charset calls `A`, beside `2` and `B`.
fn a_cmap_sending_alpha_to_the_a() -> Vec<u8> {
    a_windows_cmap(1, [0x32, 0x42, 0x391, 0xFFFF], [1, 4, 3, 0])
}

/// The fixture's program with a (3, 0) `cmap`, which sends the codes 50, 65 and 66 of a symbolic font to
/// its glyphs from 0xF000 on (ISO 32000-2 §9.6.5.4) and says no character of any.
fn a_symbol_cmap() -> Vec<u8> {
    a_windows_cmap(0, [0xF032, 0xF041, 0xF042, 0xFFFF], [1, 3, 4, 0])
}

/// The fixture's program with the one `cmap` subtable (3, `encoding`), which sends `codes` to `glyphs`.
fn a_windows_cmap(encoding: u16, codes: [u16; 4], glyphs: [u16; 4]) -> Vec<u8> {
    let mut words = vec![0_u16, 1, 3, encoding, 0, 12, 4, 48, 0, 8, 8, 2, 0];
    words.extend(codes);
    words.push(0);
    words.extend(codes);
    words.extend(
        codes
            .iter()
            .zip(glyphs)
            .map(|(code, glyph)| glyph.wrapping_sub(*code)),
    );
    words.extend([0; 4]);
    with_table(
        *b"cmap",
        words.into_iter().flat_map(u16::to_be_bytes).collect(),
    )
}

/// ISO 32000-2 §9.10.2 reads a font with no `/ToUnicode` by the names of its encoding. The encoding of
/// the `Type1` font written names glyphs by the program's charset, which is no word of the file's about a
/// character, so the page reads as the producer's encoding has it. A name that says no character at all
/// leaves the word to the program's Unicode `cmap`, and asks for no map.
#[test]
fn a_font_written_as_type1_reads_as_the_producers_encoding_has_it() {
    let greek = "<< /Type /Encoding /BaseEncoding /WinAnsiEncoding /Differences [65 /Alpha] >>";
    for (program, encoding, read, maps) in [
        (
            a_charset_naming_no_character(),
            "/WinAnsiEncoding",
            "2AB",
            0,
        ),
        (a_cmap_sending_alpha_to_the_a(), greek, "2\u{391}B", 1),
    ] {
        let source = a_truetype_font_over(&program, encoding);
        assert_eq!(interpreted(&source).1, read, "the source");
        for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
            let (report, output) = convert_with_plan(&source, &shipped("refuse-any-loss", target));
            let output = written(&report, output);
            assert_eq!(
                holds(&output, target).verdict(),
                Verdict::Conforms,
                "{target}"
            );
            assert_eq!(interpreted(&output).1, read, "{target}");
            assert_eq!(drawn(&output), drawn(&source), "{target}");
            assert_eq!(
                conversion(&report).restated_font_maps.len(),
                maps,
                "{target}"
            );
        }
    }
}

/// The `/Encoding` that names code 65 the Greek capital, and object 9 as the font's `/ToUnicode`.
const GREEK_AND_A_MAP: &str = "<< /Type /Encoding /BaseEncoding /WinAnsiEncoding /Differences [65 /Alpha] >> /ToUnicode 9 0 R";

/// A `/ToUnicode` whose blocks of mappings are `blocks` (ISO 32000-2 §9.10.3).
fn a_map_of(blocks: &str) -> Vec<u8> {
    let program = format!(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CMapName /Test def\n\
         /CMapType 2 def\n1 begincodespacerange\n<00> <FF>\nendcodespacerange\n{blocks}\
         endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n"
    );
    stream(&format!("/Length {}", program.len()), program.as_bytes())
}

/// A symbolic font over [`a_symbol_cmap`] with no `/Encoding` and the map `blocks`: nothing but that map
/// says a character, while the `Type1` font it is written as names its glyphs `two`, `A` and `B`.
fn a_symbolic_font_mapped(blocks: &str) -> Vec<u8> {
    let mut source = a_truetype_font_over_beside(
        &a_symbol_cmap(),
        "null /ToUnicode 9 0 R",
        vec![a_map_of(blocks)],
    );
    // As long as what it replaces, so that the cross-reference table stays exact.
    let stated = b"/Flags 32";
    let at = source
        .windows(stated.len())
        .position(|window| window == stated)
        .expect("the fixture states it");
    source.splice(
        at..at.saturating_add(stated.len()),
        b"/Flags 4 ".iter().copied(),
    );
    source
}

/// Three maps of which this reader reads less than they hold: one with an entry that is no entry, a
/// chain it follows to a depth of its own, and one with more ranges than it reads. None says a word of
/// the codes shown, so the page reads by the encoding's names (ISO 32000-2 §9.10.2) in the source, and
/// a file is no worse for a flaw in what no page shows: it is converted and reads the same.
#[test]
fn a_map_not_read_whole_costs_no_character_the_encoding_names() {
    let deep: Vec<String> = (0x30..0x38)
        .map(|code| format!("<{code:02X}> <00{code:02X}>"))
        .filter(|entry| !entry.starts_with("<32>"))
        .collect();
    let deep: Vec<&str> = deep.iter().map(String::as_str).collect();
    let many = "1 beginbfrange\n<30> <30> <0030>\nendbfrange\n".repeat((1 << 14) + 1);
    let not_read_whole = [
        vec![a_map_of(
            "2 beginbfchar\n<30> <0030>\n<31> <D800>\nendbfchar\n",
        )],
        to_unicode_chain("<00> <FF>", &deep, 9),
        vec![a_map_of(&many)],
    ];
    for (at, maps) in not_read_whole.into_iter().enumerate() {
        let source =
            a_truetype_font_over_beside(&a_cmap_sending_alpha_to_the_a(), GREEK_AND_A_MAP, maps);
        assert_eq!(interpreted(&source).1, "2\u{391}B", "the source, map {at}");
        for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
            let (report, output) = convert_with_plan(&source, &shipped("as-shown", target));
            let output = output
                .unwrap_or_else(|| panic!("{target}, map {at}: {}", conversion(&report).render()));
            assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
            assert_eq!(interpreted(&output).1, "2\u{391}B", "{target}, map {at}");
            assert_eq!(drawn(&output), drawn(&source), "{target}, map {at}");
            assert_eq!(conversion(&report).unknown_characters, []);
        }
    }
}

/// A map with a placeholder is written again at PDF/A-4, and leaves out each code nothing is stated for.
/// The encoding of the `Type1` font written names those codes `A` and `B`, the program's own names for
/// their glyphs, and ISO 32000-2 §9.10.2 would read them where the map is silent. So the map says that the
/// characters are unknown.
#[test]
fn the_type1_encoding_names_no_code_a_map_written_again_leaves_out() {
    let target = Target::Four(Flavour::Plain);
    let source = a_symbolic_font_mapped("2 beginbfchar\n<32> <0032>\n<42> <0000>\nendbfchar\n");
    let (report, output) = convert(&source, target, Authorisations::default());
    let output = written(&report, output);
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(drawn(&output), drawn(&source));
    assert_eq!(interpreted(&output).1, "2\u{FFFD}\u{FFFD}");
}

/// A range that reaches past the last value of its low byte leaves the codes beyond it undefined, and
/// this reader counts on for them (ISO 32000-2 §9.10.3). The name the `Type1` encoding gives the code
/// would answer before that count, so the map states the character as this reader's (ADR 10626) or loses
/// it: a loss that is asked before the font is written, and named with the font and the count after.
#[test]
fn a_counted_character_the_type1_encoding_answers_for_is_a_loss_that_is_asked() {
    let target = Target::Two(Level::B);
    let source = a_symbolic_font_mapped("1 beginbfrange\n<32> <42> <00F0>\nendbfrange\n");
    assert_eq!(interpreted(&source).1, "\u{F0}\u{FF}\u{100}", "the source");

    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(output.is_none(), "{:?}", decision(&report, FILED));
    assert_eq!(
        decision(&report, FILED),
        Decision::Unauthorised {
            losses: Losses::one(Loss::CountedCharacter),
            rewrite: Rewrite::FontProgramRefiled,
        }
    );
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::CountedCharacter);
    let (report, output) = convert(&source, target, authorised);
    let output = written(&report, output);
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let said = conversion(&report);
    let [font] = said.unknown_characters.as_slice() else {
        panic!("one font: {}", said.render());
    };
    assert_eq!((font.unknown, font.counted, font.written), (0, 0, 1));
    assert_eq!(interpreted(&output).1, "\u{F0}\u{FF}\u{100}");

    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::UnknownCharacter);
    let (report, output) = convert(&source, target, authorised);
    let output = written(&report, output);
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let said = conversion(&report);
    let [font] = said.unknown_characters.as_slice() else {
        panic!("one font: {}", said.render());
    };
    assert_eq!((font.unknown, font.counted, font.codes), (1, 1, 3));
    assert_eq!(interpreted(&output).1, "\u{F0}\u{FF}\u{FFFD}");
    assert!(
        said.render().contains(&font.describe()),
        "{}",
        said.render()
    );
}

/// Page one's `/F1` in `bytes`, with the document holding it.
fn the_font(bytes: &[u8]) -> (Document, Dictionary) {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = Pages::new(&document).get(0).expect("a page");
    let resources = document.get_key(&page.dict, "Resources");
    let fonts = document.get_key(resources.as_dict().expect("resources"), "Font");
    let font = document.get_key(fonts.as_dict().expect("fonts"), "F1");
    let font = font.as_dict().cloned().expect("/F1");
    (document, font)
}

/// The glyph and the advance this reader draws each of the three shown codes with in `bytes`.
fn drawn(bytes: &[u8]) -> Vec<(Option<u16>, f32)> {
    let (document, font) = the_font(bytes);
    let loaded = LoadedFont::load(&document, &font, "F1").expect("the font loads");
    assert!(!loaded.is_substituted(), "drawn from its own program");
    [50_u8, 65, 66]
        .iter()
        .map(|byte| {
            let [code] = loaded.decode(&[*byte])[..] else {
                panic!("one code per byte in a simple font");
            };
            (loaded.glyph_index(code), loaded.advance(code))
        })
        .collect()
}

#[test]
fn the_source_draws_the_glyphs_its_cmap_gives_the_codes_characters() {
    assert_eq!(
        drawn(&a_truetype_font_over_cff()),
        vec![(Some(1), 0.5), (Some(3), 0.5), (Some(4), 0.5)]
    );
}

#[test]
fn a_cff_program_under_a_truetype_dictionary_is_the_type1_font_drawing_the_same_glyphs() {
    let source = a_truetype_font_over_cff();
    let before = drawn(&source);
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        // The retyping removes nothing, so every profile carries it, `refuse-any-loss` included.
        for profile in ["as-shown", "at-least-a-scan", "refuse-any-loss"] {
            let text = pdf_archive_convert::profiles::named(profile)
                .expect("a shipped profile")
                .text;
            let config = pdf_archive_convert::Configuration::read(text, target).expect("it reads");
            let plan = ArchivePlan {
                authorised: config.everywhere(),
                stopped: config.stopped(target),
                ..plan_from(text, target)
            };
            let (report, output) = convert_with_plan(&source, &plan);
            assert!(
                matches!(
                    decision(&report, FILED),
                    Decision::Mechanical(Rewrite::FontProgramRefiled)
                ),
                "{profile} at {target:?}: {:?}",
                decision(&report, FILED)
            );
            let output = written(&report, output);
            assert_eq!(
                holds(&output, target).verdict(),
                Verdict::Conforms,
                "{profile} at {target:?}"
            );
            let (document, font) = the_font(&output);
            assert_eq!(
                document
                    .get_key(&font, "Subtype")
                    .as_name()
                    .map(|name| name.as_bytes().to_vec()),
                Some(b"Type1".to_vec())
            );
            let descriptor = document.get_key(&font, "FontDescriptor");
            let descriptor = descriptor.as_dict().expect("a descriptor");
            assert!(descriptor.get("FontFile2").is_none(), "the program moved");
            let Some(Object::Reference(at)) = descriptor.get("FontFile3").cloned() else {
                panic!("the program is under /FontFile3");
            };
            let Object::Stream(program) = document.get(at) else {
                panic!("a stream");
            };
            assert_eq!(
                document
                    .get_key(&program.dict, "Subtype")
                    .as_name()
                    .map(|name| name.as_bytes().to_vec()),
                Some(b"OpenType".to_vec()),
                "Table 125's name for an OpenType program"
            );
            assert_eq!(
                document.decoded_stream_data(&program).as_deref(),
                Some(CFF_OTF),
                "the program is carried byte for byte"
            );
            assert_eq!(drawn(&output), before, "{profile} at {target:?}");
        }
    }
}

#[test]
fn the_type1_encoding_names_each_code_by_the_glyph_it_drew() {
    let (report, output) = convert(
        &a_truetype_font_over_cff(),
        Target::Two(Level::B),
        Authorisations::default(),
    );
    let output = written(&report, output);
    let (document, font) = the_font(&output);
    let encoding = document.get_key(&font, "Encoding");
    let differences = document.get_key(
        encoding.as_dict().expect("an encoding dictionary"),
        "Differences",
    );
    let names: Vec<Vec<u8>> = differences
        .as_array()
        .expect("a Differences array")
        .iter()
        .skip(1)
        .map(|name| name.as_name().expect("a name").as_bytes().to_vec())
        .collect();
    assert_eq!(names.len(), 256, "every one-byte code, from code 0");
    assert_eq!(names[50], b"two");
    assert_eq!(names[65], b"A");
    assert_eq!(names[66], b"B");
    assert_eq!(names[67], b".notdef", "a code the cmap reaches nothing for");
}

#[test]
fn a_truetype_row_failed_only_at_the_retyped_font_is_ended_by_the_retyping() {
    // ISO 19005-2 section 6.2.11.6 asks the names of a nonsymbolic TrueType font's `/Differences`
    // to be in the Adobe Glyph List, and `two.sups` is not. The clause binds TrueType fonts alone,
    // and the font is written as `Type1`, so the row has nothing left to bind: it takes the
    // refiling's decision, and no TrueType rewrite reaches the font (`doc/adr/3089`).
    let source = a_truetype_font_over_cff_encoded(
        "<< /Type /Encoding /BaseEncoding /WinAnsiEncoding /Differences [50 /two.sups] >>",
    );
    let before = drawn(&source);
    let listed = "fonts/non-symbolic-truetype-differences-are-listed-names";
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        assert!(
            holds(&source, target)
                .failures()
                .any(|failed| failed.id == listed),
            "{target:?}: the source fails the row"
        );
        for profile in ["as-shown", "at-least-a-scan", "refuse-any-loss"] {
            let text = pdf_archive_convert::profiles::named(profile)
                .expect("a shipped profile")
                .text;
            let config = pdf_archive_convert::Configuration::read(text, target).expect("it reads");
            let plan = ArchivePlan {
                authorised: config.everywhere(),
                stopped: config.stopped(target),
                ..plan_from(text, target)
            };
            let (report, output) = convert_with_plan(&source, &plan);
            for row in [FILED, listed] {
                assert!(
                    matches!(
                        decision(&report, row),
                        Decision::Mechanical(Rewrite::FontProgramRefiled)
                    ),
                    "{profile} at {target:?}, {row}: {:?}",
                    decision(&report, row)
                );
            }
            let output = written(&report, output);
            assert_eq!(
                holds(&output, target).verdict(),
                Verdict::Conforms,
                "{profile} at {target:?}"
            );
            let (document, font) = the_font(&output);
            assert_eq!(
                document
                    .get_key(&font, "Subtype")
                    .as_name()
                    .map(|name| name.as_bytes().to_vec()),
                Some(b"Type1".to_vec())
            );
            assert_eq!(drawn(&output), before, "{profile} at {target:?}");
        }
    }
}

/// A page showing [`a_truetype_font_over_cff_encoded`]'s font under `/F1`, and beside it
/// `/F2`, Liberation Sans as a nonsymbolic `TrueType` font whose `/Differences` names code 65
/// `A.alt`, a name outside the Adobe Glyph List, so section 6.2.11.6's names row fails at both.
fn two_truetype_fonts_failing_one_row() -> Vec<u8> {
    let cff_widths = vec!["500"; 17].join(" ");
    let liberation_widths = ["667"; 2].join(" ");
    Conforming {
        resources: "/Font << /F1 6 0 R /F2 8 0 R >> /ColorSpace << /CS0 [/CalGray << \
                    /WhitePoint [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (2AB) Tj /F2 12 Tf 0 20 Td (AB) Tj ET".to_vec(),
        )),
        objects: vec![
            format!(
                "<< /Type /Font /Subtype /TrueType /BaseFont /AuditCFF /FirstChar 50 /LastChar \
                 66 /Widths [{cff_widths}] /Encoding << /Type /Encoding /BaseEncoding \
                 /WinAnsiEncoding /Differences [50 /two.sups] >> /FontDescriptor 7 0 R >>"
            ),
            "<< /Type /FontDescriptor /FontName /AuditCFF /Flags 32 /FontBBox [0 0 350 460] \
             /ItalicAngle 0 /Ascent 800 /Descent -200 /CapHeight 700 /StemV 80 /FontFile2 10 0 R >>"
                .to_owned(),
            format!(
                "<< /Type /Font /Subtype /TrueType /BaseFont /LiberationSans /FirstChar 65 \
                 /LastChar 66 /Widths [{liberation_widths}] /Encoding << /Type /Encoding \
                 /BaseEncoding /WinAnsiEncoding /Differences [65 /A.alt] >> /FontDescriptor \
                 9 0 R >>"
            ),
            "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 32 /FontBBox [-543 -303 \
             1301 980] /ItalicAngle 0 /Ascent 905 /Descent -212 /CapHeight 729 /StemV 80 \
             /FontFile2 11 0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![
            stream(&format!("/Length {0} /Length1 {0}", CFF_OTF.len()), CFF_OTF),
            stream(
                &format!("/Length {0} /Length1 {0}", LIBERATION_SANS.len()),
                LIBERATION_SANS,
            ),
        ],
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn a_truetype_row_failed_at_another_font_too_keeps_its_own_answer_for_that_font() {
    // The row fails at both fonts. The retyped `/F1` leaves its population (`doc/adr/3089`), so
    // the row is not ended: its own rewrite answers `/F2`, which stays a `TrueType` font, and
    // never reaches `/F1`, which is written as `Type1`.
    let source = two_truetype_fonts_failing_one_row();
    let listed = "fonts/non-symbolic-truetype-differences-are-listed-names";
    let target = Target::Two(Level::B);
    let failed = holds(&source, target);
    let named = failed
        .failures()
        .find(|judgement| judgement.id == listed)
        .map(|judgement| judgement.named.objects().len());
    assert_eq!(named, Some(2), "the row fails at both fonts");
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(
        matches!(
            decision(&report, FILED),
            Decision::Mechanical(Rewrite::FontProgramRefiled)
        ),
        "{:?}",
        decision(&report, FILED)
    );
    assert!(
        matches!(
            decision(&report, listed),
            Decision::Stated {
                rewrite: Rewrite::TrueTypeCmapRestated,
                ..
            }
        ),
        "{:?}",
        decision(&report, listed)
    );
    let output = written(&report, output);
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let page = Pages::new(&document).get(0).expect("a page");
    let resources = document.get_key(&page.dict, "Resources");
    let fonts = document.get_key(resources.as_dict().expect("resources"), "Font");
    let subtype = |name: &str| {
        let font = document.get_key(fonts.as_dict().expect("fonts"), name);
        document
            .get_key(font.as_dict().expect("a font"), "Subtype")
            .as_name()
            .map(|subtype| subtype.as_bytes().to_vec())
    };
    assert_eq!(subtype("F1"), Some(b"Type1".to_vec()));
    assert_eq!(subtype("F2"), Some(b"TrueType".to_vec()));
}
