//! A name-keyed CFF program under a `CIDFontType0` that states a `/CIDToGIDMap` is written as the
//! CID-keyed program whose charset states the map, end to end (`doc/adr/3446`).
//!
//! ISO 32000-2 §9.7.4.2 selects a `CIDFontType0`'s glyphs through a CID-keyed program's charset,
//! and for a program with no `CIDFont` operators uses the CIDs "directly as GID values"; Table 115
//! gives `/CIDToGIDMap` to a Type 2 `CIDFont` alone. ISO 19005-2 section 6.2.11.2 and ISO 19005-4
//! section 6.2.10.2 hold the font to those clauses. The fixture's map sends CID 1 to glyph 2 and
//! CID 2 to glyph 1, so the clause's reading and the map's draw different boxes, and the written
//! program has to draw at each CID the box the map chose.

use pdf_font::{Code, LoadedFont};
use pdf_syntax::object::{Object, ObjectId};
use pdf_syntax::{Document, Limits};

use super::{
    Authorisations, Conforming, Decision, Level, Rewrite, Target, Verdict, conversion, convert,
    decision, for_verapdf, holds, stream,
};

const SELECTED_BY_CID: &str = "fonts/cidfonttype0-glyphs-selected-by-cid";

/// An INDEX of `items`, offset size four (Adobe Technical Note #5176, section 5).
#[expect(
    clippy::arithmetic_side_effects,
    reason = "a fixture builder: every offset is a few hundred bytes"
)]
fn index(items: &[&[u8]]) -> Vec<u8> {
    let mut out = u16::try_from(items.len())
        .expect("a small INDEX")
        .to_be_bytes()
        .to_vec();
    out.push(4);
    let mut offset = 1u32;
    out.extend_from_slice(&offset.to_be_bytes());
    for item in items {
        offset += u32::try_from(item.len()).expect("a small item");
        out.extend_from_slice(&offset.to_be_bytes());
    }
    for item in items {
        out.extend_from_slice(item);
    }
    out
}

/// `ROS`, the two-byte operator `12 30` (Technical Note #5176, Table 10).
const ROS: u16 = 0x0c1e;

/// The INDEX at `at`: its items' extents and where it ends (Technical Note #5176 section 5).
#[expect(
    clippy::arithmetic_side_effects,
    reason = "a reader of a program this test wrote: every offset is a few thousand bytes"
)]
fn index_items(cff: &[u8], at: usize) -> Option<(Vec<std::ops::Range<usize>>, usize)> {
    let count = usize::from(u16::from_be_bytes([*cff.get(at)?, *cff.get(at + 1)?]));
    if count == 0 {
        return Some((Vec::new(), at + 2));
    }
    let size = usize::from(*cff.get(at + 2)?);
    let offset = |n: usize| -> Option<usize> {
        let start = at + 3 + n * size;
        cff.get(start..start + size)?
            .iter()
            .try_fold(0usize, |sum, byte| {
                sum.checked_mul(256).map(|v| v + usize::from(*byte))
            })
    };
    let data = at + 3 + (count + 1) * size - 1;
    let items = (0..count)
        .map(|n| Some(data + offset(n)?..data + offset(n + 1)?))
        .collect::<Option<Vec<_>>>()?;
    let end = data + offset(count)?;
    Some((items, end))
}

/// The first operator of the CFF's Top DICT, a two-byte one as `12 << 8 | b1`, read past its
/// operands as Technical Note #5176 section 4 encodes them.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "a reader of a program this test wrote: every offset is a few thousand bytes"
)]
fn first_top_dict_operator(cff: &[u8]) -> Option<u16> {
    let (_, after_names) = index_items(cff, usize::from(*cff.get(2)?))?;
    let (tops, _) = index_items(cff, after_names)?;
    let top = cff.get(tops.first()?.clone())?;
    let mut at = 0;
    loop {
        let byte = *top.get(at)?;
        at += match byte {
            12 => return Some(u16::from_be_bytes([12, *top.get(at + 1)?])),
            0..=21 => return Some(u16::from(byte)),
            28 => 3,
            29 => 5,
            30 => {
                let end = top[at + 1..]
                    .iter()
                    .position(|nibbles| nibbles & 0x0f == 0x0f || nibbles >> 4 == 0x0f)?;
                end + 2
            }
            32..=246 => 1,
            247..=254 => 2,
            _ => return None,
        };
    }
}

