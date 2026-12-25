//! Programs built to the TrueType Reference Manual's chapter 6 and the OpenType specification, and
//! one departure each, with the page that makes it one. The builder writes what both texts ask of a
//! directory — records in tag order, tables on four-byte boundaries padded with zeros, each
//! checksum the sum of the table's words and `checkSumAdjustment` 0xB1B0AFBA less the whole sum —
//! so a test that wants a departure makes it after building, or before the checksums are summed.

#![allow(
    clippy::arithmetic_side_effects,
    reason = "a fixture's sizes are a few hundred bytes, written here"
)]

use super::{CmapFault, Fault, GlyphFault, Reach, judge, judge_within};
use crate::sfnt::checksummed;

/// The three glyphs every fixture holds: a triangle, an empty glyph and a composite of the first.
const GLYPHS: u16 = 3;

/// Writes `value` over `bytes` from `at`.
pub(super) fn put(bytes: &mut [u8], at: usize, value: &[u8]) {
    bytes
        .get_mut(at..at.saturating_add(value.len()))
        .expect("a fixture writes inside its own bytes")
        .copy_from_slice(value);
}

pub(super) fn be16(value: u16) -> [u8; 2] {
    value.to_be_bytes()
}

/// `head`, 54 bytes: version 1.0, the magic number, `unitsPerEm` 1000 and short `loca` offsets.
pub(super) fn head() -> Vec<u8> {
    let mut head = vec![0u8; 54];
    put(&mut head, 0, &0x0001_0000u32.to_be_bytes());
    put(&mut head, 12, &0x5F0F_3CF5u32.to_be_bytes());
    put(&mut head, 18, &be16(1000));
    head
}

/// `maxp` version 1.0, its 32 bytes, for a program with `glyf`.
pub(super) fn maxp() -> Vec<u8> {
    let mut maxp = vec![0u8; 32];
    put(&mut maxp, 0, &0x0001_0000u32.to_be_bytes());
    put(&mut maxp, 4, &be16(GLYPHS));
    maxp
}

/// `hhea`, 36 bytes, version 1.0, with one long metric per glyph.
pub(super) fn hhea() -> Vec<u8> {
    let mut hhea = vec![0u8; 36];
    put(&mut hhea, 0, &0x0001_0000u32.to_be_bytes());
    put(&mut hhea, 34, &be16(GLYPHS));
    hhea
}

/// A triangle: one contour ending at point 2, no instructions, three on-curve points with
/// two-byte coordinates; then two padding bytes, so the next glyph starts on an even offset as a
/// short `loca` requires.
pub(super) fn triangle() -> Vec<u8> {
    let mut glyph = Vec::new();
    glyph.extend(be16(1)); // numberOfContours
    glyph.extend([0u8; 8]); // the bounding box
    glyph.extend(be16(2)); // endPtsOfContours
    glyph.extend(be16(0)); // instructionLength
    glyph.extend([0x01, 0x01, 0x01]); // flags: on the curve, two-byte x and y
    for value in [0u16, 500, 250, 0, 0, 700] {
        glyph.extend(be16(value));
    }
    glyph.push(0);
    glyph
}

/// A composite of glyph 0, its arguments words and offsets.
pub(super) fn composite_of(component: u16) -> Vec<u8> {
    let mut glyph = Vec::new();
    glyph.extend(be16(0xFFFF)); // numberOfContours -1
    glyph.extend([0u8; 8]);
    glyph.extend(be16(0x0003)); // ARG_1_AND_2_ARE_WORDS | ARGS_ARE_XY_VALUES
    glyph.extend(be16(component));
    glyph.extend([0u8; 4]);
    glyph
}

/// `glyf` and its short `loca` for three glyphs: the triangle, an empty glyph, a composite.
pub(super) fn outlines(composite: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let mut glyf = triangle();
    let triangle_end = glyf.len();
    glyf.extend(composite);
    let mut loca = Vec::new();
    for offset in [0, triangle_end, triangle_end, glyf.len()] {
        loca.extend(be16(
            u16::try_from(offset / 2).expect("a fixture's offset fits"),
        ));
    }
    (glyf, loca)
}

