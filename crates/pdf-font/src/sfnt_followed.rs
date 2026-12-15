//! An sfnt program restated to follow the font directory the TrueType Reference Manual and the
//! OpenType specification give it, where the restatement changes no byte a reader takes a glyph
//! from (ADR 7557), and two values inside a table that no reader reads restated with it (ADRs 7621
//! and 7622).
//!
//! [`super::judge`] names each departure of a program from the two texts. Six kinds of them are
//! the directory's own: the fields that say where each table is and what it sums to, all of which
//! both texts derive from the tables themselves, so a program can be made to state them without any
//! value of the producer's being chosen:
//!
//! - **`searchRange`, `entrySelector` and `rangeShift`**, which both texts derive from the table
//!   count (the Manual's chapter 6, *Font files*; OpenType, *OpenType font file*);
//! - **records out of tag order**, which both texts have sorted in ascending order of tag;
//! - **a table off its four-byte boundary**, and **padding after a table that is not zero**, which
//!   both texts lay out as a table starting on a boundary and padded to the next with zeros;
//! - **a table's checksum** that is not the sum of its 32-bit words, and **`head`'s
//!   `checkSumAdjustment`** that is not 0xB1B0AFBA less the whole program's sum (OpenType,
//!   *Calculating checksums*). A producer that leaves both at 0, the commonest departure a corpus
//!   shows (ADR 7429), states two numbers each text defines as sums, and nothing else.
//!
//! None of them is read to draw a glyph: a reader finds a table by its tag and reads the bytes its
//! record gives, and every offset inside a table — `loca`'s into `glyf`, a `cmap` subtable's, a
//! `CFF ` table's — is counted from the table's own start. So the program is laid out again:
//! every table's bytes copied unchanged, in ascending order of tag, each on a four-byte boundary
//! padded with zeros, the search fields derived and every checksum summed by
//! `crate::sfnt::checksummed`.
//!
//! Two departures inside a table are restated with it, each because the texts give the value no
//! meaning a reader could act on:
//!
//! - **A component's flag word with bit 4 set** (ADR 7621). The Manual's `glyf` page calls the bit
//!   obsolete and OpenType's reserves it, and both say to set it to zero; neither gives it a
//!   meaning, so no reader draws by it. The bit is cleared and every other bit of the word, and
//!   every other byte of `glyf`, is kept: the outline, the metrics and the instructions are the
//!   producer's as written.
//! - **`cmap`'s encoding records out of order** (ADR 7622). Both `cmap` pages sort the records by
//!   platform and then by encoding, and both leave which subtable to use to the reader, which
//!   finds a record by those two numbers. The records are sorted by them, stably, so two records
//!   naming the same pair keep the producer's order; each record keeps its offset, so every
//!   subtable keeps its bytes and its place, a shared one included. One reader in this tree does
//!   ask the subtables in the order the records list them — the code table's last tier,
//!   `crate::truetype::in_turn` — and the sort is refused where it changes the glyph that tier
//!   gives any of a simple font's 256 codes ([`NotFollowed::CmapOrderDraws`]).
//!
//! Every other departure states something inside a table — a glyph description, a `cmap` segment,
//! a field of `head` — or a table the bytes do not hold, and is answered
//! [`NotFollowed::Departs`], naming it; so is a directory naming one tag twice
//! ([`NotFollowed::TableTwice`]), where the texts give each table one record and which of two a
//! reader takes is the reader's. An `OpenType` program's `CFF ` table is judged as the row judges
//! it, as a bare CFF program (Technical Notes #5176 and #5177), and a departure there is answered
//! [`NotFollowed::CompactLayout`] or [`NotFollowed::CompactCharstrings`]: what such a table meant
//! is not in the file either.
//!
//! # What is proved
//!
//! Every table of the restatement is compared with the program's, byte for byte, with three
//! exceptions each proved for what it is: `head`'s `checkSumAdjustment`; in `glyf`, bit 4 of each
//! flag word the judge found it set in, and nothing else; and `cmap`'s records, which must be the
//! program's records sorted, every byte past them the same. The restatement is then judged again:
//! a restatement that changed a byte a reader reads, or left a departure, is refused rather than
//! written.

use std::borrow::Cow;
use std::collections::BTreeMap;

