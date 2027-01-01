//! The picture of a page is always to be had: however many pages need one, however large the page,
//! whatever this reader could not draw of it; and the page's text lies under it (ADRs 9977 to 9981).
//!
//! The expected values come from ISO 32000-2: §9.10.2 (a Type 1 font under `WinAnsiEncoding` names
//! its characters, and an `Identity` collection with no `/ToUnicode` names none), §8.3.2.3 (72 units
//! to the inch), §10.7.4 (an image paints the pixels whose centres its half-open region holds, so
//! two images that share an edge paint each pixel once) and §12.5.5 (the appearance stream is what
//! is drawn for an annotation).

use super::annotation_flags::shipped;
use super::photographed::{
    a_page_no_reader_can_read, a_page_with_text_and_an_undefined_operator, drawn,
    largest_difference, with_more_pages,
};
use super::statement::{holds_fact, stated};
use super::*;
use pdf_archive_convert::SiteAnswers;
use pdf_syntax::object::Object;
use pdf_transform::render::{Drawing, Sizing};

const TWO_B: Target = Target::Two(Level::B);
/// §9.6.2.2's Helvetica, which the file names and does not embed.
const HELVETICA: &str =
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>";

/// The text the first page of `bytes` reads back.
pub(super) fn read_back(bytes: &[u8]) -> String {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("a page");
    pdf_model::content::interpret(&document, &page).text
}

/// The first page of `bytes` drawn at `dpi`.
pub(super) fn drawn_at(bytes: &[u8], dpi: f32) -> pdf_render::Raster {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("a page");
    pdf_transform::render::render_page(
        &document,
        &page,
        &pdf_model::view::ViewState::of(&document),
        &pdf_model::content::FontCache::new(),
        &mut render_cpu::CpuRasterizer::new(),
        Drawing {
            size: Sizing::Dpi(dpi),
            page_box: None,
            annotations: true,
        },
        &Budget::default(),
    )
    .expect("the page draws")
    .raster
}

/// A page 3 m wide (8 504 units of §8.3.2.3's 1/72 inch) and 400 units tall, whose content is
/// `content` and then an operator no standard defines.
fn a_wide_page(content: &str) -> Vec<u8> {
    let bytes = Conforming {
        contents: Some((
            String::new(),
            format!("{content} 1 2 Frobnicate").into_bytes(),
        )),
        ..Conforming::part_two()
    }
    .build();
    // One spelling for another of the same length, so that no offset of the file moves.
    let (stated, wide) = (b"/MediaBox [0 0 200 200]", b"/MediaBox[0 0 8640 384]");
    let at = bytes
        .windows(stated.len())
        .position(|window| window == stated)
        .expect("the page states its box");
    let mut bytes = bytes;
    bytes.splice(at..at.saturating_add(stated.len()), wide.iter().copied());
    bytes
}

#[test]
fn no_count_of_pages_stops_the_picture() {
    // The first page is faulty too: 33 pages.
    let source = with_more_pages(a_page_with_text_and_an_undefined_operator(), 32, 0);
    let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", TWO_B));
    let output = written(&report, output);
    assert_eq!(holds(&output, TWO_B).verdict(), Verdict::Conforms);
    let pages = &conversion(&report).photographed;
    assert_eq!(pages.len(), 33);
    assert!(pages.iter().all(|page| page.dots_per_inch == 300));
}