/// `cmap` version 0 with one (3, 1) format 4 subtable mapping `A` to glyph 0 and ending in the
/// 0xFFFF segment, its search fields derived from two segments.
pub(super) fn cmap() -> Vec<u8> {
    let mut cmap = Vec::new();
    cmap.extend(be16(0));
    cmap.extend(be16(1));
    cmap.extend(be16(3));
    cmap.extend(be16(1));
    cmap.extend(12u32.to_be_bytes());
    let fields: [u16; 16] = [
        4,
        32,
        0, // format, length, language
        4,
        4,
        1,
        0, // segCountX2, searchRange, entrySelector, rangeShift
        0x41,
        0xFFFF, // endCode
        0,      // reservedPad
        0x41,
        0xFFFF, // startCode
        0u16.wrapping_sub(0x41),
        1, // idDelta
        0,
        0, // idRangeOffset
    ];
    for field in fields {
        cmap.extend(be16(field));
    }
    cmap
}

/// The tables of a conforming TrueType program, in ascending order of tag.
pub(super) fn tables() -> Vec<([u8; 4], Vec<u8>)> {
    let (glyf, loca) = outlines(&composite_of(0));
    vec![
        (*b"cmap", cmap()),
        (*b"glyf", glyf),
        (*b"head", head()),
        (*b"hhea", hhea()),
        (*b"hmtx", vec![0u8; usize::from(GLYPHS) * 4]),
        (*b"loca", loca),
        (*b"maxp", maxp()),
    ]
}

/// The tables laid out under a directory in the order given, each on a four-byte boundary and
/// padded with zeros, the search fields derived; checksums not yet summed.
pub(super) fn assembled(tables: &[([u8; 4], Vec<u8>)]) -> Vec<u8> {
    let count = u16::try_from(tables.len()).expect("a fixture's table count fits");
    let power = 1u16 << count.ilog2();
    let mut font = Vec::new();
    font.extend(0x0001_0000u32.to_be_bytes());
    for field in [
        count,
        power * 16,
        u16::try_from(power.ilog2()).expect("small"),
        count * 16 - power * 16,
    ] {
        font.extend(be16(field));
    }
    let mut offset = 12 + tables.len() * 16;
    let mut bodies = Vec::new();
    for (tag, body) in tables {
        font.extend(tag);
        font.extend([0u8; 4]);
        font.extend(u32::try_from(offset).expect("small").to_be_bytes());
        font.extend(u32::try_from(body.len()).expect("small").to_be_bytes());
        let mut padded = body.clone();
        padded.resize(body.len().next_multiple_of(4), 0);
        offset += padded.len();
        bodies.extend(padded);
    }
    font.extend(bodies);
    font
}

/// A program of `tables`, with `change` made before the checksums are summed.
pub(super) fn program(tables: &[([u8; 4], Vec<u8>)], change: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let mut font = assembled(tables);
    change(&mut font);
    checksummed(font).expect("the fixture's directory is readable")
}

/// The conforming program with one table replaced before assembly.
fn with_table(tag: [u8; 4], body: &[u8]) -> Vec<u8> {
    let tables: Vec<_> = tables()
        .into_iter()
        .map(|(t, b)| if t == tag { (t, body.to_vec()) } else { (t, b) })
        .collect();
    program(&tables, |_| {})
}

pub(super) fn faults(font: &[u8]) -> Vec<Fault> {
    judge(font)
        .departures
        .into_iter()
        .map(|d| d.fault)
        .collect()
}

#[test]
fn a_program_written_to_both_texts_conforms() {
    let judged = judge(&program(&tables(), |_| {}));
    assert!(judged.conforms(), "{:?}", judged.departures);
    assert_eq!(judged.reach, Reach::Whole { glyphs: 3 });
}

/// Both texts: the table directory's records are sorted in ascending order of tag.
#[test]
fn records_out_of_tag_order_depart() {
    let mut unsorted = tables();
    unsorted.swap(0, 1);
    assert_eq!(faults(&program(&unsorted, |_| {})), [Fault::TagOrder]);
}

