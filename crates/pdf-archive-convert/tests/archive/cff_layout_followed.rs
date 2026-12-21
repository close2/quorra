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
    decision, holds, stream, the_face_losses_authorised,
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

/// [`FACE`] with `BlueScale`'s real left without its ending nibble, a departure Technical Note
/// #5176 section 4 gives no restatement, inside RFC 1950 framing whose Adler-32 disowns it: the
/// decode reaches its end-of-data and the check value says the bytes are not the ones compressed.
fn a_disowned_departing_program() -> Vec<u8> {
    let mut face = face_with(&STEMS);
    let real = face
        .windows(5)
        .position(|window| window == [0x1e, 0xa0, 0x39, 0x63, 0xff])
        .expect("BlueScale's real");
    *face
        .get_mut(real.saturating_add(4))
        .expect("the real's last byte") = 0x99;
    let mut zlib = super::cut_program::zlib_stored(&face);
    *zlib.last_mut().expect("the Adler-32's last byte") ^= 0xFF;
    zlib
}

/// A page whose font `F1` files `zlib` under `FlateDecode` as its `/FontFile3`, showing `AB` in
/// it where `shown`, and otherwise selecting it and showing nothing.
fn a_page_filing(zlib: &[u8], shown: bool) -> Vec<u8> {
    let contents: &[u8] = if shown {
        b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (AB) Tj ET"
    } else {
        b"BT /F1 12 Tf ET"
    };
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((String::new(), contents.to_vec())),
        objects: vec![
            format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /ChromSerifOTF /FirstChar 1 \
                 /LastChar 66 /Widths [{}] /FontDescriptor 7 0 R /Encoding \
                 /WinAnsiEncoding >>",
                vec!["500"; 66].join(" ")
            ),
            "<< /Type /FontDescriptor /FontName /ChromSerifOTF /Flags 34 /FontBBox [-200 -300 \
             1200 900] /ItalicAngle 0 /Ascent 900 /Descent -250 /CapHeight 700 /StemV 80 \
             /FontFile3 8 0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![stream(
            &format!(
                "/Subtype /Type1C /Filter /FlateDecode /Length {}",
                zlib.len()
            ),
            zlib,
        )],
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn a_program_a_face_replaces_is_not_judged_in_its_place() {
    // A program whose check value disowns its bytes is not one the file holds (ADR 2636), so the
    // embedding drops it and writes a face under the font's names; no descriptor of the output
    // names the dropped stream (ADR 7557), so its departure is not this requirement's to refuse.
    let source = a_page_filing(&a_disowned_departing_program(), true);
    let target = Target::Two(Level::B);
    assert!(
        holds(&source, target)
            .failures()
            .any(|judgement| judgement.id == ROW)
    );
    let (report, output) = convert(&source, target, the_face_losses_authorised());
    assert!(
        !matches!(decision(&report, ROW), Decision::Refused(_)),
        "{:?}",
        decision(&report, ROW)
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
}

#[test]
fn a_program_decoded_only_in_part_that_no_face_replaces_is_refused_as_that() {
    // The same stream in a font the page selects and never shows: no face takes its place, and the
    // departure the judge finds is in bytes the stream's own check value disowns, so the refusal
    // names the damage rather than the byte as the producer's departure.
    let source = a_page_filing(&a_disowned_departing_program(), false);
    let (report, output) = convert(&source, Target::Two(Level::B), the_face_losses_authorised());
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

/// A name-keyed program in Technical Note #5176's layout whose glyphs are `glyphs`, under the
/// predefined `ISOAdobe` charset (glyph 34 is `A`, 35 `B`) and an empty Private DICT, which section
/// 15 allows, so a width a charstring states is its advance.
fn program_of(glyphs: &[&[u8]]) -> Vec<u8> {
    let int5 = |value: usize| -> Vec<u8> {
        let value = i32::try_from(value).expect("small");
        [vec![29], value.to_be_bytes().to_vec()].concat()
    };
    // Header, Name INDEX "Fixture", then a Top DICT INDEX of one 17-byte DICT, an empty String
    // INDEX and an empty Global Subr INDEX.
    let charstrings_at: usize = 4 + 12 + (5 + 17) + 2 + 2;
    let mut charstrings = u16::try_from(glyphs.len())
        .expect("few")
        .to_be_bytes()
        .to_vec();
    charstrings.push(2);
    let mut offset = 1usize;
    charstrings.extend_from_slice(&1u16.to_be_bytes());
    for glyph in glyphs {
        offset = offset.checked_add(glyph.len()).expect("small");
        charstrings.extend_from_slice(&u16::try_from(offset).expect("small").to_be_bytes());
    }
    for glyph in glyphs {
        charstrings.extend_from_slice(glyph);
    }
    let private_at = charstrings_at
        .checked_add(charstrings.len())
        .expect("small");
    let top = [
        int5(charstrings_at),
        vec![17],
        int5(0),
        int5(private_at),
        vec![18],
    ]
    .concat();
    let mut program = vec![1, 0, 4, 4, 0, 1, 1, 1, 8];
    program.extend_from_slice(b"Fixture");
    program.extend_from_slice(&[
        0,
        1,
        1,
        1,
        u8::try_from(top.len().checked_add(1).expect("small")).expect("small"),
    ]);
    program.extend_from_slice(&top);
    program.extend_from_slice(&[0, 0, 0, 0]);
    assert_eq!(program.len(), charstrings_at);
    program.extend_from_slice(&charstrings);
    program
}

/// Technical Note #5177 section 4.1 defines `hlineto` by its arguments, so `A`'s last `hlineto`,
/// with none, states no segment; sections 3.1 and 4.2 end `B`'s run at its first `endchar`, so
/// its second is never read. Each is removed, every glyph drawing as it did (ADR 7726).
#[test]
fn a_charstring_operator_stating_nothing_is_removed_and_every_glyph_draws_as_it_did() {
    // `500 100 100 rmoveto 300 hlineto 300 vlineto -300 hlineto hlineto endchar`
    const A: &[u8] = &[
        248, 136, 239, 239, 21, 247, 192, 6, 247, 192, 7, 251, 192, 6, 6, 14,
    ];
    // `500 100 100 rmoveto 300 hlineto 300 vlineto endchar endchar`
    const B: &[u8] = &[248, 136, 239, 239, 21, 247, 192, 6, 247, 192, 7, 14, 14];
    let mut glyphs: Vec<&[u8]> = vec![&[14]; 34];
    glyphs.extend([A, B]);
    let source = a_page_in(&program_of(&glyphs));
    let (program, before) = program_and_font(&source);
    assert!(
        pdf_font::cff::conformance::judge(&program).conforms(),
        "the layout follows"
    );
    assert!(
        !pdf_font::cff::conformance::charstrings::judge(&program).conforms(),
        "the charstrings depart"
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
        let judged = pdf_font::cff::conformance::charstrings::judge(&written);
        assert!(judged.conforms(), "{:?}", judged.departures);
        for code in b"AB".map(Code::single_byte) {
            let drawn = |font: &LoadedFont| {
                (
                    font.outline(code)
                        .map(|outline| format!("{:?}", outline.commands())),
                    font.program_advance(code),
                )
            };
            assert!(drawn(&before).0.is_some(), "the glyph draws");
            assert_eq!(drawn(&after), drawn(&before));
        }
    }
}

/// Technical Note #5177 section 4.7 locates a global subroutine in the Global Subr INDEX, which
/// here holds none, so what `A` draws past its call is not in the file: refused by its section.
#[test]
fn a_call_into_a_subroutine_the_program_lacks_is_refused_by_its_section() {
    // `500 100 100 rmoveto 0 callgsubr endchar`
    const A: &[u8] = &[248, 136, 239, 239, 21, 139, 29, 14];
    let mut glyphs: Vec<&[u8]> = vec![&[14]; 34];
    glyphs.extend([A, &[14][..]]);
    let source = a_page_in(&program_of(&glyphs));
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    assert!(output.is_none(), "refused");
    let Decision::Refused(because) = decision(&report, ROW) else {
        panic!("{:?}", decision(&report, ROW));
    };
    let cause = because
        .cause()
        .map_or_else(String::new, ToString::to_string);
    assert!(cause.contains("charstrings"), "{cause}");
    assert!(cause.contains("section 4.7"), "{cause}");
}
