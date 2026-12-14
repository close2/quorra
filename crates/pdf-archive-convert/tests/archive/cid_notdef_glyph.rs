//! A CID a `CIDFontType2` font's `/CIDToGIDMap` sends to its program's `.notdef` glyph is given a
//! glyph of its own whose outline and advance are `.notdef`'s, one for each width, and the map is
//! restated as a stream while the content stream stays the producer's bytes (`doc/adr/2556`,
//! `doc/questions/A694` item 3).
//!
//! ISO 19005-2 section 6.2.11.8 and ISO 19005-4 section 6.2.10.9 forbid a text-showing operator
//! to reference `.notdef`; ISO 32000-2 Table 115 states the map stream's layout, and §9.7.4.3 keys
//! a composite font's widths by CID, which ISO 19005-2 section 6.2.11.5 holds the program's
//! advance to.

use pdf_font::LoadedFont;
use pdf_syntax::object::ObjectId;
use pdf_syntax::{Document, Limits};

use super::{
    Authorisations, Because, Conforming, Decision, LIBERATION_SANS, Level, Loss, Losses, Rewrite,
    Target, Verdict, conversion, convert, decision, holds, stream,
};

const NOTDEF_SHOWN: &str = "fonts/no-notdef-glyph-shown";

/// What the descendant's `/CIDToGIDMap` states in a fixture.
#[derive(Clone, Copy)]
enum Map {
    /// A stream of 37 entries sending CID 36 to glyph 36 (`A` in the program) and every other
    /// CID to glyph 0; the page shows CIDs 1, 2 and 36.
    Stream,
    /// `/Identity`; the page shows CIDs 0 and 36.
    Identity,
    /// A stream of 37 entries sending CIDs 0 and 36 to glyph 36 and every other CID to glyph 0;
    /// the page shows CIDs 0 and 36, neither on glyph 0.
    CidZeroDrawn,
}

/// The CIDs on glyph 0 a fixture's page shows, then the one that reaches `A`.
fn shown(map: Map) -> [u16; 3] {
    match map {
        Map::Stream => [1, 2, 36],
        Map::Identity | Map::CidZeroDrawn => [0, 0, 36],
    }
}

/// A page showing, in one `Identity-H` font over a `CIDFontType2` whose program is Liberation
/// Sans, the CIDs [`shown`] names, the ones on glyph 0 at `widths` by `/W`.
fn a_page_showing_notdef(map: Map, widths: (u16, u16)) -> Vec<u8> {
    a_page_showing_notdef_under(map, widths, false)
}

/// [`a_page_showing_notdef`]'s page, its descendant written inside `/DescendantFonts` where
/// `direct`, which leaves the copy no object to write its new entries into.
fn a_page_showing_notdef_under(map: Map, widths: (u16, u16), direct: bool) -> Vec<u8> {
    let [first, second, letter] = shown(map);
    let (codes, w, map_entry) = match map {
        Map::Stream => (
            format!("<{first:04X}{second:04X}{letter:04X}>"),
            format!("{first} [{} {}] 36 [667]", widths.0, widths.1),
            "/CIDToGIDMap 10 0 R",
        ),
        Map::Identity | Map::CidZeroDrawn => (
            format!("<{first:04X}{letter:04X}>"),
            format!("{first} [{}] 36 [667]", widths.0),
            if matches!(map, Map::Identity) {
                "/CIDToGIDMap /Identity"
            } else {
                "/CIDToGIDMap 10 0 R"
            },
        ),
    };
    let entries: Vec<u8> = (0..=36_u16)
        .flat_map(|cid| {
            let drawn = cid == 36 || (cid == 0 && matches!(map, Map::CidZeroDrawn));
            if drawn { 36_u16 } else { 0 }.to_be_bytes()
        })
        .collect();
    let mut binary_objects = vec![stream(
        &format!("/Length {}", LIBERATION_SANS.len()),
        LIBERATION_SANS,
    )];
    if !matches!(map, Map::Identity) {
        binary_objects.push(stream(&format!("/Length {}", entries.len()), &entries));
    }
    let descendant = format!(
        "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /LiberationSans /CIDSystemInfo << \
         /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 8 0 R /DW 1000 \
         /W [{w}] {map_entry} >>"
    );
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            format!("/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td {codes} Tj ET").into_bytes(),
        )),
        objects: vec![
            format!(
                "<< /Type /Font /Subtype /Type0 /BaseFont /LiberationSans /Encoding /Identity-H \
                 /DescendantFonts [{}] >>",
                if direct { &descendant } else { "7 0 R" }
            ),
            if direct {
                "null".to_owned()
            } else {
                descendant
            },
            "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 4 /FontBBox [-543 -303 \
             1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 /CapHeight 716 /StemV 80 \
             /FontFile2 9 0 R >>"
                .to_owned(),
        ],
        binary_objects,
        ..Conforming::part_two()
    }
    .build()
}

