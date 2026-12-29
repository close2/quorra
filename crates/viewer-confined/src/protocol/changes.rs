//! Which part of a page's pixels is not what the last answer carried, so that a letter typed into a
//! page that crosses as pixels sends the letter and not the page (ADR 11199).
//!
//! # Why this exists, with the count
//!
//! A page whose marks are larger than its pixels crosses as pixels (ADR 0607), and every letter typed
//! into a field on it draws it again: `bug1815476.pdf` sent 2767 KiB for each, and sends
//! 5.5 KiB now (`doc/checks/confined-path.toml`, `key_kib`).
//!
//! # What it costs
//!
//! The confined process keeps the pixels it last sent, up to [`MOST_KEPT`], and reads both once to
//! compare them. They are the viewer's own while it shows them still, so what is held besides is one
//! picture between an edit and its answer. Without them there is only a digest to compare, and two
//! pictures of one digest would be a wrong page nobody could tell. The host writes the changed rows into a copy of the
//! pixels it holds, which is no more than reading them from the pipe was.

use pdf_render::Raster;

use super::error::ProtocolError;
use super::wire::{Reader, Writer};

/// The bytes of one pixel, RGBA.
const PIXEL: usize = 4;

/// How many rows are compared as one: a letter's change is a box a few bands high, and what changed at
/// the top of a page and at its foot are two boxes and not the page between them.
const BAND: usize = 16;

/// The most bytes of pixels kept to compare the next with, all pages together: a window of 3840 by 2160
/// pixels fits. Past it a page crosses whole each time, as every page did.
pub(crate) const MOST_KEPT: usize = 32 << 20;

/// A box of pixels that are others than before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Patch {
    x: usize,
    y: usize,
    width: usize,
    height: usize,
}

impl Patch {
    /// The bytes of its pixels.
    fn bytes(self) -> usize {
        self.width.saturating_mul(self.height).saturating_mul(PIXEL)
    }

    /// Where each of its rows stands in the bytes of a raster `across` pixels wide, or `None` where it
    /// has no such place. A box from the other side is held to the raster's own rows before it is asked.
    fn rows(self, across: usize) -> impl Iterator<Item = Option<std::ops::Range<usize>>> {
        (self.y..self.y.saturating_add(self.height)).map(move |row| {
            let start = row
                .checked_mul(across)?
                .checked_add(self.x)?
                .checked_mul(PIXEL)?;
            Some(start..start.checked_add(self.width.checked_mul(PIXEL)?)?)
        })
    }
}

/// The boxes in which `now` differs from `before`, at most one a band; none at all where the pixels are
/// the same. `None` where the two are not of one extent, or where the boxes are half the page or more
/// and it crosses whole instead.
pub(super) fn changed(before: &Raster, now: &Raster) -> Option<Vec<Patch>> {
    let extent = |raster: &Raster| (raster.width, raster.height, raster.format);
    if extent(before) != extent(now) || before.data.len() != now.data.len() {
        return None;
    }
    let row = usize::try_from(now.width).ok()?.checked_mul(PIXEL)?;
    let band = row.checked_mul(BAND)?;
    if band == 0 {
        return None;
    }
    let mut patches = Vec::new();
    let mut bytes = 0_usize;
    for (index, (old, new)) in before
        .data
        .chunks(band)
        .zip(now.data.chunks(band))
        .enumerate()
    {
        // The whole band first: nearly every one is the same, and this is one comparison of memory.
        if old == new {
            continue;
        }
        let Some(inside) = boxed(old, new, row) else {
            continue;
        };
        let patch = Patch {
            y: index.checked_mul(BAND)?.checked_add(inside.y)?,
            ..inside
        };
        bytes = bytes.saturating_add(patch.bytes());
        patches.push(patch);
    }
    (bytes < now.data.len() / 2 || patches.is_empty()).then_some(patches)
}

/// The smallest box round what differs between two bands of rows of `row` bytes.
fn boxed(old: &[u8], new: &[u8], row: usize) -> Option<Patch> {
    let mut rows: Option<(usize, usize)> = None;
    let mut columns: Option<(usize, usize)> = None;
    for (y, (one, other)) in old.chunks(row).zip(new.chunks(row)).enumerate() {
        let differs = |(one, other): (&[u8], &[u8])| one != other;
        let pixels = || one.chunks(PIXEL).zip(other.chunks(PIXEL));
        let Some(first) = pixels().position(differs) else {
            continue;
        };
        let last = pixels().rposition(differs).unwrap_or(first);
        rows = Some((rows.map_or(y, |(top, _)| top), y));
        columns = Some(columns.map_or((first, last), |(left, right)| {
            (left.min(first), right.max(last))
        }));
    }
    let ((top, bottom), (left, right)) = rows.zip(columns)?;
    Some(Patch {
        x: left,
        y: top,
        width: right.saturating_sub(left).saturating_add(1),
        height: bottom.saturating_sub(top).saturating_add(1),
    })
}

/// Writes the boxes, each with its pixels out of `now`.
pub(super) fn write(writer: &mut Writer, now: &Raster, patches: &[Patch]) {
    writer.usize(patches.len());
    let across = usize::try_from(now.width).unwrap_or(usize::MAX);
    for patch in patches {
        writer
            .usize(patch.x)
            .usize(patch.y)
            .usize(patch.width)
            .usize(patch.height);
        let mut pixels = Vec::new();
        for row in patch.rows(across).flatten() {
            pixels.extend_from_slice(now.data.get(row).unwrap_or_default());
        }
        writer.bytes(&pixels);
    }
}

/// Reads the boxes of [`write()`] into `pixels`, rows of a raster `width` by `height`.
///
/// The worker is the untrusted side: a box outside the raster, one of no pixels, or one whose bytes are
/// not its extent's is refused, and there are no more boxes than bands.
pub(super) fn read_over(
    reader: &mut Reader<'_>,
    pixels: &mut [u8],
    (width, height): (u32, u32),
) -> Result<(), ProtocolError> {
    const WHAT: &str = "the changed pixels of a page";
    let refused = |why: &'static str| ProtocolError::Unbuildable { what: WHAT, why };
    let across = usize::try_from(width).map_err(|_| refused("the raster is too wide"))?;
    let down = usize::try_from(height).map_err(|_| refused("the raster is too high"))?;
    // Each answers its bytes only because a table is of something.
    reader.list_of_at_most(WHAT, down.div_ceil(BAND), |reader| {
        let patch = Patch {
            x: reader.usize(WHAT)?,
            y: reader.usize(WHAT)?,
            width: reader.usize(WHAT)?,
            height: reader.usize(WHAT)?,
        };
        let ends = |from: usize, length: usize, most: usize| {
            length > 0 && from.checked_add(length).is_some_and(|end| end <= most)
        };
        if !ends(patch.x, patch.width, across) || !ends(patch.y, patch.height, down) {
            return Err(refused("a box is empty or outside the page's pixels"));
        }
        let bytes = reader.bytes(WHAT)?;
        if bytes.len() != patch.bytes() {
            return Err(refused("a box's bytes are not its extent's"));
        }
        for (row, from) in patch
            .rows(across)
            .zip(bytes.chunks(patch.width.saturating_mul(PIXEL)))
        {
            row.and_then(|row| pixels.get_mut(row))
                .ok_or_else(|| refused("a box is outside the page's pixels"))?
                .copy_from_slice(from);
        }
        Ok(bytes.len())
    })?;
    Ok(())
}
