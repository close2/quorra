//! An sfnt program restated to follow the font directory the TrueType Reference Manual and the
//! OpenType specification give it, where the restatement changes no byte a reader takes a glyph
//! from (ADR 7557).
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
//! Every table of the restatement is compared with the program's, byte for byte, `head`'s
//! `checkSumAdjustment` alone excepted, and the restatement is judged again: a restatement that
//! changed a byte a reader reads, or left a departure, is refused rather than written.

use std::collections::BTreeMap;

use super::{CHECKSUM_ADJUSTMENT, Departure, Fault, judge};
use crate::cff::conformance as compact;
use crate::sfnt::{laid_out, sfnt_records};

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
    let judged = judge(data);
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
            let restated =
                laid_out_again(data)?.ok_or_else(|| NotFollowed::Departs(first.clone()))?;
            if !same_tables(data, &restated) {
                return Err(NotFollowed::TablesChanged);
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
/// own in ascending order of tag; `Ok(None)` where a record does not lie inside the program or the
/// directory does not lay out.
fn laid_out_again(data: &[u8]) -> Result<Option<Vec<u8>>, NotFollowed> {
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
        if tables.insert(tag, bytes).is_some() {
            return Err(NotFollowed::TableTwice(tag));
        }
    }
    let kept: Vec<(&[u8], &[u8])> = tables
        .iter()
        .map(|(tag, bytes)| (tag.as_slice(), *bytes))
        .collect();
    Ok(laid_out(data, &kept))
}

/// Whether `restated` holds the tags `data` holds, each table the same bytes, `head`'s
/// `checkSumAdjustment` excepted: the one field of a table the restatement writes.
fn same_tables(data: &[u8], restated: &[u8]) -> bool {
    let (Some(before), Some(after)) = (tables_of(data), tables_of(restated)) else {
        return false;
    };
    before.len() == after.len()
        && before.iter().all(|(tag, bytes)| {
            after.get(tag).is_some_and(|written| {
                if tag == b"head" {
                    without_adjustment(bytes) == without_adjustment(written)
                } else {
                    bytes == written
                }
            })
        })
}

/// Each table's bytes by its tag; `None` where a record lies outside the program or a tag repeats.
fn tables_of(data: &[u8]) -> Option<BTreeMap<[u8; 4], &[u8]>> {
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