/// The glyph each CID [`shown`] names reaches in the font object 6 of `bytes`.
fn glyphs_of(bytes: &[u8], map: Map) -> [Option<u16>; 3] {
    let held = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let dict = held
        .get(ObjectId::new(6, 0))
        .as_dict()
        .cloned()
        .expect("the font object");
    let font = LoadedFont::load(&held, &dict, "").expect("the font loads");
    shown(map).map(|cid| {
        let code = *font.decode(&cid.to_be_bytes()).first().expect("one code");
        font.glyph_index(code)
    })
}

#[test]
fn two_cids_on_notdef_at_two_widths_reach_two_glyphs_of_their_own() {
    // 500 and 502 thousandths of an em are 1024 and 1028 of the program's 2048 units: one copy
    // would carry one advance, and the other CID's width would differ from it by more than ISO
    // 19005-2 section 6.2.11.5's thousandth.
    given_glyphs(
        &a_page_showing_notdef(Map::Stream, (500, 502)),
        Map::Stream,
        false,
    );
}

#[test]
fn a_width_no_advance_can_hold_is_refused_and_no_file_is_written() {
    // 40 em is 81 920 of the program's units, past the 16 bits an advance is stored in, so the
    // copy refuses the font with its own condition (`doc/adr/2590`).
    let source = a_page_showing_notdef(Map::Stream, (500, 40_000));
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    assert!(
        matches!(
            decision(&report, NOTDEF_SHOWN),
            Decision::Refused(Because::NotBuiltYet(why)) if why.contains("one for each width")
        ),
        "{:?}",
        decision(&report, NOTDEF_SHOWN)
    );
    assert!(output.is_none(), "and no file is written");
}

#[test]
fn two_cids_on_notdef_at_one_width_share_one_glyph_of_their_own() {
    given_glyphs(
        &a_page_showing_notdef(Map::Stream, (500, 500)),
        Map::Stream,
        true,
    );
}

/// The font object 6 of `bytes` as loaded, with the document it was read from.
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

/// Converts a page whose code `<0000>` selects CID 0 at 2b and part 4, and holds each output to
/// the fresh CID's properties: the code selects `fresh`, which draws `drawn` — a glyph other
/// than 0 — at the width CID 0 had, code `<0024>` still selects CID 36 on `A`, the encoding is
/// an embedded `CMap`, and the content stream is the producer's bytes (`doc/adr/2622`).
fn sent_to_a_fresh_cid(source: &[u8], fresh: u32, drawn: Option<u16>) {
    let (_, before) = font_of(source);
    let zero = *before.decode(&[0, 0]).first().expect("one code");
    assert_eq!(before.cid(zero), Some(0), "the code selects CID 0");
    let failed: Vec<&str> = holds(source, Target::Two(Level::B))
        .failures()
        .map(|failed| failed.id)
        .collect();
    assert!(failed.contains(&NOTDEF_SHOWN), "{failed:?}");
    for target in [
        Target::Two(Level::B),
        Target::Four(pdf_archive::Flavour::Plain),
    ] {
        let (report, output) = convert(source, target, Authorisations::default());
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
        let (document, after) = font_of(&output);
        let code = *after.decode(&[0, 0]).first().expect("one code");
        assert_eq!(
            after.cid(code),
            Some(fresh),
            "the code selects the fresh CID"
        );
        assert_eq!(after.drawn_cid(code), Some(fresh), "and draws it");
        let glyph = after.glyph_index(code);
        assert!(glyph.is_some_and(|glyph| glyph != 0), "{glyph:?}");
        if let Some(drawn) = drawn {
            assert_eq!(glyph, Some(drawn), "the glyph CID 0 drew");
        }
        assert!(
            (after.advance(code) - before.advance(zero)).abs() < 0.001,
            "at CID 0's width"
        );
        let letter = *after.decode(&[0, 0x24]).first().expect("one code");
        assert_eq!(
            (after.cid(letter), after.glyph_index(letter)),
            (Some(36), Some(36))
        );
        let font = document.get(ObjectId::new(6, 0));
        let encoding = document.get_key(font.as_dict().expect("a font"), "Encoding");
        assert!(
            matches!(encoding, pdf_syntax::object::Object::Stream(_)),
            "{encoding:?}"
        );
        let text = String::from_utf8_lossy(&output).into_owned();
        assert!(
            text.contains("BT /F1 12 Tf 10 100 Td <00000024> Tj ET"),
            "the content stream is the producer's bytes"
        );
        let packet = String::from_utf8(super::document_packet(&output)).expect("UTF-8");
        assert!(packet.contains("goes to a fresh CID"), "{packet}");
    }
}