/// A DICT integer in the five-byte form (Adobe Technical Note #5176, Table 3).
fn int5(value: usize) -> Vec<u8> {
    let mut out = vec![29];
    out.extend_from_slice(&u32::try_from(value).expect("a small offset").to_be_bytes());
    out
}

/// A name-keyed program of three glyphs and an empty Private DICT (`nominalWidthX` 0): glyph 0,
/// `.notdef`, a 700 by 700 box of width 100; glyph 1, `A` (SID 34), a 500 by 600 box of width
/// 500; glyph 2, `B` (SID 35), a 300 by 400 box of width 400. The charset in format 0.
fn program() -> Vec<u8> {
    program_with(&[], false)
}

/// [`program`] with the Private DICT `private`, and glyph 2 as wide as glyph 1 where
/// `fixed_pitch`, so that no width tells the two glyphs apart.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "a fixture builder: every offset is a few hundred bytes"
)]
fn program_with(private: &[u8], fixed_pitch: bool) -> Vec<u8> {
    // `100 100 100 rmoveto 700 hlineto 700 vlineto -700 hlineto endchar`.
    let notdef: &[u8] = &[239, 239, 239, 21, 249, 80, 6, 249, 80, 7, 253, 80, 6, 14];
    // `500 50 0 rmoveto 500 hlineto 600 vlineto -500 hlineto endchar`.
    let a: &[u8] = &[
        248, 136, 189, 139, 21, 248, 136, 6, 248, 236, 7, 252, 136, 6, 14,
    ];
    // `400 50 0 rmoveto 300 hlineto 400 vlineto -300 hlineto endchar`.
    let mut b = vec![
        248, 36, 189, 139, 21, 247, 192, 6, 248, 36, 7, 251, 192, 6, 14,
    ];
    if fixed_pitch {
        b[1] = 136;
    }
    let header = [1u8, 0, 4, 4];
    let names = index(&[b"F"]);
    let strings = vec![0u8, 0];
    let gsubrs = vec![0u8, 0];
    let charset = [0u8, 0, 34, 0, 35];
    let charstrings = index(&[notdef, a, &b]);
    let top_len = 23;
    let charset_at = header.len() + names.len() + 3 + 8 + top_len + strings.len() + gsubrs.len();
    let charstrings_at = charset_at + charset.len();
    let private_at = charstrings_at + charstrings.len();
    let mut top = Vec::new();
    top.extend_from_slice(&int5(charset_at));
    top.push(15);
    top.extend_from_slice(&int5(charstrings_at));
    top.push(17);
    top.extend_from_slice(&int5(private.len()));
    top.extend_from_slice(&int5(private_at));
    top.push(18);
    assert_eq!(top.len(), top_len);
    let mut out = Vec::new();
    out.extend_from_slice(&header);
    out.extend_from_slice(&names);
    out.extend_from_slice(&index(&[&top]));
    out.extend_from_slice(&strings);
    out.extend_from_slice(&gsubrs);
    out.extend_from_slice(&charset);
    out.extend_from_slice(&charstrings);
    out.extend_from_slice(private);
    out
}

/// A page showing CIDs 1 and 2 under `Identity-H` in a `CIDFontType0` over [`program`], filed as
/// `/CIDFontType0C`, whose `/CIDToGIDMap` stream sends CID 1 to glyph 2 and CID 2 to glyph 1 and
/// whose `/W` states the widths of the glyphs the map chose.
fn a_page_drawn_through_a_map() -> Vec<u8> {
    a_page_of(&program(), "[400 500]")
}

