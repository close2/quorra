//! The part of a large raster the page's boundary can show, kept in place of the whole.
//!
//! ISO 32000-2 §14.11.2.1, and it is a `shall`:
//!
//! > The crop box defines the region to which the contents of the page shall be clipped
//! > (cropped) when displayed or printed.
//!
//! A sample whose square lies wholly outside that region is therefore never shown, at any
//! magnification, by any backend: each applies the list's content clip
//! ([`pdf_render::DisplayList::content_clip`]) to everything it draws. A page whose boundary
//! shows a corner of a large image held the whole raster until it was dropped all the same.
//! `GHOSTSCRIPT-702872-0`'s crop box is 79 × 66 points of a 1428 × 2075-point map drawn as
//! thirteen 7 932 × 11 528 coverages, so it held 1.19 GB of samples to show 0.2 % of each (ADR
//! 6757). This module keeps the window of samples that can reach the region instead, with the
//! placement that puts that window where it lay in the whole.
//!
//! # What is kept, and why that is every sample a pixel inside the region reads
//!
//! The window is the samples whose squares meet the region's box mapped into the image's unit
//! square, widened by [`MARGIN`] on each side and cut to the grid. The margin holds the neighbour
//! a backend's filter between two samples reads beyond the last square the region meets, and the
//! rounding of the inverse placement in `f32`.
//!
//! **One thing changes that is not a sample, and it is a choice, not a clause's.** A backend that
//! draws an image smaller than its grid averages squares of samples counted from the grid's first
//! sample ([`pdf_render::Image::area_averaged`]); counted from the window's, the squares fall
//! elsewhere and a pixel may average a neighbouring set. §8.9.5 states how samples map onto the
//! unit square and nothing of how a device resamples them, so neither alignment is the clause's,
//! and the picture inside the region is the same image at the same place.
//!
//! # Where it applies
//!
//! Where it saves the most and costs nothing else (`Interpreter::draw_image` asks):
//!
//! - on a page's own list, which has a content clip, and outside a tiling pattern's cell, whose
//!   commands are copied to other places after they are made (`pdf_render::Cell`);
//! - on a raster past [`FLOOR`], which no cache of the page or the document keeps, so the window
//!   replaces the raster rather than adding a second copy beside it;
//! - where the window is at most half the raster: a smaller saving is not worth its copy;
//! - not under `Purpose::Print`, whose job may pass a `DCTDecode` image's own codestream through
//!   whole and match it to the samples by identity (ADR 4493).

use std::sync::Arc;

use pdf_render::{Image, Rect, Transform};

/// The rasters a window is taken of: those past what the page's raster cache keeps.
///
/// A raster under it may be held by `RasterCache` for the next `Do` of its stream, and by the
/// document's memo beside it, so a window would be a second copy rather than the only one. The two
/// budgets are equal by their own argument (`content::document_memo::MEMO_BUDGET`); a host that sets
/// the memo's larger keeps the whole raster there and the window costs its own bytes again, at most
/// half the raster's.
pub(crate) const FLOOR: usize = super::cache::RASTER_BUDGET;

/// Samples kept beyond the last square the region meets, on each side.
///
/// One for the neighbour a filter between two samples reads; one more for the inverse placement's
/// rounding, which in `f32` is about a ten-millionth of the grid's side.
const MARGIN: u64 = 2;

/// The window of `image` that `region` can show under `placement`, and the placement that puts
/// it where it lay; `None` where the image is kept whole.
///
/// `placement` maps the image's unit square into the space `region` is stated in (ISO 32000-2
/// §8.9.5.1: the sample in row `j` and column `i` covers `[i ÷ w, (i + 1) ÷ w]` across and
/// `[1 − (j + 1) ÷ h, 1 − j ÷ h]` up, the first row at the top). Kept whole: an image no larger
/// than [`FLOOR`], a placement with no inverse, an image the region does not meet, and a window
/// larger than half the grid.
#[must_use]
pub(crate) fn window(
    image: &Image,
    placement: Transform,
    region: Rect,
) -> Option<(Image, Transform)> {
    if image.data.len() <= FLOOR || !image.is_consistent() {
        return None;
    }
    let (columns, rows) = spans((image.width, image.height), placement, region)?;
    let samples = cut(image, columns, rows)?;
    // The window's unit square onto the part of the whole's it covers, then the whole's placement.
    Some((
        samples,
        within((columns, rows), (image.width, image.height)).then(placement),
    ))
}