#[test]
#[ignore = "a minute: three checks each read twenty million tokens"]
fn pages_past_what_one_check_reads_are_kept_as_pictures_too() {
    // One check reads twenty million tokens of content, which is four of these pages, and names no
    // fault of the ones after them. A third check has to follow the second.
    const PAGES: usize = 15;
    let content = |page: usize| {
        let mut content = b"1 w ".repeat(2_500_000);
        content.extend_from_slice(format!("1 {page} Frobnicate").as_bytes());
        pdf_syntax::serialize::flate_encode(&content, 6).expect("it deflates")
    };
    let first_page = 6;
    let first_content = first_page + PAGES - 1;
    let source = Conforming {
        contents: Some(("/Filter /FlateDecode".to_owned(), content(0))),
        more_pages: (first_page..first_content).collect(),
        objects: (1..PAGES)
            .map(|page| {
                let content = first_content + page - 1;
                format!(
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> \
                     /Contents {content} 0 R >>"
                )
            })
            .collect(),
        binary_objects: (1..PAGES)
            .map(|page| stream("/Filter /FlateDecode", &content(page)))
            .collect(),
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", TWO_B));
    let output = written(&report, output);
    assert_eq!(holds(&output, TWO_B).verdict(), Verdict::Conforms);
    assert_eq!(conversion(&report).photographed.len(), PAGES);
}

#[test]
fn a_page_three_metres_wide_is_kept_at_full_sharpness_in_pictures_that_meet_without_a_seam() {
    // One dark colour over the whole page: at any magnification a pixel two pictures share would
    // show the paper through, and none may.
    let source = a_wide_page("0.2 0.1 0.4 rg 0 0 8640 384 re f");
    let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", TWO_B));
    let output = written(&report, output);
    assert_eq!(holds(&output, TWO_B).verdict(), Verdict::Conforms);
    let pages = &conversion(&report).photographed;
    assert_eq!((pages.len(), pages[0].dots_per_inch), (1, 300));
    assert_eq!((pages[0].width, pages[0].height), (36_000, 1600));
    assert!(pages[0].parts > 1, "{pages:?}");
    for dpi in [7.0, 31.7, 72.0, 100.3] {
        let raster = drawn_at(&output, dpi);
        let first = &raster.data[..4];
        // §8.6.4.3: each component is a share of the greatest there is, 255 here.
        assert!(
            first
                .iter()
                .zip([51_u8, 26, 102])
                .all(|(drawn, stated)| drawn.abs_diff(stated) <= 1),
            "the colour the content states, not paper: {first:?}"
        );
        // The last column and row hold the page's own fraction of a pixel.
        let odd = raster
            .data
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .filter(|(at, _)| {
                let across = u32::try_from(*at).expect("small") % raster.width;
                let down = u32::try_from(*at).expect("small") / raster.width;
                across.saturating_add(1) < raster.width && down.saturating_add(1) < raster.height
            })
            .find(|(_, pixel)| pixel.iter().zip(first).any(|(a, b)| a.abs_diff(*b) > 1));
        assert_eq!(odd, None, "at {dpi} dpi");
    }
}

#[test]
fn the_text_of_a_page_lies_under_its_picture_and_level_u_takes_the_picture_with_it() {
    let source = a_page_with_text_and_an_undefined_operator();
    for target in [TWO_B, Target::Two(Level::U), Target::Four(Flavour::Plain)] {
        let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", target));
        let output = written(&report, output);
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        assert_eq!(conversion(&report).photographed.len(), 1, "{target}");
        assert_eq!(read_back(&output), "Hello", "{target}");
        assert!(
            largest_difference(&drawn(&source), &drawn(&output)) <= 1,
            "{target}: the text marks nothing"
        );
    }
}

/// Helvetica, and a symbolic font that embeds no program and states no encoding.
fn symbolic_beside_helvetica() -> Vec<String> {
    vec![
        HELVETICA.to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Marks /FirstChar 97 /LastChar 99 \
         /Widths [500 500 500] /FontDescriptor 8 0 R >>"
            .to_owned(),
        "<< /Type /FontDescriptor /FontName /Marks /Flags 4 /FontBBox [0 0 500 700] \
         /ItalicAngle 0 /Ascent 700 /Descent 0 /CapHeight 700 /StemV 80 >>"
            .to_owned(),
    ]
}

/// What the first page of `bytes` shows, character by character, each with the corners of its box
/// on the page.
fn placed(bytes: &[u8]) -> Vec<(String, [f32; 8])> {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("a page");
    let read = pdf_model::content::interpret(&document, &page);
    read.text_layer
        .iter()
        .map(|placed| (read.text[placed.span.clone()].to_owned(), placed.quad))
        .filter(|(text, _)| !text.trim().is_empty())
        .collect()
}

#[test]
fn the_text_under_a_picture_lies_where_the_page_showed_it() {
    // §9.3's character and word spacing, horizontal scaling and rise, §9.4.2's text matrix turned
    // and slanted, §9.3.6's invisible mode, which a scan keeps its read text in, and a code whose
    // /ToUnicode is three characters (§9.10.3), on a page Table 31 turns and magnifies.
    let map = "/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CMapName /X def \
               /CMapType 2 def 1 begincodespacerange <00> <FF> endcodespacerange 1 beginbfchar \
               <61> <006600660069> endbfchar endcmap end end";
    let source = Conforming {
        page: "/Rotate 90 /UserUnit 2".to_owned(),
        resources: "/Font << /F1 6 0 R /F2 7 0 R >>".to_owned(),
        contents: Some((
            String::new(),
            b"BT /F1 12 Tf 10 150 Td 2 Tc (Wide) Tj 0 Tc 7 Tw ( a b) Tj 0 Tw 50 Tz (Thin) Tj 100 Tz \
              5 Ts (up) Tj 0 Ts [(ke) 200 (rn)] TJ ET \
              BT /F1 9 Tf 0.7 0.7 -0.7 0.7 40 40 Tm (Turned) Tj 1 0 0.4 1 90 60 Tm (Slant) Tj ET \
              BT /F2 10 Tf 100 20 Td (xax) Tj 3 Tr 0 -10 Td (Hid) Tj ET 1 2 Frobnicate"
                .to_vec(),
        )),
        objects: vec![
            HELVETICA.to_owned(),
            HELVETICA.replace(">>", "/ToUnicode 8 0 R >>"),
        ],
        binary_objects: vec![stream(&format!("/Length {}", map.len()), map.as_bytes())],
        ..Conforming::part_two()
    }
    .build();
    let shown = placed(&source);
    let characters: String = shown.iter().map(|(text, _)| text.as_str()).collect();
    assert_eq!(characters, "WideabThinupkernTurnedSlantxffixHid");
    for target in [TWO_B, Target::Two(Level::U), Target::Four(Flavour::Plain)] {
        let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", target));
        let output = written(&report, output);
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        assert_eq!(conversion(&report).photographed.len(), 1, "{target}");
        let under = placed(&output);
        assert_eq!(under.len(), shown.len(), "{target}: {under:?}");
        for ((text, at), (kept, under)) in shown.iter().zip(&under) {
            assert_eq!(text, kept, "{target}");
            for (one, other) in at.iter().zip(under) {
                // A twentieth of a unit: a width is written in whole thousandths of the em, and an
                // em here is 24 units at most.
                assert!(
                    (one - other).abs() <= 0.05,
                    "{target} {text}: {at:?} {under:?}"
                );
            }
        }
    }
}

/// ADR 10021: a code nothing names reads as U+FFFD under the picture where the rows about
/// characters accept the loss, whichever site's fault made the page a picture; where they do not,
/// Level U is refused with the level that converts.
#[test]
fn a_code_no_character_names_reads_as_unknown_under_the_picture() {
    let source = a_page_no_reader_can_read("", b"1 2 Frobnicate", "", &[]);
    let level_u = Target::Two(Level::U);
    let plan = shipped("at-least-a-scan", level_u);
    let (report, output) = convert_with_plan(&source, &plan);
    let output = written(&report, output);
    assert_eq!(holds(&output, level_u).verdict(), Verdict::Conforms);
    assert_eq!(read_back(&output).trim(), "\u{FFFD}\u{FFFD}");
    let said = conversion(&report);
    assert_eq!(said.photographed.len(), 1);
    assert!(said.photographed[0].unknown_characters);
    assert!(said.losses().contains(Loss::UnknownCharacter));
    // The font went with the page, so it is not named a second time as a font of the output.
    assert_eq!(said.unknown_characters, []);

    let mut stops = plan;
    for site in [
        "fonts/to-unicode-present",
        "fonts/to-unicode-values-are-usable",
        "fonts/to-unicode-maps-every-shown-code",
    ] {
        stops.stopped = without(&stops.stopped, site);
    }
    let (report, output) = convert_with_plan(&source, &stops);
    assert!(output.is_none(), "level U asks a character of every code");
    let said = conversion(&report).render();
    assert!(said.contains("PDF/A-2b"), "{said}");
    let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", TWO_B));
    written(&report, output);
}

/// `answers` with nothing admitted at `site`.
fn without(answers: &SiteAnswers, site: &str) -> SiteAnswers {
    let mut left = SiteAnswers::default();
    for (at, losses) in answers.iter() {
        left.admit(
            at,
            if at == site {
                Losses::default()
            } else {
                losses
            },
        );
    }
    left
}

#[test]
fn text_the_file_replaces_is_laid_once() {
    // §14.9.4's own example, "Drucker" broken as "Druk-ker", with its replacement `c` for `k-k`, and
    // a replacement over codes only this reader would name, which the file then does.
    let source = Conforming {
        resources: "/Font << /F1 6 0 R /F2 7 0 R >>".to_owned(),
        contents: Some((
            String::new(),
            b"BT /F1 12 Tf 10 100 Td (Dru) Tj /Span << /ActualText (c) >> BDC (k-) Tj 0 -14 Td \
              (k) Tj EMC (ker) Tj 0 -14 Td /Span << /ActualText (three words here) >> BDC \
              /F2 12 Tf (abc) Tj EMC ET 1 2 Frobnicate"
                .to_vec(),
        )),
        objects: symbolic_beside_helvetica(),
        ..Conforming::part_two()
    }
    .build();
    let words = |bytes: &[u8]| read_back(bytes).split_whitespace().collect::<String>();
    assert_eq!(words(&source), "Druckerthreewordshere");
    for target in [TWO_B, Target::Two(Level::U)] {
        let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", target));
        let output = written(&report, output);
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        assert_eq!(words(&output), "Druckerthreewordshere", "{target}");
    }
}

/// 3290-C05, ADR 10020: a code nothing names, shown in a layer that is off or under a replacement
/// the file states. ISO 32000-2 §8.11.4.1 has the first not shown, and §14.9.4 has the
/// replacement stand for the second, so neither is a character the archive's text lacks.
#[test]
fn a_code_the_page_hides_or_replaces_lacks_no_character() {
    let replaced = a_page_no_reader_can_read(
        "",
        b"BT /F1 12 Tf 10 60 Td /Span << /ActualText (a) >> BDC <0024> Tj EMC ET",
        "",
        &[],
    );
    // The fixture shows its codes once in the open; the case under test wants them only covered.
    let covered = |bytes: Vec<u8>, by: &[u8; 15]| -> Vec<u8> {
        let open = b"<00240025> Tj ET ";
        let at = bytes
            .windows(open.len())
            .position(|window| window == open)
            .expect("the fixture's string");
        let mut bytes = bytes;
        bytes[at..at + 14].copy_from_slice(&by[..14]);
        bytes
    };
    let replaced = covered(replaced, b"()             ");
    for target in [TWO_B, Target::Two(Level::U)] {
        let (report, output) = convert_with_plan(&replaced, &shipped("at-least-a-scan", target));
        let output = written(&report, output);
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{target}"
        );
        assert_eq!(read_back(&output).trim(), "a", "{target}");
        let conversion = conversion(&report);
        let page = conversion.photographed.first().expect("one page a picture");
        assert_eq!(page.unnamed_codes, 0, "{target}");
    }
}

