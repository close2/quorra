//! A Type 1 program that departs from Adobe Type 1 Font Format only by leaving out what the
//! specification fixes itself is restated to state it, and one that departs otherwise is refused
//! by its departure (`doc/adr/7325`).
//!
//! ISO 32000-2 §9.9's Table 124 holds a `/FontFile` program to Adobe Type 1 Font Format, and ISO
//! 19005-2 section 6.2.11.2 and ISO 19005-4 section 6.2.10.2 hold the file to it. Section 5.3
//! requires `BlueValues` and gives a font wanting no alignment zones the empty array; section 5.13
//! requires `MinFeature` and `password` and gives each its one value; section 2.3 gives the
//! fixed-content portion as 512 zeros and `cleartomark`. Section 6.4 restricts `vstem3`'s zones,
//! and one that breaks them is written as the three `vstem`s it declares at the loss
//! `counter-control-hint` (`doc/adr/7445`). Section 5.6 restricts `BlueScale`, and one past the
//! restriction is written within it at the loss `content-as-drawn` (`doc/adr/8805`).

use pdf_font::{Code, LoadedFont};
use pdf_syntax::object::ObjectId;
use pdf_syntax::{Document, Limits, Object};

use super::{
    Authorisations, Conforming, Decision, Level, Loss, Losses, Rewrite, Target, Verdict,
    conversion, convert, decision, holds, stream,
};

const ROW: &str = "fonts/type1-programs-follow-their-format";
const WIDTHS: &str = "fonts/widths-agree-with-the-program";

/// Section 7.1's encryption under the initial key `r`.
fn encrypt(plain: &[u8], mut r: u16) -> Vec<u8> {
    plain
        .iter()
        .map(|&byte| {
            let cipher = byte ^ r.to_be_bytes()[0];
            r = u16::from(cipher)
                .wrapping_add(r)
                .wrapping_mul(52845)
                .wrapping_add(22719);
            cipher
        })
        .collect()
}

/// A number from -107 to 107, or a two-byte one up to 1131, in section 6.2's encoding.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "a fixture's numbers are the few this file writes, each inside the range its arm encodes"
)]
fn number(value: i32) -> Vec<u8> {
    if (-107..=107).contains(&value) {
        vec![u8::try_from(value + 139).expect("in range")]
    } else {
        let v = value - 108;
        vec![
            u8::try_from(v / 256 + 247).expect("in range"),
            u8::try_from(v % 256).expect("in range"),
        ]
    }
}

/// `50 <width> hsbw`, a triangle `size` units across, `closepath endchar`.
fn triangle(width: i32, size: i32) -> Vec<u8> {
    let mut body = [number(50), number(width), vec![13]].concat();
    for (dx, dy) in [(0, 0), (size, 0), (0, size)] {
        body.extend([number(dx), number(dy), vec![5]].concat());
    }
    body.extend([9, 14]);
    body
}

/// `body`, which opens with [`triangle`]'s `hsbw`, with `hints` run after it.
fn hinted(body: &[u8], hints: &[u8]) -> Vec<u8> {
    let opening = [number(50), number(722), vec![13]].concat().len();
    let (head, tail) = body.split_at(opening);
    [head, hints, tail].concat()
}

/// The entries a program following the specification states in its Private dictionary.
const FOLLOWING: &str = "/BlueValues [] def\n/MinFeature {16 16} def\n/password 5839 def\n";

/// The program with `private` among its Private dictionary's entries and `fixed` after its
/// encrypted portion, its `/Length1` and its `/Length2`; `A` states 722, `B` 500.
fn program(private: &str, fixed: &[u8], hints: &[u8]) -> (Vec<u8>, usize, usize) {
    let mut plain = b"dup /Private 8 dict dup begin\n/RD{string currentfile exch readstring pop}\
        executeonly def\n/ND{noaccess def}executeonly def\n/NP{noaccess put}executeonly def\n"
        .to_vec();
    plain.extend_from_slice(private.as_bytes());
    plain.extend_from_slice(b"/Subrs 0 array\n2 index /CharStrings 3 dict dup begin\n");
    for (name, body) in [
        (".notdef", triangle(250, 200)),
        ("A", hinted(&triangle(722, 600), hints)),
        ("B", triangle(500, 400)),
    ] {
        let body = encrypt(&[vec![0; 4], body].concat(), 4330);
        plain.extend_from_slice(format!("/{name} {} RD ", body.len()).as_bytes());
        plain.extend_from_slice(&body);
        plain.extend_from_slice(b" ND\n");
    }
    plain.extend_from_slice(b"end\nend\nreadonly put\nnoaccess put\nmark currentfile closefile\n");
    let section = encrypt(&[b"\xff\xff\xff\xff".to_vec(), plain].concat(), 55665);
    let mut data = b"%!PS-AdobeFont-1.0: Fixture 001\n/FontType 1 def\n/FontName /Fixture def\n\
        /FontMatrix [0.001 0 0 0.001 0 0] readonly def\n/Encoding StandardEncoding def\n\
        currentfile eexec\n"
        .to_vec();
    let length1 = data.len();
    data.extend_from_slice(&section);
    data.extend_from_slice(fixed);
    (data, length1, section.len())
}

