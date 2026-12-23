//! A Type 1 program's charstrings restated where Adobe Type 1 Font Format lets the restatement
//! keep every outline segment for segment (ADR 7445).
//!
//! [`super::conformance::charstrings::judge`] names each departure of a charstring from chapters
//! 6 and 8. Five kinds of them can be written out of a program without moving one point of one
//! outline, because what they break is not the outline:
//!
//! - **`hstem3` or `vstem3` against section 6.4's restrictions** (pages 53 and 54): zones of
//!   unequal outer widths or unequal centre spacing, or the command beside the one-stem form of
//!   its direction in one charstring. Each `x0 dx0 x1 dx1 x2 dx2 vstem3` is written as
//!   `x0 dx0 vstem x1 dx1 vstem x2 dx2 vstem`, the same three zones by the same numbers, and every
//!   such command of that direction in the program is written so, glyphs and `Subrs` alike,
//!   since a `Subrs` entry may serve glyphs that conform and glyphs that do not. Section 6.4 says
//!   what is lost: the three-stem form declares that "these stems and the counters between them
//!   will all be controlled", and the one-stem form declares the stems and nothing about the
//!   counters. That control is a hint — chapter 5's "declarative hints" are constraints for a
//!   rasterizer, and no command of the outline (section 6.4's path construction commands) reads
//!   it — so the outline stays the producer's, and the counter control the producer asked for
//!   with numbers the format does not let it ask with is gone. The caller states that out loud,
//!   from [`HintsRestated::stem_threes`]. The three zones are written only where they do not
//!   overlap, which section 6.4 requires of the one-stem form.
//! - **Bytes after the `endchar` that ends a glyph's charstring** (page 51: `endchar` "must be the
//!   last command in a character's outline definition"). No interpreter reads them, so removing
//!   them loses nothing; [`HintsRestated::trailing`] counts the glyphs.
//! - **A `Subrs` entry that finishes the glyph instead of returning** (ADR 7909). Chapter 8 (page
//!   67) has a charstring subroutine end with `return`; an entry whose last command is `endchar`,
//!   with at most a `return` after it that nothing reaches, ends the glyph from inside the call.
//!   Where every charstring that calls such an entry by a literal index calls it as its own last
//!   command, the entry is written ending with `return` in the `endchar`'s place and each glyph
//!   calling it gains the `endchar` after its call: the commands run in the order they ran, the
//!   one `return` between them aside, which moves nothing. An entry whose last command is a call
//!   of such an entry finishes the glyph the same way, and is written ending with `return` after
//!   that call. [`HintsRestated::returning`] counts the entries.
//! - **`vmoveto` or `hmoveto` inside a Flex sequence** (section 8.3, pages 75 to 77, gives every
//!   point of the sequence as an `rmoveto`; ADR 8022). Section 6.4 defines `dy vmoveto` as the
//!   move `0 dy rmoveto` makes and `dx hmoveto` as `dx 0 rmoveto`'s, so each is written as that
//!   `rmoveto`: the same point, given in the form the sequence reads. A sequence is the glyph's
//!   run from a call of `Subrs` 1 to the next call of `Subrs` 0, the entries section 8.4 fixes;
//!   a move of either kind there in a `Subrs` entry is left, and the caller refuses it.
//!   [`HintsRestated::flex_moves`] counts the moves.
//!
//! - **An accented glyph whose `hsbw` gives another left sidebearing than its base glyph's**
//!   (section 6.4, page 51: the `hsbw` beginning a `seac` glyph "must be the same as the
//!   corresponding command in the base character"; ADR 9183). Where the glyph's charstring is its
//!   `hsbw` and its `seac` alone, both glyphs open with `hsbw` and their widths agree, the glyph's
//!   `hsbw` is written with the base glyph's sidebearing, the value the section fixes, and `adx`
//!   with the difference added. A reader places the base glyph by the base glyph's own `hsbw`
//!   and the accent at `adx` plus the accented glyph's sidebearing past the origin (`read-fonts`
//!   and `FreeType` alike), so the sum it places the accent by is kept and every point lands where
//!   it landed. [`HintsRestated::seac_sidebearings`] counts the glyphs.
//!
//! Every other departure is left to the caller to refuse by name: an entry that runs out without
//! `return` or `endchar`, one called where commands follow the call, one reached only by an index
//! the charstring computes. A restated charstring keeps the
//! `lenIV` random bytes it opened with, so only its own bytes and the count before `RD` change
//! (section 2.4); the caller judges the whole program again and draws every glyph from both.