#[test]
fn cid_zero_under_the_identity_is_sent_to_a_fresh_cid_given_a_copy_of_notdef() {
    // ISO 32000-2 §9.7.4.2: CID 0's glyph is the CIDFont's analogue of `.notdef`, so the code that
    // selects it is sent by an embedded CMap (§9.7.5.3) to a CID past every glyph of the program,
    // which the identity restated as a stream sends to a copy of `.notdef`'s outline.
    let source = a_page_showing_notdef(Map::Identity, (750, 750));
    let glyphs = glyph_count(LIBERATION_SANS);
    sent_to_a_fresh_cid(&source, u32::from(glyphs), Some(glyphs));
}

/// A TrueType program's glyph count, `maxp`'s `numGlyphs`, by its table directory.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "a fixture reader: every offset is inside the program the test embeds"
)]
fn glyph_count(program: &[u8]) -> u16 {
    let u16_at = |at: usize| u16::from_be_bytes([program[at], program[at + 1]]);
    let tables = usize::from(u16_at(4));
    let record = (0..tables)
        .map(|index| 12 + 16 * index)
        .find(|record| &program[*record..*record + 4] == b"maxp")
        .expect("a maxp table");
    let offset = u32::from_be_bytes(
        program[record + 8..record + 12]
            .try_into()
            .expect("four bytes"),
    );
    u16_at(usize::try_from(offset).expect("an offset") + 4)
}

#[test]
fn a_shown_cid_0_on_a_glyph_of_the_program_is_sent_to_a_fresh_cid_on_that_glyph() {
    // ISO 32000-2 §9.7.4.2: CID 0 is the CIDFont's `.notdef` character whatever glyph the map
    // sends it to, so the code is sent to a fresh CID past the map's 37 entries, which the map
    // sends to the glyph CID 0 drew (`doc/adr/2582`, `doc/adr/2622`).
    let source = a_page_showing_notdef(Map::CidZeroDrawn, (667, 667));
    assert_eq!(
        glyphs_of(&source, Map::CidZeroDrawn),
        [Some(36); 3],
        "CID 0 draws the program's `A`"
    );
    sent_to_a_fresh_cid(&source, 37, Some(36));
}

/// `source` with its descendant's collection Adobe-Japan1 instead of Adobe-Identity, every
/// offset where it was.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "a fixture edit: the offset is inside the file the test built"
)]
fn in_japan1(source: &[u8]) -> Vec<u8> {
    let (from, to): (&[u8], &[u8]) = (b"/Ordering (Identity)", b"/Ordering (Japan1)  ");
    let at = source
        .windows(from.len())
        .position(|window| window == from)
        .expect("the collection");
    let mut out = source.to_vec();
    out[at..at + to.len()].copy_from_slice(to);
    out
}

#[test]
fn a_shown_cid_0_whose_collection_text_extraction_reads_by_cid_keeps_the_refusal() {
    // ISO 32000-2 §9.10.2's third method reads a CID of the Adobe-Japan1 collection as a
    // character when the font has no ToUnicode, so a fresh CID would change what the code reads
    // as; the refusal names the condition and no file is written.
    let source = a_page_showing_notdef(Map::Identity, (750, 750));
    let japanese = in_japan1(&source);
    for target in [
        Target::Two(Level::B),
        Target::Four(pdf_archive::Flavour::Plain),
    ] {
        let (report, output) = convert(&japanese, target, Authorisations::default());
        let row = decision(&report, NOTDEF_SHOWN);
        assert!(
            matches!(
                row,
                Decision::Refused(Because::NotBuiltYet(why)) if why.contains("does not read by CID")
            ),
            "{row:?}"
        );
        assert!(output.is_none(), "and no file is written");
    }
}

