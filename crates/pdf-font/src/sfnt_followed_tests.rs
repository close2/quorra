//! One program per departure kind the directory's restatement takes, each restated to the program
//! [`super::tests::program`] builds to both texts, and one per kind it refuses, with the refusal
//! that names it; then the two values inside a table restated with the directory, composite flag
//! bit 4 (ADR 7621), `cmap`'s record order (ADR 7622), `hmtx`'s missing bearings and
//! `numberOfHMetrics` (ADR 7677), format 4's search fields (ADR 7678), format 4's length past
//! the table (ADR 7886), format 4's last segment reaching outside the subtable (ADR 8045), a
//! point flag's bit 7 (ADR 8157) and format 4's segments sharing an `endCode` (ADR 8158).

#![allow(
    clippy::arithmetic_side_effects,
    reason = "a fixture's sizes are a few hundred bytes, written here"
)]

use super::followed::with_format_followed_within;
use super::tests::{
    assembled, be16, cmap, composite_of, faults, head, outlines, program, put, tables,
};
use super::{CmapFault, Fault, GlyphFault, NotFollowed, judge, with_format_followed};
use crate::sfnt::checksummed;

/// The program [`tables`] builds to both texts, which every restatement below has to come back to.
fn conforming() -> Vec<u8> {
    program(&tables(), |_| {})
}

/// The restatement of `font`, which departs from the directory only, judged again.
fn restated(font: &[u8]) -> Vec<u8> {
    let restated = with_format_followed(font)
        .expect("a directory's departures are restated")
        .expect("the program departs");
    assert!(judge(&restated).conforms(), "{:?}", faults(&restated));
    restated
}

#[test]
fn a_program_written_to_both_texts_is_left_as_it_is() {
    assert_eq!(with_format_followed(&conforming()), Ok(None));
}

/// The commonest departure a corpus shows (ADR 7429): every checksum and `checkSumAdjustment` left
/// at 0. Both are sums each text defines, and the restatement states them.
#[test]
fn checksums_left_at_zero_are_summed() {
    let unsummed = assembled(&tables());
    assert!(
        faults(&unsummed).iter().all(|fault| matches!(
            fault,
            Fault::Checksum { .. } | Fault::ChecksumAdjustment { .. }
        )),
        "{:?}",
        faults(&unsummed)
    );
    assert_eq!(restated(&unsummed), conforming());
}

/// Both texts start a table on a four-byte boundary: a producer that packs them end to end has
/// `hhea` follow `head`'s 54 bytes two bytes off one.
#[test]
fn a_table_off_its_boundary_is_laid_out_on_one() {
    let tables = tables();
    let count = tables.len();
    let mut font = assembled(&tables);
    font.truncate(12 + count * 16);
    let mut offset = font.len();
    for (index, (_, body)) in tables.iter().enumerate() {
        put(
            &mut font,
            12 + index * 16 + 8,
            &u32::try_from(offset).expect("small").to_be_bytes(),
        );
        offset += body.len();
    }
    for (_, body) in &tables {
        font.extend(body);
    }
    let packed = checksummed(font).expect("the fixture's directory is readable");
    assert!(faults(&packed).contains(&Fault::TableUnaligned));
    assert_eq!(restated(&packed), conforming());
}

/// Both texts sort the records in ascending order of tag.
#[test]
fn records_out_of_tag_order_are_sorted() {
    let mut unsorted = tables();
    unsorted.swap(0, 1);
    assert_eq!(restated(&program(&unsorted, |_| {})), conforming());
}

/// Both texts derive `searchRange` from the table count.
#[test]
fn search_fields_other_than_derived_are_derived() {
    let stated = program(&tables(), |font| put(font, 6, &be16(7 * 16)));
    assert_eq!(restated(&stated), conforming());
}

/// Both texts pad a table to the next boundary with zeros.
#[test]
fn padding_that_is_not_zero_is_written_as_zeros() {
    let padded = program(&tables(), |font| {
        put(font, 12 + 7 * 16 + 44 + 48 + 54, &[1]);
    });
    assert_eq!(restated(&padded), conforming());
}

/// A glyph description is the producer's: a flag whose repeat count runs past the glyph's last
/// point is refused by name, whatever directory departures come with it.
#[test]
fn a_departure_inside_a_table_is_refused_by_name() {
    let mut tables = tables();
    if let Some((_, glyf)) = tables.iter_mut().find(|(tag, _)| tag == b"glyf") {
        put(glyf, 14, &[0x09, 0x05]);
    }
    let refused = with_format_followed(&assembled(&tables));
    assert!(
        matches!(
            &refused,
            Err(NotFollowed::Departs(departure)) if departure.fault == Fault::Glyph {
                glyph: 0,
                what: GlyphFault::RepeatPastPoints,
            }
        ),
        "{refused:?}"
    );
}

/// Both `glyf` pages reserve a point flag's bit 7 and set it to zero (ADR 8157): the triangle's
/// last point, on the curve, with the bit set, draws as the program built to both texts draws it,
/// and is written with the bit cleared, which is that program.
#[test]
fn a_point_flags_reserved_bit_7_is_cleared() {
    let mut tables = tables();
    if let Some((_, glyf)) = tables.iter_mut().find(|(tag, _)| tag == b"glyf") {
        put(glyf, 16, &[0x81]);
    }
    let set = program(&tables, |_| {});
    assert_eq!(
        faults(&set),
        [Fault::Glyph {
            glyph: 0,
            what: GlyphFault::FlagReserved,
        }]
    );
    assert_eq!(
        crate::as_read::sfnt_draws_alike(&set, &conforming()),
        Ok(()),
        "the reader drops the bit, so every glyph draws as the conforming program's"
    );
    assert_eq!(restated(&set), conforming());
}