use std::collections::BTreeSet;

use std::collections::HashMap;

use super::glyphs_given::{Blob, blobs, charstring_closed, charstring_opened, number};
use crate::encoding::BaseEncoding;

/// Section 6.4: `hstem`, `vstem`, and the escaped `hstem3` and `vstem3`.
const HSTEM: u16 = 1;
const VSTEM: u16 = 3;
const VSTEM3: u16 = 0x0c01;
const HSTEM3: u16 = 0x0c02;
/// Pages 50 and 51: `endchar`, and `seac`, which ends a charstring as `endchar` does.
const ENDCHAR: u16 = 14;
const SEAC: u16 = 0x0c06;
/// Section 6.4: `vmoveto`, `rmoveto` and `hmoveto`.
const VMOVETO: u16 = 4;
const RMOVETO: u8 = 21;
const HMOVETO: u16 = 22;
/// Section 6.2: the number 0, in the one byte 139 encodes it as.
const ZERO: u8 = 139;
/// Section 8.4: the `Subrs` entries that open and close a Flex sequence.
const FLEX_OPENS: i64 = 1;
const FLEX_CLOSES: i64 = 0;
/// Section 6.4: `hsbw`.
const HSBW: u16 = 13;
/// Section 6.4 and chapter 8: `callsubr` and `return`.
const CALLSUBR: u16 = 10;
const RETURN: u16 = 11;
/// Section 6.2: the escape byte that opens a two-byte command.
const ESCAPE: u8 = 12;

/// Which restatements a program is given.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag asks for one restatement, independent of the others"
)]
pub(super) struct Wanted {
    /// Every `hstem3` written as three `hstem`s.
    pub(super) horizontal: bool,
    /// Every `vstem3` written as three `vstem`s.
    pub(super) vertical: bool,
    /// How the charstrings' ends are restated.
    pub(super) endings: Endings,
    /// Every `vmoveto` and `hmoveto` inside a glyph's Flex sequence written as an `rmoveto`.
    pub(super) flex_moves: bool,
    /// Every accented glyph's `hsbw` written with its base glyph's sidebearing.
    pub(super) seac_sidebearings: bool,
}

/// The restatements of where a charstring ends (section 6.4's `endchar`, chapter 8's `return`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Endings {
    /// Bytes after a glyph's `endchar` removed.
    pub(super) trailing: bool,
    /// Every `Subrs` entry that finishes the glyph written ending with `return`, and the
    /// `endchar` after each call of it.
    pub(super) returning: bool,
}

/// What a restatement changed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HintsRestated {
    /// The `hstem3` and `vstem3` commands written as three one-stem commands, each a request to
    /// control the counters between its stems (section 6.4) no longer stated.
    pub stem_threes: usize,
    /// The glyph charstrings whose bytes after `endchar` were removed.
    pub trailing: usize,
    /// The `Subrs` entries that finished the glyph, written ending with `return` (chapter 8).
    pub returning: usize,
    /// The `vmoveto` and `hmoveto` commands inside a Flex sequence written as `rmoveto`s
    /// (section 8.3), each the same point.
    pub flex_moves: usize,
    /// The accented glyphs whose `hsbw` was written with their base glyph's sidebearing and whose
    /// `seac` `adx` took the difference (section 6.4, page 51).
    pub seac_sidebearings: usize,
}

