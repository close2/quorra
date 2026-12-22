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
//! whose range holds the code, and may land on a later one. [`TextSearch`] is the text's search,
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
//! # What it may cost
//!
//! The codes are asked in rising order, so the source's segments are walked once beside them
//! ([`TextSearch`]). A `cmap` may name 65 535 places as subtables, overlapping as they like, so
//! everything one program's `cmap` is read for here is charged to one [`Work`], and past it
//! nothing is restated: the font's own table stands, and the caller says the bound was met (ADR
//! 9559).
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

/// The most steps one program's `cmap` is given, each a segment read or a code asked.
///
/// One proof costs 65 536 codes and four walks of at most 8 189 segments, so this is room for some
/// twenty full subtables; a font states a handful, and all but one or two of those are read as stated,
/// which costs two walks of their segments.
pub(crate) const MOST_STEPS: u64 = 1 << 21;

/// The codes a proof asks.
const CODES: usize = 1 << 16;

/// What is left of [`MOST_STEPS`] for one program's `cmap`, shared by every reading of it that a
/// repair or a restatement makes.
#[derive(Debug)]
pub(crate) struct Work {
    left: u64,
}

/// One program's `cmap` asked for more than [`MOST_STEPS`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WorkSpent;

impl Work {
    /// The whole of [`MOST_STEPS`].
    pub(crate) const fn new() -> Self {
        Self { left: MOST_STEPS }
    }

    /// Charges `steps`, refused where fewer are left; what is refused leaves nothing for the next.
    pub(crate) fn spend(&mut self, steps: usize) -> Result<(), WorkSpent> {
        // not a repair: a count past `u64` is past every bound, and is refused as such.
        let left = u64::try_from(steps)
            .ok()
            .and_then(|steps| self.left.checked_sub(steps));
        self.left = left.unwrap_or(0);
        left.map(|_| ()).ok_or(WorkSpent)
    }
}

/// How many segments the format 4 subtable at `at` in `cmap` states; none where it is no such
/// subtable.
pub(crate) fn segments_stated(cmap: &[u8], at: usize) -> usize {
    if be16(cmap, at) != Some(4) {
        return 0;
    }
    at.checked_add(6)
        .and_then(|field| be16(cmap, field))
        .map_or(0, |doubled| usize::from(doubled / 2))
}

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
    #[cfg(test)]
    crate::cost::add("cmap segments read", segments.len());
    Some(Arrays {
        segments,
        range_offsets,
        end,
    })
}

/// The text's search over the format 4 subtable `subtable` starts, asked codes that do not fall:
/// a segment that ends below one code ends below every later one, so the first segment reaching a
/// code is looked for from the first that reached the code before it.
pub(crate) struct TextSearch<'s> {
    subtable: &'s [u8],
    /// The subtable's arrays; `None` where they do not lie in the bytes, which maps nothing.
    arrays: Option<Arrays>,
    /// The first segment whose `endCode` reached the last code asked.
    reached: usize,
}

impl<'s> TextSearch<'s> {
    /// The search over the subtable `subtable` starts, read to the end of the bytes given as
    /// `read-fonts` does.
    pub(crate) fn new(subtable: &'s [u8]) -> Self {
        Self {
            subtable,
            arrays: arrays(subtable),
            reached: 0,
        }
    }

    /// The glyph the text's search gives `code`, which is no lower than the code asked before it:
    /// 0, the missing glyph, where the first segment whose `endCode` reaches the code starts after
    /// it, where none reaches it, or where the `glyphIdArray` word its `idRangeOffset` names is
    /// not in the bytes.
    ///
    /// The text's address is "`*(idRangeOffset[i]/2 + (c - startCode[i]) + &idRangeOffset[i])`",
    /// and a word read there other than 0 has `idDelta` added to it modulo 65536.
    pub(crate) fn glyph(&mut self, code: u16) -> u16 {
        // not a repair: a subtable whose arrays do not lie in its bytes maps nothing, which is the
        // missing glyph the text returns for a code no segment reaches.
        self.read(code).unwrap_or(0)
    }