/// Both texts: a table's checksum is the unsigned sum of its 32-bit words; a directory that states
/// another departs, and so does `checkSumAdjustment`, which sums the directory too.
#[test]
fn a_wrong_checksum_departs() {
    let mut font = program(&tables(), |_| {});
    // `cmap` is the first record; its checksum is bytes 16 to 20.
    let byte = font
        .get(19)
        .copied()
        .expect("the directory holds the record");
    put(&mut font, 19, &[byte ^ 1]);
    let found = faults(&font);
    assert!(
        matches!(found.first(), Some(Fault::Checksum { .. })),
        "{found:?}"
    );
    assert!(
        found
            .iter()
            .any(|fault| matches!(fault, Fault::ChecksumAdjustment { .. }))
    );
}

/// Both texts derive `searchRange` from the table count: seven tables give 4 × 16.
#[test]
fn search_fields_other_than_derived_depart() {
    let font = program(&tables(), |font| put(font, 6, &be16(7 * 16)));
    assert!(matches!(
        faults(&font).as_slice(),
        [Fault::SearchFields { .. }]
    ));
}

/// Both texts: a table's padding up to the next four-byte boundary is zeros.
#[test]
fn padding_that_is_not_zero_departs() {
    // `cmap` is 44 bytes, `glyf` 48: `head` (54 bytes) is the first table padded, at 12 + 7 × 16
    // + 44 + 48 + 54.
    let font = program(&tables(), |font| {
        put(font, 12 + 7 * 16 + 44 + 48 + 54, &[1]);
    });
    assert_eq!(faults(&font), [Fault::PaddingNotZero]);
}

/// A collection's `ttcf` is no scaler type either text names for one font.
#[test]
fn a_scaler_type_neither_text_names_departs() {
    let font = program(&tables(), |font| put(font, 0, b"ttcf"));
    assert_eq!(faults(&font), [Fault::ScalerType(0x7474_6366)]);
}

/// The texts' `unitsPerEm` floors differ (16 and 64); 16 is admitted, 8 is not.
#[test]
fn units_per_em_is_judged_against_the_wider_range() {
    let mut low = head();
    put(&mut low, 18, &be16(16));
    assert!(judge(&with_table(*b"head", &low)).conforms());
    put(&mut low, 18, &be16(8));
    assert_eq!(faults(&with_table(*b"head", &low)), [Fault::UnitsPerEm(8)]);
}

/// The OpenType `maxp` page: a program with TrueType outlines uses version 1.0.
#[test]
fn a_half_maxp_under_truetype_outlines_departs() {
    let mut half = maxp();
    put(&mut half, 0, &0x0000_5000u32.to_be_bytes());
    assert_eq!(
        faults(&with_table(*b"maxp", &half)),
        [Fault::MaxpForOutlines(0x5000)]
    );
}

/// The `hmtx` page: the left side bearings number the glyphs less `numberOfHMetrics`, and the
/// Manual requires one long metric at least.
#[test]
fn no_long_metric_departs() {
    let mut none = hhea();
    put(&mut none, 34, &be16(0));
    assert_eq!(
        faults(&with_table(*b"hhea", &none)),
        [Fault::HorizontalMetricsCount {
            stated: 0,
            glyphs: 3
        }]
    );
}

/// The `loca` page: offsets ascend.
#[test]
fn a_descending_loca_departs() {
    let (_, mut loca) = outlines(&composite_of(0));
    put(&mut loca, 4, &be16(1));
    assert_eq!(
        faults(&with_table(*b"loca", &loca)),
        [Fault::LocaDescending(2)]
    );
}

/// The `glyf` page: flag bit 7 is reserved in both texts.
#[test]
fn a_reserved_flag_bit_departs() {
    let mut tables = tables();
    if let Some((_, glyf)) = tables.iter_mut().find(|(tag, _)| tag == b"glyf") {
        put(glyf, 16, &[0x81]);
    }
    assert_eq!(
        faults(&program(&tables, |_| {})),
        [Fault::Glyph {
            glyph: 0,
            what: GlyphFault::FlagReserved
        }]
    );
}

