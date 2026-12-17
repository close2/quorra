//! A format 4 `cmap` subtable read by the search the OpenType specification states, and restated
//! so that a reader that searches it otherwise reads the same glyphs (ADR 8158).
//!
//! # The search the text states
//!
//! ISO 32000-2 §9.9 (Table 124) sends a `/FontFile2` to the TrueType and OpenType specifications.
//! OpenType 1.9.1's `cmap` page, format 4, sorts the segments "in order of increasing endCode
//! values" and states the lookup: "You search for the first endCode that is greater than or
//! equal to the character code you want to map. If the corresponding startCode is less than or
//! equal to the character code, then you use the corresponding idDelta and idRangeOffset to map
//! the character code to a glyph index (otherwise, the missingGlyph is returned)."
//!
//! Where segments overlap, or two share an `endCode`, that search still answers every code: the
//! first segment whose `endCode` reaches it. `read-fonts` binary-searches instead for a segment
//! whose range holds the code, and may land on a later one. [`text_search`] is the text's search,
//! and [`searched_subtable`] writes each segment cut to the codes that search reaches it for, so
//! that every reader of the result reads the text's answer.
//!
//! # Why it is a derivation and not a guess
//!
//! No mapping is chosen: each code keeps the segment the text's search gives it, and so the glyph
//! that segment's `idDelta` and `idRangeOffset` give it. A segment the search reaches for no code
//! states no mapping the text reads, and is left out; a segment cut at its start keeps reaching
//! the same `glyphIdArray` words, its `idRangeOffset` counted again from its new place. Every code
//! of the 16 bits is then asked of the source by the text's search and of the result through
//! `read-fonts` ([`first_code_searched_otherwise`]), and a code answered otherwise refuses the
//! restatement.
//!
//! Segments whose `endCode`s decrease are not this module's: the order the text's search walks is
//! then itself in question, and [`crate::sfnt`]'s order repair (ADR 5109) or the program's
//! refusal answers them.

use skrifa::raw::tables::cmap::Cmap4;
use skrifa::raw::{FontData, FontRead};

use crate::sfnt::{be16, be32};
use crate::sfnt_conformance::derived_search;

/// Format 4's fixed fields before `endCode`: `format`, `length`, `language`, `segCountX2`,
/// `searchRange`, `entrySelector` and `rangeShift`, two bytes each.
const ENDS_AT: usize = 14;

/// One segment of a format 4 subtable, as its four arrays state it.
#[derive(Debug, Clone, Copy)]
struct Segment {
    end: u16,
    start: u16,
    delta: u16,
    range_offset: u16,
}

/// A format 4 subtable's segments and where its arrays lie, counted from the subtable's start.
struct Arrays {
    segments: Vec<Segment>,
    /// Where the `idRangeOffset` array starts.
    range_offsets: usize,
    /// Where the four arrays end and `glyphIdArray` starts.
    end: usize,
}