impl HintsRestated {
    /// Whether nothing was restated.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.stem_threes == 0
            && self.trailing == 0
            && self.returning == 0
            && self.flex_moves == 0
            && self.seac_sidebearings == 0
    }
}

/// The decrypted text after its random bytes, `text`, with its charstrings restated as `wanted`
/// says; `None` where a command to restate does not stand on six literal numbers or would write
/// overlapping zones, a move inside a Flex sequence does not stand on one literal number, a `Subrs` entry to end with `return` cannot be, or a charstring does not
/// decode.
pub(super) fn restated(text: &[u8], wanted: Wanted) -> Option<(Vec<u8>, HintsRestated)> {
    let (text, mut done) =
        if wanted.horizontal || wanted.vertical || wanted.endings.trailing || wanted.flex_moves {
            stems_restated(text, wanted)?
        } else {
            (text.to_vec(), HintsRestated::default())
        };
    let text = if wanted.endings.returning {
        let (text, returning) = returned(&text)?;
        done.returning = returning;
        text
    } else {
        text
    };
    if !wanted.seac_sidebearings {
        return Some((text, done));
    }
    let (text, seacs) = seacs_restated(&text)?;
    done.seac_sidebearings = seacs;
    Some((text, done))
}

/// `text` with each accented glyph's `hsbw` written with its base glyph's sidebearing, as the
/// module comment's fifth item says, and how many; `None` where a glyph's `seac` runs after
/// anything but a lone `hsbw`, or a charstring does not decode. A glyph
/// whose width is not its base glyph's, or whose base glyph does not open with `hsbw`, is left
/// as it is.
fn seacs_restated(text: &[u8]) -> Option<(Vec<u8>, usize)> {
    let found = blobs(text);
    let mut opened = Vec::with_capacity(found.len());
    for blob in &found {
        let (plain, leading) = charstring_opened(text.get(blob.data.clone())?, blob.len_iv)?;
        let parsed = items(plain.get(leading..)?)?;
        opened.push((plain, leading, parsed));
    }
    // Each glyph's `hsbw` operands, by name, where its charstring opens with one.
    let mut metrics: HashMap<&[u8], (i64, i64)> = HashMap::new();
    for (blob, (_, _, parsed)) in found.iter().zip(&opened) {
        if let (
            Some(name),
            [
                Item::Number(sbx, _),
                Item::Number(wx, _),
                Item::Command(HSBW, _),
                ..,
            ],
        ) = (&blob.name, parsed.as_slice())
        {
            metrics.insert(text.get(name.clone())?, (*sbx, *wx));
        }
    }
    let mut written = Vec::with_capacity(text.len());
    let mut from = 0;
    let mut count: usize = 0;
    for (blob, (plain, leading, parsed)) in found.iter().zip(&opened) {
        if !blob.glyph
            || !parsed
                .iter()
                .any(|item| matches!(item, Item::Command(SEAC, _)))
        {
            continue;
        }
        let [
            Item::Number(sbx, _),
            Item::Number(wx, _),
            Item::Command(HSBW, hsbw),
            Item::Number(asb, _),
            Item::Number(adx, _),
            Item::Number(_, ady),
            Item::Number(bchar, _),
            Item::Number(_, _),
            Item::Command(SEAC, _),
        ] = parsed.as_slice()
        else {
            return None;
        };
        // not a repair: a code past a byte names no StandardEncoding glyph (section 6.4), and the
        // program is left to the judgement that names it.
        let base = BaseEncoding::Standard.glyph_name(u8::try_from(*bchar).ok()?);
        // A width other than the base glyph's is the glyph's own advance, which no restatement
        // here moves: the glyph is left, and the judgement of what is written names it.
        let Some((base_sbx, base_wx)) = metrics.get(base.as_bytes()).copied() else {
            continue;
        };
        if base_wx != *wx || base_sbx == *sbx {
            continue;
        }
        let body = plain.get(*leading..)?;
        let moved = adx.checked_add(*sbx)?.checked_sub(base_sbx)?;
        let mut new_body = number_written(base_sbx)?;
        new_body.extend(number_written(*wx)?);
        new_body.extend_from_slice(body.get(hsbw.clone())?);
        new_body.extend(number_written(*asb)?);
        new_body.extend(number_written(moved)?);
        new_body.extend_from_slice(body.get(ady.start..)?);
        from = rewritten(
            text,
            from,
            (&blob.count, &blob.data),
            (plain.as_slice(), *leading, blob.len_iv),
            &new_body,
            &mut written,
        )?;
        count = count.saturating_add(1);
    }
    written.extend_from_slice(text.get(from..)?);
    Some((written, count))
}