/// The `glyf` page: a glyph's fields lie inside the range `loca` gives it.
#[test]
fn a_glyph_whose_instructions_run_past_its_range_departs() {
    let mut tables = tables();
    if let Some((_, glyf)) = tables.iter_mut().find(|(tag, _)| tag == b"glyf") {
        put(glyf, 12, &be16(100));
    }
    assert_eq!(
        faults(&program(&tables, |_| {})),
        [Fault::Glyph {
            glyph: 0,
            what: GlyphFault::Cut
        }]
    );
}

/// Both `glyf` pages: a glyph without contours may end at its header, OpenType's asking no data
/// past it and the Manual's none at all (ADR 8077); data past the header is read whole, so
/// instructions it states and does not hold are cut short.
#[test]
fn a_glyph_without_contours_may_end_at_its_header() {
    let with_glyph_2 = |description: &[u8]| {
        let (glyf, loca) = outlines(description);
        let tables: Vec<_> = tables()
            .into_iter()
            .map(|(tag, body)| match &tag {
                b"glyf" => (tag, glyf.clone()),
                b"loca" => (tag, loca.clone()),
                _ => (tag, body),
            })
            .collect();
        program(&tables, |_| {})
    };
    let judged = judge(&with_glyph_2(&[0; 10]));
    assert!(judged.conforms(), "{:?}", judged.departures);
    let mut instructed = [0; 12];
    put(&mut instructed, 10, &be16(4));
    assert_eq!(
        faults(&with_glyph_2(&instructed)),
        [Fault::Glyph {
            glyph: 2,
            what: GlyphFault::Cut
        }]
    );
}

/// The OpenType `glyf` page: the composite graph is acyclic.
#[test]
fn a_composite_that_names_itself_departs() {
    let (glyf, loca) = outlines(&composite_of(2));
    let tables: Vec<_> = tables()
        .into_iter()
        .map(|(tag, body)| match &tag {
            b"glyf" => (tag, glyf.clone()),
            b"loca" => (tag, loca.clone()),
            b"head" => {
                let mut head = body;
                head[18..20].copy_from_slice(&be16(1000)); // unitsPerEm
                (tag, head)
            }
            _ => (tag, body),
        })
        .collect();
    assert_eq!(
        faults(&program(&tables, |_| {})),
        [Fault::Glyph {
            glyph: 2,
            what: GlyphFault::Cycle
        }]
    );
}

/// The `glyf` page: a component is a glyph of the font.
#[test]
fn a_component_past_the_glyph_count_departs() {
    let (glyf, loca) = outlines(&composite_of(9));
    let tables: Vec<_> = tables()
        .into_iter()
        .map(|(tag, body)| match &tag {
            b"glyf" => (tag, glyf.clone()),
            b"loca" => (tag, loca.clone()),
            _ => (tag, body),
        })
        .collect();
    assert_eq!(
        faults(&program(&tables, |_| {})),
        [Fault::Glyph {
            glyph: 2,
            what: GlyphFault::ComponentGlyph(9)
        }]
    );
}

/// The `cmap` page, format 4, in both texts: the last segment's end is 0xFFFF.
#[test]
fn a_format_4_without_the_last_segment_departs() {
    let mut cmap = cmap();
    // endCode[1] is at the subtable's byte 16, the table's 28.
    put(&mut cmap, 28, &be16(0xFFFE));
    put(&mut cmap, 34, &be16(0xFFFE));
    assert_eq!(
        faults(&with_table(*b"cmap", &cmap)),
        [Fault::Cmap {
            platform: 3,
            encoding: 1,
            what: CmapFault::LastSegment
        }]
    );
}