/// Converts `source` at 2b and part 4 and holds each output to the restatement's properties, the
/// two CIDs on one glyph where `shared` and on two otherwise.
fn given_glyphs(source: &[u8], map: Map, shared: bool) {
    let before = glyphs_of(source, map);
    assert_eq!(
        before,
        [Some(0), Some(0), Some(36)],
        "the CIDs reach .notdef and A"
    );
    let failed: Vec<&str> = holds(source, Target::Two(Level::B))
        .failures()
        .map(|failed| failed.id)
        .collect();
    assert!(failed.contains(&NOTDEF_SHOWN), "{failed:?}");
    for target in [
        Target::Two(Level::B),
        Target::Four(pdf_archive::Flavour::Plain),
    ] {
        let (report, output) = convert(source, target, Authorisations::default());
        assert!(
            matches!(
                decision(&report, NOTDEF_SHOWN),
                Decision::Stated {
                    rewrite: Rewrite::NotdefGlyphGiven,
                    ..
                }
            ),
            "{:?}",
            decision(&report, NOTDEF_SHOWN)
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
        let after = glyphs_of(&output, map);
        let given = after[0].expect("the first CID reaches a glyph");
        assert_ne!(given, 0, "no CID reaches .notdef");
        if shared {
            assert_eq!(after[1], Some(given), "the two CIDs share the one copy");
        } else {
            assert!(
                after[1].is_some_and(|other| other != given && other != 0),
                "two widths, two glyphs: {after:?}"
            );
        }
        assert_eq!(after[2], Some(36), "A reaches the glyph it reached");
        let text = String::from_utf8_lossy(&output).into_owned();
        assert!(
            text.contains(match map {
                Map::Stream => "BT /F1 12 Tf 10 100 Td <000100020024> Tj ET",
                Map::Identity | Map::CidZeroDrawn => "BT /F1 12 Tf 10 100 Td <00000024> Tj ET",
            }),
            "the content stream is the producer's bytes"
        );
        let packet = String::from_utf8(super::document_packet(&output)).expect("UTF-8");
        assert!(packet.contains("CIDToGIDMap is restated"), "{packet}");
    }
}

#[test]
fn a_descendant_the_copy_does_not_reach_states_the_copy_s_own_reason() {
    // The same page with its descendant written in place, which the copy does not reach: the
    // program row names the remedy's condition, never the placeholder for a construction nobody
    // asked for.
    let source = a_page_showing_notdef_under(Map::Stream, (500, 500), true);
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    let program_row = decision(&report, "fonts/embedded-programs-define-every-glyph-shown");
    assert!(
        matches!(
            program_row,
            Decision::Refused(Because::NotBuiltYet(why)) if why.contains("a font here is another kind")
        ),
        "{program_row:?}"
    );
    assert!(output.is_none(), "and no file is written");
}

#[test]
fn a_font_both_remedies_refuse_states_the_cid_remedy_s_reason() {
    // The `.notdef` row tries a Type 3 rename first and the glyph given second (`doc/adr/2543`).
    // The rename is fenced off from a font with a program, which says only that it does not reach
    // the font, so the reason the row is refused is the second remedy's own (`doc/adr/2590`).
    for (source, condition) in [
        (
            in_japan1(&a_page_showing_notdef(Map::Identity, (750, 750))),
            "does not read by CID",
        ),
        (
            a_page_showing_notdef_under(Map::Stream, (500, 500), true),
            "a font here is another kind",
        ),
    ] {
        let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
        let row = decision(&report, NOTDEF_SHOWN);
        assert!(
            matches!(
                row,
                Decision::Refused(Because::NotBuiltYet(why)) if why.contains(condition)
            ),
            "{row:?}"
        );
        assert!(output.is_none(), "and no file is written");
    }
}

/// The `CMap` file a fixture's `Type0` font embeds: a one-byte and a three-byte codespace range,
/// the shape of UTF-8's, and `<41>` sent to CID 36, under the descendant's collection.
const EMBEDDED_CMAP: &str = "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
     /CIDSystemInfo << /Registry (Adobe) /Ordering (Japan1) /Supplement 6 >> def\n\
     /CMapName /Test-UTF8-H def\n/CMapType 1 def\n/WMode 0 def\n2 begincodespacerange\n\
     <00> <7f>\n<e08080> <efbfbf>\nendcodespacerange\n1 begincidchar\n<41> 36\nendcidchar\n\
     endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n";

/// A page showing `<E0E0E041>` in a `Type0` font over an `Adobe-Japan1` `CIDFontType2` whose
/// program is Liberation Sans, encoded by [`EMBEDDED_CMAP`] with no `ToUnicode`: the first three
/// bytes are a code no codespace range matches, which ISO 32000-2 §9.7.6.3 draws as CID 0, and
/// `<41>` is CID 36 on `A`. The descriptor states a `/CIDSet` marking CID 36.
fn a_page_showing_an_invalid_code() -> Vec<u8> {
    let entries: Vec<u8> = (0..=36_u16)
        .flat_map(|cid| if cid == 36 { 36_u16 } else { 0 }.to_be_bytes())
        .collect();
    let cid_set = [0_u8, 0, 0, 0, 0x08];
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td <E0E0E041> Tj ET".to_vec(),
        )),
        objects: vec![
            "<< /Type /Font /Subtype /Type0 /BaseFont /LiberationSans-Test-UTF8-H /Encoding \
             11 0 R /DescendantFonts [7 0 R] >>"
                .to_owned(),
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /LiberationSans /CIDSystemInfo << \
             /Registry (Adobe) /Ordering (Japan1) /Supplement 6 >> /FontDescriptor 8 0 R \
             /DW 1000 /W [36 [667]] /CIDToGIDMap 10 0 R >>"
                .to_owned(),
            "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 4 /FontBBox [-543 -303 \
             1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 /CapHeight 716 /StemV 80 \
             /FontFile2 9 0 R /CIDSet 12 0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![
            stream(
                &format!("/Length {}", LIBERATION_SANS.len()),
                LIBERATION_SANS,
            ),
            stream(&format!("/Length {}", entries.len()), &entries),
            stream(
                &format!(
                    "/Type /CMap /CMapName /Test-UTF8-H /CIDSystemInfo << /Registry (Adobe) \
                     /Ordering (Japan1) /Supplement 6 >> /WMode 0 /Length {}",
                    EMBEDDED_CMAP.len()
                ),
                EMBEDDED_CMAP.as_bytes(),
            ),
            stream(&format!("/Length {}", cid_set.len()), &cid_set),
        ],
        ..Conforming::part_two()
    }
    .build()
}