/// A tag stated twice: which of the two tables a reader takes is the reader's, so neither is
/// chosen.
#[test]
fn a_table_named_twice_is_refused() {
    let mut twice = tables();
    let hmtx = twice
        .iter()
        .position(|(tag, _)| tag == b"hmtx")
        .expect("the fixture has hmtx");
    let copy = twice.get(hmtx).cloned().expect("found above");
    twice.insert(hmtx, copy);
    assert_eq!(
        with_format_followed(&program(&twice, |_| {})),
        Err(NotFollowed::TableTwice(*b"hmtx"))
    );
}

/// A table whose record runs past the program: the bytes it names are not there to copy.
#[test]
fn a_table_past_the_end_is_refused_by_name() {
    let mut cut = conforming();
    let length = cut.len();
    cut.truncate(length - 8);
    let refused = with_format_followed(&cut);
    assert!(
        matches!(&refused, Err(NotFollowed::Departs(departure)) if departure.fault == Fault::TableOutside),
        "{refused:?}"
    );
}

/// An `OpenType` program of `glyphs` glyphs whose `CFF ` table is `cff`, every other table to both
/// texts.
fn open_type_with(cff: Vec<u8>, glyphs: u16) -> Vec<u8> {
    let mut maxp = vec![0u8; 6];
    put(&mut maxp, 0, &0x0000_5000u32.to_be_bytes());
    put(&mut maxp, 4, &be16(glyphs));
    let mut hhea = vec![0u8; 36];
    put(&mut hhea, 0, &0x0001_0000u32.to_be_bytes());
    put(&mut hhea, 34, &be16(glyphs));
    let tables = vec![
        (*b"CFF ", cff),
        (*b"head", head()),
        (*b"hhea", hhea),
        (*b"hmtx", vec![0u8; usize::from(glyphs) * 4]),
        (*b"maxp", maxp),
    ];
    let mut font = assembled(&tables);
    put(&mut font, 0, b"OTTO");
    checksummed(font).expect("a directory to sum")
}

/// An `OpenType` program's `CFF ` table is judged as a bare CFF program, and a table that is no
/// CFF program at all is refused under the note, its directory restated or not.
#[test]
fn a_cff_table_departing_from_its_note_is_refused() {
    let font = open_type_with(vec![1, 0, 4, 4, 0, 0, 0, 0], 3);
    let refused = with_format_followed(&font);
    assert!(
        matches!(refused, Err(NotFollowed::CompactLayout(_))),
        "{refused:?} {:?}",
        faults(&font)
    );
}

/// A `CFF ` table whose charstrings depart only as a bare program's are restated (ADR 7758) is
/// restated the same way inside the sfnt: the table written back, every other table's bytes kept,
/// the directory and its checksums laid out again, and the program judged conforming whole.
#[test]
fn a_cff_table_a_bare_restatement_answers_is_restated_inside_the_program() {
    use crate::cff::conformance::charstrings;
    use crate::cff::width_tests::name_keyed_with;
    // `.notdef` a charstring of no bytes, and `100 100 rmoveto 50 hlineto hlineto endchar`, whose
    // second `hlineto` states no segment (Technical Note #5177 sections 3.1, 4.1 and 4.2).
    let cff = name_keyed_with(&[&[], &[239, 239, 21, 189, 6, 6, 14]], &[]);
    assert!(
        !charstrings::judge(&cff).departures.is_empty(),
        "the table departs"
    );
    let font = open_type_with(cff, 2);
    assert!(judge(&font).conforms(), "{:?}", faults(&font));
    let restated = with_format_followed(&font)
        .expect("restated")
        .expect("the table departs");
    assert!(judge(&restated).conforms(), "{:?}", faults(&restated));
    let table_after = table(&restated, *b"CFF ");
    assert!(crate::cff::conformance::judge(&table_after).conforms());
    assert!(charstrings::judge(&table_after).conforms());
    // The table is the bare restatement's, byte for byte.
    assert_eq!(
        Ok(Some(table_after)),
        crate::cff::with_charstrings_followed(&table(&font, *b"CFF "))
    );
    for tag in [*b"hhea", *b"hmtx", *b"maxp"] {
        assert_eq!(table(&restated, tag), table(&font, tag));
    }
}

/// A `CFF ` table whose charstrings depart otherwise is refused by the departure, inside the sfnt
/// as in a bare program.
#[test]
fn a_cff_table_no_restatement_answers_is_refused_by_its_charstrings() {
    use crate::cff::width_tests::name_keyed_with;
    // `rmoveto` with no argument: a moveto begins a contour, and is not removed (ADR 7726).
    let cff = name_keyed_with(&[&[14], &[21, 189, 6, 14]], &[]);
    let refused = with_format_followed(&open_type_with(cff, 2));
    assert!(
        matches!(refused, Err(NotFollowed::CompactCharstrings(_))),
        "{refused:?}"
    );
}

