//! A font written directly in the resources of several pages is one font, proved over the text of
//! all of them (ADR 9640).
//!
//! ISO 32000-2 §7.7.3.4 lets one resource dictionary serve every page beneath a page tree node, and
//! §7.3.10 makes a direct value and a reference to it one value, so equal dictionaries written out
//! as one object (ADR 2162) are what every one of those pages shows its text in. The widths a page
//! places its glyphs by are the dictionary's (§9.2.4), and ISO 19005-2 section 6.2.11.5 holds the
//! embedded program to them for every code shown, on whichever page.

use super::{
    Conforming, Decision, Level, Target, Verdict, a_supplied_font, convert_with_plan, decision,
    holds, stream,
};
use pdf_syntax::object::Object;
use pdf_syntax::{Document, Limits};

/// Two pages whose `/Resources` write the font `font` directly under `/F1`, the first showing
/// `first` in it and the second `second`, with `objects` numbered from 8.
fn two_pages_writing(font: &str, (first, second): (&str, &str), objects: Vec<Vec<u8>>) -> Vec<u8> {
    let resources = format!(
        "/Font << /F1 {font} >> /ColorSpace << /CS0 [/CalGray << /WhitePoint [0.9505 1.0 1.089] \
         >>] >>"
    );
    let content = |text: &str| format!("/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td {text} Tj ET");
    let page = format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 7 0 R \
         /Resources << {resources} >> >>"
    );
    let shown = content(second);
    Conforming {
        resources,
        contents: Some((String::new(), content(first).into_bytes())),
        objects: vec![page],
        more_pages: vec![6],
        binary_objects: std::iter::once(stream(
            &format!("/Length {}", shown.len()),
            shown.as_bytes(),
        ))
        .chain(objects)
        .collect(),
        ..Conforming::part_two()
    }
    .build()
}

/// The program embedded for the font page `index` shows as `/F1`, loaded as the page would.
fn font_of_page(held: &Document, index: usize) -> pdf_font::LoadedFont {
    let page = pdf_model::Pages::new(held).get(index).expect("the page");
    let fonts = held.get_key(&page.resources, "Font");
    let font = held.get_key(fonts.as_dict().expect("the fonts"), "F1");
    pdf_font::LoadedFont::load(held, font.as_dict().expect("the font"), "F1").expect("it loads")
}

/// §9.2.4's widths: `A` at the face's own 667 on page one and `B`, which Helvetica advances by 667,
/// at 500 on page two. The one program written for the font states both.
#[test]
fn a_code_only_a_later_page_shows_is_asked_of_the_face() {
    let source = two_pages_writing(
        "<< /Type /Font /Subtype /TrueType /BaseFont /Helvetica /FirstChar 65 /LastChar 66 \
         /Widths [667 500] /Encoding /WinAnsiEncoding /FontDescriptor 8 0 R >>",
        ("(A)", "(B)"),
        vec![
            b"<< /Type /FontDescriptor /FontName /Helvetica /Flags 32 /FontBBox [-166 -225 1000 \
              931] /ItalicAngle 0 /Ascent 718 /Descent -207 /CapHeight 718 /StemV 88 >>"
                .to_vec(),
        ],
    );
    let plan = a_supplied_font(Target::Two(Level::B), "NotThisFont", &[]);
    let (report, output) = convert_with_plan(&source, &plan);
    let Some(output) = output else {
        panic!(
            "it converts: {:?}",
            decision(&report, "fonts/font-programs-embedded")
        );
    };
    let held = Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("it opens");
    for (page, code, width) in [(0, b'A', 0.667), (1, b'B', 0.5)] {
        let font = font_of_page(&held, page);
        assert!(!font.is_substituted());
        let advance = font
            .program_advance(pdf_font::Code::single_byte(code))
            .expect("the program states it");
        assert!((advance - width).abs() < 0.0015, "{advance} for {width}");
    }
    assert_eq!(
        holds(&output, Target::Two(Level::B)).verdict(),
        Verdict::Conforms
    );
}

/// The same font with no descriptor, whose route embeds a face unmodified or not at all
/// (`doc/questions/A550`, ADR 2146): the width only page two shows is one the face does not have,
/// so the refusal a page showing both codes gets is the one these two pages get.
#[test]
fn a_font_with_no_descriptor_is_refused_for_the_width_a_later_page_shows() {
    let font = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /FirstChar 65 /LastChar 66 \
                /Widths [667 500] >>";
    let plan = a_supplied_font(Target::Two(Level::B), "NotThisFont", &[]);
    for shown in [("(A)", "(B)"), ("(AB)", "(A)")] {
        let (report, output) = convert_with_plan(&two_pages_writing(font, shown, vec![]), &plan);
        assert!(output.is_none(), "{shown:?}");
        let Decision::Refused(because) = decision(&report, "fonts/font-programs-embedded") else {
            panic!("a refusal for {shown:?}: {report:#?}");
        };
        assert!(
            because.sentence().contains("reserves its name"),
            "{shown:?}: {}",
            because.sentence()
        );
    }
}

/// The same for a program the file embeds: `A` and `B` both disagree with the dictionary, one page
/// each, and one restatement of the one program answers both.
#[test]
fn a_program_the_file_embeds_is_restated_for_every_pages_codes_at_once() {
    let program: &[u8] =
        include_bytes!("../../../pdf-model/tests/fixtures/opentype-selection/glyf.ttf");
    let source = two_pages_writing(
        "<< /Type /Font /Subtype /TrueType /BaseFont /AuditGlyf /FirstChar 65 /LastChar 66 \
         /Widths [400 450] /Encoding /WinAnsiEncoding /FontDescriptor 8 0 R >>",
        ("(A)", "(B)"),
        vec![
            b"<< /Type /FontDescriptor /FontName /AuditGlyf /Flags 32 /FontBBox [0 0 1000 1000] \
              /ItalicAngle 0 /Ascent 800 /Descent -200 /CapHeight 700 /StemV 80 \
              /FontFile2 9 0 R >>"
                .to_vec(),
            stream(&format!("/Length {0} /Length1 {0}", program.len()), program),
        ],
    );
    let plan = a_supplied_font(Target::Two(Level::B), "NotThisFont", &[]);
    let (report, output) = convert_with_plan(&source, &plan);
    let Some(output) = output else {
        panic!(
            "it converts: {:?}",
            decision(&report, "fonts/widths-agree-with-the-program")
        );
    };
    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let mut programs = Vec::new();
    for (page, code, width) in [(0, b'A', 0.4), (1, b'B', 0.45)] {
        let advance = font_of_page(&held, page)
            .program_advance(pdf_font::Code::single_byte(code))
            .expect("the program states it");
        assert!((advance - width).abs() < 0.0015, "{advance} for {width}");
    }
    for number in held.xref().object_numbers() {
        let object = held.get(held.defined_id(number));
        if let Some(descriptor) = object.as_dict()
            && let Some(at) = descriptor.get("FontFile2").and_then(Object::as_reference)
        {
            programs.push(at);
        }
    }
    assert_eq!(programs.len(), 1, "one program for one font");
}