/// What a page shows of an image it is about to decode: the placement of its unit square and the
/// boundary of the page's list, the two [`window`] reads (ADR 6941).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Seen {
    /// The image's unit square in the space `region` is stated in.
    pub(crate) placement: Transform,
    /// The page's boundary (`DisplayList::content_clip`).
    pub(crate) region: Rect,
}

/// The window [`window`] would cut from a raster on `grid` of [`ASKED_SAMPLE`] bytes a sample,
/// asked of the decode before the raster exists so that the whole never does (ADR 6941); `None`
/// where [`window`] would keep that raster whole.
///
/// The same arithmetic as [`window`]'s on the same grid, so a decode that keeps this window holds
/// the samples, and states the placement, that the cut of the whole decode would.
#[must_use]
pub(crate) fn asked(grid: (u32, u32), seen: Seen) -> Option<pdf_sandbox::Window> {
    let bytes = u64::from(grid.0)
        .saturating_mul(u64::from(grid.1))
        .saturating_mul(ASKED_SAMPLE);
    // not a repair: this crate's own budget, not the file's; past u64 it bounds nothing.
    if bytes <= u64::try_from(FLOOR).unwrap_or(u64::MAX) {
        return None;
    }
    let (columns, rows) = spans(grid, seen.placement, seen.region)?;
    // not a repair: spans inside a grid of u32 sides, so each fits; one that did not would be no
    // window, and the frame is decoded whole.
    Some(pdf_sandbox::Window {
        left: u32::try_from(columns.0).ok()?,
        top: u32::try_from(rows.0).ok()?,
        width: u32::try_from(columns.1.checked_sub(columns.0)?).ok()?,
        height: u32::try_from(rows.1.checked_sub(rows.0)?).ok()?,
    })
}

/// The bytes a sample of the raster [`asked`] sizes against [`FLOOR`]: a `DCTDecode` frame's four
/// (`SampleLayout::Rgba`), the most any layout holds. A grey frame the decode then writes one byte
/// a sample is cut too where its four-byte twin would be, which keeps every sample a pixel inside
/// the region reads, so only the bytes saved differ from [`window`]'s own threshold.
const ASKED_SAMPLE: u64 = 4;

/// The placement of `window` of a grid inside the grid's unit square: what puts a picture that
/// is that window where it lay in the whole.
#[must_use]
pub(crate) fn placed(window: pdf_sandbox::Window, grid: (u32, u32)) -> Transform {
    let columns = (
        u64::from(window.left),
        u64::from(window.left).saturating_add(u64::from(window.width)),
    );
    let rows = (
        u64::from(window.top),
        u64::from(window.top).saturating_add(u64::from(window.height)),
    );
    within((columns, rows), grid)
}

/// The columns and rows of a grid whose squares `region` meets under `placement`, widened by
/// [`MARGIN`]; `None` where the placement has no inverse, the region meets none, or they are more
/// than half the grid.
fn spans(
    (width, height): (u32, u32),
    placement: Transform,
    region: Rect,
) -> Option<((u64, u64), (u64, u64))> {
    let seen = region.mapped(placement.invert()?);
    let (width, height) = (u64::from(width), u64::from(height));
    let columns = span(seen.min.x, seen.max.x, width)?;
    let rows = span(1.0 - seen.max.y, 1.0 - seen.min.y, height)?;
    let kept = columns
        .1
        .saturating_sub(columns.0)
        .saturating_mul(rows.1.saturating_sub(rows.0));
    (kept.saturating_mul(2) <= width.saturating_mul(height)).then_some((columns, rows))
}