/// `tables` with `glyf` and `loca` holding `composite` as the third glyph.
fn with_composite(composite: &[u8]) -> Vec<([u8; 4], Vec<u8>)> {
    let (glyf, loca) = outlines(composite);
    tables()
        .into_iter()
        .map(|(tag, body)| match &tag {
            b"glyf" => (tag, glyf.clone()),
            b"loca" => (tag, loca.clone()),
            _ => (tag, body),
        })
        .collect()
}

/// The table `tag` of `font`, as its record gives it.
fn table(font: &[u8], tag: [u8; 4]) -> Vec<u8> {
    super::followed::tables_of(font)
        .and_then(|tables| tables.get(&tag).map(|bytes| bytes.to_vec()))
        .expect("the table is in the program")
}

/// The composite fixture with bit 4 set in its one flag word.
fn composite_with_bit_4() -> Vec<u8> {
    let mut composite = composite_of(0);
    put(&mut composite, 10, &be16(0x0013));
    composite
}

/// The Manual's `glyf` page calls component flag bit 4 obsolete and OpenType's reserves it, both
/// saying to set it to zero: the bit is cleared and the program is the one written to both texts.
#[test]
fn a_component_flag_with_bit_4_set_is_cleared() {
    let set = program(&with_composite(&composite_with_bit_4()), |_| {});
    assert_eq!(
        faults(&set),
        [Fault::Glyph {
            glyph: 2,
            what: GlyphFault::ComponentFlagReserved,
        }]
    );
    assert_eq!(restated(&set), conforming());
}

/// The outline is the producer's: `glyf` is the same byte for byte but for the one flag word's
/// bit, and every other table is the same.
#[test]
fn clearing_bit_4_keeps_every_other_bit_of_the_outline() {
    let set = program(&with_composite(&composite_with_bit_4()), |_| {});
    let cleared = restated(&set);
    let (before, after) = (table(&set, *b"glyf"), table(&cleared, *b"glyf"));
    assert_eq!(before.len(), after.len());
    let differing: Vec<(usize, u8, u8)> = before
        .iter()
        .zip(&after)
        .enumerate()
        .filter(|(_, (was, is))| was != is)
        .map(|(at, (&was, &is))| (at, was, is))
        .collect();
    // The composite starts at byte 30 of `glyf` (the triangle's 30 bytes), its flag word at 10 of
    // its own, so the word's low byte is `glyf`'s byte 41.
    assert_eq!(differing, [(41, 0x13, 0x03)]);
    for tag in [*b"cmap", *b"hhea", *b"hmtx", *b"loca", *b"maxp"] {
        assert_eq!(table(&set, tag), table(&cleared, tag));
    }
}

/// Bit 4 cleared does not hide a departure the same glyph has besides: a component past the glyph
/// count is still refused by name, found when the restatement is judged again.
#[test]
fn bit_4_cleared_leaves_the_glyphs_other_departures_refused() {
    let mut composite = composite_of(9);
    put(&mut composite, 10, &be16(0x0013));
    let refused = with_format_followed(&program(&with_composite(&composite), |_| {}));
    assert!(
        matches!(
            &refused,
            Err(NotFollowed::Departs(departure)) if departure.fault == Fault::Glyph {
                glyph: 2,
                what: GlyphFault::ComponentGlyph(9),
            }
        ),
        "{refused:?}"
    );
}

/// A format 4 subtable mapping `A` to `glyph`, the fixture's `cmap` subtable with its `idDelta`
/// moved.
fn subtable_mapping_a_to(glyph: u16) -> Vec<u8> {
    let mut subtable = cmap().get(12..).expect("the fixture's subtable").to_vec();
    // `idDelta[0]`, at the subtable's byte 24, for the segment holding only `A`.
    put(&mut subtable, 24, &be16(glyph.wrapping_sub(0x41)));
    subtable
}

/// A `cmap` of `records`, each a platform, an encoding and the index into `subtables` of the one
/// it names, the subtables laid out after the records in the order given.
fn cmap_of(records: &[(u16, u16, usize)], subtables: &[Vec<u8>]) -> Vec<u8> {
    let mut cmap = Vec::new();
    cmap.extend(be16(0));
    cmap.extend(be16(u16::try_from(records.len()).expect("small")));
    let mut at = 4 + records.len() * 8;
    let mut offsets = Vec::new();
    for subtable in subtables {
        offsets.push(at);
        at += subtable.len();
    }
    for &(platform, encoding, index) in records {
        cmap.extend(be16(platform));
        cmap.extend(be16(encoding));
        let offset = *offsets
            .get(index)
            .expect("a fixture's record names a subtable");
        cmap.extend(u32::try_from(offset).expect("small").to_be_bytes());
    }
    for subtable in subtables {
        cmap.extend(subtable);
    }
    cmap
}

/// The conforming tables with `cmap` replaced.
fn with_cmap(cmap: &[u8]) -> Vec<([u8; 4], Vec<u8>)> {
    tables()
        .into_iter()
        .map(|(tag, body)| {
            if &tag == b"cmap" {
                (tag, cmap.to_vec())
            } else {
                (tag, body)
            }
        })
        .collect()
}

/// Both `cmap` pages sort the records by platform and then encoding: two out of order are sorted,
/// each keeping its offset, and the subtables keep their bytes and their places.
#[test]
fn two_records_out_of_order_are_sorted() {
    let subtables = [subtable_mapping_a_to(0), subtable_mapping_a_to(0)];
    let unsorted = program(
        &with_cmap(&cmap_of(&[(3, 1, 0), (0, 3, 1)], &subtables)),
        |_| {},
    );
    assert_eq!(faults(&unsorted), [Fault::CmapOrder]);
    let sorted = restated(&unsorted);
    // The records moved, each with its offset; nothing after them did.
    assert_eq!(
        table(&sorted, *b"cmap"),
        cmap_of(&[(0, 3, 1), (3, 1, 0)], &subtables)
    );
}

