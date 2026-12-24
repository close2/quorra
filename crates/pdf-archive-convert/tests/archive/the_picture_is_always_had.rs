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
use pdf_syntax::object::Object;
use pdf_transform::render::{Drawing, Sizing};

const TWO_B: Target = Target::Two(Level::B);
/// §9.6.2.2's Helvetica, which the file names and does not embed.
const HELVETICA: &str =
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>";

/// The text the first page of `bytes` reads back.
fn read_back(bytes: &[u8]) -> String {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("a page");
    pdf_model::content::interpret(&document, &page).text
}

/// The first page of `bytes` drawn at `dpi`.
fn drawn_at(bytes: &[u8], dpi: f32) -> pdf_render::Raster {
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

#[test]
fn a_code_no_character_names_stops_level_u_with_the_level_that_converts() {
    let source = a_page_no_reader_can_read("", b"1 2 Frobnicate", "", &[]);
    let (report, output) =
        convert_with_plan(&source, &shipped("at-least-a-scan", Target::Two(Level::U)));
    assert!(output.is_none(), "level U asks a character of every code");
    let said = conversion(&report).render();
    assert!(said.contains("PDF/A-2b"), "{said}");
    let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", TWO_B));
    written(&report, output);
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
    assert_eq!(read_back(&output).trim(), "Hello");
    let (report, output) =
        convert_with_plan(&source, &shipped("at-least-a-scan", Target::Two(Level::U)));
    assert!(output.is_none(), "{}", conversion(&report).render());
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