    /// [`Self::glyph`], `None` where a word it reads is not in the bytes.
    fn read(&mut self, code: u16) -> Option<u16> {
        let arrays = self.arrays.as_ref()?;
        let segment = loop {
            let segment = arrays.segments.get(self.reached)?;
            #[cfg(test)]
            crate::cost::add("cmap segments read", 1);
            if segment.end >= code {
                break segment;
            }
            self.reached = self.reached.checked_add(1)?;
        };
        if segment.start > code {
            return Some(0);
        }
        if segment.range_offset == 0 {
            return Some(code.wrapping_add(segment.delta));
        }
        let word = arrays
            .range_offsets
            .checked_add(self.reached.checked_mul(2)?)?;
        let address = word
            .checked_add(usize::from(segment.range_offset / 2).checked_mul(2)?)?
            .checked_add(usize::from(code.checked_sub(segment.start)?).checked_mul(2)?)?;
        let glyph = be16(self.subtable, address)?;
        Some(if glyph == 0 {
            0
        } else {
            glyph.wrapping_add(segment.delta)
        })
    }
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
    let mut source = TextSearch::new(cmap.get(at..).unwrap_or_default());
    // not a repair: a restatement `read-fonts` cannot read maps every code to the missing glyph,
    // and the codes the source maps then refuse it.
    let read = Cmap4::read(FontData::new(restated)).ok();
    (0..=u16::MAX)
        .find(|&code| {
            let after = read
                .as_ref()
                .and_then(|subtable| subtable.map_codepoint(code))
                .map_or(0, skrifa::GlyphId::to_u32);
            u32::from(source.glyph(code)) != after
        })
        .map(u32::from)
}

/// What restating one format 4 subtable by the text's search came to.
pub(crate) enum Proved {
    /// Restated, and every code reads the glyph the text's search gives it in the source.
    Alike(Vec<u8>),
    /// Restated, and this code reads another glyph.
    Otherwise(u32),
    /// Read as stated, or declined ([`Searched`]).
    Unrestated,
}

/// The subtable at `at` in `cmap` restated by the text's search and proved code by code, both
/// charged to `work`.
pub(crate) fn proved(cmap: &[u8], at: usize, work: &mut Work) -> Result<Proved, WorkSpent> {
    let segments = segments_stated(cmap, at);
    // Once to derive what the text's search reaches, once to compare it with what is stated.
    work.spend(segments.saturating_mul(2))?;
    let Searched::Restated(subtable) = searched_subtable(cmap, at) else {
        return Ok(Proved::Unrestated);
    };
    // Each code is asked of a walk that passes each segment once, after one reading of them.
    work.spend(CODES.saturating_add(segments.saturating_mul(2)))?;
    Ok(match first_code_searched_otherwise(cmap, at, &subtable) {
        Some(code) => Proved::Otherwise(code),
        None => Proved::Alike(subtable),
    })
}

/// `cmap` with each subtable `replaced` names, by where it starts and in ascending order, written
/// as the bytes beside it: one copy of the table, with every encoding record's offset moved by
/// what the subtables before it grew or shrank. `None` where a stated subtable does not lie in
/// the table after its records, or a record names a place inside one other than its start.
pub(crate) fn with_subtables(cmap: &[u8], replaced: &[(usize, Vec<u8>)]) -> Option<Vec<u8>> {
    /// A replaced subtable's stated range, and what it and those before it took out and put in.
    struct Moved {
        at: usize,
        end: usize,
        taken: usize,
        given: usize,
    }

    let records = usize::from(be16(cmap, 2)?);
    let mut out = Vec::with_capacity(cmap.len());
    let mut moves: Vec<Moved> = Vec::with_capacity(replaced.len());
    // The records themselves are written below, so no subtable may start among them.
    let mut copied = 0usize;
    let mut free_from = 4usize.checked_add(records.checked_mul(8)?)?;
    let (mut taken, mut given) = (0usize, 0usize);
    for (at, subtable) in replaced {
        let length = usize::from(be16(cmap, at.checked_add(2)?)?);
        let end = at.checked_add(length)?;
        if *at < free_from {
            return None;
        }
        out.extend_from_slice(cmap.get(copied..*at)?);
        out.extend_from_slice(subtable);
        taken = taken.checked_add(length)?;
        given = given.checked_add(subtable.len())?;
        moves.push(Moved {
            at: *at,
            end,
            taken,
            given,
        });
        (copied, free_from) = (end, end);
    }
    out.extend_from_slice(cmap.get(copied..)?);
    for index in 0..records {
        let field = 4usize.checked_add(index.checked_mul(8)?)?.checked_add(4)?;
        // not a repair: a width conversion that declines where the value does not fit; nothing is
        // substituted.
        let offset = usize::try_from(be32(cmap, field)?).ok()?;
        let before = moves.partition_point(|moved| moved.at < offset);
        let Some(last) = before.checked_sub(1).and_then(|last| moves.get(last)) else {
            continue;
        };
        if offset < last.end {
            return None;
        }
        let restated = offset.checked_sub(last.taken)?.checked_add(last.given)?;
        // not a repair: an offset narrowed to its field's width, declining on overflow.
        let restated = u32::try_from(restated).ok()?;
        out.get_mut(field..field.checked_add(4)?)?
            .copy_from_slice(&restated.to_be_bytes());
    }
    Some(out)
}