/// [`a_page_drawn_through_a_map`] over `program`, CIDs 1 and 2 stating `widths`.
fn a_page_of(program: &[u8], widths: &str) -> Vec<u8> {
    let map: &[u8] = &[0, 0, 0, 2, 0, 1];
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td <00010002> Tj ET".to_vec(),
        )),
        objects: vec![
            "<< /Type /Font /Subtype /Type0 /BaseFont /F /Encoding /Identity-H \
             /DescendantFonts [7 0 R] >>"
                .to_owned(),
            format!(
                "<< /Type /Font /Subtype /CIDFontType0 /BaseFont /F /CIDSystemInfo << /Registry \
                 (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 8 0 R /DW 100 \
                 /W [1 {widths}] /CIDToGIDMap 10 0 R >>"
            ),
            "<< /Type /FontDescriptor /FontName /F /Flags 4 /FontBBox [0 0 800 800] \
             /ItalicAngle 0 /Ascent 800 /Descent 0 /CapHeight 700 /StemV 80 /FontFile3 9 0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![
            stream(
                &format!("/Subtype /CIDFontType0C /Length {}", program.len()),
                program,
            ),
            stream(&format!("/Length {}", map.len()), map),
        ],
        ..Conforming::part_two()
    }
    .build()
}

/// The font object 6 of `bytes`, loaded, with the document holding it.
fn font_of(bytes: &[u8]) -> (Document, LoadedFont) {
    let held = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let dict = held
        .get(ObjectId::new(6, 0))
        .as_dict()
        .cloned()
        .expect("the font object");
    let font = LoadedFont::load(&held, &dict, "").expect("the font loads");
    (held, font)
}

#[test]
fn a_name_keyed_program_drawn_through_a_map_is_written_cid_keyed_drawing_what_the_map_chose() {
    let source = a_page_drawn_through_a_map();
    let (_, before) = font_of(&source);
    let [one, two]: [Code; 2] = before
        .decode(&[0, 1, 0, 2])
        .try_into()
        .expect("two codes under Identity-H");
    assert_eq!(
        before.glyph_index(one),
        Some(2),
        "the map sends CID 1 to glyph 2"
    );
    assert_eq!(before.glyph_index(two), Some(1), "and CID 2 to glyph 1");
    let failed: Vec<&str> = holds(&source, Target::Two(Level::B))
        .failures()
        .map(|failed| failed.id)
        .collect();
    assert!(failed.contains(&SELECTED_BY_CID), "{failed:?}");
    let outline = |font: &LoadedFont, code| {
        font.outline(code)
            .map_or_default(|outline| outline.commands().to_vec())
    };
    for target in [
        Target::Two(Level::B),
        Target::Four(pdf_archive::Flavour::Plain),
    ] {
        let (report, output) = convert(&source, target, Authorisations::default());
        assert!(
            matches!(
                decision(&report, SELECTED_BY_CID),
                Decision::Mechanical(Rewrite::CidKeyedProgramWritten)
            ),
            "{target:?}: {:?}",
            decision(&report, SELECTED_BY_CID)
        );
        let output = output.unwrap_or_else(|| {
            panic!(
                "{:?}\n{:?}\n{:?}",
                conversion(&report).achieved,
                report.report.refused,
                report.report.warnings
            )
        });
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        // For veraPDF, the second reader of every archive fixture's output.
        if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
            let path =
                std::path::Path::new(&directory).join(format!("cid-keyed-by-map-{target:?}.pdf"));
            std::fs::write(path, &output).expect("the artifact is written");
        }
        let (written, after) = font_of(&output);
        let cid_font = written
            .get(ObjectId::new(7, 0))
            .as_dict()
            .cloned()
            .expect("the CIDFont is written at its own number");
        assert!(
            written.get_key(&cid_font, "CIDToGIDMap").is_null(),
            "Table 115 gives the map to Type 2 alone, so it goes"
        );
        let descriptor = written.get_key(&cid_font, "FontDescriptor");
        let descriptor = descriptor.as_dict().expect("a descriptor");
        let Object::Stream(file) = written.get_key(descriptor, "FontFile3") else {
            panic!("the program is filed under FontFile3");
        };
        assert_eq!(
            file.dict
                .get("Subtype")
                .and_then(Object::as_name)
                .map(|name| name.as_bytes().to_vec()),
            Some(b"CIDFontType0C".to_vec()),
            "Table 124's subtype for a CID-keyed CFF"
        );
        let program = written
            .decoded_stream_data(&file)
            .expect("the program decodes");
        assert_eq!(
            first_top_dict_operator(&program),
            Some(ROS),
            "Technical Note #5176 section 18 puts ROS first in a CIDFont's Top DICT"
        );
        for (code, cid) in [(one, 1), (two, 2)] {
            assert_ne!(outline(&before, code), [] as [pdf_render::PathCommand; 0]);
            assert_eq!(
                outline(&after, code),
                outline(&before, code),
                "CID {cid} draws the box the map chose"
            );
            assert!(
                (after.advance(code) - before.advance(code)).abs() <= 0.001,
                "CID {cid} keeps its width"
            );
        }
        let text = String::from_utf8_lossy(&output).into_owned();
        assert!(
            text.contains("BT /F1 12 Tf 10 100 Td <00010002> Tj ET"),
            "the content stream is the producer's bytes"
        );
    }
}

