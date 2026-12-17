//! The text's search over a hand-made format 4 subtable whose overlapping segments give two
//! answers, and its restatement (ADR 8158).

#![allow(
    clippy::arithmetic_side_effects,
    reason = "a fixture's sizes are a few dozen bytes, written here"
)]

use skrifa::raw::tables::cmap::Cmap4;
use skrifa::raw::{FontData, FontRead};

use super::{Searched, first_code_searched_otherwise, repaired_cmap_search, searched_subtable};
use super::{text_search, with_subtable};
use crate::sfnt::be16;
use crate::sfnt_conformance::derived_search;

/// A format 4 subtable of `segments`, each its `endCode`, `startCode`, `idDelta` and
/// `idRangeOffset`, followed by `glyphs` as its `glyphIdArray`; the search fields derived.
pub(crate) fn format_4(segments: &[(u16, u16, u16, u16)], glyphs: &[u16]) -> Vec<u8> {
    let count = u16::try_from(segments.len()).expect("a fixture's segments are few");
    let length = 16 + 8 * segments.len() + 2 * glyphs.len();
    let mut fields = vec![4, u16::try_from(length).expect("small"), 0, count * 2];
    fields.extend(
        derived_search(u32::from(count), 2).map(|field| u16::try_from(field).expect("small")),
    );
    fields.extend(segments.iter().map(|segment| segment.0));
    fields.push(0);
    fields.extend(segments.iter().map(|segment| segment.1));
    fields.extend(segments.iter().map(|segment| segment.2));
    fields.extend(segments.iter().map(|segment| segment.3));
    fields.extend(glyphs);
    fields
        .iter()
        .flat_map(|field| field.to_be_bytes())
        .collect()
}

/// `issue3025`'s shape: 0x8D–0x8F by `idDelta` to glyphs 107 to 109; 0x8F–0x90 through
/// `glyphIdArray` to 224 and 110; 0x90–0x90 by `idDelta` to 225, sharing the `endCode` before it;
/// and the 0xFFFF segment.
pub(crate) fn overlapping() -> Vec<u8> {
    format_4(
        &[
            (0x8F, 0x8D, 107u16.wrapping_sub(0x8D), 0),
            // The `idRangeOffset` word is the second of four, and `glyphIdArray` starts six
            // bytes after it.
            (0x90, 0x8F, 0, 6),
            (0x90, 0x90, 225u16.wrapping_sub(0x90), 0),
            (0xFFFF, 0xFFFF, 1, 0),
        ],
        &[224, 110],
    )
}

/// The glyph `read-fonts` maps `code` to in `subtable`, the missing glyph where it maps none.
fn read_fonts(subtable: &[u8], code: u16) -> u32 {
    Cmap4::read(FontData::new(subtable))
        .expect("the fixture reads")
        .map_codepoint(code)
        .map_or(0, skrifa::GlyphId::to_u32)
}

/// OpenType's `cmap` page: "You search for the first endCode that is greater than or equal to
/// the character code you want to map." The first `endCode` reaching 0x8F is segment 0's, and
/// the first reaching 0x90 is segment 1's; `read-fonts`' binary search lands on segment 1 for 0x8F
/// and on segment 2 for 0x90.
#[test]
fn overlapping_segments_give_two_answers() {
    let subtable = overlapping();
    assert_eq!(text_search(&subtable, 0x8F), 109);
    assert_eq!(text_search(&subtable, 0x90), 110);
    assert_eq!(
        text_search(&subtable, 0x8C),
        0,
        "no segment starts at or before it"
    );
    assert_eq!(read_fonts(&subtable, 0x8F), 224);
    assert_eq!(read_fonts(&subtable, 0x90), 225);
}

/// Each segment cut to the codes the search reaches it for: segment 1 to 0x90 alone, its
/// `idRangeOffset` counted again to the same `glyphIdArray` word, and segment 2 left out.
#[test]
fn the_restatement_reads_the_texts_answer_through_read_fonts() {
    let subtable = overlapping();
    let expected = format_4(
        &[
            (0x8F, 0x8D, 107u16.wrapping_sub(0x8D), 0),
            // Three words now: from the second, `glyphIdArray`'s second word is six bytes on.
            (0x90, 0x90, 0, 6),
            (0xFFFF, 0xFFFF, 1, 0),
        ],
        &[224, 110],
    );
    assert_eq!(
        searched_subtable(&subtable, 0),
        Searched::Restated(expected.clone())
    );
    assert_eq!(read_fonts(&expected, 0x90), 110);
    assert_eq!(read_fonts(&expected, 0x8F), 109);
    assert_eq!(first_code_searched_otherwise(&subtable, 0, &expected), None);
    // The source itself, read through `read-fonts`, answers 0x8F otherwise first.
    assert_eq!(
        first_code_searched_otherwise(&subtable, 0, &subtable),
        Some(0x8F)
    );
}

/// A subtable whose segments neither overlap nor share an `endCode` is read as it stands.
#[test]
fn segments_in_order_are_stated() {
    let subtable = format_4(
        &[
            (0x41, 0x41, 0u16.wrapping_sub(0x41), 0),
            (0xFFFF, 0xFFFF, 1, 0),
        ],
        &[],
    );
    assert_eq!(searched_subtable(&subtable, 0), Searched::Stated);
}

/// `endCode`s that decrease are the order repair's question (ADR 5109), not this module's.
#[test]
fn decreasing_ends_are_declined() {
    let subtable = format_4(
        &[
            (0x50, 0x41, 0, 0),
            (0x30, 0x20, 0, 0),
            (0xFFFF, 0xFFFF, 1, 0),
        ],
        &[],
    );
    assert_eq!(searched_subtable(&subtable, 0), Searched::Declined);
}

/// An `idRangeOffset` that would reach a word inside the arrays is not counted again.
#[test]
fn a_range_offset_into_the_arrays_is_declined() {
    let subtable = format_4(
        &[
            (0x8F, 0x8D, 0, 0),
            (0x90, 0x8F, 0, 2),
            (0xFFFF, 0xFFFF, 1, 0),
        ],
        &[],
    );
    assert_eq!(searched_subtable(&subtable, 0), Searched::Declined);
}

/// A `cmap` whose overlapping subtable comes first: the subtable after it moves up by the eight
/// bytes the left-out segment held, and its record's offset with it.
#[test]
fn a_subtable_after_a_restated_one_moves_with_its_record() {
    let first = overlapping();
    let second = format_4(&[(0x41, 0x41, 1, 0), (0xFFFF, 0xFFFF, 1, 0)], &[]);
    let mut cmap = vec![0, 0, 0, 2];
    cmap.extend([0, 1, 0, 0]);
    cmap.extend(20u32.to_be_bytes());
    cmap.extend([0, 3, 0, 1]);
    cmap.extend(
        u32::try_from(20 + first.len())
            .expect("small")
            .to_be_bytes(),
    );
    cmap.extend(&first);
    cmap.extend(&second);
    let written = repaired_cmap_search(&cmap).expect("the first subtable is restated");
    let moved = 20 + first.len() - 8;
    assert_eq!(
        written.get(16..20),
        Some(&u32::try_from(moved).expect("small").to_be_bytes()[..])
    );
    assert_eq!(written.get(moved..), Some(&second[..]));
    assert_eq!(
        be16(&written, 20 + 2),
        Some(u16::try_from(first.len() - 8).expect("small"))
    );
    // A record naming a place inside a subtable is no layout this can move.
    let mut inside = cmap.clone();
    inside.splice(16..20, 24u32.to_be_bytes());
    assert_eq!(with_subtable(&inside, 20, &first), None);
}