/// A page showing `AB` in font 6, whose dictionary states `widths` for them and whose program is
/// [`program`]'s.
fn a_page(private: &str, fixed: &[u8], widths: &str) -> Vec<u8> {
    a_hinted_page(private, fixed, widths, &[])
}

/// [`a_page`] whose `A` runs `hints` after its `hsbw`.
fn a_hinted_page(private: &str, fixed: &[u8], widths: &str, hints: &[u8]) -> Vec<u8> {
    a_page_showing(private, fixed, widths, hints, "AB")
}

/// [`a_hinted_page`] showing `shown`, the dictionary's widths from `A` on.
fn a_page_showing(private: &str, fixed: &[u8], widths: &str, hints: &[u8], shown: &str) -> Vec<u8> {
    let (data, length1, length2) = program(private, fixed, hints);
    let last_char = widths
        .split_whitespace()
        .count()
        .checked_add(64)
        .expect("a few codes");
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            format!("/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td ({shown}) Tj ET").into_bytes(),
        )),
        objects: vec![
            format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /Fixture /FirstChar 65 /LastChar {last_char} \
                 /Widths [{widths}] /FontDescriptor 7 0 R /Encoding /WinAnsiEncoding >>"
            ),
            "<< /Type /FontDescriptor /FontName /Fixture /Flags 34 /FontBBox [0 0 700 700] \
             /ItalicAngle 0 /Ascent 700 /Descent 0 /CapHeight 700 /StemV 80 /FontFile 8 0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![stream(
            &format!(
                "/Length {} /Length1 {length1} /Length2 {length2} /Length3 {}",
                data.len(),
                fixed.len()
            ),
            &data,
        )],
        ..Conforming::part_two()
    }
    .build()
}

/// The decoded program font 6 of `bytes` embeds, its three lengths, and the font, loaded.
fn program_and_font(bytes: &[u8]) -> (Vec<u8>, [i64; 3], LoadedFont) {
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
    let Object::Stream(program) = held.get_key(&descriptor, "FontFile") else {
        panic!("a FontFile stream");
    };
    let lengths = ["Length1", "Length2", "Length3"].map(|key| {
        held.get_key(&program.dict, key)
            .as_integer()
            .expect("the length is stated")
    });
    let decoded = held
        .decoded_stream_data(&program)
        .expect("the program decodes")
        .to_vec();
    let font = LoadedFont::load(&held, &dict, "").expect("the font loads");
    assert!(!font.is_substituted(), "the program is the file's own");
    (decoded, lengths, font)
}

/// Whether the program written in `bytes` follows the specification, divided by its own lengths.
fn follows(bytes: &[u8]) -> bool {
    let (program, [length1, length2, length3], _) = program_and_font(bytes);
    let length = |value: i64| usize::try_from(value).expect("a length");
    let (program, portions) = pdf_archive::type1_portions(
        &program,
        Some(length(length1)),
        Some(length(length2)),
        length3 != 0,
    );
    pdf_font::type1::conformance::judge(&program, portions).conforms()
}