/// The other half of 3290-C05: ISO 32000-2 §8.11.3.2 shows nothing of a group that is off, so a code
/// there has no character to owe the text under the picture.
#[test]
fn a_code_in_a_layer_that_is_off_lacks_no_character() {
    let source = Conforming {
        catalog: "/OCProperties << /OCGs [9 0 R] /D << /Name (Default) /Order [9 0 R] \
                  /OFF [9 0 R] >> >>"
            .to_owned(),
        resources: "/Font << /F1 6 0 R >> /Properties << /MC0 9 0 R >>".to_owned(),
        contents: Some((
            String::new(),
            b"1 2 Frobnicate /OC /MC0 BDC BT /F1 12 Tf 10 60 Td <0024> Tj ET EMC".to_vec(),
        )),
        objects: vec![
            "<< /Type /Font /Subtype /Type0 /BaseFont /Arial /Encoding /Identity-H \
             /DescendantFonts [7 0 R] >>"
                .to_owned(),
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Arial /CIDSystemInfo \
             << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 8 0 R \
             /DW 1000 /W [36 [667 667]] >>"
                .to_owned(),
            "<< /Type /FontDescriptor /FontName /Arial /Flags 32 \
             /FontBBox [-665 -325 2000 1006] /ItalicAngle 0 /Ascent 905 /Descent -212 \
             /CapHeight 716 /StemV 80 >>"
                .to_owned(),
            "<< /Type /OCG /Name (Hidden) >>".to_owned(),
        ],
        ..Conforming::part_two()
    }
    .build();
    for target in [TWO_B, Target::Two(Level::U)] {
        let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", target));
        let output = written(&report, output);
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{target}"
        );
        let conversion = conversion(&report);
        let page = conversion.photographed.first().expect("one page a picture");
        assert_eq!(page.unnamed_codes, 0, "{target}");
        assert!(!page.unknown_characters, "{target}");
    }
}

/// 3290-C06, ADR 10020: a report about a font says nothing of its characters. The program here is
/// no program, which the page reports, and `/WinAnsiEncoding` names every code it shows (ISO
/// 32000-2 Annex D.2), so the picture at Level U has its text under it.
#[test]
fn a_report_about_a_font_is_not_a_code_without_a_character() {
    let source = Conforming {
        resources: "/Font << /F1 6 0 R >>".to_owned(),
        contents: Some((
            String::new(),
            b"BT /F1 12 Tf 10 100 Td (Hello) Tj ET 1 2 Frobnicate".to_vec(),
        )),
        objects: vec![
            "<< /Type /Font /Subtype /TrueType /BaseFont /Damaged /FirstChar 72 /LastChar 111 \
             /Widths 9 0 R /FontDescriptor 7 0 R /Encoding /WinAnsiEncoding >>"
                .to_owned(),
            "<< /Type /FontDescriptor /FontName /Damaged /Flags 32 /FontBBox [0 -200 1000 900] \
             /ItalicAngle 0 /Ascent 900 /Descent -200 /CapHeight 700 /StemV 80 /FontFile2 8 0 R >>"
                .to_owned(),
            "<< /Length 4 /Length1 4 >>\nstream\njunk\nendstream".to_owned(),
            format!("[{}]", "600 ".repeat(40)),
        ],
        ..Conforming::part_two()
    }
    .build();
    for target in [TWO_B, Target::Two(Level::U)] {
        let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", target));
        let output = written(&report, output);
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{target}"
        );
        assert_eq!(conversion(&report).photographed.len(), 1, "{target}");
        assert_eq!(read_back(&output).trim(), "Hello", "{target}");
    }
}

#[test]
fn a_character_this_reader_assumed_is_not_laid_under_the_picture() {
    // §9.6.5.1 has the encoding of a symbolic font be its program's own, and this one embeds none and
    // states none: what its codes are read as is this reader's choice, which the archive would state
    // as the producer's words (ADR 10001).
    let source = Conforming {
        resources: "/Font << /F1 6 0 R /F2 7 0 R >>".to_owned(),
        contents: Some((
            String::new(),
            b"BT /F1 12 Tf 10 100 Td (Hello) Tj /F2 12 Tf 0 -20 Td (abc) Tj ET 1 2 Frobnicate"
                .to_vec(),
        )),
        objects: symbolic_beside_helvetica(),
        ..Conforming::part_two()
    }
    .build();
    assert!(
        read_back(&source).contains("abc"),
        "this reader reads the codes"
    );
    let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", TWO_B));
    let output = written(&report, output);
    let pages = &conversion(&report).photographed;
    assert_eq!((pages.len(), pages[0].unnamed_codes), (1, 3));
    assert_eq!(pages[0].unnamed_in, [("Marks".to_owned(), 3)]);
    let named = pages[0].text_layer_named();
    assert!(named.contains("but for 3 character codes"), "{named}");
    assert!(named.contains("(3 in Marks)"), "{named}");
    assert_eq!(read_back(&output).trim(), "Hello");
    // Level U asks a value of each code: the one that says the character is unknown, never the guess.
    let (report, output) =
        convert_with_plan(&source, &shipped("at-least-a-scan", Target::Two(Level::U)));
    let output = written(&report, output);
    let under = read_back(&output);
    assert!(!under.contains("abc"), "{under}");
    assert_eq!(under.matches('\u{FFFD}').count(), 3, "{under}");
    let page = &conversion(&report).photographed[0];
    assert!(page.unknown_characters);
    // What lies under the picture is not said to be left out of it.
    let named = page.text_layer_named();
    assert!(
        named.contains("U+FFFD standing in it for each of 3"),
        "{named}"
    );
    assert!(named.contains("(3 in Marks)"), "{named}");
    assert!(!named.contains("but for"), "{named}");
}