/// [`restated`]'s stems and trailing bytes.
fn stems_restated(text: &[u8], wanted: Wanted) -> Option<(Vec<u8>, HintsRestated)> {
    let mut written = Vec::with_capacity(text.len().saturating_add(256));
    let mut done = HintsRestated::default();
    let mut from = 0;
    for Blob {
        count,
        data,
        glyph,
        len_iv,
        ..
    } in blobs(text)
    {
        let (plain, leading) = charstring_opened(text.get(data.clone())?, len_iv)?;
        let body = plain.get(leading..)?;
        let Some(new_body) = charstring_restated(body, glyph, wanted, &mut done)? else {
            continue;
        };
        from = rewritten(
            text,
            from,
            (&count, &data),
            (plain.as_slice(), leading, len_iv),
            &new_body,
            &mut written,
        )?;
    }
    written.extend_from_slice(text.get(from..)?);
    Some((written, done))
}

/// Writes `text` from `from` up to the charstring at `data`, then the charstring as `new_body`
/// under its own `leading` bytes and encryption, with the count before `RD` it now takes
/// (section 2.4); the byte after the charstring, from which the caller copies on.
fn rewritten(
    text: &[u8],
    from: usize,
    (count, data): (&std::ops::Range<usize>, &std::ops::Range<usize>),
    (plain, leading, len_iv): (&[u8], usize, i64),
    new_body: &[u8],
    written: &mut Vec<u8>,
) -> Option<usize> {
    let mut new_plain = plain.get(..leading)?.to_vec();
    new_plain.extend_from_slice(new_body);
    let stored = charstring_closed(&new_plain, len_iv);
    written.extend_from_slice(text.get(from..count.start)?);
    written.extend_from_slice(stored.len().to_string().as_bytes());
    written.extend_from_slice(text.get(count.end..data.start)?);
    written.extend_from_slice(&stored);
    Some(data.end)
}

/// How a charstring's commands end, a `Subrs` entry's one trailing `return` set aside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ending {
    /// With `endchar`, the item at this place.
    Endchar(usize),
    /// With `callsubr` of a literal index, the call at this place.
    Calls(i64, usize),
    /// Otherwise.
    Other,
}

/// How `items` end; a trailing `return` is looked past in a `Subrs` entry, `subr`.
fn ending(items: &[Item], subr: bool) -> Ending {
    #[cfg(test)]
    crate::cost::add("Subrs endings asked", 1);
    let last = match items.split_last() {
        Some((Item::Command(RETURN, _), rest)) if subr => rest.len().checked_sub(1),
        _ => items.len().checked_sub(1),
    };
    let Some(last) = last else {
        return Ending::Other;
    };
    match (
        last.checked_sub(1).and_then(|before| items.get(before)),
        items.get(last),
    ) {
        (_, Some(Item::Command(ENDCHAR, _))) => Ending::Endchar(last),
        (Some(Item::Number(index, _)), Some(Item::Command(CALLSUBR, _))) => {
            Ending::Calls(*index, last)
        }
        _ => Ending::Other,
    }
}