/// Each code's outline and program advance, as the loaded font draws it.
fn drawn(font: &LoadedFont) -> Vec<(Option<String>, Option<f32>)> {
    b"AB"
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

/// Converts `source` to both parts, asserting the row is answered by the restatement and the
/// output conforms; each output.
fn converted(source: &[u8]) -> Vec<Vec<u8>> {
    let failed: Vec<&str> = holds(source, Target::Two(Level::B))
        .failures()
        .map(|failed| failed.id)
        .collect();
    assert!(failed.contains(&ROW), "{failed:?}");
    [
        Target::Two(Level::B),
        Target::Four(pdf_archive::Flavour::Plain),
    ]
    .into_iter()
    .map(|target| {
        let (report, output) = convert(source, target, Authorisations::default());
        assert_eq!(
            decision(&report, ROW),
            Decision::Mechanical(Rewrite::Type1FontFormatFollowed)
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
        assert!(follows(&output), "the program written follows the format");
        output
    })
    .collect()
}

#[test]
fn the_private_entries_the_format_gives_the_value_of_are_written_and_nothing_drawn_moves() {
    let source = a_page("", &[], "722 500");
    assert!(!follows(&source), "the witness departs");
    let (_, _, before) = program_and_font(&source);
    for output in converted(&source) {
        let (_, _, after) = program_and_font(&output);
        assert!(drawn(&before).iter().all(|(outline, _)| outline.is_some()));
        assert_eq!(drawn(&after), drawn(&before));
    }
}

#[test]
fn a_fixed_content_portion_of_other_bytes_is_written_as_512_zeros_and_cleartomark() {
    let source = a_page(FOLLOWING, &[0x9a; 532], "722 500");
    assert!(!follows(&source), "the witness departs");
    let (_, _, before) = program_and_font(&source);
    for output in converted(&source) {
        let (program, lengths, after) = program_and_font(&output);
        assert_eq!(lengths[2], 532);
        assert!(program.ends_with(b"cleartomark\n"));
        assert_eq!(drawn(&after), drawn(&before));
    }
}

/// The widths route restates the program's `hsbw` advances to the dictionary's (ADR 2685): the
/// program restated to follow the format is made from that one, so both hold in the output.
#[test]
fn a_program_the_widths_route_restates_is_restated_from_what_that_route_writes() {
    let source = a_page("", &[], "600 500");
    let failed: Vec<&str> = holds(&source, Target::Two(Level::B))
        .failures()
        .map(|failed| failed.id)
        .collect();
    assert!(failed.contains(&WIDTHS), "{failed:?}");
    for output in converted(&source) {
        let (_, _, after) = program_and_font(&output);
        let advances: Vec<Option<f32>> = drawn(&after)
            .into_iter()
            .map(|(_, advance)| advance)
            .collect();
        assert_eq!(advances, [Some(0.6), Some(0.5)]);
    }
}

/// Converts `source` unauthorised, where `lost` stops it, then with `authorised` to both parts,
/// asserting the row is answered at `lost`, the output conforms, the program written follows the
/// format and every glyph draws as it did.
fn converted_at(source: &[u8], lost: Losses, authorised: Authorisations) {
    let failed: Vec<&str> = holds(source, Target::Two(Level::B))
        .failures()
        .map(|failed| failed.id)
        .collect();
    assert!(failed.contains(&ROW), "{failed:?}");
    let (report, output) = convert(source, Target::Two(Level::B), Authorisations::default());
    assert!(
        output.is_none(),
        "an unauthorised loss stops the conversion"
    );
    assert_eq!(
        decision(&report, ROW),
        Decision::Unauthorised {
            losses: lost,
            rewrite: Rewrite::Type1FontFormatFollowed
        }
    );
    let (_, _, before) = program_and_font(source);
    for target in [
        Target::Two(Level::B),
        Target::Four(pdf_archive::Flavour::Plain),
    ] {
        let (report, output) = convert(source, target, authorised);
        assert_eq!(
            decision(&report, ROW),
            Decision::Authorised {
                losses: lost,
                rewrite: Rewrite::Type1FontFormatFollowed
            }
        );
        let output = output.expect("written");
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        assert!(follows(&output), "the program written follows the format");
        let (_, _, after) = program_and_font(&output);
        assert!(drawn(&before).iter().all(|(outline, _)| outline.is_some()));
        assert_eq!(drawn(&after), drawn(&before));
    }
}

/// Section 5.6: `BlueScale` times the tallest zone, here 0.5 × 100, is to stay below 1. The value
/// decides only how a hinting rasterizer suppresses overshoot, and this reader draws the program
/// without its hints, so one within the restriction draws what it drew: the loss
/// `content-as-drawn` (`doc/adr/8805`).
#[test]
fn a_blue_scale_past_its_restriction_is_written_within_it_at_the_loss_content_as_drawn() {
    let private = "/BlueValues [-10 0 500 600] def\n/BlueScale 0.5 def\n\
        /MinFeature {16 16} def\n/password 5839 def\n";
    let source = a_page(private, &[], "722 500");
    let authorised = Authorisations {
        content_as_drawn: true,
        ..Authorisations::default()
    };
    converted_at(&source, Losses::one(Loss::ContentAsDrawn), authorised);
}

/// A program whose `vstem3` and `BlueScale` both depart is written at both losses, and a profile
/// granting one of them alone keeps the refusal (`doc/adr/8805`).
#[test]
fn a_blue_scale_beside_an_uneven_vstem3_is_written_at_both_losses() {
    let private = "/BlueValues [-10 0 500 600] def\n/BlueScale 0.5 def\n\
        /MinFeature {16 16} def\n/password 5839 def\n";
    let hints = [
        number(0),
        number(69),
        number(202),
        number(69),
        number(403),
        number(69),
        vec![12, 1],
    ]
    .concat();
    let source = a_hinted_page(private, &[], "722 500", &hints);
    let lost = Losses::one(Loss::CounterControlHint).with(Loss::ContentAsDrawn);
    let one_of_them = Authorisations {
        content_as_drawn: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, Target::Two(Level::B), one_of_them);
    assert!(output.is_none(), "one loss of two is not enough");
    assert_eq!(
        decision(&report, ROW),
        Decision::Unauthorised {
            losses: lost,
            rewrite: Rewrite::Type1FontFormatFollowed
        }
    );
    let authorised = Authorisations {
        counter_control_hint: true,
        content_as_drawn: true,
        ..Authorisations::default()
    };
    converted_at(&source, lost, authorised);
}

/// Section 6.4, page 54: `vstem3`'s centres are to be evenly spaced, and `0 69 202 69 403 69`
/// (`cweb.pdf`'s `/T`) spaces them 202 then 201 apart. The three zones are written as `vstem`s by
/// the producer's numbers; the outline is unchanged and the counter control is the loss.
#[test]
fn an_uneven_vstem3_is_written_as_its_three_zones_at_the_loss_counter_control_hint() {
    let hints = [
        number(0),
        number(69),
        number(202),
        number(69),
        number(403),
        number(69),
        vec![12, 1],
    ]
    .concat();
    let source = a_hinted_page(FOLLOWING, &[], "722 500", &hints);
    assert!(follows(&source), "the structure conforms");
    let failed: Vec<&str> = holds(&source, Target::Two(Level::B))
        .failures()
        .map(|failed| failed.id)
        .collect();
    assert!(failed.contains(&ROW), "{failed:?}");
    let lost = Losses::one(Loss::CounterControlHint);
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    assert!(
        output.is_none(),
        "an unauthorised loss stops the conversion"
    );
    assert_eq!(
        decision(&report, ROW),
        Decision::Unauthorised {
            losses: lost,
            rewrite: Rewrite::Type1FontFormatFollowed
        }
    );
    let authorised = Authorisations {
        counter_control_hint: true,
        ..Authorisations::default()
    };
    let (_, _, before) = program_and_font(&source);
    for target in [
        Target::Two(Level::B),
        Target::Four(pdf_archive::Flavour::Plain),
    ] {
        let (report, output) = convert(&source, target, authorised);
        assert_eq!(
            decision(&report, ROW),
            Decision::Authorised {
                losses: lost,
                rewrite: Rewrite::Type1FontFormatFollowed
            }
        );
        let output = output.expect("written");
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        let (_, _, after) = program_and_font(&output);
        assert_eq!(drawn(&after), drawn(&before));
    }
}

/// A shown code the program has no glyph for (`C`, under `WinAnsiEncoding`) is given one by the
/// notdef-glyph restatement, which writes the program again at a number of its own (ADR 7725).
/// That program is the source's with a glyph appended, its uneven `vstem3` included, so it is
/// restated too: before, it was written unrestated and the output failed the row.
#[test]
fn a_program_given_a_glyph_at_a_number_of_its_own_is_restated_too() {
    let hints = [
        number(0),
        number(69),
        number(202),
        number(69),
        number(403),
        number(69),
        vec![12, 1],
    ]
    .concat();
    let source = a_page_showing(FOLLOWING, &[], "722 500 250", &hints, "ABC");
    let failed: Vec<&str> = holds(&source, Target::Two(Level::B))
        .failures()
        .map(|failed| failed.id)
        .collect();
    assert!(failed.contains(&ROW), "{failed:?}");
    let authorised = Authorisations {
        counter_control_hint: true,
        ..Authorisations::default()
    };
    for target in [
        Target::Two(Level::B),
        Target::Four(pdf_archive::Flavour::Plain),
    ] {
        let (report, output) = convert(&source, target, authorised);
        let output = output.unwrap_or_else(|| {
            panic!(
                "{:?}\n{:?}",
                conversion(&report).achieved,
                report.report.refused
            )
        });
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        assert!(follows(&output), "the program written follows the format");
    }
}