/// A subtable two records share is left where it is, under both records, sorted.
#[test]
fn a_subtable_two_records_share_stays_shared() {
    let subtables = [subtable_mapping_a_to(0)];
    let unsorted = program(
        &with_cmap(&cmap_of(&[(3, 1, 0), (0, 3, 0)], &subtables)),
        |_| {},
    );
    assert_eq!(faults(&unsorted), [Fault::CmapOrder]);
    assert_eq!(
        table(&restated(&unsorted), *b"cmap"),
        cmap_of(&[(0, 3, 0), (3, 1, 0)], &subtables)
    );
}

/// Two records naming the same platform and encoding keep the order the producer gave them, so a
/// reader that takes the first of a pair takes the one it took before.
#[test]
fn records_naming_the_same_pair_keep_their_order() {
    let subtables = [
        subtable_mapping_a_to(0),
        subtable_mapping_a_to(0),
        subtable_mapping_a_to(0),
    ];
    let unsorted = program(
        &with_cmap(&cmap_of(&[(3, 1, 2), (0, 3, 0), (3, 1, 1)], &subtables)),
        |_| {},
    );
    assert_eq!(faults(&unsorted), [Fault::CmapOrder]);
    assert_eq!(
        table(&restated(&unsorted), *b"cmap"),
        cmap_of(&[(0, 3, 0), (3, 1, 2), (3, 1, 1)], &subtables)
    );
}

/// Where the subtables map a code to different glyphs, the code table's last tier, which asks them
/// in the records' order, would draw another glyph once they are sorted: refused, naming the code.
#[test]
fn a_sort_that_changes_a_glyph_asked_in_turn_is_refused() {
    let subtables = [subtable_mapping_a_to(0), subtable_mapping_a_to(2)];
    let unsorted = program(
        &with_cmap(&cmap_of(&[(3, 1, 0), (0, 3, 1)], &subtables)),
        |_| {},
    );
    assert_eq!(faults(&unsorted), [Fault::CmapOrder]);
    assert_eq!(
        with_format_followed(&unsorted),
        Err(NotFollowed::CmapOrderDraws(0x41))
    );
}

/// The conforming tables with each of `changed` replaced.
fn with_tables(changed: &[([u8; 4], Vec<u8>)]) -> Vec<([u8; 4], Vec<u8>)> {
    tables()
        .into_iter()
        .map(|(tag, body)| {
            changed
                .iter()
                .find(|(new, _)| *new == tag)
                .map_or((tag, body), |(_, new)| (tag, new.clone()))
        })
        .collect()
}

/// `hhea` stating `pairs` long metrics.
fn hhea_of(pairs: u16) -> Vec<u8> {
    let mut hhea = super::tests::hhea();
    put(&mut hhea, 34, &be16(pairs));
    hhea
}

/// The fixture's triangle as glyph 0 and glyphs 1 and 2 with no outline: `loca` gives both an
/// empty range at the end of `glyf`.
fn outline_then_two_empty() -> Vec<([u8; 4], Vec<u8>)> {
    let (glyf, loca) = outlines(&[]);
    let end = be16(u16::try_from(glyf.len() / 2).expect("small"));
    let mut loca = loca;
    put(&mut loca, 6, &end);
    vec![(*b"glyf", glyf), (*b"loca", loca)]
}

/// OpenType's `hmtx` page has a glyph with no contours take a bearing of zero: a table that ends
/// after its one pair, where glyphs 1 and 2 have no outline, is given their zeros and keeps every
/// byte it had.
#[test]
fn a_bearing_hmtx_omits_for_a_glyph_with_no_outline_is_written_as_zero() {
    let mut short = outline_then_two_empty();
    short.extend([
        (*b"hhea", hhea_of(1)),
        (*b"hmtx", vec![0x01, 0xF4, 0x00, 0x05]),
    ]);
    let short = program(&with_tables(&short), |_| {});
    assert!(faults(&short).iter().any(|fault| matches!(
        fault,
        Fault::TableShort {
            length: 4,
            needs: 8
        }
    )));
    let mut whole = outline_then_two_empty();
    whole.extend([
        (*b"hhea", hhea_of(1)),
        (*b"hmtx", vec![0x01, 0xF4, 0x00, 0x05, 0, 0, 0, 0]),
    ]);
    assert_eq!(restated(&short), program(&with_tables(&whole), |_| {}));
}

/// A glyph with an outline is placed by its bearing in a reader that draws by `xMin` less it, so
/// a bearing `hmtx` omits for glyph 2, the composite, is refused by that glyph.
#[test]
fn a_bearing_omitted_for_a_glyph_with_an_outline_is_refused() {
    let short = program(
        &with_tables(&[(*b"hhea", hhea_of(2)), (*b"hmtx", vec![0; 8])]),
        |_| {},
    );
    assert_eq!(
        with_format_followed(&short),
        Err(NotFollowed::BearingUnstated(2))
    );
}