/// `text` with every `Subrs` entry that finishes the glyph written ending with `return`, and
/// `endchar` after each glyph's call of one, as the module comment's fourth item says; with how
/// many entries. `None` where no entry finishes the glyph, a charstring does not decode, or one
/// calls such an entry by a literal index anywhere but as its last command.
fn returned(text: &[u8]) -> Option<(Vec<u8>, usize)> {
    let found = blobs(text);
    let mut opened = Vec::with_capacity(found.len());
    for blob in &found {
        let (plain, leading) = charstring_opened(text.get(blob.data.clone())?, blob.len_iv)?;
        let parsed = items(plain.get(leading..)?)?;
        opened.push((plain, leading, parsed));
    }
    // An entry ending with a call of one that finishes the glyph finishes it too: followed from
    // the entries that state `endchar` back along the calls, so that each entry is asked how it
    // ends once.
    let mut finishing = BTreeSet::new();
    let mut found_finishing = Vec::new();
    let mut callers: HashMap<i64, Vec<i64>> = HashMap::new();
    for (blob, (_, _, parsed)) in found.iter().zip(&opened) {
        let Some(index) = blob.subr.filter(|_| !blob.glyph) else {
            continue;
        };
        match ending(parsed, true) {
            Ending::Endchar(_) => found_finishing.push(index),
            Ending::Calls(called, _) => callers.entry(called).or_default().push(index),
            Ending::Other => {}
        }
    }
    while let Some(index) = found_finishing.pop() {
        if finishing.insert(index)
            && let Some(calling) = callers.remove(&index)
        {
            found_finishing.extend(calling);
        }
    }
    if finishing.is_empty() {
        return None;
    }
    let mut written = Vec::with_capacity(text.len().saturating_add(found.len()));
    let mut from = 0;
    let mut returning = 0usize;
    for (blob, (plain, leading, parsed)) in found.iter().zip(&opened) {
        let entry = blob.subr.filter(|_| !blob.glyph);
        let ends = ending(parsed, entry.is_some());
        // A call of a finishing entry anywhere but last leaves commands after it that ran never
        // and would run now.
        let last_call = match ends {
            Ending::Calls(_, at) => Some(at),
            Ending::Endchar(_) | Ending::Other => None,
        };
        for (at, pair) in parsed.windows(2).enumerate() {
            if let [Item::Number(called, _), Item::Command(CALLSUBR, _)] = pair
                && finishing.contains(called)
                && last_call != at.checked_add(1)
            {
                return None;
            }
        }
        let body = plain.get(*leading..)?;
        let new_body = match (entry, ends) {
            (Some(index), Ending::Endchar(at)) if finishing.contains(&index) => {
                let Item::Command(_, range) = parsed.get(at)? else {
                    return None;
                };
                [body.get(..range.start)?, &[byte(RETURN)?]].concat()
            }
            (Some(index), Ending::Calls(_, at)) if finishing.contains(&index) => {
                let Item::Command(_, range) = parsed.get(at)? else {
                    return None;
                };
                [body.get(..range.end)?, &[byte(RETURN)?]].concat()
            }
            (None, Ending::Calls(called, _)) if blob.glyph && finishing.contains(&called) => {
                [body, &[byte(ENDCHAR)?]].concat()
            }
            _ => continue,
        };
        if entry.is_some() {
            returning = returning.saturating_add(1);
        }
        from = rewritten(
            text,
            from,
            (&blob.count, &blob.data),
            (plain.as_slice(), *leading, blob.len_iv),
            &new_body,
            &mut written,
        )?;
    }
    written.extend_from_slice(text.get(from..)?);
    Some((written, returning))
}

/// `value` in section 6.2's encoding; `None` past the 32-bit integers it encodes.
fn number_written(value: i64) -> Option<Vec<u8>> {
    // not a repair: a charstring number is a 32-bit integer (section 6.2), so a value past one is
    // a glyph this module leaves unwritten.
    i32::try_from(value).ok().map(number)
}

/// A one-byte command's byte (section 6.2: commands 0 to 31 but the escape are one byte).
fn byte(command: u16) -> Option<u8> {
    // not a repair: only `return` and `endchar`, 11 and 14, are asked, and each fits a byte.
    u8::try_from(command).ok()
}

