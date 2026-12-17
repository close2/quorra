//! A Macintosh Roman format 6 `cmap` subtable that states more entries than its bytes hold,
//! restated to the entries held: the one value a caller may have this module write, and only for a
//! program no reader looks a glyph up through (ADR 8333, `doc/questions/A2501`).
//!
//! The OpenType specification's `cmap` page gives format 6 as `format`, `length`, `language`,
//! `firstCode` and `entryCount`, each 16 bits, then `glyphIdArray[entryCount]`, the "Array of glyph
//! index values for character codes in the range" (ADR 8159). A subtable whose `entryCount` passes
//! both its `length` and the end of `cmap` states glyphs for codes its bytes do not hold, and
//! `super::judge` names it (`CmapFault::Cut(6)`); `super::with_format_followed` refuses it, because
//! which glyph those codes reach is the producer's to say.
//!
//! **Whether that refusal stands depends on who reads the subtable, which the program does not
//! know.** A `CIDFontType2` whose `/CIDToGIDMap` is a stream maps every CID to its glyph through
//! that stream (ISO 32000-2 Table 115), so no PDF reader consults the program's `cmap` at all. The
//! owner took that case as a stated loss: `entryCount` written as the entries held and `length` as
//! the bytes those entries take, every mapping the subtable does hold kept, and the codes past
//! them reaching no glyph (A2501). The caller, which knows the font the program is embedded in,
//! decides whether this applies; this module only writes it, and proves it.
//!
//! **Only the (1, 0) record's subtable is touched**, the one A2501 answers: any other subtable that
//! departs stays refused by `super::with_format_followed`.

use std::collections::BTreeSet;

use skrifa::raw::tables::cmap::Cmap6;
use skrifa::raw::{FontData, FontRead};

use crate::sfnt::{be16, be32, sfnt_records};

/// `format`, `length`, `language`, `firstCode` and `entryCount`: the bytes before format 6's
/// `glyphIdArray` (the OpenType `cmap` page).
const FIXED: usize = 10;

/// Where `length` sits in a format 6 subtable.
const LENGTH: usize = 2;

/// Where `firstCode` sits in a format 6 subtable.
const FIRST_CODE: usize = 6;

/// Where `entryCount` sits in a format 6 subtable.
const ENTRY_COUNT: usize = 8;

/// The platform and encoding A2501 answers for: Macintosh, Roman.
const MACINTOSH_ROMAN: (u16, u16) = (1, 0);

/// `data` with each (1, 0) format 6 `cmap` subtable whose `entryCount` passes the bytes it holds
/// written with `entryCount` as the entries held and `length` as their extent, as the module
/// comment describes; `None` where no such subtable is found, or where the restatement does not
/// read back through `read-fonts` as every held entry and nothing more.
///
/// Only `cmap`'s bytes change, and only those two fields of each subtable; the directory's
/// checksums are left for `super::with_format_followed` to sum.
#[must_use]
pub fn with_format_six_held(data: &[u8]) -> Option<Vec<u8>> {
    let (cmap_at, cmap_length) = sfnt_records(data)?
        .into_iter()
        .find(|(tag, ..)| tag == b"cmap")
        .map(|(_, offset, length)| (offset, length))?;
    // not a repair: a `cmap` record past `usize` locates no table, so nothing is restated and the
    // program stays refused by `with_format_followed`'s judge.
    let cmap_at = usize::try_from(cmap_at).ok()?;
    // not a repair: as above, a table that does not fit restates nothing.
    let cmap = data.get(cmap_at..cmap_at.checked_add(usize::try_from(cmap_length).ok()?)?)?;
    let sites = short_subtables(cmap)?;
    if sites.is_empty() {
        return None;
    }
    let mut restated = data.to_vec();
    for &(offset, held) in &sites {
        let at = cmap_at.checked_add(offset)?;
        // not a repair: `held` is below a 16-bit `entryCount`, so both fit; were they not, nothing
        // would be restated and the program stays refused.
        let length = u16::try_from(held.checked_mul(2)?.checked_add(FIXED)?).ok()?;
        // not a repair: as above.
        let count = u16::try_from(held).ok()?;
        put16(&mut restated, at.checked_add(LENGTH)?, length)?;
        put16(&mut restated, at.checked_add(ENTRY_COUNT)?, count)?;
    }
    let after = restated.get(cmap_at..cmap_at.checked_add(cmap.len())?)?;
    sites
        .iter()
        .all(|&(offset, held)| reads_as_held(cmap, after, offset, held))
        .then_some(restated)
}

/// Each (1, 0) format 6 subtable of `cmap` that states more entries than it holds, by its offset
/// inside `cmap` and the count it holds; `None` where a record cannot be read.
fn short_subtables(cmap: &[u8]) -> Option<BTreeSet<(usize, usize)>> {
    let records = usize::from(be16(cmap, 2)?);
    let mut sites = BTreeSet::new();
    for index in 0..records {
        let record = index.checked_mul(8)?.checked_add(4)?;
        let pair = (be16(cmap, record)?, be16(cmap, record.checked_add(2)?)?);
        // not a repair: a record whose offset passes `usize` reads no subtable, and the whole
        // restatement declines, leaving the program refused by name.
        let offset = usize::try_from(be32(cmap, record.checked_add(4)?)?).ok()?;
        if pair != MACINTOSH_ROMAN || be16(cmap, offset) != Some(6) {
            continue;
        }
        let length = usize::from(be16(cmap, offset.checked_add(LENGTH)?)?);
        let stated = usize::from(be16(cmap, offset.checked_add(ENTRY_COUNT)?)?);
        // The bytes the subtable holds: its `length`, cut at the end of `cmap`.
        let bytes = length.min(cmap.len().checked_sub(offset)?);
        let Some(held) = bytes.checked_sub(FIXED).map(|array| array / 2) else {
            // not a repair: a subtable shorter than its own fixed fields states no entry to keep,
            // and stays refused by name.
            continue;
        };
        if held < stated {
            sites.insert((offset, held));
        }
    }
    Some(sites)
}

/// Whether the restated subtable at `offset` of `after` maps, through `read-fonts`, exactly the
/// `held` codes from `firstCode` on, each to the glyph `before`'s bytes state for it.
fn reads_as_held(before: &[u8], after: &[u8], offset: usize, held: usize) -> bool {
    // not a repair: a subtable `read-fonts` cannot read proves nothing, and the restatement is not
    // made.
    let Some(subtable) = after
        .get(offset..)
        .and_then(|bytes| Cmap6::read(FontData::new(bytes)).ok())
    else {
        return false;
    };
    let Some(first) = offset
        .checked_add(FIRST_CODE)
        .and_then(|at| be16(before, at))
        .map(u32::from)
    else {
        return false;
    };
    (0..=u32::from(u16::MAX)).all(|code| {
        let stated = code
            .checked_sub(first)
            // not a repair: a 16-bit code's index fits `usize`.
            .and_then(|index| usize::try_from(index).ok())
            .filter(|&index| index < held)
            .and_then(|index| {
                let at = offset
                    .checked_add(FIXED)?
                    .checked_add(index.checked_mul(2)?)?;
                be16(before, at)
            })
            .map(u32::from);
        subtable.map_codepoint(code).map(skrifa::GlyphId::to_u32) == stated
    })
}

/// Writes `value` big-endian at `at`; `None` past the end.
fn put16(data: &mut [u8], at: usize, value: u16) -> Option<()> {
    data.get_mut(at..at.checked_add(2)?)?
        .copy_from_slice(&value.to_be_bytes());
    Some(())
}
