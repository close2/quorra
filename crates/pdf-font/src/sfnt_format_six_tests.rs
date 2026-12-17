//! A (1, 0) format 6 `cmap` subtable stating more entries than its bytes hold is written with the
//! entries held, every held mapping kept and read back through `read-fonts` (ADR 8333,
//! `doc/questions/A2501`); every other subtable is left to `with_format_followed`'s refusal.

#![allow(
    clippy::arithmetic_side_effects,
    reason = "a fixture's sizes are a few dozen bytes, written here"
)]

use skrifa::raw::tables::cmap::Cmap6;
use skrifa::raw::{FontData, FontRead};

use super::tests::{be16, cmap, faults, program, tables};
use super::{CmapFault, Fault, NotFollowed, judge, with_format_followed, with_format_six_held};

/// The glyphs the fixture's format 6 subtable holds, from `firstCode` 0x41 on.
const HELD: [u16; 3] = [1, 2, 1];

/// A format 6 subtable from 0x41 holding [`HELD`] and stating `stated` entries; its `length`
/// covers the entries held, as `issue7544.pdf`'s (1, 0) subtable does (ADR 8159).
fn format_six(stated: u16) -> Vec<u8> {
    let held = u16::try_from(HELD.len()).expect("small");
    let mut subtable = Vec::new();
    for field in [6, 10 + 2 * held, 0, 0x41, stated] {
        subtable.extend(be16(field));
    }
    for glyph in HELD {
        subtable.extend(be16(glyph));
    }
    subtable
}

/// The fixture's `cmap` with its (3, 1) format 4 subtable kept and a record for
/// `platform`/`encoding` naming `six`, laid out last so that `cmap` ends where `six` does.
fn cmap_with(platform: u16, encoding: u16, six: &[u8]) -> Vec<u8> {
    let four = cmap().get(12..).expect("the fixture's subtable").to_vec();
    let mut records = [((platform, encoding), 20 + four.len()), ((3, 1), 20)];
    records.sort_unstable();
    let mut table = Vec::new();
    table.extend(be16(0));
    table.extend(be16(2));
    for ((platform, encoding), offset) in records {
        table.extend(be16(platform));
        table.extend(be16(encoding));
        table.extend(u32::try_from(offset).expect("small").to_be_bytes());
    }
    table.extend(four);
    table.extend(six);
    table
}

/// The conforming program with `cmap` replaced.
fn with_cmap(table: &[u8]) -> Vec<u8> {
    let tables: Vec<_> = tables()
        .into_iter()
        .map(|(tag, body)| {
            if &tag == b"cmap" {
                (tag, table.to_vec())
            } else {
                (tag, body)
            }
        })
        .collect();
    program(&tables, |_| {})
}

/// `cmap`'s bytes in `font`.
fn cmap_of(font: &[u8]) -> Vec<u8> {
    let records = crate::sfnt::sfnt_records(font).expect("a directory");
    let (_, offset, length) = records
        .into_iter()
        .find(|(tag, ..)| tag == b"cmap")
        .expect("a cmap");
    let at = usize::try_from(offset).expect("small");
    font.get(at..at + usize::try_from(length).expect("small"))
        .expect("inside")
        .to_vec()
}

/// The OpenType `cmap` page's `glyphIdArray[entryCount]` holds one glyph for each code from
/// `firstCode`: a subtable stating 256 and holding 3 is refused by `with_format_followed` as the
/// format names it, and written by `with_format_six_held` with `entryCount` 3 and `length` 16, each
/// held code reaching its glyph and no other code reaching one, as A2501 has it.
#[test]
fn a_short_macintosh_roman_format_6_is_written_with_the_entries_it_holds() {
    let source = with_cmap(&cmap_with(1, 0, &format_six(256)));
    assert!(
        faults(&source).contains(&Fault::Cmap {
            platform: 1,
            encoding: 0,
            what: CmapFault::Cut(6)
        }),
        "{:?}",
        faults(&source)
    );
    assert!(matches!(
        with_format_followed(&source),
        Err(NotFollowed::Departs(_))
    ));
    let held = with_format_six_held(&source).expect("the subtable is restated");
    let written = with_format_followed(&held)
        .expect("only the directory's sums depart once the count is held")
        .unwrap_or(held);
    assert!(judge(&written).conforms(), "{:?}", faults(&written));
    let table = cmap_of(&written);
    let four_length = cmap().len() - 12;
    let six = table
        .get(20 + four_length..)
        .expect("the format 6 subtable");
    assert_eq!(
        six,
        format_six(3),
        "entryCount and length are the entries held"
    );
    let read = Cmap6::read(FontData::new(six)).expect("read-fonts reads it");
    for code in 0..=u32::from(u16::MAX) {
        let stated = code
            .checked_sub(0x41)
            .and_then(|index| HELD.get(usize::try_from(index).ok()?))
            .map(|&glyph| u32::from(glyph));
        assert_eq!(
            read.map_codepoint(code).map(skrifa::GlyphId::to_u32),
            stated
        );
    }
}

/// A2501 answers the (1, 0) subtable only: the same subtable under (0, 3) is not restated, and
/// `with_format_followed` goes on refusing it.
#[test]
fn a_short_format_6_under_another_record_is_left_refused() {
    let source = with_cmap(&cmap_with(0, 3, &format_six(256)));
    assert_eq!(with_format_six_held(&source), None);
    assert!(with_format_followed(&source).is_err());
}

/// A format 6 subtable holding every entry it states departs nowhere and is not touched.
#[test]
fn a_whole_format_6_is_left_as_it_is() {
    let source = with_cmap(&cmap_with(1, 0, &format_six(3)));
    assert!(judge(&source).conforms(), "{:?}", faults(&source));
    assert_eq!(with_format_six_held(&source), None);
}