#[test]
fn a_value_that_says_nothing_is_not_laid_under_the_picture_where_the_file_says_the_character() {
    // ISO 19005-2 section 6.2.11.7.2 calls U+0000, U+FEFF and U+FFFE "simply placeholders", and
    // ISO 32000-2 section 9.10.2 has WinAnsiEncoding name code 0x48 `H` (ADR 10173).
    for placeholder in ["0000", "FEFF", "FFFE"] {
        let map = format!("1 beginbfchar <48> <{placeholder}> endbfchar");
        let source = Conforming {
            resources: "/Font << /F1 6 0 R >>".to_owned(),
            contents: Some((
                String::new(),
                b"BT /F1 12 Tf 10 100 Td (Hello) Tj ET 1 2 Frobnicate".to_vec(),
            )),
            objects: vec![HELVETICA.replace(">>", "/ToUnicode 7 0 R >>")],
            binary_objects: vec![stream(&format!("/Length {}", map.len()), map.as_bytes())],
            ..Conforming::part_two()
        }
        .build();
        for target in [TWO_B, Target::Two(Level::U)] {
            let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", target));
            let output = written(&report, output);
            assert_eq!(read_back(&output), "Hello", "{target} {placeholder}");
            assert_eq!(conversion(&report).photographed[0].unnamed_codes, 0);
        }
    }
}

#[test]
fn text_this_reader_did_not_read_is_said_so_and_never_that_the_page_shows_none() {
    // The page names a font its resources do not hold (ISO 32000-2 section 9.3.1), so no code of the
    // string is read; what the page says there is known to nobody (ADR 10173).
    for (content, laid) in [
        ("BT /F9 12 Tf 10 100 Td (abc) Tj ET", false),
        (
            "BT /F1 12 Tf 10 100 Td (Hello) Tj /F9 12 Tf (abc) Tj ET",
            true,
        ),
    ] {
        let source = a_page_showing(content);
        let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", TWO_B));
        written(&report, output);
        let said = conversion(&report);
        let page = &said.photographed[0];
        assert_eq!((page.text_laid, page.text_unread), (laid, true));
        let named = page.text_layer_named();
        assert!(named.contains("were not read"), "{named}");
        let said = said.render();
        assert!(!said.contains("showing no text"), "{said}");
    }
    let (report, output) = convert_with_plan(
        &a_page_showing("BT /F1 12 Tf 10 100 Td (Hello) Tj ET"),
        &shipped("at-least-a-scan", TWO_B),
    );
    written(&report, output);
    assert!(!conversion(&report).photographed[0].text_unread);
}

#[test]
fn the_statement_page_says_of_an_unknown_character_where_it_is() {
    let source = Conforming {
        resources: "/Font << /F1 6 0 R /F2 7 0 R >>".to_owned(),
        contents: Some((
            String::new(),
            b"BT /F1 12 Tf 10 100 Td (Hello) Tj /F2 12 Tf 0 -20 Td (abc) Tj ET 1 2 Frobnicate"
                .to_vec(),
        )),
        objects: symbolic_beside_helvetica(),
        ..Conforming::part_two()
    }
    .build();
    for (target, says, says_not) in [
        (TWO_B, "and so not under the photograph: 3", "as U+FFFD"),
        (
            Target::Two(Level::U),
            "each under the photograph as U+FFFD",
            "not under the photograph",
        ),
    ] {
        let (report, output) = convert_with_plan(&source, &shipped("state-every-loss", target));
        let output = written(&report, output);
        let statement = conversion(&report).statement.as_ref().expect("a statement");
        let said = stated(&output, statement);
        assert!(holds_fact(&said, says), "{target}: {said}");
        assert!(!holds_fact(&said, says_not), "{target}: {said}");
        assert!(
            holds_fact(&said, "Fonts they are shown in: Marks (3)"),
            "{target}: {said}"
        );
    }
}

/// The same loss where the page stays text: its entry names the font and how many of its codes.
#[test]
fn the_statement_page_names_the_font_of_a_code_mapped_to_an_unknown_character() {
    let source = a_type_three_font_mapped_by("C66", &["<41> <0041>"]);
    let (report, output) =
        convert_with_plan(&source, &shipped("state-every-loss", Target::Two(Level::U)));
    let output = written(&report, output);
    assert_eq!(conversion(&report).photographed, []);
    let statement = conversion(&report).statement.as_ref().expect("a statement");
    let said = stated(&output, statement);
    assert!(
        holds_fact(
            &said,
            "Without a character: F1: 1 of the 2 codes shown in it"
        ),
        "{said}"
    );
}