#[test]
fn a_program_another_restatement_writes_is_written_cid_keyed_too() {
    // The Private DICT states `StdHW` as a real of no digit, which Technical Note #5176's Table 5
    // gives no number for, so the program is restated for that row as well; and both glyphs are
    // 500 wide, so no width shows which of them a CID draws. The map leaves the CIDFont with the
    // CID-keyed program, so that has to be the program written, and it has to be the repaired
    // one: the name-keyed program without the map would draw glyph 1 at CID 1.
    let digitless_std_hw: &[u8] = &[30, 0xfc, 10];
    let source = a_page_of(&program_with(digitless_std_hw, true), "[500 500]");
    let failed: Vec<&str> = holds(&source, Target::Two(Level::B))
        .failures()
        .map(|failed| failed.id)
        .collect();
    assert!(failed.contains(&SELECTED_BY_CID), "{failed:?}");
    assert!(
        failed.iter().any(|id| id.starts_with("fonts/compact-font")),
        "the digitless real fails a row of its own: {failed:?}"
    );
    let (_, before) = font_of(&source);
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    let output = output.unwrap_or_else(|| panic!("{:?}", conversion(&report).achieved));
    for_verapdf("cid-keyed-and-restated-2b.pdf", &output);
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let (_, after) = font_of(&output);
    let outline = |font: &LoadedFont, code| {
        font.outline(code)
            .map_or_default(|outline| outline.commands().to_vec())
    };
    for code in before.decode(&[0, 1, 0, 2]) {
        assert_ne!(outline(&before, code), [] as [pdf_render::PathCommand; 0]);
        assert_eq!(outline(&after, code), outline(&before, code), "{code:?}");
    }
    for rewrite in [
        Rewrite::CidKeyedProgramWritten,
        Rewrite::CompactFontRealsRestated,
    ] {
        assert!(
            conversion(&report)
                .decided
                .iter()
                .any(|decided| decided.changed == 1
                    && matches!(decided.decision, Decision::Mechanical(done) if done == rewrite)),
            "{rewrite:?} is counted: {:?}",
            conversion(&report).decided
        );
    }
}

const MAP_ONLY_ON_TYPE2: &str = "fonts/cid-to-gid-map-only-on-embedded-type2";