/// The distinct subtable offsets `cmap`'s encoding records name, in ascending order; `None` where a
/// record cannot be read.
pub(crate) fn subtable_offsets(cmap: &[u8]) -> Option<Vec<usize>> {
    let records = usize::from(be16(cmap, 2)?);
    let mut subtables = (0..records)
        .map(|index| {
            let field = 4usize.checked_add(index.checked_mul(8)?)?.checked_add(4)?;
            // not a repair: a width conversion that declines where the value does not fit.
            usize::try_from(be32(cmap, field)?).ok()
        })
        .collect::<Option<Vec<_>>>()?;
    subtables.sort_unstable();
    subtables.dedup();
    Some(subtables)
}

/// `cmap` with every format 4 subtable at one of `sites` restated by the text's search and proved
/// code by code; `None` where one of them is not restated or answers a code otherwise, or where
/// all of them pass one program's [`Work`].
pub(crate) fn cmap_searched(cmap: &[u8], sites: &[usize]) -> Option<Vec<u8>> {
    let mut sites = sites.to_vec();
    sites.sort_unstable();
    let mut work = Work::new();
    let mut replaced = Vec::with_capacity(sites.len());
    for at in sites {
        // not a repair: a restatement past its bound is not written, and the judge asked again
        // refuses the program by its departure.
        let Ok(Proved::Alike(subtable)) = proved(cmap, at, &mut work) else {
            return None;
        };
        replaced.push((at, subtable));
    }
    with_subtables(cmap, &replaced)
}

/// Every format 4 subtable of `cmap` that the text's search restates (ADR 8158), each proved code
/// by code; `None` where none is.
///
/// This is the code table's reading for drawing: a subtable whose segments overlap is read as the
/// text searches it, by every reader of the program after it. A subtable the module declines,
/// whose restatement would answer a code otherwise, or that another record names a place inside,
/// is left as the font states it, and `skrifa`'s own reading of it stands.
///
/// # Errors
///
/// [`WorkSpent`] where the subtables ask for more than `work` has left. Nothing is restated then,
/// not even the subtables proved before it: a repair that stopped partway would find more to do in
/// its own output.
pub(crate) fn repaired_cmap_search(
    cmap: &[u8],
    work: &mut Work,
) -> Result<Option<Vec<u8>>, WorkSpent> {
    let Some(offsets) = subtable_offsets(cmap) else {
        return Ok(None);
    };
    let mut replaced = Vec::new();
    for (index, &at) in offsets.iter().enumerate() {
        let next = index.checked_add(1).and_then(|next| offsets.get(next));
        let end = at
            .checked_add(2)
            .and_then(|field| be16(cmap, field))
            .and_then(|length| at.checked_add(usize::from(length)));
        if next.zip(end).is_some_and(|(next, end)| *next < end) {
            continue;
        }
        if let Proved::Alike(subtable) = proved(cmap, at, work)? {
            replaced.push((at, subtable));
        }
    }
    if replaced.is_empty() {
        return Ok(None);
    }
    Ok(with_subtables(cmap, &replaced))
}

#[cfg(test)]
#[path = "cmap_search_tests.rs"]
pub(crate) mod tests;
