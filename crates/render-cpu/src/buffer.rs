//! The processor's buffers, reserved before they are written (review 2476, C04; ADR 8564).
//!
//! `tiny-skia` makes a pixmap with `vec![0; len]`, which aborts the process where the memory cannot
//! be had; its `None` covers only a zero side or a byte count past `usize`. A target whose sides
//! are each under `pdf_render::MAX_EXTENT` can still ask for 2^50 bytes, so every buffer here is
//! reserved with `try_reserve_exact` first and handed to `tiny-skia` whole, and a reservation the
//! system refuses is [`CpuRasterError::Allocation`].
//!
//! **The zeroes are written here rather than left to the allocator**, and that costs nothing
//! measurable: a zeroed allocation's pages are zeroed by the kernel when first touched, and every
//! page of a target is touched by the passes that finish it. Allocating, filling and touching
//! every 64th byte measured 4.7 ms against 4.7 ms for `vec![0; len]` at 1192 × 1684, and 30.7 ms
//! against 30.8 ms at 3840 × 2160 (200 repetitions each, release build, this machine).

use crate::CpuRasterError;

/// A clear `width` × `height` pixmap.
///
/// # Errors
///
/// [`CpuRasterError::Misplaced`] for a zero side, and [`CpuRasterError::Allocation`] where the
/// buffer cannot be reserved.
pub(crate) fn pixmap(width: u32, height: u32) -> Result<tiny_skia::Pixmap, CpuRasterError> {
    let size = tiny_skia::IntSize::from_wh(width, height)
        .ok_or(CpuRasterError::Misplaced { width, height })?;
    tiny_skia::Pixmap::from_vec(zeroes(width, height, 4)?, size)
        .ok_or(CpuRasterError::Misplaced { width, height })
}

/// A clear `width` × `height` mask.
///
/// # Errors
///
/// As [`pixmap`].
pub(crate) fn mask(width: u32, height: u32) -> Result<tiny_skia::Mask, CpuRasterError> {
    let size = tiny_skia::IntSize::from_wh(width, height)
        .ok_or(CpuRasterError::Misplaced { width, height })?;
    tiny_skia::Mask::from_vec(zeroes(width, height, 1)?, size)
        .ok_or(CpuRasterError::Misplaced { width, height })
}

/// `width` × `height` samples of `per_pixel` bytes, every one zero, reserved before they are
/// written.
fn zeroes(width: u32, height: u32, per_pixel: usize) -> Result<Vec<u8>, CpuRasterError> {
    let refused = || CpuRasterError::Allocation { width, height };
    let length = usize::try_from(width)
        .ok()
        .and_then(|width| width.checked_mul(usize::try_from(height).ok()?))
        .and_then(|pixels| pixels.checked_mul(per_pixel))
        .ok_or_else(refused)?;
    let mut data = Vec::new();
    data.try_reserve_exact(length).map_err(|_| refused())?;
    data.resize(length, 0);
    Ok(data)
}

/// The bytes of a `width` × `height` pixmap, for the message that says what was refused; wide
/// enough that no pair of sides overflows it.
pub(crate) fn bytes(width: u32, height: u32) -> u128 {
    u128::from(width)
        .saturating_mul(u128::from(height))
        .saturating_mul(4)
}

#[cfg(test)]
mod tests {
    use pdf_render::{DisplayList, Rasterizer, Size, TargetSpec, Transform};

    use crate::{CpuRasterError, CpuRasterizer};

    /// **A target that fits each side and not memory is refused by name** (review 2476, C04):
    /// 2^24 × 2^24 is under `MAX_EXTENT` on both sides and asks for 2^50 bytes, more than any
    /// address space holds. Before, `tiny-skia` was asked for it and the process aborted inside
    /// `vec!`.
    #[test]
    fn a_target_past_what_can_be_reserved_is_refused_by_name() {
        let side = pdf_render::MAX_EXTENT;
        let list = DisplayList::new(Size {
            width: 612.0,
            height: 792.0,
        });
        let target = TargetSpec {
            width: side,
            height: side,
            transform: Transform::IDENTITY,
        };
        let refused = CpuRasterizer::new().rasterize(&list, target);
        assert_eq!(
            refused.as_ref().err(),
            Some(&CpuRasterError::Allocation {
                width: side,
                height: side,
            }),
            "the target is refused as an allocation"
        );
        let said = refused
            .err()
            .map_or_else(String::new, |error| error.to_string());
        assert!(
            said.contains(&(1_u128 << 50).to_string()),
            "the message names the bytes refused: {said}"
        );
    }

    /// An empty side is the backend's own defect, never an allocation.
    #[test]
    fn an_empty_side_is_misplaced_not_unallocated() {
        assert_eq!(
            super::pixmap(0, 4).err(),
            Some(CpuRasterError::Misplaced {
                width: 0,
                height: 4
            })
        );
        assert_eq!(super::mask(3, 2).map(|mask| mask.data().len()), Ok(6));
    }
}