/// The `cmap` page, format 4: segments are sorted by increasing end code.
#[test]
fn format_4_segments_out_of_order_depart() {
    let mut cmap = cmap();
    put(&mut cmap, 26, &be16(0xFFFF));
    let found = faults(&with_table(*b"cmap", &cmap));
    assert!(
        found.contains(&Fault::Cmap {
            platform: 3,
            encoding: 1,
            what: CmapFault::Order(4)
        }),
        "{found:?}"
    );
}

/// The `cmap` page, format 4, in both texts: the segments are sorted by increasing end code, and a
/// code is mapped by the first segment whose end is at or past it, the missing glyph where that
/// segment starts after it. Neither text forbids format 4's segments to overlap (OpenType forbids it
/// for format 12's groups alone), so the search decides every code and the program conforms as
/// written: here 0x20 is the missing glyph although segment 1 holds it (`doc/adr/8301`).
#[test]
fn overlapping_format_4_segments_with_increasing_ends_conform() {
    let mut cmap = Vec::new();
    for field in [0_u16, 1, 3, 1] {
        cmap.extend(be16(field));
    }
    cmap.extend(12_u32.to_be_bytes());
    let fields: [u16; 20] = [
        4, 40, 0, // format, length, language
        6, 4, 1, 2, // segCountX2, searchRange, entrySelector, rangeShift
        0x60, 0x70, 0xFFFF, // endCode
        0,      // reservedPad
        0x50, 0x10, 0xFFFF, // startCode: segment 1 begins before segment 0 and holds it
        0, 0, 1, // idDelta
        0, 0, 0, // idRangeOffset
    ];
    for field in fields {
        cmap.extend(be16(field));
    }
    assert_eq!(faults(&with_table(*b"cmap", &cmap)), []);
}

/// Past the budget a program is named as not judged, and what was found before stands.
#[test]
fn a_program_past_its_budget_is_not_judged() {
    let judged = judge_within(&program(&tables(), |_| {}), 10);
    assert_eq!(judged.reach, Reach::PastBudget);
    assert!(!judged.conforms());
}

/// A program cut inside its table directory departs there, and nothing after it is read.
#[test]
fn a_cut_directory_departs() {
    let font = program(&tables(), |_| {});
    assert_eq!(
        faults(font.get(..40).expect("the program is longer")),
        [Fault::DirectoryCut]
    );
}

/// ISO/IEC 14496-22's composite glyph is made of other glyphs, so one naming itself describes
/// nothing. It draws nothing, and the font says so; a triangle in its place draws, and an empty
/// description draws nothing the program did not state.
#[test]
fn a_composite_that_names_itself_is_refused_by_name() {
    use crate::cmap::Code;
    use crate::loading::LoadedFont;
    // Glyph 1 is `glyph`, 0 and 2 are empty, and the `cmap` sends `A` to glyph 1.
    let holding = |glyph: Vec<u8>| {
        let end = u16::try_from(glyph.len() / 2).expect("a fixture's length fits");
        let tables: Vec<_> = tables()
            .into_iter()
            .map(|(tag, mut body)| {
                match &tag {
                    b"cmap" => put(&mut body, 36, &be16(1u16.wrapping_sub(0x41))),
                    b"glyf" => body.clone_from(&glyph),
                    b"loca" => body = [0, 0, end, end].into_iter().flat_map(be16).collect(),
                    _ => {}
                }
                (tag, body)
            })
            .collect();
        let (document, dict) = crate::fixture::symbolic_font_with_binary_program(
            "TrueType",
            &program(&tables, |_| {}),
        );
        LoadedFont::load(&document, &dict, "F1").expect("the program loads")
    };
    let code = Code::single_byte(b'A');
    let triangle = holding(triangle());
    assert!(triangle.outline(code).is_some());
    assert_eq!(triangle.outline_refusal(code), None);
    assert_eq!(holding(Vec::new()).outline_refusal(code), None);

    let unreadable = holding(composite_of(1));
    assert!(unreadable.outline(code).is_none());
    let refusal = unreadable.outline_refusal(code).expect("it says why");
    assert!(
        refusal
            .reason
            .contains("glyph 1 is a composite glyph whose components include itself"),
        "{}",
        refusal.reason
    );
}
