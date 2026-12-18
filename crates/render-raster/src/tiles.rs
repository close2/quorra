//! A target wider or taller than the adapter renders, drawn as tiles and stitched (ADR 1472).
//!
//! An adapter states a largest texture side — 16 384 on the machines this tree measures — and a
//! frame is one texture, so a target past it is refused by the device as a capability. The
//! window never asks for one: it draws a viewport, and a viewport is at most the window. What
//! does ask is [`pdf_render::Rasterizer::rasterize`]'s own contract, a raster of the whole target,
//! which the correctness gate asks of every page at the page's own scale — and a page of
//! 12 608 × 16 806 points (`issue19517.pdf`) is that at 1×.
//!
//! **A tile is the same page under a whole-pixel translation**, so it is the same picture: every
//! placement this backend makes is the target's transform followed by the tile's offset, and an
//! offset of whole device pixels moves no edge, sample or glyph phase relative to the pixel grid.
//! The post-passes [`crate::QuorraRasterizer`]'s `rasterize` runs over a readback — the four-
//! component pair, the curve and the cube, the crop, the medium, the transfer functions — run over
//! the stitched raster against the whole target, exactly as they do over one frame.
//!
//! **What the host holds is the stitched rasters and one tile.** Each tile is drawn, read back,
//! copied into its place and dropped before the next is drawn. For the device's picture alone that
//! is `width × height × 4` bytes plus one tile's readback — 0.99 GB for `issue19517.pdf`'s 847 MB
//! raster, measured. A page `finish` converts after drawing holds more rasters of the whole target
//! beside it, each stitched the same way: §11.4.7's black plane, one per §10.8.3 spot plane and
//! §11.7.5.2's shapes (review 2475, R09). The raster is reserved before the first tile, and a target whose raster
//! cannot be reserved is refused as [`QuorraRasterError::Allocation`] with its size, before any
//! tile is drawn; how large a target a caller may ask for is that caller's pixel budget
//! ([`pdf_render::TargetSpec::for_page`]), which the correctness gate sets at 2^28 pixels (ADR 1481).

use pdf_render::{TargetSpec, Transform};

use crate::{FrameCost, QuorraRasterError};

/// The smallest tile side considered, so that a device stating a tiny budget is still asked for
/// tiles worth a frame each.
const MIN_TILE_SIDE: u32 = 256;

/// `target` drawn by `draw_tile` in tiles no side of which exceeds what a device of `limits`
/// renders, stitched into one straight-alpha RGBA8 raster of the whole target.
///
/// # Errors
///
/// The first tile's refusal, as `draw_tile` gives it, or
/// [`QuorraRasterError::Allocation`] where the stitched raster cannot be held.
pub(crate) fn render_in_tiles(
    limits: raster_gpu::Limits,
    target: TargetSpec,
    cost: &mut FrameCost,
    mut draw_tile: impl FnMut(TargetSpec, &mut FrameCost) -> Result<Vec<u8>, QuorraRasterError>,
) -> Result<Vec<u8>, QuorraRasterError> {
    let side = tile_side(limits.max_target_size, limits.max_frame_bytes);
    let allocation = || QuorraRasterError::Allocation {
        width: target.width,
        height: target.height,
    };
    let row_bytes = usize::try_from(target.width)
        .ok()
        .and_then(|width| width.checked_mul(4))
        .ok_or_else(allocation)?;
    let bytes = usize::try_from(target.height)
        .ok()
        .and_then(|height| height.checked_mul(row_bytes))
        .ok_or_else(allocation)?;
    let mut stitched: Vec<u8> = Vec::new();
    stitched
        .try_reserve_exact(bytes)
        .map_err(|_| allocation())?;
    stitched.resize(bytes, 0);

    let mut top = 0;
    while top < target.height {
        let height = side.min(target.height.saturating_sub(top));
        let mut left = 0;
        while left < target.width {
            let width = side.min(target.width.saturating_sub(left));
            let tile = TargetSpec {
                width,
                height,
                transform: target
                    .transform
                    .then(Transform::translate(-device(left), -device(top))),
            };
            let mut tile_cost = FrameCost::default();
            let drawn = draw_tile(tile, &mut tile_cost);
            cost.add(tile_cost);
            copy_tile(
                &mut stitched,
                row_bytes,
                &drawn?,
                (left, top),
                (width, height),
            )?;
            left = left.saturating_add(width);
        }
        top = top.saturating_add(height);
    }
    Ok(stitched)
}