/// A table that ends before an advance is not given one (ADR 3621): the judge's departure stays.
#[test]
fn an_advance_hmtx_omits_is_refused_by_the_judges_departure() {
    let short = program(&with_tables(&[(*b"hmtx", vec![0; 8])]), |_| {});
    assert!(matches!(
        with_format_followed(&short),
        Err(NotFollowed::Departs(departure)) if departure.table == Some(*b"hmtx")
    ));
}

/// A `numberOfHMetrics` above the glyph count is lowered to it: every glyph keeps its own pair,
/// and the pairs past the count stay in `hmtx`, which keeps every byte.
#[test]
fn a_count_above_the_glyph_count_is_lowered_to_it() {
    let pairs: Vec<u8> = (0u8..20).collect();
    let above = program(
        &with_tables(&[(*b"hhea", hhea_of(5)), (*b"hmtx", pairs.clone())]),
        |_| {},
    );
    assert!(faults(&above).contains(&Fault::HorizontalMetricsCount {
        stated: 5,
        glyphs: 3
    }));
    let lowered = program(
        &with_tables(&[(*b"hhea", hhea_of(3)), (*b"hmtx", pairs)]),
        |_| {},
    );
    assert_eq!(restated(&above), lowered);
}

/// Both `cmap` pages derive format 4's `searchRange`, `entrySelector` and `rangeShift` from
/// `segCountX2`: fields stated otherwise are written as derived, every other byte kept.
#[test]
fn format_4_search_fields_other_than_derived_are_derived() {
    let mut stated = cmap();
    // The subtable starts at byte 12; its search fields at 8, 10 and 12 into it.
    put(&mut stated, 20, &[0, 8, 0, 3, 0, 0]);
    let stated = program(&with_cmap(&stated), |_| {});
    assert!(faults(&stated).iter().any(|fault| matches!(
        fault,
        Fault::Cmap {
            what: CmapFault::SearchFields,
            ..
        }
    )));
    assert_eq!(restated(&stated), conforming());
}

/// Both `cmap` pages give format 4's `reservedPad`, between `endCode` and `startCode`, the value
/// zero, and no reader takes a segment from it: `F001u_3_7j.pdf`'s (3, 1) subtable states another,
/// which is written as zero, every other byte kept.
#[test]
fn a_format_4_reserved_pad_other_than_zero_is_written_as_zero() {
    let mut stated = cmap();
    // The subtable starts at byte 12; `reservedPad` follows the 14 bytes of its fields and the
    // two `endCode` entries.
    put(&mut stated, 30, &[0x12, 0x34]);
    let stated = program(&with_cmap(&stated), |_| {});
    assert!(faults(&stated).iter().any(|fault| matches!(
        fault,
        Fault::Cmap {
            what: CmapFault::ReservedPad,
            ..
        }
    )));
    assert_eq!(restated(&stated), conforming());
}

/// The fixture's `cmap` with its format 4 subtable's last `idRangeOffset`, at byte 42, written as
/// `offset`, and the last `idDelta`, at byte 38, as `delta`: the subtable starts at byte 12, and
/// its four arrays of two entries follow its 14 bytes of fields, `reservedPad` after the first.
fn cmap_with_last_segment(delta: u16, offset: u16) -> Vec<u8> {
    let mut stated = cmap();
    put(&mut stated, 38, &be16(delta));
    put(&mut stated, 42, &be16(offset));
    stated
}

/// Whether `departure` is a format 4 `idRangeOffset` landing outside its subtable.
fn reaches_outside(departure: &super::Departure) -> bool {
    matches!(
        departure.fault,
        Fault::Cmap {
            what: CmapFault::RangeOffset(4),
            ..
        }
    )
}

/// The last segment, 0xFFFF to 0xFFFF with `idDelta` 1, whose `idRangeOffset` lands outside the
/// subtable — 0xFFFF, as five corpus programs state it, or just past the subtable's end, as
/// `ThuluthFeatures`' (1, 4) subtable does — is written with `idRangeOffset` 0: both `cmap` pages
/// give that segment as the one mapping 0xFFFF to glyph 0, which its `idDelta` of 1 then states
/// (ADR 8045). Every other byte is the fixture's.
#[test]
fn a_last_segments_range_offset_outside_the_subtable_is_written_as_zero() {
    for offset in [0xFFFF, 2] {
        let stated = program(&with_cmap(&cmap_with_last_segment(1, offset)), |_| {});
        assert!(
            judge(&stated).departures.iter().any(reaches_outside),
            "{offset}"
        );
        assert_eq!(restated(&stated), conforming(), "{offset}");
    }
}

/// The last segment with an `idDelta` other than 1 keeps its `idRangeOffset` refused by name:
/// written as 0, the offset would send 0xFFFF to a glyph other than the missing one, which the
/// texts do not give this segment and the producer did not state.
#[test]
fn a_last_segment_with_another_delta_keeps_its_range_offset_refused() {
    let stated = program(&with_cmap(&cmap_with_last_segment(2, 0xFFFF)), |_| {});
    assert!(matches!(
        with_format_followed(&stated),
        Err(NotFollowed::Departs(departure)) if reaches_outside(&departure)
    ));
}

/// A segment other than the last whose `idRangeOffset` lands outside the subtable is refused by
/// name: its codes are characters, and which glyph each meant is not in the subtable.
#[test]
fn a_range_offset_outside_the_subtable_in_another_segment_is_refused() {
    let mut stated = cmap();
    // The first segment's `idRangeOffset`, at byte 40.
    put(&mut stated, 40, &be16(0xFFFF));
    let stated = program(&with_cmap(&stated), |_| {});
    assert!(matches!(
        with_format_followed(&stated),
        Err(NotFollowed::Departs(departure)) if reaches_outside(&departure)
    ));
}