/// The highest CID `Adobe-Japan1-UCS2` maps, which §9.10.2's third method reads a CID of the
/// collection through.
fn highest_japan1_cid_read() -> u32 {
    pdf_font::predefined::cid_to_unicode("Adobe", "Japan1")
        .expect("the collection's Unicode CMap is carried")
        .mappings()
        .map(|mapping| match mapping {
            pdf_font::tounicode::Mapping::Single { code, .. } => code,
            pdf_font::tounicode::Mapping::Span { high, .. } => high,
        })
        .max()
        .expect("it maps CIDs")
}

#[test]
fn an_invalid_code_under_an_embedded_cmap_is_sent_to_a_fresh_cid_by_its_own_cmap() {
    // ISO 32000-2 §9.7.6.3 draws a code no codespace range matches as CID 0, which §9.7.4.2 makes
    // the CIDFont's `.notdef`: the font's own CMap is restated with a range holding that one code
    // and a `cidchar` to a fresh CID past every CID Adobe-Japan1-UCS2 maps, so §9.10.2's third
    // method reads nothing for it as it read nothing before; the fresh CID draws a copy of
    // `.notdef`'s outline at CID 0's width (`doc/adr/3237`).
    let source = a_page_showing_an_invalid_code();
    let shown = [0xE0_u8, 0xE0, 0xE0, 0x41];
    let (_, before) = font_of(&source);
    let codes = before.decode(&shown);
    assert_eq!(codes.len(), 2);
    assert_eq!(codes[0].length(), 3);
    assert!(!codes[0].in_codespace(), "the code matches no range");
    assert_eq!(before.drawn_cid(codes[0]), Some(0));
    let failed: Vec<&str> = holds(&source, Target::Two(Level::B))
        .failures()
        .map(|failed| failed.id)
        .collect();
    assert!(failed.contains(&NOTDEF_SHOWN), "{failed:?}");
    let fresh = highest_japan1_cid_read() + 1;
    for target in [
        Target::Two(Level::B),
        Target::Four(pdf_archive::Flavour::Plain),
    ] {
        let (report, output) = convert(&source, target, Authorisations::default());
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
        let (document, after) = font_of(&output);
        let now = after.decode(&shown);
        assert_eq!(
            now.iter()
                .map(|code| (code.value(), code.length()))
                .collect::<Vec<_>>(),
            codes
                .iter()
                .map(|code| (code.value(), code.length()))
                .collect::<Vec<_>>(),
            "the string is split as before"
        );
        assert!(now[0].in_codespace());
        assert_eq!(
            after.cid(now[0]),
            Some(fresh),
            "the code selects the fresh CID"
        );
        assert_eq!(after.drawn_cid(now[0]), Some(fresh), "and draws it");
        assert!(after.glyph_index(now[0]).is_some_and(|glyph| glyph != 0));
        assert!((after.advance(now[0]) - before.advance(codes[0])).abs() < 0.001);
        let (mut was, mut is) = (String::new(), String::new());
        assert_eq!(
            before.text(codes[0], &mut was),
            after.text(now[0], &mut is),
            "{was:?} {is:?}"
        );
        assert_eq!(was, is, "extracted text is unchanged");
        assert_eq!(
            (after.cid(now[1]), after.glyph_index(now[1])),
            (Some(36), Some(36))
        );
        let font = document.get(ObjectId::new(6, 0));
        let encoding = document.get_key(font.as_dict().expect("a font"), "Encoding");
        let pdf_syntax::object::Object::Stream(cmap) = encoding else {
            panic!("{encoding:?}");
        };
        let name = document.get_key(&cmap.dict, "CMapName");
        assert!(
            name.as_name()
                .is_some_and(|name| name.as_bytes().starts_with(b"FreshCid-")),
            "the restated CMap is not the one its old name registers: {name:?}"
        );
        // The map sends CIDs other than 0 to glyph 0, where `/CIDSet` is read two ways, so the
        // descriptor written states none.
        let descendant = document.get_key(font.as_dict().expect("a font"), "DescendantFonts");
        let descendant = document.resolve(&descendant.as_array().expect("an array")[0]);
        let descriptor =
            document.get_key(descendant.as_dict().expect("a CIDFont"), "FontDescriptor");
        assert!(
            descriptor
                .as_dict()
                .is_some_and(|descriptor| descriptor.get("CIDSet").is_none()),
            "{descriptor:?}"
        );
        let text = String::from_utf8_lossy(&output).into_owned();
        assert!(
            text.contains("BT /F1 12 Tf 10 100 Td <E0E0E041> Tj ET"),
            "the content stream is the producer's bytes"
        );
    }
}