use skrifa::raw::tables::cmap::Cmap;
use skrifa::raw::{FontData, FontRead};

use super::{
    CHECKSUM_ADJUSTMENT, Departure, Fault, GlyphFault, judge, judged_with_reserved_components,
};
use crate::cff::conformance as compact;
use crate::sfnt::{laid_out, sfnt_records};
use crate::truetype::in_turn;

/// A component's flag bit 4, which the Manual's `glyf` page calls obsolete and OpenType's reserves.
const COMPONENT_BIT_4: u8 = 0x10;

/// Why a program is not restated.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum NotFollowed {
    /// The first departure this module does not restate, or the first the restated program still
    /// has.
    #[error("{0}")]
    Departs(Departure),
    /// The directory names a table twice, and which of the two is the program's is not stated.
    #[error(
        "the font directory names the '{}' table twice (the TrueType Reference Manual's chapter \
         6, Font files; the OpenType specification's OpenType font file), and which of the two \
         is the program's table is not stated",
        tag_text(*.0)
    )]
    TableTwice([u8; 4]),
    /// The restatement's tables are not the program's, byte for byte.
    #[error(
        "the program laid out again does not hold every table of the program as read byte for \
         byte"
    )]
    TablesChanged,
    /// The first departure of an `OpenType` program's `CFF ` table from Technical Note #5176's
    /// layout.
    #[error("the program's CFF table: {0}")]
    CompactLayout(compact::Departure),
    /// The first departure of an `OpenType` program's `CFF ` table's charstrings from Technical
    /// Note #5177.
    #[error("the program's CFF table's charstrings: {0}")]
    CompactCharstrings(compact::charstrings::Departure),
    /// Sorting `cmap`'s encoding records would change the glyph the code table's last tier gives
    /// this code, which asks every subtable in the order the records list them.
    #[error(
        "the 'cmap' table's encoding records are not in ascending order of platform and encoding \
         (the 'cmap' pages of the TrueType Reference Manual's chapter 6 and of the OpenType \
         specification), and sorting them would change the glyph code {0} reaches where every \
         subtable is asked in the order the records list them, so the order is kept as the \
         program's"
    )]
    CmapOrderDraws(u32),
}

fn tag_text(tag: [u8; 4]) -> String {
    tag.iter().map(|&byte| char::from(byte)).collect()
}

/// Whether `fault` is one of the directory's own, which laying the program out again restates.
const fn restated_here(fault: &Fault) -> bool {
    matches!(
        fault,
        Fault::SearchFields { .. }
            | Fault::TagOrder
            | Fault::TableUnaligned
            | Fault::PaddingNotZero
            | Fault::Checksum { .. }
            | Fault::ChecksumAdjustment { .. }
            | Fault::Glyph {
                what: GlyphFault::ComponentFlagReserved,
                ..
            }
            | Fault::CmapOrder
    )
}

/// `data` restated to follow the font directory the two texts give it, as the module comment
/// describes; `Ok(None)` where neither it nor its `CFF ` table departs anywhere the judges look.
///
/// # Errors
///
/// [`NotFollowed`] naming the first departure the module does not restate, or the first the
/// restated program still has; a directory naming a table twice; a restatement whose tables are
/// not the program's.
pub fn with_format_followed(data: &[u8]) -> Result<Option<Vec<u8>>, NotFollowed> {
    let (judged, reserved) = judged_with_reserved_components(data);
    let restated = match judged.departures.first() {
        None => None,
        Some(first) => {
            if let Some(kept) = judged
                .departures
                .iter()
                .find(|departure| !restated_here(&departure.fault))
            {
                return Err(NotFollowed::Departs(kept.clone()));
            }
            let restated = laid_out_again(data, &reserved)?
                .ok_or_else(|| NotFollowed::Departs(first.clone()))?;
            if !same_tables(data, &restated, &reserved) {
                return Err(NotFollowed::TablesChanged);
            }
            if let Some(code) = first_code_drawn_otherwise(data, &restated) {
                return Err(NotFollowed::CmapOrderDraws(code));
            }
            Some(restated)
        }
    };
    // not a repair: a program nothing departs in is written as it is, so it is the one judged.
    let written = restated.as_deref().unwrap_or(data);
    let again = match &restated {
        Some(restated) => judge(restated),
        None => judged,
    };
    if let Some(left) = again.departures.first() {
        return Err(NotFollowed::Departs(left.clone()));
    }
    if let Some(cff) = again.cff.and_then(|range| written.get(range)) {
        if let Some(first) = compact::judge(cff).departures.first() {
            return Err(NotFollowed::CompactLayout(first.clone()));
        }
        if let Some(first) = compact::charstrings::judge(cff).departures.first() {
            return Err(NotFollowed::CompactCharstrings(first.clone()));
        }
    }
    Ok(restated)
}