/// The part of the unit square `columns` and `rows` of a grid cover, as the transform that maps
/// a unit square onto it.
fn within((columns, rows): ((u64, u64), (u64, u64)), (width, height): (u32, u32)) -> Transform {
    let (width, height) = (u64::from(width), u64::from(height));
    let (left, top) = (as_f32(columns.0, width), as_f32(rows.0, height));
    let (across, down) = (
        as_f32(columns.1.saturating_sub(columns.0), width),
        as_f32(rows.1.saturating_sub(rows.0), height),
    );
    Transform::new(across, 0.0, 0.0, down, left, 1.0 - top - down)
}

/// The samples `[first, last)` along a side of `count` whose squares meet `[from, to]` of the unit
/// interval, widened by [`MARGIN`] and cut to the side; `None` where none meets it.
fn span(from: f32, to: f32, count: u64) -> Option<(u64, u64)> {
    if !(from.is_finite() && to.is_finite()) || to < 0.0 || from > 1.0 {
        return None;
    }
    let side = as_f64(count);
    let first = floor_sample(f64::from(from.max(0.0)) * side).saturating_sub(MARGIN);
    let last = ceil_sample(f64::from(to.min(1.0)) * side)
        .saturating_add(MARGIN)
        .min(count);
    (first < last).then_some((first, last))
}

/// The rows `rows` and columns `columns` of `image`, as an image of their own.
fn cut(image: &Image, columns: (u64, u64), rows: (u64, u64)) -> Option<Image> {
    let bytes = image.layout.bytes_per_sample();
    // not a repair: these are this reader's own counts, a window inside a consistent raster, and a
    // `None` keeps the raster whole rather than standing in for any value of the file.
    let stride = usize::try_from(image.width).ok()?.checked_mul(bytes)?;
    let from = usize::try_from(columns.0).ok()?.checked_mul(bytes)?;
    let to = usize::try_from(columns.1).ok()?.checked_mul(bytes)?;
    let (top, bottom) = (usize::try_from(rows.0).ok()?, usize::try_from(rows.1).ok()?);
    let mut data = Vec::with_capacity(
        to.checked_sub(from)?
            .checked_mul(bottom.checked_sub(top)?)?,
    );
    for row in image.data.chunks_exact(stride).take(bottom).skip(top) {
        data.extend_from_slice(row.get(from..to)?);
    }
    // not a repair: the window's sides, each under the raster's own `u32` side.
    Some(Image {
        width: u32::try_from(columns.1.checked_sub(columns.0)?).ok()?,
        height: u32::try_from(rows.1.checked_sub(rows.0)?).ok()?,
        data: Arc::new(data),
        layout: image.layout,
        interpolate: image.interpolate,
        sample_alpha: image.sample_alpha,
    })
}

/// `samples ÷ count` as a fraction of the unit square's side.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a fraction in [0, 1] to the precision of the transform it goes into, which is f32"
)]
fn as_f32(samples: u64, count: u64) -> f32 {
    (as_f64(samples) / as_f64(count)) as f32
}

/// A sample count as a float: exact, since a grid's side is under 2^32.
#[expect(
    clippy::cast_precision_loss,
    reason = "a grid's side or a part of it, under 2^32 and so exact in f64's 53 bits"
)]
fn as_f64(count: u64) -> f64 {
    count as f64
}

/// The sample whose square holds `at`, at `at ≥ 0`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "`at` is in [0, side] by the clamp in `span`, so its floor is a sample index"
)]
fn floor_sample(at: f64) -> u64 {
    at.floor() as u64
}

/// One past the sample whose square holds `at`, at `at ≥ 0`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "`at` is in [0, side] by the clamp in `span`, so its ceiling is a sample index"
)]
fn ceil_sample(at: f64) -> u64 {
    at.ceil() as u64
}

#[cfg(test)]
#[expect(
    clippy::arithmetic_side_effects,
    reason = "fixtures of a few thousand samples a side, built by the test"
)]
mod tests {
    use super::*;
    use pdf_render::{Point, SampleAlpha, SampleLayout};