/// An operator no standard defines beside an image behind a filter this reader does not run.
fn a_page_with_an_image_nobody_decodes() -> Vec<u8> {
    Conforming {
        resources: "/Font << /F1 6 0 R >> /XObject << /Im0 7 0 R >>".to_owned(),
        contents: Some((
            String::new(),
            b"BT /F1 12 Tf 10 100 Td (Hello) Tj ET 1 2 Frobnicate q 10 0 0 10 0 0 cm /Im0 Do Q"
                .to_vec(),
        )),
        objects: vec![HELVETICA.to_owned()],
        binary_objects: vec![stream(
            "/Type /XObject /Subtype /Image /Width 4 /Height 4 /ColorSpace /DeviceGray \
             /BitsPerComponent 8 /Filter /Frobnicate",
            &[0; 16],
        )],
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn a_page_drawn_in_part_is_kept_as_far_as_it_is_drawn_and_what_is_missing_is_named() {
    let source = a_page_with_an_image_nobody_decodes();
    let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", TWO_B));
    let output = written(&report, output);
    assert_eq!(holds(&output, TWO_B).verdict(), Verdict::Conforms);
    let said = conversion(&report).render();
    assert!(said.contains("picture-incomplete"), "{said}");
    assert!(said.contains("Im0"), "what is missing is named: {said}");
    assert_eq!(read_back(&output), "Hello");
}

#[test]
fn the_statement_page_names_every_page_kept_as_a_picture_and_what_each_does_not_show() {
    let source = with_more_pages(a_page_with_an_image_nobody_decodes(), 69, 0);
    let target = Target::Four(Flavour::Plain);
    let (report, output) = convert_with_plan(&source, &shipped("state-every-loss", target));
    let output = written(&report, output);
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(conversion(&report).photographed.len(), 70);
    let statement = conversion(&report)
        .statement
        .as_ref()
        .expect("a page of statements");
    let said = stated(&output, statement);
    assert!(holds_fact(&said, "Page: 1, photographed"), "{said}");
    assert!(holds_fact(&said, "Not drawn on page 1: "), "{said}");
    assert!(holds_fact(&said, "Im0"), "{said}");
    assert!(holds_fact(&said, "Page: 2 to 70, photographed"), "{said}");
}

#[test]
#[ignore = "half a minute: a million names are looked up each time the page is read"]
fn a_page_with_more_names_than_are_kept_gets_its_picture() {
    // The record of which fonts a page shows holds a million names, so the font in front of them is
    // known to need the picture and one after them would not be. One dictionary of 62 000 names is as many as this reader reads of one, and each form that
    // selects them makes them its own.
    let (mut names, mut defined) = (String::new(), String::from("<< /ExtGState << "));
    for name in 0..62_000 {
        let _ = write!(names, "/{name:x} gs ");
        let _ = write!(defined, "/{name:x} 9 0 R ");
    }
    defined.push_str(">> >>");
    let form = format!(
        "<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] /Resources 10 0 R /Length {} >>\nstream\n\
         {names}\nendstream",
        names.len().saturating_add(1)
    );
    let mut objects = vec!["<< /Type /ExtGState >>", defined.as_str()];
    objects.extend([form.as_str(); 17]);
    let (mut forms, mut painted) = (String::from(">> /XObject << "), String::new());
    for form in 0..17 {
        let _ = write!(forms, "/G{form} {} 0 R ", form + 11);
        let _ = write!(painted, "/G{form} Do ");
    }
    let source = a_page_no_reader_can_read(&forms, painted.as_bytes(), "", &objects);
    let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", TWO_B));
    let output = written(&report, output);
    assert_eq!(holds(&output, TWO_B).verdict(), Verdict::Conforms);
    assert_eq!(
        conversion(&report).photographed.len(),
        1,
        "{}",
        conversion(&report).render()
    );
}

#[test]
fn a_page_written_inside_the_page_tree_is_given_an_object_and_its_picture() {
    // Table 30 makes /Kids an array of indirect references; the page is written inside it.
    let mut source = a_page_with_text_and_an_undefined_operator();
    let text = String::from_utf8_lossy(&source).into_owned();
    let previous = text.rsplit_once("startxref\n").expect("xref").1;
    let previous = previous.lines().next().expect("offset").to_owned();
    let at = source.len();
    source.extend_from_slice(
        b"2 0 obj\n<< /Type /Pages /Count 1 /Kids [<< /Type /Page /Parent 2 0 R /MediaBox \
          [0 0 200 200] /Resources << /Font << /F1 6 0 R >> >> /Contents 4 0 R >>] >>\nendobj\n",
    );
    let table = source.len();
    let trailer = text.rsplit_once("trailer").expect("a trailer").1;
    let trailer = trailer.split_once("startxref").expect("its end").0;
    let trailer = trailer.replacen("<<", &format!("<< /Prev {previous}"), 1);
    source.extend_from_slice(
        format!("xref\n2 1\n{at:010} 00000 n \ntrailer{trailer}startxref\n{table}\n%%EOF\n")
            .as_bytes(),
    );
    let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", TWO_B));
    let output = written(&report, output);
    assert_eq!(holds(&output, TWO_B).verdict(), Verdict::Conforms);
    assert_eq!(conversion(&report).photographed.len(), 1);
    assert!(largest_difference(&drawn(&source), &drawn(&output)) <= 1);
}

/// A page with a Square annotation that stays, whose appearance holds an operator no standard
/// defines, and `beside` further annotations.
fn a_page_with_a_fault_in_an_appearance(subtype: &str) -> Vec<u8> {
    Conforming {
        resources: "/Font << /F1 6 0 R >>".to_owned(),
        page: "/Annots [7 0 R]".to_owned(),
        contents: Some((
            String::new(),
            b"BT /F1 12 Tf 10 100 Td (Hello) Tj ET".to_vec(),
        )),
        objects: vec![
            HELVETICA.to_owned(),
            format!(
                "<< /Type /Annot /Subtype /{subtype} /Rect [20 20 70 70] /F 4 /Contents (seen) \
                 /AP << /N 8 0 R >> >>"
            ),
        ],
        binary_objects: vec![stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 50 50] /Resources << >>",
            b"0.8 0.1 0.1 rg 0 0 30 40 re f 3 Twirl",
        )],
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn a_fault_inside_an_appearance_puts_the_annotations_marks_in_the_picture_and_the_annotation_stays()
{
    let source = a_page_with_a_fault_in_an_appearance("Square");
    let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", TWO_B));
    let output = written(&report, output);
    assert_eq!(holds(&output, TWO_B).verdict(), Verdict::Conforms);
    assert_eq!(conversion(&report).photographed.len(), 1);
    assert!(largest_difference(&drawn(&source), &drawn(&output)) <= 1);
    assert_eq!(read_back(&output), "Hello");
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("a page");
    let annotations = document.get_key(&page.dict, "Annots");
    let annotations = annotations.as_array().expect("the page lists it").to_vec();
    assert_eq!(annotations.len(), 1);
    let square = document.resolve(&annotations[0]);
    assert_eq!(
        document.get_key(square.as_dict().expect("a dictionary"), "Contents"),
        Object::String(b"seen".to_vec().into()),
        "the annotation keeps what was written in it"
    );
}

/// A CFF INDEX (Adobe Technical Note #5176 section 5) with offsets of four bytes.
fn index(items: &[Vec<u8>]) -> Vec<u8> {
    let mut out = u16::try_from(items.len())
        .expect("few items")
        .to_be_bytes()
        .to_vec();
    if items.is_empty() {
        return out;
    }
    out.push(4);
    let mut offset = 1_u32;
    out.extend(offset.to_be_bytes());
    for item in items {
        offset = offset.saturating_add(u32::try_from(item.len()).expect("a small item"));
        out.extend(offset.to_be_bytes());
    }
    out.extend(items.concat());
    out
}

/// A bare CFF of `.notdef`, `space`, `exclam` and `quotedbl` under the predefined `ISOAdobe`
/// charset, both marks a triangle 500 units wide. `exclam` then calls ten levels of global
/// subroutines, each calling the next `fan` times: at 3 it is drawn, at 5 it is past the operations
/// this program's evaluator runs for one glyph (ADR 2572).
fn two_triangles(fan: usize) -> Vec<u8> {
    const LEVELS: u8 = 10;
    let subroutines: Vec<Vec<u8>> = (1..=LEVELS)
        .map(|next| {
            // Technical Note #5177 section 4.7: the operand is 107 less than the subroutine's
            // number, and a number `v` of one byte is `v + 139`; 29 is `callgsubr`, 11 `return`.
            let calls = if next < LEVELS { fan } else { 0 };
            let mut one = [next.saturating_add(32), 29].repeat(calls);
            one.push(11);
            one
        })
        .collect();
    // `500 0 0 rmoveto 100 0 rlineto 0 100 rlineto`, whose first number is the width.
    let triangle = [28, 1, 244, 139, 139, 21, 239, 139, 5, 139, 239, 5];
    let glyphs = index(&[
        vec![28, 1, 244, 14],
        vec![28, 1, 244, 14],
        [&triangle[..], &[32, 29, 14]].concat(),
        [&triangle[..], &[14]].concat(),
    ]);
    let header = [vec![1, 0, 4, 4], index(&[b"Triangles".to_vec()])].concat();
    let after = [index(&[]), index(&subroutines)].concat();
    // The Top DICT: `CharStrings` (17) and `Private` (18), of no bytes, each offset five bytes long.
    let top = |at: u32| {
        let offset = |at: u32| [&[29][..], &at.to_be_bytes()[..]].concat();
        index(&[[offset(at), vec![17], offset(0), offset(at), vec![18]].concat()])
    };
    let at: usize = [header.len(), top(0).len(), after.len()].iter().sum();
    let top = top(u32::try_from(at).expect("a small program"));
    [header, top, after, glyphs].concat()
}

/// A page showing two glyphs of an embedded font every row about fonts passes, and then an operator
/// no standard defines.
fn a_page_with_two_triangles(fan: usize) -> Vec<u8> {
    let program = two_triangles(fan);
    Conforming {
        resources: "/Font << /F1 6 0 R >>".to_owned(),
        contents: Some((
            String::new(),
            b"BT /F1 48 Tf 10 100 Td (!\") Tj ET 1 2 Frobnicate".to_vec(),
        )),
        objects: vec![
            "<< /Type /Font /Subtype /Type1 /BaseFont /Triangles /FirstChar 33 /LastChar 34 \
             /Widths [500 500] /FontDescriptor 7 0 R /Encoding /WinAnsiEncoding >>"
                .to_owned(),
            "<< /Type /FontDescriptor /FontName /Triangles /Flags 32 /FontBBox [0 0 500 100] \
             /ItalicAngle 0 /Ascent 100 /Descent 0 /CapHeight 100 /StemV 80 /FontFile3 8 0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![stream("/Subtype /Type1C", &program)],
        ..Conforming::part_two()
    }
    .build()
}

/// `at-least-a-scan` for a person who takes a picture of a page and not one that lacks a mark.
fn without_an_incomplete_picture(target: Target) -> ArchivePlan {
    let text = pdf_archive_convert::profiles::named("at-least-a-scan")
        .expect("a shipped profile")
        .text;
    let line = "picture-incomplete = \"discard\"\n";
    assert!(text.contains(line), "the profile answers it once");
    let text = text.replace(line, "");
    let config = pdf_archive_convert::Configuration::read(&text, target).expect("it reads");
    ArchivePlan {
        authorised: config.everywhere(),
        stopped: config.stopped(target),
        ..plan_from(&text, target)
    }
}

#[test]
fn a_glyph_the_picture_lacks_is_named_though_every_row_about_fonts_passed() {
    // ADR 9980: what the picture does not show is a loss of its own, wherever it is asked.
    let source = a_page_with_two_triangles(5);
    let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", TWO_B));
    let output = written(&report, output);
    assert_eq!(holds(&output, TWO_B).verdict(), Verdict::Conforms);
    let pages = &conversion(&report).photographed;
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].fonts, Vec::<String>::new(), "no font row failed");
    let said = conversion(&report).render();
    assert!(said.contains("picture-incomplete"), "{said}");
    assert!(said.contains("font /F1: the evaluator refuses"), "{said}");
    let history = String::from_utf8_lossy(&output).into_owned();
    assert!(
        history.contains("the evaluator refuses the outline"),
        "the file's own history"
    );

    let (report, output) = convert_with_plan(&source, &without_an_incomplete_picture(TWO_B));
    assert!(output.is_none(), "{}", conversion(&report).render());
    let said = conversion(&report).render();
    assert!(
        said.contains("picture-incomplete"),
        "the refusal says how: {said}"
    );

    // Both glyphs drawn: there is nothing to name, and nothing to ask.
    let sound = a_page_with_two_triangles(3);
    let (report, output) = convert_with_plan(&sound, &without_an_incomplete_picture(TWO_B));
    written(&report, output);
    assert_eq!(conversion(&report).photographed[0].missing, [""; 0]);
}

/// A page whose content is `content` in Helvetica as `/F1`, then an operator no standard defines.
fn a_page_showing(content: &str) -> Vec<u8> {
    Conforming {
        resources: "/Font << /F1 6 0 R >>".to_owned(),
        contents: Some((
            String::new(),
            format!("{content} 1 2 Frobnicate").into_bytes(),
        )),
        objects: vec![HELVETICA.to_owned()],
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn a_replacement_longer_than_one_code_may_stand_for_is_read_back_whole() {
    // §9.10.3 gives the destination of one code at most 512 bytes, 256 units of UTF-16BE, and
    // §14.9.4 sets no length to a replacement.
    let words = (0..100).fold(String::new(), |words, word| words + &format!("w{word:02} "));
    let words = words.trim_end();
    let source = a_page_showing(&format!(
        "/Span << /ActualText ({words}) >> BDC BT /F1 12 Tf 10 100 Td (x) Tj ET EMC"
    ));
    assert_eq!(read_back(&source), words);
    for target in [TWO_B, Target::Two(Level::U), Target::Four(Flavour::Plain)] {
        let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", target));
        let output = written(&report, output);
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        assert_eq!(read_back(&output), words, "{target}");
    }
}

/// 3330-C01, ADR 10219: ISO 19005-2 section 6.2.11.7.2 refuses U+0000, U+FEFF and U+FFFE in what a
/// map states, and ISO 32000-2 §14.9.4 has the words beside one stand for the content all the same.
#[test]
fn a_replacement_keeps_its_words_where_it_holds_a_character_no_map_may_state() {
    let text = "BT /F1 12 Tf 10 100 Td (x) Tj ET EMC";
    let drawing = "10 10 20 20 re f EMC";
    for (stated, content, kept) in [
        ("0077006F00720064FEFF", text, "word"),
        ("0077006F00000072FFFE0064", text, "word"),
        ("0057FEFF", drawing, "W"),
        // One of nothing else is an empty replacement: no word is there, and none is lacked.
        ("FEFF", text, ""),
        ("FEFF", drawing, ""),
    ] {
        let source = a_page_showing(&format!(
            "/Span << /ActualText <FEFF{stated}> >> BDC {content}"
        ));
        for target in [TWO_B, Target::Two(Level::U), Target::Four(Flavour::Plain)] {
            let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", target));
            let output = written(&report, output);
            assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
            assert_eq!(read_back(&output), kept, "{target} {stated}");
            let page = &conversion(&report).photographed[0];
            assert_eq!(page.unnamed_codes, 0, "{target} {stated}");
            assert_eq!(page.unseen_characters, 0, "{target} {stated}");
            assert!(
                !conversion(&report)
                    .losses()
                    .contains(Loss::UnknownCharacter)
            );
        }
    }
}

#[test]
fn a_letter_that_is_a_drawing_is_read_back_where_the_file_says_which_letter_it_is() {
    // §14.9.4: the replacement stands for "the content", and names an illuminated character as a case.
    let source = a_page_showing(
        "/Span << /ActualText (W) >> BDC 10 10 20 20 re f EMC BT /F1 12 Tf 40 10 Td (ord) Tj ET",
    );
    assert_eq!(read_back(&source), "Word");
    for target in [TWO_B, Target::Two(Level::U)] {
        let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", target));
        let output = written(&report, output);
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        assert_eq!(read_back(&output), "Word", "{target}");
        let letter = &placed(&output)[0];
        assert_eq!(letter.0, "W");
        // The drawing is 20 units square at (10, 10), and a letter's box reaches below its foot.
        let (left, foot) = (letter.1[0], letter.1[1]);
        assert!((left - 10.0).abs() < 0.5, "{:?}", letter.1);
        assert!((0.0..=10.5).contains(&foot), "{:?}", letter.1);
    }
}

#[test]
fn text_written_downwards_is_read_back_as_the_line_it_is() {
    // §9.7.4.3: in vertical writing the glyphs of one line follow one another down the page.
    let map = "/CIDInit /ProcSet findresource begin 12 dict begin begincmap \
               1 begincodespacerange <0000> <FFFF> endcodespacerange \
               3 beginbfchar <0001> <7E26> <0002> <66F8> <0003> <304D> endbfchar \
               endcmap end end";
    let source = Conforming {
        resources: "/Font << /F1 6 0 R >>".to_owned(),
        contents: Some((
            String::new(),
            b"BT /F1 20 Tf 100 180 Td <000100020003> Tj 0 -70 Td <0001> Tj -40 70 Td <0002> Tj ET \
              1 2 Frobnicate"
                .to_vec(),
        )),
        objects: vec![
            "<< /Type /Font /Subtype /Type0 /BaseFont /Upright-Identity-V /Encoding /Identity-V \
             /DescendantFonts [7 0 R] /ToUnicode 9 0 R >>"
                .to_owned(),
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Upright /CIDSystemInfo \
             << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /DW 1000 \
             /FontDescriptor 8 0 R >>"
                .to_owned(),
            "<< /Type /FontDescriptor /FontName /Upright /Flags 4 /FontBBox [0 -120 1000 880] \
             /ItalicAngle 0 /Ascent 880 /Descent -120 /CapHeight 880 /StemV 80 >>"
                .to_owned(),
        ],
        binary_objects: vec![stream("", map.as_bytes())],
        ..Conforming::part_two()
    }
    .build();
    let read = read_back(&source);
    assert_eq!(
        read.lines().next(),
        Some("\u{7e26}\u{66f8}\u{304d} \u{7e26}")
    );
    assert_eq!(read.lines().count(), 2, "two columns are two lines");
    let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", TWO_B));
    let output = written(&report, output);
    assert_eq!(conversion(&report).photographed.len(), 1);
    assert_eq!(read_back(&output), read);
    // Each character is over the ground it stood on.
    for (one, other) in placed(&source).iter().zip(placed(&output)) {
        assert_eq!(one.0, other.0);
        let middle = |quad: &[f32; 8]| {
            (
                (quad[0] + quad[2] + quad[4] + quad[6]) / 4.0,
                (quad[1] + quad[3] + quad[5] + quad[7]) / 4.0,
            )
        };
        let (one, other) = (middle(&one.1), middle(&other.1));
        assert!(
            (one.0 - other.0).abs() < 0.5 && (one.1 - other.1).abs() < 0.5,
            "{one:?} {other:?}"
        );
    }
}

#[test]
fn text_the_page_does_not_show_is_not_written_under_its_picture() {
    // §14.11.2: the crop box is "the region to which the contents of the page shall be clipped",
    // and §8.5.4 paints nothing outside the clipping path.
    let shown = "BT /F1 12 Tf 10 100 Td (Shown) Tj ET ";
    let cut_away = [
        (
            "/CropBox [0 0 100 200]",
            "BT /F1 12 Tf 150 100 Td (Cut) Tj ET",
        ),
        (
            "",
            "q 0 0 50 50 re W n BT /F1 12 Tf 150 100 Td (Cut) Tj ET Q",
        ),
    ];
    for (page, cut) in cut_away {
        let source = Conforming {
            resources: "/Font << /F1 6 0 R >>".to_owned(),
            page: page.to_owned(),
            contents: Some((
                String::new(),
                format!("{shown} {cut} 1 2 Frobnicate").into_bytes(),
            )),
            objects: vec![HELVETICA.to_owned()],
            ..Conforming::part_two()
        }
        .build();
        assert!(read_back(&source).contains("Cut"));
        let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", TWO_B));
        let output = written(&report, output);
        assert_eq!(read_back(&output).trim(), "Shown", "{cut}");
        let said = conversion(&report).render();
        assert!(said.contains("does not show"), "the report says so: {said}");
    }
}

/// A page with a check box that is off, whose appearance for that state is `off` and for the other
/// `yes`.
fn a_page_with_a_check_box(state: &str, off: &[u8], yes: &[u8]) -> Vec<u8> {
    let form = |marks| {
        stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 20 20] /Resources << >>",
            marks,
        )
    };
    Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        contents: Some((String::new(), b"0 0 5 5 re f".to_vec())),
        objects: vec![format!(
            "<< /Type /Annot /Subtype /Widget /FT /Btn /T (box) {state} /Rect [20 20 40 40] \
                 /F 4 /AP << /N << /Off 7 0 R /Yes 8 0 R >> >> >>"
        )],
        binary_objects: vec![form(off), form(yes)],
        catalog: "/AcroForm << /Fields [6 0 R] >>".to_owned(),
        ..Conforming::part_two()
    }
    .build()
}