/// The fixture with its string `<00000024>` replaced by `string`, ten bytes long so that no
/// offset moves.
fn a_page_showing(string: [u8; 10]) -> Vec<u8> {
    let mut source = a_page_showing_notdef(Map::Identity, (600, 600));
    let at = source
        .windows(10)
        .position(|window| window == b"<00000024>")
        .expect("the fixture's string");
    let end = at
        .checked_add(10)
        .expect("the string is inside the fixture");
    source.splice(at..end, string);
    source
}

/// `(code value, length)` of each code `font` splits `text` into.
fn split(font: &LoadedFont, text: &[u8]) -> Vec<(u32, u8)> {
    font.decode(text)
        .iter()
        .map(|code| (code.value(), code.length()))
        .collect()
}

#[test]
fn a_string_ending_partway_through_a_code_is_given_a_code_of_its_own_at_the_loss() {
    // ISO 32000-2 §9.7.6.3: `(\000$#)` under `Identity-H` is code <0024> and then one byte, `#`,
    // which begins the two-byte range and is all the string has left, so the code is invalid and
    // drawn as CID 0, which §9.7.4.2 makes the CIDFont's `.notdef`. No string shows a two-byte code
    // beginning with `#`, so the encoding is restated with `#` split out of the codespace as a
    // one-byte range (§9.7.6.2 matches it on the first byte read) and sent to a fresh CID past
    // every glyph of the program, drawing a copy of `.notdef` at CID 0's width; the codes
    // `<2300>` to `<23FF>` no longer read as `Identity-H` read them, the loss
    // `unshown-codes-re-split` (ADR 7381, `doc/questions/A2379`).
    let source = a_page_showing(*b"(\\000$#)  ");
    let shown = b"\x00$#";
    let (_, before) = font_of(&source);
    assert_eq!(split(&before, shown), [(0x24, 2), (0x23, 1)]);
    let cut = before.decode(shown)[1];
    assert!(!cut.in_codespace(), "the last code is cut short");
    assert_eq!(before.drawn_cid(cut), Some(0));
    let fresh = u32::from(glyph_count(LIBERATION_SANS));
    for target in [
        Target::Two(Level::B),
        Target::Four(pdf_archive::Flavour::Plain),
    ] {
        let (report, output) = convert(&source, target, Authorisations::default());
        assert!(
            matches!(
                decision(&report, NOTDEF_SHOWN),
                Decision::Unauthorised { losses, rewrite: Rewrite::NotdefGlyphGiven }
                    if losses == Losses::one(Loss::UnshownCodesReSplit)
            ),
            "{:?}",
            decision(&report, NOTDEF_SHOWN)
        );
        assert!(output.is_none(), "not without the grant");
        let granted = Authorisations {
            unshown_codes_re_split: true,
            ..Authorisations::default()
        };
        let (report, output) = convert(&source, target, granted);
        let output = output.unwrap_or_else(|| {
            panic!(
                "{:?}\n{:?}",
                conversion(&report).achieved,
                report.report.refused
            )
        });
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        let (_, after) = font_of(&output);
        assert_eq!(
            split(&after, shown),
            [(0x24, 2), (0x23, 1)],
            "split as before"
        );
        let now = after.decode(shown)[1];
        assert!(now.in_codespace(), "the byte is a code of its own");
        assert_eq!(after.cid(now), Some(fresh), "sent to the fresh CID");
        assert_eq!(after.drawn_cid(now), Some(fresh), "and drawn by it");
        assert!(after.glyph_index(now).is_some_and(|glyph| glyph != 0));
        assert!((after.advance(now) - before.advance(cut)).abs() < 0.001);
        let letter = after.decode(&[0, 0x24])[0];
        assert_eq!(
            (after.cid(letter), after.glyph_index(letter)),
            (Some(36), Some(36))
        );
        // §9.7.6.2: `<2341>`, one code before, is now the code `#` and the start of another.
        assert_eq!(split(&before, &[0x23, 0x41]), [(0x2341, 2)]);
        assert_eq!(split(&after, &[0x23, 0x41]).first(), Some(&(0x23, 1)));
        let text = String::from_utf8_lossy(&output).into_owned();
        assert!(
            text.contains("BT /F1 12 Tf 10 100 Td (\\000$#)   Tj ET"),
            "the content stream is the producer's bytes"
        );
        let packet = String::from_utf8(super::document_packet(&output)).expect("UTF-8");
        assert!(packet.contains("unshown-codes-re-split"), "{packet}");
        assert!(packet.contains("&lt;2300&gt; to &lt;23FF&gt;"), "{packet}");
    }
}

#[test]
fn a_cut_short_byte_beginning_a_shown_code_keeps_the_refusal() {
    // `<002400>` is code <0024> and then the byte 0x00 cut short. Splitting 0x00 out of the
    // codespace would make <0024> itself the code <00> and the start of another (§9.7.6.2), a
    // string the page shows split differently, so the refusal stands and says why (ADR 7381).
    let source = a_page_showing(*b"<002400>  ");
    let (_, before) = font_of(&source);
    assert_eq!(split(&before, &[0, 0x24, 0]), [(0x24, 2), (0, 1)]);
    for target in [
        Target::Two(Level::B),
        Target::Four(pdf_archive::Flavour::Plain),
    ] {
        let granted = Authorisations {
            unshown_codes_re_split: true,
            ..Authorisations::default()
        };
        let (report, output) = convert(&source, target, granted);
        assert!(
            matches!(
                decision(&report, NOTDEF_SHOWN),
                Decision::Refused(Because::NotBuiltYet(why))
                    if why.contains("ends partway through")
                        && why.contains("no string the pages show holds a two-byte code")
            ),
            "{:?}",
            decision(&report, NOTDEF_SHOWN)
        );
        assert!(output.is_none(), "and no file is written");
    }
}