/// The four arrays of the format 4 subtable `subtable` starts, `None` where they do not lie in it.
fn arrays(subtable: &[u8]) -> Option<Arrays> {
    let doubled = usize::from(be16(subtable, 6)?);
    // `reservedPad` sits between `endCode` and `startCode`.
    let starts = ENDS_AT.checked_add(doubled)?.checked_add(2)?;
    let deltas = starts.checked_add(doubled)?;
    let range_offsets = deltas.checked_add(doubled)?;
    let end = range_offsets.checked_add(doubled)?;
    let read =
        |array: usize, index: usize| be16(subtable, array.checked_add(index.checked_mul(2)?)?);
    let segments = (0..doubled / 2)
        .map(|index| {
            Some(Segment {
                end: read(ENDS_AT, index)?,
                start: read(starts, index)?,
                delta: read(deltas, index)?,
                range_offset: read(range_offsets, index)?,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Arrays {
        segments,
        range_offsets,
        end,
    })
}

/// The glyph the text's search gives `code` in the format 4 subtable `subtable` starts, reading
/// to the end of the bytes given as `read-fonts` does: 0, the missing glyph, where the first
/// segment whose `endCode` reaches the code starts after it, where none reaches it, or where the
/// `glyphIdArray` word its `idRangeOffset` names is not in the bytes.
///
/// The text's address is "`*(idRangeOffset[i]/2 + (c - startCode[i]) + &idRangeOffset[i])`",
/// and a word read there other than 0 has `idDelta` added to it modulo 65536.
pub(crate) fn text_search(subtable: &[u8], code: u16) -> u16 {
    // not a repair: a subtable whose arrays do not lie in its bytes maps nothing, which is the
    // missing glyph the text returns for a code no segment reaches.
    text_search_read(subtable, code).unwrap_or(0)
}

/// [`text_search`], `None` where a word it reads is not in the bytes.
fn text_search_read(subtable: &[u8], code: u16) -> Option<u16> {
    let arrays = arrays(subtable)?;
    let (index, segment) = arrays
        .segments
        .iter()
        .enumerate()
        .find(|(_, segment)| segment.end >= code)?;
    if segment.start > code {
        return Some(0);
    }
    if segment.range_offset == 0 {
        return Some(code.wrapping_add(segment.delta));
    }
    let word = arrays.range_offsets.checked_add(index.checked_mul(2)?)?;
    let address = word
        .checked_add(usize::from(segment.range_offset / 2).checked_mul(2)?)?
        .checked_add(usize::from(code.checked_sub(segment.start)?).checked_mul(2)?)?;
    let glyph = be16(subtable, address)?;
    Some(if glyph == 0 {
        0
    } else {
        glyph.wrapping_add(segment.delta)
    })
}

/// What the text's search makes of a format 4 subtable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Searched {
    /// Every segment is reached for every code of its range, so the subtable is read as stated.
    Stated,
    /// The subtable with each segment cut to the codes the search reaches it for: its bytes, from
    /// its `format` to the end of its `glyphIdArray`.
    Restated(Vec<u8>),
    /// Not restated here: the `endCode`s decrease, a segment starts after its end, the arrays or a
    /// word an `idRangeOffset` reaches lie outside the subtable, or a field does not fit.
    Declined,
}

/// The format 4 subtable at `at` in `cmap`, restated by the text's search (see the module
/// comment).
pub(crate) fn searched_subtable(cmap: &[u8], at: usize) -> Searched {
    // not a repair: a subtable this cannot read whole is left as the font states it, and
    // `skrifa`'s own reading of it stands.
    searched_read(cmap, at).unwrap_or(Searched::Declined)
}

/// [`searched_subtable`], `None` where a field cannot be read or written.
fn searched_read(cmap: &[u8], at: usize) -> Option<Searched> {
    if be16(cmap, at)? != 4 {
        return Some(Searched::Declined);
    }
    let length = usize::from(be16(cmap, at.checked_add(2)?)?);
    let subtable = cmap.get(at..at.checked_add(length)?)?;
    let Some(arrays) = arrays(subtable).filter(|arrays| arrays.end <= length) else {
        return Some(Searched::Declined);
    };
    if arrays.segments.iter().any(|s| s.start > s.end)
        || arrays
            .segments
            .windows(2)
            .any(|pair| matches!(pair, [one, other] if one.end > other.end))
    {
        return Some(Searched::Declined);
    }
    // Each segment, with the first code the search reaches it for: the code after the last
    // `endCode` before it, where that is past its own `startCode`.
    let mut kept: Vec<(usize, Segment, u16)> = Vec::with_capacity(arrays.segments.len());
    let mut reached: Option<u16> = None;
    for (index, segment) in arrays.segments.iter().enumerate() {
        let first = match reached {
            None => Some(segment.start),
            Some(previous) => previous
                .checked_add(1)
                .map(|after| after.max(segment.start)),
        };
        if let Some(first) = first.filter(|&first| first <= segment.end) {
            kept.push((index, *segment, first));
        }
        reached = Some(segment.end);
    }
    if kept.len() == arrays.segments.len() && kept.iter().all(|(_, s, first)| *first == s.start) {
        return Some(Searched::Stated);
    }
    let count = kept.len();
    let doubled = count.checked_mul(2)?;
    let starts = ENDS_AT.checked_add(doubled)?.checked_add(2)?;
    let deltas = starts.checked_add(doubled)?;
    let range_offsets = deltas.checked_add(doubled)?;
    let end = range_offsets.checked_add(doubled)?;
    // `glyphIdArray` follows the arrays, and moves up by the bytes the segments left out held.
    let tail = subtable.get(arrays.end..)?;
    let moved_up = arrays.end.checked_sub(end)?;
    // not a repair: a width conversion that declines where the restated subtable would not fit
    // its `length` field; nothing is substituted.
    let new_length = u16::try_from(end.checked_add(tail.len())?).ok()?;
    let mut out = Vec::new();
    let push = |out: &mut Vec<u8>, value: u16| out.extend_from_slice(&value.to_be_bytes());
    push(&mut out, 4);
    push(&mut out, new_length);
    // `language`, as the source states it.
    push(&mut out, be16(subtable, 4)?);
    // not a repair: a count no larger than the source's, narrowed to its field's width; it
    // declines on overflow.
    push(&mut out, u16::try_from(doubled).ok()?);
    // not a repair: the search fields both `cmap` pages derive from the count, each narrowed to
    // its field's width, declining on overflow.
    for field in derived_search(u32::try_from(count).ok()?, 2) {
        // not a repair: as above.
        push(&mut out, u16::try_from(field).ok()?);
    }
    for (_, segment, _) in &kept {
        push(&mut out, segment.end);
    }
    // `reservedPad`, which both `cmap` pages give the value zero.
    push(&mut out, 0);
    for (_, _, first) in &kept {
        push(&mut out, *first);
    }
    for (_, segment, _) in &kept {
        push(&mut out, segment.delta);
    }
    for (place, (index, segment, first)) in kept.iter().enumerate() {
        let range_offset = if segment.range_offset == 0 {
            0
        } else {
            // The word the segment's new first code reached in the source, which must lie in
            // `glyphIdArray` with every word after it the segment reaches.
            let word = arrays.range_offsets.checked_add(index.checked_mul(2)?)?;
            let target = word
                .checked_add(usize::from(segment.range_offset / 2).checked_mul(2)?)?
                .checked_add(usize::from(first.checked_sub(segment.start)?).checked_mul(2)?)?;
            let last = target
                .checked_add(usize::from(segment.end.checked_sub(*first)?).checked_mul(2)?)?;
            if target < arrays.end || last.checked_add(2)? > length {
                return Some(Searched::Declined);
            }
            let moved = target.checked_sub(moved_up)?;
            let new_word = range_offsets.checked_add(place.checked_mul(2)?)?;
            match moved.checked_sub(new_word).map(u16::try_from) {
                Some(Ok(offset)) if offset > 0 => offset,
                _ => return Some(Searched::Declined),
            }
        };
        push(&mut out, range_offset);
    }
    out.extend_from_slice(tail);
    Some(Searched::Restated(out))
}

/// The first code of the 16 bits that `restated` maps through `read-fonts` to another glyph than
/// the text's search gives it in the format 4 subtable at `at` in `cmap`; `None` where every code
/// is answered alike. `read-fonts` answering no glyph is read as the missing glyph, 0, which is
/// what the text returns there.
pub(crate) fn first_code_searched_otherwise(
    cmap: &[u8],
    at: usize,
    restated: &[u8],
) -> Option<u32> {
    // not a repair: a subtable start past the table holds no segment, and the text's search
    // answers every code there with the missing glyph.
    let source = cmap.get(at..).unwrap_or_default();
    // not a repair: a restatement `read-fonts` cannot read maps every code to the missing glyph,
    // and the codes the source maps then refuse it.
    let read = Cmap4::read(FontData::new(restated)).ok();
    (0..=u16::MAX)
        .find(|&code| {
            let after = read
                .as_ref()
                .and_then(|subtable| subtable.map_codepoint(code))
                .map_or(0, skrifa::GlyphId::to_u32);
            u32::from(text_search(source, code)) != after
        })
        .map(u32::from)
}

/// `cmap` with the subtable at `at`, of the `length` it states, replaced by `subtable`: every byte
/// after it moved by the difference, and each encoding record's offset past it moved with it.
/// `None` where the stated subtable does not lie in the table or a record names a place inside
/// it other than its start.
pub(crate) fn with_subtable(cmap: &[u8], at: usize, subtable: &[u8]) -> Option<Vec<u8>> {
    let length = usize::from(be16(cmap, at.checked_add(2)?)?);
    let old_end = at.checked_add(length)?;
    let records = usize::from(be16(cmap, 2)?);
    let mut out = Vec::with_capacity(cmap.len());
    out.extend_from_slice(cmap.get(..at)?);
    out.extend_from_slice(subtable);
    out.extend_from_slice(cmap.get(old_end..)?);
    for index in 0..records {
        let field = 4usize.checked_add(index.checked_mul(8)?)?.checked_add(4)?;
        // not a repair: a width conversion that declines where the value does not fit; nothing is
        // substituted.
        let offset = usize::try_from(be32(cmap, field)?).ok()?;
        if offset > at && offset < old_end {
            return None;
        }
        if offset >= old_end {
            let moved = offset.checked_sub(length)?.checked_add(subtable.len())?;
            // not a repair: an offset narrowed to its field's width, declining on overflow.
            let moved = u32::try_from(moved).ok()?;
            out.get_mut(field..field.checked_add(4)?)?
                .copy_from_slice(&moved.to_be_bytes());
        }
    }
    Some(out)
}

/// The distinct subtable offsets `cmap`'s encoding records name, highest first, so that a
/// subtable restated in place moves none of those still to be read; `None` where a record cannot
/// be read.
pub(crate) fn subtables_from_the_end(cmap: &[u8]) -> Option<Vec<usize>> {
    let records = usize::from(be16(cmap, 2)?);
    let mut subtables = (0..records)
        .map(|index| {
            let field = 4usize.checked_add(index.checked_mul(8)?)?.checked_add(4)?;
            // not a repair: a width conversion that declines where the value does not fit.
            usize::try_from(be32(cmap, field)?).ok()
        })
        .collect::<Option<Vec<_>>>()?;
    subtables.sort_unstable_by(|one, other| other.cmp(one));
    subtables.dedup();
    Some(subtables)
}

/// `cmap` with every format 4 subtable at one of `sites` restated by the text's search and proved
/// code by code; `None` where one of them is not restated or answers a code otherwise.
pub(crate) fn cmap_searched(cmap: &[u8], sites: &[usize]) -> Option<Vec<u8>> {
    let mut sites = sites.to_vec();
    sites.sort_unstable_by(|one, other| other.cmp(one));
    let mut written = cmap.to_vec();
    for at in sites {
        let Searched::Restated(subtable) = searched_subtable(&written, at) else {
            return None;
        };
        if first_code_searched_otherwise(&written, at, &subtable).is_some() {
            return None;
        }
        written = with_subtable(&written, at, &subtable)?;
    }
    Some(written)
}

/// Every format 4 subtable of `cmap` that the text's search restates (ADR 8158), each proved code
/// by code; `None` where none is.
///
/// This is the code table's reading for drawing: a subtable whose segments overlap is read as the
/// text searches it, by every reader of the program after it. A subtable the module declines, or
/// whose restatement would answer a code otherwise, is left as the font states it, and `skrifa`'s
/// own reading of it stands.
pub(crate) fn repaired_cmap_search(cmap: &[u8]) -> Option<Vec<u8>> {
    let mut written = cmap.to_vec();
    let mut changed = false;
    for at in subtables_from_the_end(cmap)? {
        let Searched::Restated(subtable) = searched_subtable(&written, at) else {
            continue;
        };
        if first_code_searched_otherwise(&written, at, &subtable).is_some() {
            continue;
        }
        if let Some(spliced) = with_subtable(&written, at, &subtable) {
            written = spliced;
            changed = true;
        }
    }
    changed.then_some(written)
}

#[cfg(test)]
#[path = "cmap_search_tests.rs"]
pub(crate) mod tests;