/// ISO 32000-2 section 12.5.5: a check box states an appearance for each of its states, and the page
/// shows the one `/AS` names.
/// Converts [`a_page_with_a_check_box`] to a file whose page is drawn as the source's, and says how
/// many bytes of marks its states `/Off` and `/Yes` keep, and what is reported.
fn the_states_kept(state: &str, off: &[u8], yes: &[u8]) -> (usize, usize, String) {
    let source = a_page_with_a_check_box(state, off, yes);
    let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", TWO_B));
    let output = written(&report, output);
    assert_eq!(holds(&output, TWO_B).verdict(), Verdict::Conforms);
    assert!(largest_difference(&drawn(&source), &drawn(&output)) <= 1);
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("a page");
    let annotations = document.get_key(&page.dict, "Annots");
    let widget = document.resolve(&annotations.as_array().expect("the page lists it")[0]);
    let appearance = document.get_key(widget.as_dict().expect("a dictionary"), "AP");
    let states = document.get_key(appearance.as_dict().expect("a dictionary"), "N");
    let marks = |state: &str| {
        let stream = document.get_key(states.as_dict().expect("the states"), state);
        let stream = stream.as_stream().expect("a stream").clone();
        document
            .decoded_stream_data(&stream)
            .expect("it decodes")
            .len()
    };
    let (off, yes) = (marks("Off"), marks("Yes"));
    (off, yes, conversion(&report).render())
}