/// A page showing CIDs 1 and 2 under `Identity-H` in a `CIDFontType0` over [`program`] written
/// directly in its Type 0 font's `/DescendantFonts` array, as ISO 32000-2 §9.7.6.1 allows, and
/// stating `/CIDToGIDMap /Identity`, as `bug1669099.pdf` does.
fn a_direct_cid_font_stating_identity() -> Vec<u8> {
    let program = program();
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td <00010002> Tj ET".to_vec(),
        )),
        objects: vec![
            "<< /Type /Font /Subtype /Type0 /BaseFont /F /Encoding /Identity-H \
             /DescendantFonts [<< /Type /Font /Subtype /CIDFontType0 /BaseFont /F \
             /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> \
             /FontDescriptor 8 0 R /DW 100 /W [1 [500 400]] /CIDToGIDMap /Identity >>] >>"
                .to_owned(),
            "null".to_owned(),
            "<< /Type /FontDescriptor /FontName /F /Flags 4 /FontBBox [0 0 800 800] \
             /ItalicAngle 0 /Ascent 800 /Descent 0 /CapHeight 700 /StemV 80 /FontFile3 9 0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![stream(
            &format!("/Subtype /CIDFontType0C /Length {}", program.len()),
            &program,
        )],
        ..Conforming::part_two()
    }
    .build()
}

/// ISO 32000-1:2008's Table 117 permits `/CIDToGIDMap` only in a Type 2 `CIDFont` with an embedded
/// program, and ISO 32000-2 §9.7.4.2 has a name-keyed program's CIDs "used directly as GID values",
/// which `Identity` states again: written directly inside the Type 0 font, the entry is removed
/// there, every CID drawing the glyph it drew (ADR 9224).
#[test]
fn a_direct_cid_font_type0_loses_its_identity_map() {
    let source = a_direct_cid_font_stating_identity();
    let (_, before) = font_of(&source);
    let codes: Vec<Code> = before.decode(&[0, 1, 0, 2]);
    let failed: Vec<&str> = holds(&source, Target::Two(Level::B))
        .failures()
        .map(|failed| failed.id)
        .collect();
    assert!(failed.contains(&MAP_ONLY_ON_TYPE2), "{failed:?}");
    let target = Target::Two(Level::B);
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(
        matches!(
            decision(&report, MAP_ONLY_ON_TYPE2),
            Decision::Mechanical(Rewrite::CidToGidMapRemoved)
        ),
        "{:?}",
        decision(&report, MAP_ONLY_ON_TYPE2)
    );
    let output = output.unwrap_or_else(|| {
        panic!(
            "{:?}\n{:?}\n{:?}",
            conversion(&report).achieved,
            report.report.refused,
            report.report.warnings
        )
    });
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    // For veraPDF, the second reader of every archive fixture's output.
    if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
        let path = std::path::Path::new(&directory).join("cid-to-gid-map-direct-identity.pdf");
        std::fs::write(path, &output).expect("the artifact is written");
    }
    let (written, after) = font_of(&output);
    let type0 = written
        .get(ObjectId::new(6, 0))
        .as_dict()
        .cloned()
        .expect("the Type 0 font object");
    let descendants = written.get_key(&type0, "DescendantFonts");
    let cid_font = descendants
        .as_array()
        .and_then(|array| array.first())
        .map(|named| written.resolve(named));
    let Some(Object::Dictionary(cid_font)) = &cid_font else {
        panic!("the array holds the CIDFont");
    };
    assert!(
        cid_font.get("CIDToGIDMap").is_none(),
        "Table 117 gives the map to an embedded Type 2 CIDFont alone, so it goes"
    );
    for code in codes {
        assert_ne!(
            before
                .outline(code)
                .map_or_default(|outline| outline.commands().to_vec()),
            [] as [pdf_render::PathCommand; 0]
        );
        assert_eq!(
            after
                .outline(code)
                .map_or_default(|outline| outline.commands().to_vec()),
            before
                .outline(code)
                .map_or_default(|outline| outline.commands().to_vec()),
            "each CID draws the glyph it drew"
        );
    }
}
