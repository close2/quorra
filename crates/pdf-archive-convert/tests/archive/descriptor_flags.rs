//! A font descriptor that states no `/Flags` is given them where its program and the font's
//! encoding decide them (ADR 9644).
//!
//! ISO 32000-2 §9.8.1's Table 120 requires the entry, and ISO 19005-2 section 6.2.11.2 and ISO
//! 19005-4 section 6.2.10.2 hold a font to it. §9.8.2's Table 121 gives the bits: 1 `FixedPitch`,
//! 2 `Serif`, 3 `Symbolic`, 4 `Script`, 6 `Nonsymbolic`, 7 `Italic`.

use super::{
    Conforming, Decision, Flavour, LIBERATION_SANS, Level, Target, Verdict, a_supplied_font,
    convert_with_plan, decision, holds, stream,
};
use pdf_syntax::{Document, Limits};

const ROW: &str = "fonts/simple-font-states-its-widths";

/// A page showing `AB` in rendering mode `mode` in the font `font`, its descriptor the object 7
/// holding `descriptor`, with Liberation Sans's program as object 8.
fn a_page_showing(mode: u8, font: &str, descriptor: &str) -> Vec<u8> {
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            format!("/CS0 cs 0 sc BT {mode} Tr /F1 12 Tf 10 100 Td (AB) Tj ET").into_bytes(),
        )),
        objects: vec![format!("<< {font} >>"), format!("<< {descriptor} >>")],
        binary_objects: vec![stream(
            &format!("/Length {}", LIBERATION_SANS.len()),
            LIBERATION_SANS,
        )],
        ..Conforming::part_two()
    }
    .build()
}

/// The `/Flags` and the `/Widths` length of the one font of `output`.
fn flags_and_widths(output: &[u8]) -> (Option<i64>, usize) {
    let held = Document::open_with_limits(output.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&held).get(0).expect("the page");
    let fonts = held.get_key(&page.resources, "Font");
    let font = held.get_key(fonts.as_dict().expect("the fonts"), "F1");
    let font = font.as_dict().expect("the font");
    let descriptor = held.get_key(font, "FontDescriptor");
    let flags = held
        .get_key(descriptor.as_dict().expect("a descriptor"), "Flags")
        .as_integer();
    let widths = held.get_key(font, "Widths");
    (flags, widths.as_array().map_or(0, <[_]>::len))
}

// Liberation Sans is upright, proportional and of family class 8, sans serif, and WinAnsiEncoding
// names only glyphs of the Standard Latin character set: bit 6 alone. The widths the file states
// are complete and stay the producer's two.
#[test]
fn an_embedded_program_decides_the_flags_its_descriptor_leaves_out() {
    let source = a_page_showing(
        0,
        "/Type /Font /Subtype /TrueType /BaseFont /LiberationSans /FirstChar 65 /LastChar 66 \
         /Widths [667 667] /Encoding /WinAnsiEncoding /FontDescriptor 7 0 R",
        "/Type /FontDescriptor /FontName /LiberationSans /FontBBox [-543 -303 1300 980] \
         /ItalicAngle 0 /Ascent 905 /Descent -212 /CapHeight 716 /StemV 80 /FontFile2 8 0 R",
    );
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let plan = a_supplied_font(target, "NotThisFont", &[]);
        let (report, output) = convert_with_plan(&source, &plan);
        let Some(output) = output else {
            panic!("{target}: {:?}", decision(&report, ROW));
        };
        assert_eq!(flags_and_widths(&output), (Some(32), 2), "{target}");
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    }
}

// The program is the face embedded for Courier, whose Top DICT states no isFixedPitch, and the
// encoding is the Standard Latin one: bit 6 alone. The descriptor the output's font names is the copy
// the embedding route wrote.
#[test]
fn the_face_embedded_for_a_font_decides_the_flags_its_descriptor_leaves_out() {
    let source = a_page_showing(
        0,
        "/Type /Font /Subtype /Type1 /BaseFont /Courier /FontDescriptor 7 0 R",
        "/Type /FontDescriptor /FontName /Courier /FontBBox [-23 -250 715 805] /ItalicAngle 0 \
         /Ascent 629 /Descent -157 /CapHeight 562 /StemV 51",
    );
    let target = Target::Two(Level::B);
    let plan = a_supplied_font(target, "NotThisFont", &[]);
    let (report, output) = convert_with_plan(&source, &plan);
    let Some(output) = output else {
        panic!("{:?}", decision(&report, ROW));
    };
    assert_eq!(flags_and_widths(&output).0, Some(32));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
}

// A font shown in mode 3 alone is embedded by nobody, so no program is there to decide.
#[test]
fn flags_no_program_decides_are_refused_by_name() {
    let source = a_page_showing(
        3,
        "/Type /Font /Subtype /TrueType /BaseFont /Unheard /FirstChar 65 /LastChar 66 \
         /Widths [667 667] /Encoding /WinAnsiEncoding /FontDescriptor 7 0 R",
        "/Type /FontDescriptor /FontName /Unheard /FontBBox [0 0 1000 1000] /ItalicAngle 0 \
         /Ascent 905 /Descent -212 /CapHeight 716 /StemV 80",
    );
    let plan = a_supplied_font(Target::Two(Level::B), "NotThisFont", &[]);
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(output.is_none());
    let Decision::Refused(because) = decision(&report, ROW) else {
        panic!("a refusal: {report:#?}");
    };
    assert!(
        because.sentence().contains("states no integer Flags"),
        "{}",
        because.sentence()
    );
}
