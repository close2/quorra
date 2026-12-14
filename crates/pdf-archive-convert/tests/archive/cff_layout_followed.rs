//! A bare CFF program that departs from Adobe Technical Note #5176's layout only where the note's
//! own default states the same value is restated in the layout, and one that departs otherwise
//! is refused by its departure (`doc/adr/7277`).
//!
//! ISO 32000-2 §9.9's Table 124 holds a `/FontFile3 /Type1C` program to Technical Note #5176, and
//! ISO 19005-2 section 6.2.11.2 and ISO 19005-4 section 6.2.10.2 hold the file to it. The witness
//! is a shipped program whose Private DICT entry `28 StdHW` is overwritten, in the same two bytes,
//! with `FamilyBlues FamilyOtherBlues` and no operand: two delta arrays the note's Table 6 makes
//! one or more numbers, which Table 23 gives no default, so stating them empty and leaving them
//! out state the same thing.

use pdf_font::{Code, LoadedFont};
use pdf_syntax::object::ObjectId;
use pdf_syntax::{Document, Limits, Object};

use super::{
    Authorisations, Conforming, Decision, Level, Rewrite, Target, Verdict, conversion, convert,
    decision, holds, stream,
};

const ROW: &str = "fonts/compact-font-programs-follow-their-format";

/// The shipped program the witness is made from.
const FACE: &[u8] = include_bytes!("../../../../data/standard-fonts/FoxitSerif.pfb");

/// The program's Private DICT entries `28 StdHW 84 StdVW`, which occur once in it.
const STEMS: [u8; 4] = [0xa7, 0x0a, 0xdf, 0x0b];

/// [`FACE`] with its first [`STEMS`] bytes overwritten by `with`.
fn face_with(with: &[u8]) -> Vec<u8> {
    let mut face = FACE.to_vec();
    let found: Vec<usize> = face
        .windows(STEMS.len())
        .enumerate()
        .filter(|(_, window)| *window == STEMS)
        .map(|(at, _)| at)
        .collect();
    assert_eq!(found.len(), 1, "the stems are stated once");
    let end = found[0]
        .checked_add(with.len())
        .expect("inside the program");
    face[found[0]..end].copy_from_slice(with);
    face
}

/// A page showing `AB` in a simple font whose `/FontFile3` is `program`, each width the
/// program's own advance in thousandths of text space, as ISO 19005-2 section 6.2.11.5 asks.
fn a_page_in(program: &[u8]) -> Vec<u8> {
    let (_, font) = program_and_font(&a_page_stating(program, &vec!["500".to_owned(); 66]));
    let widths: Vec<String> = (1..=66u8)
        .map(|code| {
            font.program_advance(Code::single_byte(code)).map_or_else(
                || "500".to_owned(),
                |advance| format!("{}", advance * 1000.0),
            )
        })
        .collect();
    a_page_stating(program, &widths)
}

/// The same page, stating `widths` for codes 1 to 66.
fn a_page_stating(program: &[u8], widths: &[String]) -> Vec<u8> {
    let widths = widths.join(" ");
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
                "<< /Type /Font /Subtype /Type1 /BaseFont /ChromSerifOTF /FirstChar 1 \
                 /LastChar 66 /Widths [{widths}] /FontDescriptor 7 0 R /Encoding \
                 /WinAnsiEncoding >>"
            ),
            "<< /Type /FontDescriptor /FontName /ChromSerifOTF /Flags 34 /FontBBox [-200 -300 \
             1200 900] /ItalicAngle 0 /Ascent 900 /Descent -250 /CapHeight 700 /StemV 80 \
             /FontFile3 8 0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![stream(
            &format!("/Subtype /Type1C /Length {}", program.len()),
            program,
        )],
        ..Conforming::part_two()
    }
    .build()
}

/// The decoded program the font descriptor of `bytes` embeds, and the font, loaded.
fn program_and_font(bytes: &[u8]) -> (Vec<u8>, LoadedFont) {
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
    let Object::Stream(program) = held.get_key(&descriptor, "FontFile3") else {
        panic!("a FontFile3 stream");
    };
    let decoded = held
        .decoded_stream_data(&program)
        .expect("the program decodes")
        .to_vec();
    let font = LoadedFont::load(&held, &dict, "").expect("the font loads");
    (decoded, font)
}

#[test]
fn an_empty_delta_array_is_dropped_and_every_glyph_draws_as_it_did() {
    let source = a_page_in(&face_with(&[8, 9]));
    let (program, before) = program_and_font(&source);
    assert!(
        !pdf_font::cff::conformance::judge(&program).conforms(),
        "the witness departs"
    );
    let failed: Vec<&str> = holds(&source, Target::Two(Level::B))
        .failures()
        .map(|failed| failed.id)
        .collect();
    assert!(failed.contains(&ROW), "{failed:?}");
    for target in [
        Target::Two(Level::B),
        Target::Four(pdf_archive::Flavour::Plain),
    ] {
        let (report, output) = convert(&source, target, Authorisations::default());
        assert_eq!(
            decision(&report, ROW),
            Decision::Mechanical(Rewrite::CompactFontLayoutFollowed)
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
        let (written, after) = program_and_font(&output);
        let judged = pdf_font::cff::conformance::judge(&written);
        assert!(judged.conforms(), "{:?}", judged.departures);
        for code in b"AB".map(Code::single_byte) {
            let outline = |font: &LoadedFont| {
                font.outline(code)
                    .map(|outline| format!("{:?}", outline.commands()))
            };
            assert!(outline(&before).is_some(), "the glyph draws");
            assert_eq!(outline(&after), outline(&before));
        }
    }
}

#[test]
fn a_real_the_format_does_not_end_is_refused_by_its_section() {
    // `BlueScale`'s real `a0 39 63 ff` loses its ending nibble, so the number runs on to the
    // DICT's end: Technical Note #5176 section 4 ends a real with 0xf, and what this one meant is
    // not in the file.
    let mut face = face_with(&STEMS);
    let real = face
        .windows(5)
        .position(|window| window == [0x1e, 0xa0, 0x39, 0x63, 0xff])
        .expect("BlueScale's real");
    face[real + 4] = 0x99;
    let source = a_page_in(&face);
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    assert!(output.is_none(), "refused");
    let Decision::Refused(because) = decision(&report, ROW) else {
        panic!("{:?}", decision(&report, ROW));
    };
    assert!(
        because.sentence().contains("Technical Note #5176"),
        "{because:?}"
    );
    let cause = because
        .cause()
        .map_or_else(String::new, ToString::to_string);
    assert!(cause.contains("section 4"), "{cause}");
}