/// Marks no rule is against, and the same with an operator no standard defines.
const SOUND: &[u8] = b"0 0 9 9 re f";
/// The second.
const FAULT: &[u8] = b"0 0 9 9 re f 3 Twirl";

#[test]
fn an_appearance_the_page_does_not_show_is_kept_where_it_is_sound_and_named_where_it_is_lost() {
    let converted = |off, yes| the_states_kept("/V /Off /AS /Off", off, yes);
    // The box as it is shown holds the fault: it is in the picture, and its tick still draws.
    let (off, yes, report) = converted(FAULT, SOUND);
    assert_eq!(off, 0);
    assert!(yes > 0, "{report}");
    assert!(!report.contains("draw nothing any more"), "{report}");
    // The tick holds it: no picture shows that, so the report says which state is gone.
    let (_, yes, report) = converted(SOUND, FAULT);
    assert_eq!(yes, 0);
    assert!(
        report.contains("draw nothing any more: /Yes of the annotation at 6 0"),
        "{report}"
    );
}

#[test]
fn a_profile_that_refuses_a_loss_refuses_every_picture() {
    for source in [
        a_page_with_text_and_an_undefined_operator(),
        a_page_with_an_image_nobody_decodes(),
        a_page_with_a_fault_in_an_appearance("Square"),
    ] {
        let (_, output) = convert_with_plan(&source, &shipped("refuse-any-loss", TWO_B));
        assert!(output.is_none());
    }
}

