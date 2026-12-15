//! A Type 1 program's charstrings restated where Adobe Type 1 Font Format lets the restatement
//! keep every outline segment for segment (ADR 7445).
//!
//! [`super::conformance::charstrings::judge`] names each departure of a charstring from chapters
//! 6 and 8. Two kinds of them can be written out of a program without moving one point of one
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
//!
//! Every other departure is left to the caller to refuse by name. A restated charstring keeps the
//! `lenIV` random bytes it opened with, so only its own bytes and the count before `RD` change
//! (section 2.4); the caller judges the whole program again and draws every glyph from both.

use super::glyphs_given::{Blob, blobs, charstring_closed, charstring_opened};

/// Section 6.4: `hstem`, `vstem`, and the escaped `hstem3` and `vstem3`.
const HSTEM: u16 = 1;
const VSTEM: u16 = 3;
const VSTEM3: u16 = 0x0c01;
const HSTEM3: u16 = 0x0c02;
/// Pages 50 and 51: `endchar`, and `seac`, which ends a charstring as `endchar` does.
const ENDCHAR: u16 = 14;
const SEAC: u16 = 0x0c06;
/// Section 6.2: the escape byte that opens a two-byte command.
const ESCAPE: u8 = 12;

/// Which restatements a program is given.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Wanted {
    /// Every `hstem3` written as three `hstem`s.
    pub(super) horizontal: bool,
    /// Every `vstem3` written as three `vstem`s.
    pub(super) vertical: bool,
    /// Bytes after a glyph's `endchar` removed.
    pub(super) trailing: bool,
}

/// What a restatement changed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HintsRestated {
    /// The `hstem3` and `vstem3` commands written as three one-stem commands, each a request to
    /// control the counters between its stems (section 6.4) no longer stated.
    pub stem_threes: usize,
    /// The glyph charstrings whose bytes after `endchar` were removed.
    pub trailing: usize,
}

impl HintsRestated {
    /// Whether nothing was restated.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.stem_threes == 0 && self.trailing == 0
    }
}

/// The decrypted text after its random bytes, `text`, with its charstrings restated as `wanted`
/// says; `None` where a command to restate does not stand on six literal numbers or would write
/// overlapping zones, or a charstring does not decode.
pub(super) fn restated(text: &[u8], wanted: Wanted) -> Option<(Vec<u8>, HintsRestated)> {
    let mut written = Vec::with_capacity(text.len().saturating_add(256));
    let mut done = HintsRestated::default();
    let mut from = 0;
    for Blob {
        count,
        data,
        glyph,
        len_iv,
    } in blobs(text)
    {
        let (plain, leading) = charstring_opened(text.get(data.clone())?, len_iv)?;
        let body = plain.get(leading..)?;
        let Some(new_body) = charstring_restated(body, glyph, wanted, &mut done)? else {
            continue;
        };
        let mut new_plain = plain.get(..leading)?.to_vec();
        new_plain.extend_from_slice(&new_body);
        let stored = charstring_closed(&new_plain, len_iv);
        written.extend_from_slice(text.get(from..count.start)?);
        written.extend_from_slice(stored.len().to_string().as_bytes());
        written.extend_from_slice(text.get(count.end..data.start)?);
        written.extend_from_slice(&stored);
        from = data.end;
    }
    written.extend_from_slice(text.get(from..)?);
    Some((written, done))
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
                if let Some(one) = one {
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
                operands.clear();
                if matches!(*command, ENDCHAR | SEAC)
                    && glyph
                    && wanted.trailing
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