/// The side of a square tile: the largest power of two no greater than the adapter's side
/// limit whose RGBA target takes at most a quarter of the frame budget, leaving the rest to the
/// layers and coverage the page's own marks ask for. 8 192 on a 16 384-texel adapter with raster's
/// 2 GiB default, and 4 096 under 256 MiB (ADR 1823).
fn tile_side(max_side: u32, max_frame_bytes: u64) -> u32 {
    let mut side = MIN_TILE_SIDE;
    while let Some(next) = side.checked_mul(2) {
        let target_bytes = u64::from(next)
            .saturating_mul(u64::from(next))
            .saturating_mul(4);
        if next > max_side || target_bytes > max_frame_bytes / 4 {
            break;
        }
        side = next;
    }
    side.min(max_side.max(1))
}

/// Copies one `width` × `height` tile into the stitched raster at `(left, top)`.
///
/// # Errors
///
/// [`QuorraRasterError::Stitch`] where the tile is not `width × height × 4` bytes or a row of it
/// would land outside the raster. A tile is placed inside the target by construction, so either is
/// a defect of the tiled path, and it is said rather than left as zeroes in the picture (review
/// 2475, R09; ADR 8561).
fn copy_tile(
    stitched: &mut [u8],
    row_bytes: usize,
    tile: &[u8],
    (left, top): (u32, u32),
    (width, height): (u32, u32),
) -> Result<(), QuorraRasterError> {
    let refused = || QuorraRasterError::Stitch {
        left,
        top,
        width,
        height,
        bytes: tile.len(),
    };
    let bytes = |pixels: u32| (pixels as usize).saturating_mul(4);
    let tile_row = bytes(width);
    if tile_row == 0 || tile.len() != tile_row.saturating_mul(height as usize) {
        return Err(refused());
    }
    let start = bytes(left);
    for (row, pixels) in tile.chunks_exact(tile_row).enumerate() {
        let at = (top as usize)
            .saturating_add(row)
            .saturating_mul(row_bytes)
            .saturating_add(start);
        stitched
            .get_mut(at..at.saturating_add(tile_row))
            .ok_or_else(refused)?
            .copy_from_slice(pixels);
    }
    Ok(())
}

/// A pixel offset as a device coordinate.
#[expect(
    clippy::cast_precision_loss,
    reason = "an offset inside a target, below `pdf_render`'s extent bound of 2^24 and so exact \
              in f32"
)]
fn device(pixels: u32) -> f32 {
    pixels as f32
}

#[cfg(test)]
mod tests {
    use pdf_render::{TargetSpec, Transform};

    use super::{copy_tile, render_in_tiles, tile_side};
    use crate::{FrameCost, QuorraRasterError};

    /// The adapter this tree measures on, with raster's default frame budget, tiles at 4 096; a
    /// limit below that is the tile.
    #[test]
    fn a_tile_is_a_quarter_of_the_budget_within_the_limit() {
        assert_eq!(tile_side(16_384, 1 << 28), 4_096);
        assert_eq!(tile_side(2_048, 1 << 28), 2_048);
        assert_eq!(tile_side(16_384, 1 << 20), 256);
    }

    /// Two tiles side by side land at their own columns of one raster.
    #[test]
    fn tiles_are_stitched_at_their_offsets() {
        let mut stitched = vec![0_u8; 3 * 4 * 2];
        copy_tile(&mut stitched, 12, &[1; 2 * 4 * 2], (0, 0), (2, 2)).expect("in place");
        copy_tile(&mut stitched, 12, &[2; 4 * 2], (2, 0), (1, 2)).expect("in place");
        assert_eq!(&stitched[..12], &[1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2]);
        assert_eq!(&stitched[12..], &[1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2]);
    }

    /// **A tile one row short is an error, not zeroes** (review 2475, R09): before, `copy_tile`
    /// copied the rows it had and the stitched raster kept zeroes where the last row belonged.
    #[test]
    fn a_tile_one_row_short_is_said() {
        let limits = raster_gpu::Limits {
            max_target_size: 256,
            max_frame_bytes: 1 << 28,
            max_resource_bytes: 1 << 28,
            max_path_edges: 1 << 20,
            max_resident_bytes: 1 << 28,
            atlas_bytes: 1 << 24,
        };
        let target = TargetSpec {
            width: 300,
            height: 10,
            transform: Transform::IDENTITY,
        };
        let mut cost = FrameCost::default();
        let stitched = render_in_tiles(limits, target, &mut cost, |tile, _| {
            let rows = tile.height.saturating_sub(1) as usize;
            Ok(vec![255; (tile.width as usize) * 4 * rows])
        });
        assert!(
            matches!(stitched, Err(QuorraRasterError::Stitch { height: 10, .. })),
            "{:?}",
            stitched.map(|raster| raster.len())
        );
        assert!(
            copy_tile(&mut [0; 16], 8, &[1; 8], (1, 1), (2, 1)).is_err(),
            "a row past the raster's end"
        );
    }
}