/// A `numberOfHMetrics` above the glyph count over a table holding fewer pairs than it states is
/// not lowered: a reader that reads the pairs whole reads none there, and lowering the count would
/// give every glyph an advance that reader never read. The judge's departure stays.
#[test]
fn a_count_above_the_pairs_hmtx_holds_is_not_lowered() {
    let above = program(
        &with_tables(&[(*b"hhea", hhea_of(5)), (*b"hmtx", vec![0; 12])]),
        |_| {},
    );
    assert!(matches!(
        with_format_followed(&above),
        Err(NotFollowed::Departs(departure))
            if departure.fault == Fault::HorizontalMetricsCount { stated: 5, glyphs: 3 }
    ));
}

/// The fixture's `cmap` with its one format 4 subtable, at byte 12, stating a `length` `beyond`
/// bytes past what the table holds from its offset.
fn cmap_with_length_past_its_end(beyond: usize) -> Vec<u8> {
    let mut stated = cmap();
    let held = stated.len() - 12;
    put(
        &mut stated,
        14,
        &be16(u16::try_from(held + beyond).expect("small")),
    );
    stated
}

/// Whether the judge finds a format 4 subtable cut short in `font`.
fn cut_short(font: &[u8]) -> bool {
    faults(font).iter().any(|fault| {
        matches!(
            fault,
            Fault::Cmap {
                what: CmapFault::Cut(4),
                ..
            }
        )
    })
}

/// Both `cmap` pages count a subtable's offset from the table's start and give `length` as the
/// subtable's length in bytes, so the bytes past the table's end are not the subtable's: the last
/// subtable's `length` running six bytes past `cmap`, every array of its segments inside the table,
/// is written as the bytes the table holds, every other byte kept.
#[test]
fn a_last_format_4_length_past_the_table_is_cut_to_its_end() {
    let stated = program(&with_cmap(&cmap_with_length_past_its_end(6)), |_| {});
    assert!(cut_short(&stated));
    assert_eq!(restated(&stated), conforming());
}

/// A subtable with another after it in the table is not cut: the table's end is not its end, and
/// the bytes between are the next subtable's. The judge's departure stays.
#[test]
fn a_format_4_length_past_the_table_with_a_subtable_after_it_is_refused() {
    let subtables = [subtable_mapping_a_to(1), subtable_mapping_a_to(2)];
    // The first subtable starts at byte 20, after two records; its `length` is made to run six
    // bytes past the table, over the whole of the second.
    let mut cmap = cmap_of(&[(0, 3, 0), (3, 1, 1)], &subtables);
    let past = cmap.len() - 20 + 6;
    put(&mut cmap, 22, &be16(u16::try_from(past).expect("small")));
    let stated = program(&with_cmap(&cmap), |_| {});
    assert!(cut_short(&stated));
    assert!(matches!(
        with_format_followed(&stated),
        Err(NotFollowed::Departs(departure)) if matches!(
            departure.fault,
            Fault::Cmap { what: CmapFault::Cut(4), .. }
        )
    ));
}

/// A `length` past the table over a subtable whose arrays the table does not hold whole is not cut:
/// what the segments read past the table is not in the program. The judge's departure stays.
#[test]
fn a_format_4_length_past_the_table_whose_arrays_run_past_it_is_refused() {
    let mut stated = cmap_with_length_past_its_end(6);
    // Twice the segment count, at byte 6 of the subtable, raised past what the table holds.
    put(&mut stated, 18, &be16(200));
    let stated = program(&with_cmap(&stated), |_| {});
    assert!(cut_short(&stated));
    assert!(matches!(
        with_format_followed(&stated),
        Err(NotFollowed::Departs(departure)) if matches!(
            departure.fault,
            Fault::Cmap { what: CmapFault::Cut(4), .. }
        )
    ));
}

/// The fixture's tables with glyph 2 a triangle carrying `instructions` bytes of instructions and
/// no pad byte, and `loca`'s last entry `stated` bytes into `glyf`, which ends after glyph 2.
fn with_last_glyph(instructions: u16, stated: usize) -> Vec<([u8; 4], Vec<u8>)> {
    let mut last = super::tests::triangle();
    last.pop();
    put(&mut last, 12, &be16(instructions));
    for at in 0..usize::from(instructions) {
        last.insert(14 + at, 0);
    }
    let (glyf, mut loca) = outlines(&last);
    put(
        &mut loca,
        6,
        &be16(u16::try_from(stated / 2).expect("a fixture's offset fits")),
    );
    tables()
        .into_iter()
        .map(|(tag, body)| match &tag {
            b"glyf" => (tag, glyf.clone()),
            b"loca" => (tag, loca.clone()),
            _ => (tag, body),
        })
        .collect()
}

/// Both `loca` pages: the last entry ends the last glyph's data. A last entry reaching past
/// `glyf` only into the zeros that pad it to its four-byte boundary, the last glyph's fields
/// ending at `glyf`'s length, is written as that length, and nothing else changes (ADR 8078).
#[test]
fn a_last_loca_entry_reaching_into_glyf_padding_is_written_as_its_length() {
    // The triangle is 30 bytes and glyph 2 is 29 and three of instructions, so `glyf` is 62
    // bytes, two short of its boundary, and `loca` says 64.
    let font = program(&with_last_glyph(3, 64), |_| {});
    assert_eq!(faults(&font), [Fault::LocaPastGlyf(3)]);
    assert_eq!(restated(&font), program(&with_last_glyph(3, 62), |_| {}));
}