    /// A one-byte image whose sample at column `i`, row `j` is `(i + 7 j) mod 251`, so that any
    /// misplaced row or column shows as a different byte.
    fn numbered(width: u32, height: u32) -> Image {
        let data = (0..height)
            .flat_map(|j| (0..width).map(move |i| u8::try_from((i + 7 * j) % 251).unwrap_or(0)))
            .collect();
        Image {
            width,
            height,
            data: Arc::new(data),
            layout: SampleLayout::Grey,
            interpolate: false,
            sample_alpha: SampleAlpha::Opacity,
        }
    }

    /// Past the floor: 10 240 × 8 192 one-byte samples is 83 886 080 bytes, over 64 MiB. Placed
    /// at 1 024 units a side, so every coordinate below is exact in `f32` and the window's edges
    /// are the arithmetic's, not its rounding's.
    const W: u32 = 10_240;
    const H: u32 = 8_192;

    #[test]
    fn a_window_keeps_the_samples_the_region_meets_where_they_lay() {
        let image = numbered(W, H);
        let placement = Transform::new(1024.0, 0.0, 0.0, 1024.0, 64.0, 64.0);
        // x in [256, 276] is u in [0.1875, 0.20703125], columns 1920..2120; y in [1068, 1088] is
        // v in [0.98046875, 1], rows 0..160 counted from the top. Two more on each open side.
        let region = Rect::from_corners(Point::new(256.0, 1068.0), Point::new(276.0, 1088.0));
        let (kept, moved) = window(&image, placement, region).expect("a window of 0.04 %");
        assert_eq!((kept.width, kept.height), (204, 162));
        let at =
            |image: &Image, i: u32, j: u32| image.data.get((j * image.width + i) as usize).copied();
        assert_eq!(at(&kept, 0, 0), at(&image, 1918, 0));
        assert_eq!(at(&kept, 203, 161), at(&image, 2121, 161));
        // And it lies where it lay: its corners land on the whole's sample edges.
        let near = |at: Point, x: f32, y: f32| (at.x - x).abs() < 1e-3 && (at.y - y).abs() < 1e-3;
        assert!(near(moved.apply(Point::new(0.0, 1.0)), 255.8, 1088.0));
        assert!(near(moved.apply(Point::new(1.0, 0.0)), 276.2, 1067.75));
    }

    #[test]
    fn an_image_under_the_floor_or_mostly_shown_or_not_met_is_kept_whole() {
        let placement = Transform::new(1024.0, 0.0, 0.0, 1024.0, 0.0, 0.0);
        let corner = Rect::from_corners(Point::new(0.0, 0.0), Point::new(8.0, 8.0));
        assert!(window(&numbered(4_000, 4_000), placement, corner).is_none());
        let most = Rect::from_corners(Point::new(0.0, 0.0), Point::new(1024.0, 700.0));
        assert!(window(&numbered(W, H), placement, most).is_none());
        let beside = Rect::from_corners(Point::new(1100.0, 0.0), Point::new(1110.0, 8.0));
        assert!(window(&numbered(W, H), placement, beside).is_none());
        let flat = Transform::new(1024.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        assert!(window(&numbered(W, H), flat, corner).is_none());
        assert!(window(&numbered(W, H), placement, corner).is_some());
    }

    #[test]
    fn a_turned_placement_keeps_the_rows_and_columns_its_box_meets() {
        let image = numbered(W, H);
        // A quarter turn: (u, v) lands at (1024 − 1024 v, 1024 u).
        let placement = Transform::new(0.0, 1024.0, -1024.0, 0.0, 1024.0, 0.0);
        let region = Rect::from_corners(Point::new(0.0, 0.0), Point::new(8.0, 8.0));
        let (kept, moved) = window(&image, placement, region).expect("a corner of a turned image");
        // y in [0, 8] is u in [0, 1/128], columns 0..80; x in [0, 8] is v in [127/128, 1], rows
        // 0..64 from the top.
        assert_eq!((kept.width, kept.height), (82, 66));
        let corner = moved.apply(Point::new(0.0, 1.0));
        assert!(corner.x.abs() < 1e-3 && corner.y.abs() < 1e-3, "{corner:?}");
    }
}