/// A number or command of a charstring, by byte range (section 6.2).
#[derive(Debug, Clone, PartialEq, Eq)]
enum Item {
    Number(i64, std::ops::Range<usize>),
    Command(u16, std::ops::Range<usize>),
}

/// The charstring's numbers and commands, in order; `None` where its last one is cut short.
///
/// Every number is a byte's value or a 32-bit integer widened to 64 bits, so the saturating
/// forms state a bound they never reach.
fn items(body: &[u8]) -> Option<Vec<Item>> {
    let mut found = Vec::new();
    let mut at = 0usize;
    while let Some(&first) = body.get(at) {
        let (item, length) = match first {
            ESCAPE => (
                Item::Command(0x0c00 | u16::from(*body.get(at.checked_add(1)?)?), 0..0),
                2,
            ),
            0..=11 | 13..=31 => (Item::Command(u16::from(first), 0..0), 1),
            32..=246 => (Item::Number(i64::from(first).saturating_sub(139), 0..0), 1),
            247..=250 => {
                let next = i64::from(*body.get(at.checked_add(1)?)?);
                (
                    Item::Number(
                        (i64::from(first).saturating_sub(247))
                            .saturating_mul(256)
                            .saturating_add(next)
                            .saturating_add(108),
                        0..0,
                    ),
                    2,
                )
            }
            251..=254 => {
                let next = i64::from(*body.get(at.checked_add(1)?)?);
                (
                    Item::Number(
                        (251_i64.saturating_sub(i64::from(first)))
                            .saturating_mul(256)
                            .saturating_sub(next)
                            .saturating_sub(108),
                        0..0,
                    ),
                    2,
                )
            }
            255 => {
                let bytes = body.get(at.checked_add(1)?..at.checked_add(5)?)?;
                // not a repair: `get` took exactly four bytes, so the conversion always succeeds.
                let value = i32::from_be_bytes(bytes.try_into().ok()?);
                (Item::Number(i64::from(value), 0..0), 5)
            }
        };
        let end = at.checked_add(length)?;
        if end > body.len() {
            return None;
        }
        found.push(match item {
            Item::Number(value, _) => Item::Number(value, at..end),
            Item::Command(command, _) => Item::Command(command, at..end),
        });
        at = end;
    }
    Some(found)
}

/// `body` restated, `Ok(None)` where nothing in it is; `None` where a command to restate cannot
/// be.
#[expect(
    clippy::option_option,
    reason = "the outer `None` refuses the program, the inner one leaves this charstring as it is"
)]
fn charstring_restated(
    body: &[u8],
    glyph: bool,
    wanted: Wanted,
    done: &mut HintsRestated,
) -> Option<Option<Vec<u8>>> {
    let items = items(body)?;
    let mut written = Vec::with_capacity(body.len().saturating_add(8));
    let mut operands: Vec<(i64, std::ops::Range<usize>)> = Vec::new();
    let mut changed = false;
    let mut in_flex = false;
    for item in &items {
        match item {
            Item::Number(value, range) => {
                operands.push((*value, range.clone()));
                written.extend_from_slice(body.get(range.clone())?);
            }
            Item::Command(command, range) => {
                let one = match *command {
                    HSTEM3 if wanted.horizontal => Some(HSTEM),
                    VSTEM3 if wanted.vertical => Some(VSTEM),
                    _ => None,
                };
                let moved =
                    matches!(*command, VMOVETO | HMOVETO) && glyph && in_flex && wanted.flex_moves;
                if moved {
                    let [(_, operand)] = operands.as_slice() else {
                        return None;
                    };
                    if *command == VMOVETO {
                        // `dy vmoveto` is `0 dy rmoveto`: the 0 goes in front of the operand.
                        written.truncate(written.len().checked_sub(operand.len())?);
                        written.push(ZERO);
                        written.extend_from_slice(body.get(operand.clone())?);
                    } else {
                        written.push(ZERO);
                    }
                    written.push(RMOVETO);
                    done.flex_moves = done.flex_moves.saturating_add(1);
                    changed = true;
                } else if let Some(one) = one {
                    let [a, b, c] = three_zones(&operands)?;
                    // The six numbers were written as read; the command goes after each pair.
                    let first = operands.first()?.1.start;
                    written.truncate(written.len().checked_sub(range.start.checked_sub(first)?)?);
                    for pair in [a, b, c] {
                        written.extend_from_slice(body.get(pair)?);
                        // not a repair: `hstem` and `vstem` are the one-byte commands 1 and 3.
                        written.push(u8::try_from(one).ok()?);
                    }
                    done.stem_threes = done.stem_threes.saturating_add(1);
                    changed = true;
                } else {
                    written.extend_from_slice(body.get(range.clone())?);
                }
                if *command == CALLSUBR {
                    match operands.last() {
                        Some((FLEX_OPENS, _)) => in_flex = true,
                        Some((FLEX_CLOSES, _)) => in_flex = false,
                        _ => {}
                    }
                }
                operands.clear();
                if matches!(*command, ENDCHAR | SEAC)
                    && glyph
                    && wanted.endings.trailing
                    && range.end < body.len()
                {
                    done.trailing = done.trailing.saturating_add(1);
                    return Some(Some(written));
                }
            }
        }
    }
    Some(changed.then_some(written))
}