/// Past the boundary, the bytes are another table's or none, and the entry stays the program's;
/// so it does where `glyf`'s length is one a short `loca` cannot state.
#[test]
fn a_last_loca_entry_past_glyf_padding_or_unstatable_stays_refused() {
    let past = program(&with_last_glyph(3, 66), |_| {});
    assert!(matches!(
        with_format_followed(&past),
        Err(NotFollowed::Departs(departure)) if departure.fault == Fault::LocaPastGlyf(3)
    ));
    // Four instruction bytes make glyph 2 33 bytes long and `glyf` 63: an odd length a short
    // `loca` cannot state, so the entry stays the program's.
    let odd = program(&with_last_glyph(4, 64), |_| {});
    assert!(matches!(
        with_format_followed(&odd),
        Err(NotFollowed::Departs(departure)) if departure.fault == Fault::LocaPastGlyf(3)
    ));
}

/// The reader's side of the same program: the OpenType `loca` page ends the last glyph's data at
/// the extra entry and its font file chapter records a table's length "not the padded length", so
/// the entry is read as `glyf`'s length where the last glyph's own fields end inside it, and the
/// glyph draws as the program written to both texts draws it; past the padding, or where a short
/// `loca` cannot state the length, the program is read as written (ADR 8109).
#[test]
fn the_reader_draws_a_last_glyph_whose_loca_entry_reaches_into_glyf_padding() {
    use crate::as_read::{Apart, sfnt_draws_alike_or_newly};
    use crate::repair::SFNT_LOCA_PAST_GLYF;
    use crate::sfnt::repaired_font_program_noting;
    use pdf_syntax::RepairClass;

    let written = program(&with_last_glyph(3, 62), |_| {});
    let font = program(&with_last_glyph(3, 64), |_| {});
    assert!(matches!(
        sfnt_draws_alike_or_newly(&written, &font),
        Err(Apart::Glyph(2))
    ));
    let read = repaired_font_program_noting(&font);
    assert_eq!(read.made, [&SFNT_LOCA_PAST_GLYF]);
    let read = read.data;
    assert!(sfnt_draws_alike_or_newly(&written, &read).is_ok());
    assert_eq!(
        repaired_font_program_noting(&read).made,
        [] as [&RepairClass; 0]
    );
    for (instructions, stated) in [(3, 66), (4, 64)] {
        let font = program(&with_last_glyph(instructions, stated), |_| {});
        assert_eq!(
            repaired_font_program_noting(&font).made,
            [] as [&RepairClass; 0]
        );
    }
}

/// OpenType's directory holds "one for each top-level table in the font", and every byte of a tag
/// lies in 0x20 to 0x7E. A `numTables` one past the records, so that the last "record" is the
/// first table's first sixteen bytes — a tag beginning 0x00 and a range past the program's end —
/// is laid out again with the records the tables have; a table past the end under a tag stays
/// refused (`a_table_past_the_end_is_refused_by_name`) (ADR 8110).
#[test]
fn a_record_past_num_tables_true_count_inside_a_table_is_left_out() {
    let mut font = conforming();
    let count = u16::from_be_bytes([font[4], font[5]]);
    put(&mut font, 4, &be16(count + 1));
    assert!(faults(&font).contains(&Fault::TableOutside));
    assert_eq!(restated(&font), conforming());
}

/// Both `cmap` pages size format 4's four arrays by `segCountX2` and give `length` as the
/// subtable's length in bytes, so a last subtable whose `length` ends before those arrays, the
/// arrays inside the table, states its extent twice and `length` is the one the arrays contradict:
/// it is written as the bytes the table holds, every code asked again (ADR 8111).
#[test]
fn a_last_format_4_length_short_of_its_arrays_is_written_as_the_tables_end() {
    let mut short = cmap();
    let segments = usize::from(u16::from_be_bytes([short[18], short[19]]) / 2);
    let arrays = 16 + 8 * segments;
    put(
        &mut short,
        14,
        &be16(u16::try_from(arrays - 2).expect("small")),
    );
    let stated = program(&with_cmap(&short), |_| {});
    assert!(cut_short(&stated));
    assert_eq!(restated(&stated), conforming());
}

/// The fixture's tables with `cmap` holding the (3, 1) format 4 subtable `cmap_search_tests.rs`'s
/// `overlapping` builds, `issue3025`'s shape.
fn overlapping_program() -> Vec<u8> {
    let subtable = crate::cmap_search::tests::overlapping();
    program(&with_cmap(&cmap_of(&[(3, 1, 0)], &[subtable])), |_| {})
}

