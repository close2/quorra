//! One program per departure kind the directory's restatement takes, each restated to the program
//! [`super::tests::program`] builds to both texts, and one per kind it refuses, with the refusal
//! that names it.

#![allow(
    clippy::arithmetic_side_effects,
    reason = "a fixture's sizes are a few hundred bytes, written here"
)]

use super::tests::{assembled, be16, faults, head, program, put, tables};
use super::{Fault, GlyphFault, NotFollowed, judge, with_format_followed};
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

/// A glyph description is the producer's: one flag with the reserved bit set is refused by name,
/// whatever directory departures come with it.
#[test]
fn a_departure_inside_a_table_is_refused_by_name() {
    let mut tables = tables();
    if let Some((_, glyf)) = tables.iter_mut().find(|(tag, _)| tag == b"glyf") {
        put(glyf, 16, &[0x81]);
    }
    let refused = with_format_followed(&assembled(&tables));
    assert!(
        matches!(
            &refused,
            Err(NotFollowed::Departs(departure)) if departure.fault == Fault::Glyph {
                glyph: 0,
                what: GlyphFault::FlagReserved,
            }
        ),
        "{refused:?}"
    );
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

/// An `OpenType` program's `CFF ` table is judged as a bare CFF program, and a table that is no
/// CFF program at all is refused under the note, its directory restated or not.
#[test]
fn a_cff_table_departing_from_its_note_is_refused() {
    let mut maxp = vec![0u8; 6];
    put(&mut maxp, 0, &0x0000_5000u32.to_be_bytes());
    put(&mut maxp, 4, &be16(3));
    let mut hhea = vec![0u8; 36];
    put(&mut hhea, 0, &0x0001_0000u32.to_be_bytes());
    put(&mut hhea, 34, &be16(3));
    let tables = vec![
        (*b"CFF ", vec![1, 0, 4, 4, 0, 0, 0, 0]),
        (*b"head", head()),
        (*b"hhea", hhea),
        (*b"hmtx", vec![0u8; 12]),
        (*b"maxp", maxp),
    ];
    let mut font = assembled(&tables);
    put(&mut font, 0, b"OTTO");
    let refused = with_format_followed(&font);
    assert!(
        matches!(refused, Err(NotFollowed::CompactLayout(_))),
        "{refused:?} {:?}",
        faults(&font)
    );
}