#[test]
fn the_state_of_a_box_that_states_none_is_the_one_its_value_names() {
    // Section 12.7.5.2.3: a check box's value "shall be used to select the appropriate appearance", so
    // with no /AS the page shows /Yes (ADR 9798), and that is what the picture shows.
    let converted = |off, yes| the_states_kept("/V /Yes", off, yes);
    let (off, yes, report) = converted(SOUND, FAULT);
    assert!(!report.contains("draw nothing any more"), "{report}");
    assert_eq!(yes, 0, "it is in the picture");
    assert!(off > 0, "and this one is not");
    // The other state holds the fault: that one is lost, and the shown one is not painted twice.
    let (off, yes, report) = converted(FAULT, SOUND);
    assert!(
        report.contains("draw nothing any more: /Off of the annotation at 6 0"),
        "{report}"
    );
    assert_eq!((off, yes), (0, 0));
}

#[test]
fn a_drawn_initial_after_a_heading_is_read_back_with_its_word() {
    let source = a_page_showing(
        "BT /F1 12 Tf 10 150 Td (Title) Tj ET /Span << /ActualText (W) >> BDC 10 -10 20 40 re f \
         EMC BT /F1 12 Tf 35 20 Td (ord) Tj ET",
    );
    let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", TWO_B));
    let output = written(&report, output);
    let (letter, word) = (&placed(&output)[5], &placed(&output)[6]);
    assert_eq!((letter.0.as_str(), word.0.as_str()), ("W", "o"));
    // One line: the same foot and the same height, and the letter ends where its word begins.
    assert!((letter.1[1] - word.1[1]).abs() < 0.5, "{letter:?} {word:?}");
    assert!((letter.1[5] - word.1[5]).abs() < 0.5, "{letter:?} {word:?}");
    assert!((letter.1[2] - word.1[0]).abs() < 0.5, "{letter:?} {word:?}");
    assert_eq!(read_back(&output), "Title\nWord");
}

#[test]
fn text_that_stands_for_what_was_not_drawn_is_not_said_to_be_clipped_away() {
    // Section 14.9.4's replacement is all that is left of an image under a filter nobody knows, so it
    // lies where the image would be.
    let source = a_page_showing(
        "/Span << /ActualText (seal) >> BDC q 30 0 0 20 50 60 cm BI /W 1 /H 1 /BPC 8 /CS /G \
         /F /Nobodys ID x EI Q EMC",
    );
    let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", TWO_B));
    let output = written(&report, output);
    let said = conversion(&report).render();
    assert!(!said.contains("clipped away"), "{said}");
    assert!(said.contains("picture-incomplete"), "{said}");
    assert_eq!(read_back(&output), "seal");
    let seal = &placed(&output)[0];
    assert!((seal.1[0] - 50.0).abs() < 0.5, "{seal:?}");
    assert!((seal.1[5] - 80.0).abs() < 0.5, "{seal:?}");

    // What a layer turned off holds is not on the page for a reason of its own (section 8.11.3.1), as
    // hidden glyphs are not, and it is not counted.
    let layered = Conforming {
        resources: "/Font << /F1 6 0 R >> /Properties << /Away 7 0 R >>".to_owned(),
        contents: Some((
            String::new(),
            b"/OC /Away BDC /Span << /ActualText (seal) >> BDC 50 60 30 20 re f EMC EMC \
              1 2 Frobnicate"
                .to_vec(),
        )),
        objects: vec![
            HELVETICA.to_owned(),
            "<< /Type /OCG /Name (Away) >>".to_owned(),
        ],
        catalog: "/OCProperties << /OCGs [7 0 R] /D << /Name (As shown) /Order [7 0 R] \
                  /OFF [7 0 R] >> >>"
            .to_owned(),
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = convert_with_plan(&layered, &shipped("at-least-a-scan", TWO_B));
    written(&report, output);
    let page = &conversion(&report).photographed[0];
    assert_eq!((page.unseen_characters, page.unplaced_characters), (0, 0));
    assert!(!page.text_laid);
    let named = page.text_layer_named();
    assert!(!named.contains("lies invisible under"), "{named}");
}

/// A character's place decides how it is laid and never whether the file names it (ADR 10289): text at
/// a size of nothing leaves no mark on the page and is counted as unseen, and a replacement over a
/// line of small type, one glyph as wide as two hundred of them are high, is laid like any other. Level
/// U asks a character of every code shown (ISO 19005-2 section 6.2.11.7.2), and here each has one.
#[test]
fn a_character_of_no_size_or_of_great_width_is_a_character_the_file_names() {
    let line = "W".repeat(250);
    for (content, text, unseen) in [
        (
            "BT /F1 12 Tf 10 100 Td (Hello) Tj /F1 0 Tf (none) Tj ET".to_owned(),
            "Hello",
            4,
        ),
        (
            format!("/Span << /ActualText (wide) >> BDC BT /F1 1 Tf 1 100 Td ({line}) Tj ET EMC"),
            "wide",
            0,
        ),
    ] {
        let source = a_page_showing(&content);
        for target in [TWO_B, Target::Two(Level::U)] {
            let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", target));
            let output = written(&report, output);
            assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
            assert_eq!(read_back(&output).trim(), text, "{target} {content}");
            let page = &conversion(&report).photographed[0];
            assert_eq!(
                (
                    page.unnamed_codes,
                    page.unknown_characters,
                    page.unseen_characters
                ),
                (0, false, unseen),
                "{target} {content}"
            );
        }
    }
}