/// OpenType's `cmap` page sorts format 4's segments "in order of increasing endCode values" and
/// searches for "the first endCode that is greater than or equal to the character code" (ADR
/// 8158): each segment is cut to the codes that search reaches it for, the one it reaches for
/// none left out, and the restatement maps 0x90 to glyph 110 through `read-fonts`, as the text's
/// search does in the program.
#[test]
fn segments_sharing_an_end_code_are_cut_to_the_texts_search() {
    let font = overlapping_program();
    assert!(
        faults(&font).iter().any(|fault| matches!(
            fault,
            Fault::Cmap {
                what: CmapFault::Order(4),
                ..
            }
        )),
        "{:?}",
        faults(&font)
    );
    let restated = restated(&font);
    let expected = crate::cmap_search::tests::format_4(
        &[
            (0x8F, 0x8D, 107u16.wrapping_sub(0x8D), 0),
            (0x90, 0x90, 0, 6),
            (0xFFFF, 0xFFFF, 1, 0),
        ],
        &[224, 110],
    );
    assert_eq!(
        table(&restated, *b"cmap"),
        cmap_of(&[(3, 1, 0)], &[expected])
    );
}

/// The viewer reads the program by the same search: the loader's repair restates the subtable,
/// names its class, and `skrifa`'s character map then gives 0x90 glyph 110 rather than 225.
#[test]
fn the_code_table_reads_overlapping_segments_by_the_texts_search() {
    use skrifa::MetadataProvider;

    let font = overlapping_program();
    let glyph = |data: &[u8]| {
        skrifa::FontRef::new(data)
            .expect("the fixture opens")
            .charmap()
            .map(0x90_u32)
            .map(skrifa::GlyphId::to_u32)
    };
    assert_eq!(glyph(&font), Some(225), "read-fonts' own search");
    let repaired = crate::sfnt::repaired_font_program_noting(&font);
    let made: Vec<&str> = repaired.made.iter().map(|class| class.name).collect();
    assert_eq!(made, [crate::repair::SFNT_CMAP_SEARCH.name]);
    assert_eq!(glyph(&repaired.data), Some(110));
}

/// `maxp` stating `glyphs`, every other byte the fixture's.
fn maxp_of(glyphs: u16) -> Vec<u8> {
    let mut maxp = super::tests::maxp();
    put(&mut maxp, 4, &be16(glyphs));
    maxp
}

/// A `numGlyphs` above the three glyphs `loca` and `hmtx` both hold is written as theirs (ADR
/// 9222): `loca`'s last entry is `glyf`'s length and `hmtx` holds three pairs, so only `maxp`
/// counts the two more, and the restatement is the fixture written to both texts.
#[test]
fn a_glyph_count_above_the_glyphs_loca_and_hmtx_hold_is_written_as_theirs() {
    let above = program(&with_tables(&[(*b"maxp", maxp_of(5))]), |_| {});
    assert!(faults(&above).iter().any(|fault| matches!(
        fault,
        Fault::TableShort {
            length: 8,
            needs: 12
        }
    )));
    assert_eq!(restated(&above), conforming());
}

/// An `hmtx` holding bearings for the glyphs `maxp` counts past `loca`'s states them too: the
/// count is not the one table's, and `loca`'s shortness stays refused by the judge's departure.
#[test]
fn a_glyph_count_hmtx_holds_metrics_for_stays_refused() {
    let above = program(
        &with_tables(&[(*b"maxp", maxp_of(5)), (*b"hmtx", vec![0; 16])]),
        |_| {},
    );
    assert!(matches!(
        with_format_followed(&above),
        Err(NotFollowed::Departs(departure)) if departure.table == Some(*b"loca")
    ));
}

/// A `loca` whose last entry stops short of `glyf`'s end leaves bytes of `glyf` in no glyph it
/// places: the glyphs past it may be there, so the count stays refused.
#[test]
fn a_glyph_count_over_a_loca_short_of_glyf_stays_refused() {
    let (mut glyf, loca) = outlines(&composite_of(0));
    glyf.extend([0, 0, 0, 0]);
    let above = program(
        &with_tables(&[(*b"maxp", maxp_of(5)), (*b"glyf", glyf), (*b"loca", loca)]),
        |_| {},
    );
    assert!(matches!(
        with_format_followed(&above),
        Err(NotFollowed::Departs(departure)) if departure.table == Some(*b"loca")
    ));
}

/// A program the judge's budget stops is refused by a name of its own: a restatement of the part
/// that was read would be written as following the format whole (ADR 9560).
#[test]
fn a_program_past_the_judges_budget_is_refused_as_unjudged() {
    // Departs only in its checksums, which the restatement would sum.
    let font = assembled(&tables());
    let spent = judge(&font).work;
    assert!(matches!(
        with_format_followed_within(&font, spent),
        Ok(Some(_))
    ));
    assert_eq!(
        with_format_followed_within(&font, spent - 1),
        Err(NotFollowed::Unjudged)
    );
    // And one that departs nowhere it was read.
    let whole = conforming();
    let spent = judge(&whole).work;
    assert_eq!(with_format_followed_within(&whole, spent), Ok(None));
    assert_eq!(
        with_format_followed_within(&whole, spent - 1),
        Err(NotFollowed::Unjudged)
    );
}

/// The records of a directory that claim the program's bytes over and over are refused by that
/// name, before any table is written once for each (ADR 9560).
#[test]
fn a_directory_claiming_the_program_many_times_over_is_refused_by_name() {
    let mut font = assembled(&tables());
    let length = u32::try_from(font.len()).expect("small") - 140;
    // Seven records after the directory: every one claims everything after it.
    for record in 0..7 {
        put(&mut font, 12 + record * 16 + 8, &140u32.to_be_bytes());
        put(&mut font, 12 + record * 16 + 12, &length.to_be_bytes());
    }
    assert_eq!(with_format_followed(&font), Err(NotFollowed::TablesOverlap));
}