/// The byte ranges of the three `z dz` pairs a three-stem command's six literal operands state,
/// in the order written; `None` where the operands are not six numbers, or where two of the
/// zones overlap, which section 6.4 forbids of the one-stem commands they are written as.
fn three_zones(operands: &[(i64, std::ops::Range<usize>)]) -> Option<[std::ops::Range<usize>; 3]> {
    let [(a, ra), (da, _), (b, rb), (db, _), (c, rc), (dc, rdc)] = operands else {
        return None;
    };
    let mut zones = [
        (*a, a.saturating_add(*da)),
        (*b, b.saturating_add(*db)),
        (*c, c.saturating_add(*dc)),
    ]
    .map(|(edge, other)| (edge.min(other), edge.max(other)));
    zones.sort_unstable();
    let [low, mid, high] = zones;
    if low.1 >= mid.0 || mid.1 >= high.0 {
        return None;
    }
    let pair_end = |next: &std::ops::Range<usize>| next.start;
    Some([
        ra.start..pair_end(rb),
        rb.start..pair_end(rc),
        rc.start..rdc.end,
    ])
}

#[cfg(test)]
mod tests {
    use super::super::glyphs_given::number;
    use super::{CALLSUBR, ENDCHAR, returned};

    /// Which `Subrs` entries finish a glyph is found along the calls, each entry asked
    /// once, however long the chain of entries that end by calling the next.
    #[test]
    fn a_chain_of_finishing_entries_is_followed_once() {
        let length = 5000i32;
        let byte = |command: u16| u8::try_from(command).expect("a one-byte command");
        // Unencrypted charstrings (section 5.12's negative `lenIV`), entry n calling entry n + 1.
        let mut text = b"/lenIV -1 def /Subrs 5000 array\n".to_vec();
        for index in 0..length {
            let body = if index.saturating_add(1) == length {
                vec![byte(ENDCHAR)]
            } else {
                let mut body = number(index.saturating_add(1));
                body.push(byte(CALLSUBR));
                body
            };
            text.extend(format!("dup {index} {} RD ", body.len()).into_bytes());
            text.extend(body);
            text.extend(b" NP\n");
        }
        let (written, asked) = crate::cost::of("Subrs endings asked", || returned(&text));
        assert_eq!(written.map(|(_, count)| count), Some(5000));
        assert!(
            (5_000..=10_000).contains(&asked),
            "{asked} endings asked of 5 000 entries"
        );
    }
}