/// Every table of `data`, its bytes as its record gives them, laid out under a directory of their
/// own in ascending order of tag; `glyf` with bit 4 cleared in the flag words `reserved` names, and
/// `cmap` with its records sorted. `Ok(None)` where a record does not lie inside the program or
/// the directory does not lay out.
fn laid_out_again(data: &[u8], reserved: &[usize]) -> Result<Option<Vec<u8>>, NotFollowed> {
    let Some(records) = sfnt_records(data) else {
        return Ok(None);
    };
    let mut tables = BTreeMap::new();
    for (tag, offset, length) in records {
        // not a repair: a record past `usize` lays nothing out (`Ok(None)`), and the caller refuses
        // the program by its first departure.
        let bytes = usize::try_from(offset).ok().and_then(|at| {
            let end = at.checked_add(usize::try_from(length).ok()?)?;
            data.get(at..end)
        });
        let Some(bytes) = bytes else {
            return Ok(None);
        };
        let bytes = match &tag {
            b"glyf" => components_cleared(bytes, reserved),
            b"cmap" => records_sorted(bytes),
            _ => Cow::Borrowed(bytes),
        };
        if tables.insert(tag, bytes).is_some() {
            return Err(NotFollowed::TableTwice(tag));
        }
    }
    let kept: Vec<(&[u8], &[u8])> = tables
        .iter()
        .map(|(tag, bytes)| (tag.as_slice(), bytes.as_ref()))
        .collect();
    Ok(laid_out(data, &kept))
}

/// `glyf` with bit 4 cleared in the low byte of each flag word `reserved` names; the bytes as they
/// are where it names none.
fn components_cleared<'a>(glyf: &'a [u8], reserved: &[usize]) -> Cow<'a, [u8]> {
    if reserved.is_empty() {
        return Cow::Borrowed(glyf);
    }
    let mut cleared = glyf.to_vec();
    for &word in reserved {
        // The flag word is big-endian, so bit 4 is in its second byte.
        if let Some(low) = word.checked_add(1).and_then(|at| cleared.get_mut(at)) {
            *low &= !COMPONENT_BIT_4;
        }
    }
    Cow::Owned(cleared)
}

/// The encoding records of a `cmap` table: where they end, and each eight-byte record.
fn encoding_records(cmap: &[u8]) -> Option<(usize, Vec<&[u8; 8]>)> {
    let count = usize::from(u16::from_be_bytes([*cmap.get(2)?, *cmap.get(3)?]));
    let end = count.checked_mul(8)?.checked_add(4)?;
    Some((end, cmap.get(4..end)?.as_chunks::<8>().0.iter().collect()))
}

/// `cmap` with its encoding records sorted by platform and then encoding, stably, each record's
/// eight bytes moved whole; the bytes as they are where the records are not all inside it.
fn records_sorted(cmap: &[u8]) -> Cow<'_, [u8]> {
    let Some((end, mut records)) = encoding_records(cmap) else {
        return Cow::Borrowed(cmap);
    };
    let (Some(header), Some(rest)) = (cmap.get(..4), cmap.get(end..)) else {
        return Cow::Borrowed(cmap);
    };
    // The key is the record's first four bytes, platform then encoding, each big-endian, so their
    // byte order is their numeric order.
    records.sort_by(|one, other| one.first_chunk::<4>().cmp(&other.first_chunk::<4>()));
    let mut sorted = header.to_vec();
    for record in records {
        sorted.extend_from_slice(record);
    }
    sorted.extend_from_slice(rest);
    Cow::Owned(sorted)
}

/// The first of a simple font's codes whose glyph, asked of every subtable in the order the
/// records list them ([`in_turn`]), `restated` answers otherwise than `data`.
fn first_code_drawn_otherwise(data: &[u8], restated: &[u8]) -> Option<u32> {
    let before = tables_of(data)?.get(b"cmap").copied()?;
    let after = tables_of(restated)?.get(b"cmap").copied()?;
    if before == after {
        return None;
    }
    // not a repair: a table `read-fonts` cannot read maps nothing to the code table's last tier,
    // which reads it the same way, so `None` is that tier's own answer, before as after.
    let before = Cmap::read(FontData::new(before)).ok();
    // not a repair: as above, for the sorted table.
    let after = Cmap::read(FontData::new(after)).ok();
    let asked = |cmap: &Option<Cmap<'_>>, code| cmap.as_ref().and_then(|cmap| in_turn(cmap, code));
    // A simple font's code table holds the 256 single-byte codes, and `in_turn` is asked of no
    // others.
    (0..=255).find(|&code| asked(&before, code) != asked(&after, code))
}

/// Whether `restated` holds the tags `data` holds, each table the same bytes but for what the
/// restatement writes: `head`'s `checkSumAdjustment`, bit 4 of the `glyf` flag words `reserved`
/// names, and the order of `cmap`'s records.
fn same_tables(data: &[u8], restated: &[u8], reserved: &[usize]) -> bool {
    let (Some(before), Some(after)) = (tables_of(data), tables_of(restated)) else {
        return false;
    };
    before.len() == after.len()
        && before.iter().all(|(tag, bytes)| {
            after.get(tag).is_some_and(|written| match tag {
                b"head" => without_adjustment(bytes) == without_adjustment(written),
                b"glyf" => only_bit_4_cleared(bytes, written, reserved),
                b"cmap" => only_records_sorted(bytes, written),
                _ => bytes == written,
            })
        })
}

/// Whether `after` is `before` with, at most, bit 4 cleared in the low byte of each flag word
/// `reserved` names: every other bit of `glyf` the same.
fn only_bit_4_cleared(before: &[u8], after: &[u8], reserved: &[usize]) -> bool {
    let low_bytes: std::collections::BTreeSet<usize> = reserved
        .iter()
        .filter_map(|word| word.checked_add(1))
        .collect();
    before.len() == after.len()
        && before
            .iter()
            .zip(after)
            .enumerate()
            .all(|(at, (&was, &is))| {
                was == is || (low_bytes.contains(&at) && is == was & !COMPONENT_BIT_4)
            })
}

/// Whether `after` is `before` with its encoding records in ascending order of platform and
/// encoding, the same records, and every byte outside them the same.
fn only_records_sorted(before: &[u8], after: &[u8]) -> bool {
    let (Some((end, was)), Some((after_end, is))) =
        (encoding_records(before), encoding_records(after))
    else {
        return false;
    };
    let keys = |records: &[&[u8; 8]]| -> Vec<[u8; 8]> {
        let mut records: Vec<[u8; 8]> = records.iter().map(|&&record| record).collect();
        records.sort_unstable();
        records
    };
    end == after_end
        && before.len() == after.len()
        && before.get(..4) == after.get(..4)
        && before.get(end..) == after.get(end..)
        && keys(&was) == keys(&is)
        && is
            .windows(2)
            .all(|pair| matches!(pair, [one, other] if one.first_chunk::<4>() <= other.first_chunk::<4>()))
}

/// Each table's bytes by its tag; `None` where a record lies outside the program or a tag repeats.
pub(super) fn tables_of(data: &[u8]) -> Option<BTreeMap<[u8; 4], &[u8]>> {
    let mut tables = BTreeMap::new();
    for (tag, offset, length) in sfnt_records(data)? {
        // not a repair: a record past `usize` reads no tables (`None`), which refuses the
        // restatement.
        let at = usize::try_from(offset).ok()?;
        let end = at.checked_add(usize::try_from(length).ok()?)?;
        if tables.insert(tag, data.get(at..end)?).is_some() {
            return None;
        }
    }
    Some(tables)
}

/// A `head` table's bytes with `checkSumAdjustment` cut out.
fn without_adjustment(head: &[u8]) -> Vec<u8> {
    head.iter()
        .enumerate()
        .filter(|(at, _)| {
            !(CHECKSUM_ADJUSTMENT..CHECKSUM_ADJUSTMENT.saturating_add(4)).contains(at)
        })
        .map(|(_, &byte)| byte)
        .collect()
}
