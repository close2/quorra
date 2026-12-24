//! The interface every rasteriser backend implements.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::display_list::DisplayList;
use crate::geom::Transform;

/// Pixel layout of a [`Raster`].
///
/// **Deliberately not `#[non_exhaustive]`** (ADR 0247). A [`Raster`] is what `viewer-core` hands a
/// host inside `Rendered::Raster` and `Answer::Frame`, so this enum is part of that crate's
/// vocabulary whichever crate declares it — and `doc/ui-boundary.md` states the rule for that
/// vocabulary in one sentence: *"a new `Event` should fail to compile in every consumer"*.
/// `#[non_exhaustive]` buys the opposite. It forces a catch-all arm on `viewer-gtk`, on
/// `viewer-qt`, on `viewer-ui`'s software path and on `viewer-confined`'s wire format, each of
/// which would have to refuse an unknown layout at *runtime* — the best a Rust consumer can do, and
/// no help at all to a C consumer, which cannot fail to compile in anybody.
///
/// What it costs is stated rather than hidden: adding a second pixel layout here is a breaking
/// change for every consumer of `pdf-render`, and that is the intended price. A raster's bytes
/// mean something, and a consumer that has not been told what they mean must not composite them.
/// ADR 0247.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RasterFormat {
    /// Four bytes per pixel: red, green, blue, alpha, with straight alpha.
    ///
    /// Straight rather than premultiplied alpha is chosen because it is what both
    /// PNG encoding and the comparison harness expect, and converting once at the
    /// backend boundary is cheaper than converting on every comparison.
    Rgba8,
}

/// What to rasterise into, and at what resolution.
///
/// The transform is supplied separately from the [`DisplayList`] so that one display
/// list can be rendered at many scales — the zoom and pan case — and tiled across
/// several targets, without rebuilding it. Rebuilding a display list means
/// re-interpreting the content stream, which is the expensive part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TargetSpec {
    /// Output width in pixels.
    pub width: u32,
    /// Output height in pixels.
    pub height: u32,
    /// Maps page user space to target pixel space.
    ///
    /// This carries the device resolution, the flip from PDF's bottom-left origin to
    /// the top-left origin of a raster, and any tile offset.
    pub transform: Transform,
}

/// Largest permitted raster dimension, in pixels.
///
/// `2^24` is the bound up to which `f32` represents every integer exactly, and the
/// page's extent in device units is converted to `f32` when the target transform is built.
/// Capping here keeps that conversion exact, and so a pixel index: the y flip depends on it,
/// see [`TargetSpec::for_page`] on why it translates by the page's height and not the raster's.
///
/// It does not keep a pixel *centre* resolvable. From `2^23` an `f32`'s spacing is one, so
/// `index + 0.5` — where §10.7.4's half-open pixel is sampled, and where the shading rasters of
/// `crate::shading` sample — rounds to a whole number. A centre is exact up to `2^23`; a target
/// between that and this bound samples its far columns and rows at pixel edges, which are ties
/// between neighbours.
pub const MAX_EXTENT: u32 = 1 << 24;

/// Deepest nesting of [`crate::Command::Group`] a backend will composite.
///
/// A backend renders a group by recursing over its elements, so the nesting depth of a
/// display list becomes stack depth. `pdf-model` bounds groups by its own form-XObject
/// depth, but a [`DisplayList`] is a public type that anything may build, and a rasteriser
/// must not be able to exhaust the stack because it was handed a list nobody checked. The
/// value matches that bound: legitimate artwork nests a handful of groups, and sixteen is
/// already far past anything the corpus contains.
pub const MAX_GROUP_DEPTH: usize = 16;

/// The most edges a backend flattens one path into: 2^22.
///
/// Each backend flattens a path its own way — `render-cpu`'s aliased converter into a count of
/// chords fixed per curve, raster's processor lane by halving each curve until it is flat — so
/// one path states a different count to each. This is the number both read, and each refuses by
/// name a path whose own flattening passes it rather than drawing the page without the mark,
/// which would be a plausible wrong image (ADR 6285, ADR 6317).
///
/// # Where the number comes from
///
/// ISO 32000-2 §C.1 is informative and describes the situation: "a particular PDF processor running
/// on a particular device and in a particular operating environment will always have practical
/// limits". The number is therefore this project's and the bound is principle 3's: the pages that
/// made it necessary state 6.5 M and 60.9 M edges to the aliased converter. A power of two, so
/// that a reader can see no measurement was fitted to.
pub const MOST_PATH_EDGES: u64 = 1 << 22;

impl TargetSpec {
    /// Builds a spec that renders a whole page at the given scale.
    ///
    /// `scale` is pixels per PDF unit: at 72 dpi it is `1.0`, and at 150 dpi it is
    /// `150.0 / 72.0`. The returned spec includes the y-axis flip.
    ///
    /// # Errors
    ///
    /// - [`BackendError::DegenerateTarget`] if either dimension is not finite or
    ///   rounds to less than one pixel.
    /// - [`BackendError::ExtentTooLarge`] if either dimension exceeds
    ///   [`MAX_EXTENT`].
    /// - [`BackendError::TargetTooLarge`] if the total pixel count exceeds
    ///   `max_pixels`.
    ///
    /// Callers must pass a real `max_pixels` bound. Page dimensions come from the
    /// document, so an unbounded scale multiplication is a memory-exhaustion vector.
    pub fn for_page(list: &DisplayList, scale: f32, max_pixels: u64) -> Result<Self, BackendError> {
        let exact_height = f64::from(list.page_size.height) * f64::from(scale);
        let width = pixel_extent(list.page_size.width, scale)?;
        let height = pixel_extent(list.page_size.height, scale)?;

        // Integer arithmetic throughout, so the limit check needs no floating-point
        // reasoning at all.
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "both factors are bounded by MAX_EXTENT = 2^24, so their product \
                      is at most 2^48 and cannot overflow u64"
        )]
        let total = u64::from(width) * u64::from(height);
        if total > max_pixels {
            return Err(BackendError::TargetTooLarge {
                requested: total,
                limit: max_pixels,
            });
        }

        Ok(Self {
            width,
            height,
            // Scale, then flip y about the page's top edge: PDF places the origin at
            // the bottom left, a raster at the top left.
            //
            // **About the page's top edge, not the raster's bottom row.** The two are the
            // same number only when the page's height in device units is a whole number of
            // pixels, and `pixel_extent` rounds *up* so that the raster contains the page —
            // so a page 56.122 units tall gets 57 rows and the leftover 0.878 has to go
            // somewhere. Translating by the raster's height puts it at the top and pushes
            // every mark on the page down by that fraction; translating by the page's own
            // height puts it at the bottom, where the x axis already puts its own leftover
            // because nothing flips x. Anchoring both axes at the crop box's top-left corner
            // is the only choice that treats them alike.
            //
            // ISO 32000-2 states none of this — §10.7 leaves scan conversion to the device
            // and says nothing about a page whose size is not a whole number of pixels — so
            // it is a documented choice. What it is not is invisible: `issue3694_reduced.pdf`
            // is 272.595 x 56.122, and under another choice its content sits one row below
            // where all four reference renderers put it, *including the one whose raster is the
            // same size as ours*. See ADR 0064.
            transform: Transform::scale(scale, -scale)
                .then(Transform::translate(0.0, height_as_f32(exact_height))),
        })
    }
}

/// The page's height in device units, for the y flip to translate by.
///
/// No validity check of its own: `pixel_extent` has already refused anything that is not
/// finite, is under one pixel, or exceeds [`MAX_EXTENT`], and this is the product it bounded.
#[expect(
    clippy::cast_possible_truncation,
    reason = "pixel_extent has already bounded this value to 1.0..=MAX_EXTENT = 2^24, which \
              f32 represents with room to spare"
)]
fn height_as_f32(exact: f64) -> f32 {
    debug_assert!(exact.is_finite() && exact > 0.0, "checked by pixel_extent");
    exact as f32
}

/// The whole pixels a side of a page takes at `scale` pixels a unit: rounded up, so that they hold
/// the page.
///
/// **This is the one statement of the rounding** (ADR 9945). A frame's size, the place a window gives
/// the page, the magnification that fits it to a window and a printed sheet's raster are each this
/// number, and where two of them rounded for themselves they came to differ by a pixel.
///
/// The answer is whole, and is not bounded: what a caller does with a side that is not finite, is
/// none or is past [`MAX_EXTENT`] is its own.
///
/// The extent is a product of two numbers that were each rounded to `f32` first, the page's
/// length and the scale, so it carries up to two parts in `2^24` that are nobody's length. At
/// 96 dpi the scale is four thirds rounded up, and Letter's 612 units come to 816.000024 pixels
/// where 8.5 inches are 816 exactly. That much is taken off before the ceiling, so that the
/// rounding buys no column or row that no part of the page covers (ADR 9877).
#[must_use]
pub fn whole_pixels(side: f32, scale: f32) -> f64 {
    // The product is taken in `f64`, which holds that of two `f32` exactly.
    let exact = f64::from(side) * f64::from(scale);
    (exact - exact * f64::from(f32::EPSILON)).ceil()
}

/// [`whole_pixels`] as a raster dimension.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "value is bounds-checked to 1.0..=MAX_EXTENT immediately before each \
              cast, and float-to-int `as` saturates rather than wrapping"
)]
fn pixel_extent(side: f32, scale: f32) -> Result<u32, BackendError> {
    let value = whole_pixels(side, scale);
    if !value.is_finite() || value < 1.0 {
        return Err(BackendError::DegenerateTarget);
    }
    if value > f64::from(MAX_EXTENT) {
        return Err(BackendError::ExtentTooLarge {
            extent: value as u64,
            limit: MAX_EXTENT,
        });
    }
    Ok(value as u32)
}

/// A rendered image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Raster {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Pixel layout of `data`.
    pub format: RasterFormat,
    /// Pixel data, row-major from the top-left, with no row padding.
    pub data: Vec<u8>,
}

/// A flag one thread raises to abandon a draw another thread is inside.
///
/// # Why this exists, and why it is not called a cancel
///
/// `doc/todo/34` §3 settled that the confined worker's cancel **is a kill**: the process being
/// stopped is interpreting a hostile document, so a stop it has to *agree* to is one the document
/// can decline. That argument holds for the worker and does not transfer, because since ADR 0633
/// a page usually crosses the confinement as *marks* and the host draws them itself — in the
/// host's own process, on the host's own thread, outside any confinement. There is nothing to
/// kill there but the program the person is using. So the two mechanisms are deliberately
/// different objects with different names, and neither is a synonym for the other: a `Canceller`
/// **ends a process**, and an `Interrupt` is *raised* and *honoured* — a loop this tree owns
/// reaches its next check and stops going round.
///
/// What makes asking sufficient here is that the loop is ours. A hostile document reaches this
/// crate as a [`DisplayList`], which is data: it can make the loop long, and it cannot make an
/// iteration of it decline to check.
///
/// # What an interrupt does and does not bound
///
/// A backend that honours this reads it **between commands**, so what it cannot interrupt is
/// one command's own scan conversion and any whole-target pass after the drawing. Both of those
/// are `O(target area)`, which `viewer-core`'s `MAX_PIXELS` and [`MAX_EXTENT`] bound — save a mesh
/// shading's, which is the sum of its triangles' boxes and is bounded by
/// [`crate::MAX_MESH_POINT_TESTS`] before it starts ([`BackendError::MeshTooCostly`]). What it does
/// interrupt is the *number* of commands, which nothing in this tree bounds at all — a display
/// list of 990 kB is ten thousand page-covering fills and **27.6 s** of drawing at a 900x1165
/// window, out of a document of 1567 bytes (ADR 0650).
///
/// # Which backends honour it
///
/// `render_cpu::CpuRasterizer::interruptible` takes one. The device backends do not offer the
/// method rather than accepting one and ignoring it, which is `doc/traps/parsers-and-streams.md`
/// trap 5 applied to an API: a host that hands an interrupt to a backend that cannot honour it
/// should fail to compile, not to stop. ADR 0650 section 4 says why a submitted frame is a different
/// question.
///
/// # Ordering
///
/// Both accesses are `Relaxed`, and that is a decision rather than a default. Nothing is
/// *published* through this flag — the abandoned draw's raster is dropped, not read — so there is
/// no data for an acquire to acquire, and the cost of the load is what makes it affordable once
/// per command. The only guarantee wanted is eventual visibility, which `Relaxed` gives.
#[derive(Debug, Clone, Default)]
pub struct Interrupt(Arc<AtomicBool>);

impl Interrupt {
    /// An interrupt that has not been raised.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Raises it. Every backend holding a clone abandons its draw at its next check.
    ///
    /// Idempotent, and callable from any thread — including while a draw is in progress, which
    /// is the only time it does anything.
    pub fn raise(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    /// Whether it has been raised.
    #[must_use]
    pub fn raised(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// A rasteriser: turns a resolved display list into pixels.
///
/// # Why the whole list at once
///
/// The interface deliberately takes an entire [`DisplayList`] rather than accepting
/// commands one at a time. A per-command interface would prevent a GPU backend from
/// batching: Vello's model is to build a scene and dispatch it as a small number of
/// compute passes, and issuing one call per command would serialise that into
/// thousands of dispatches. Whole-list submission also lets any backend parallelise
/// across tiles, since resolved commands are independent.
pub trait Rasterizer {
    /// Backend-specific failure type.
    type Error: std::error::Error + Send + Sync + 'static;

    /// Human-readable backend name, used in comparison reports and golden filenames.
    fn name(&self) -> &'static str;

    /// Renders `list` into a new raster described by `target`.
    ///
    /// # Errors
    ///
    /// Returns `Self::Error` if the backend cannot produce the raster — device loss
    /// or allocation failure for a GPU backend, allocation failure for a CPU one.
    /// Content that a backend does not yet support must be reported as an error
    /// rather than silently skipped, so the comparison harness sees a failure rather
    /// than a plausible-looking wrong image.
    fn rasterize(&mut self, list: &DisplayList, target: TargetSpec) -> Result<Raster, Self::Error>;
}

/// Failures common to all backends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum BackendError {
    /// The requested target would need more pixels than the configured limit.
    #[error("target of {requested} pixels exceeds the limit of {limit}")]
    TargetTooLarge {
        /// Pixel count that was asked for.
        requested: u64,
        /// Configured maximum.
        limit: u64,
    },
    /// A single dimension exceeds [`MAX_EXTENT`].
    #[error("raster dimension of {extent} exceeds the maximum extent of {limit}")]
    ExtentTooLarge {
        /// Dimension that was asked for.
        extent: u64,
        /// Configured maximum for a single dimension.
        limit: u32,
    },
    /// The requested target rounds to zero pixels, or its size is not finite.
    #[error("target dimensions are degenerate")]
    DegenerateTarget,
    /// The caller raised the [`Interrupt`] it handed the backend, and the draw was abandoned.
    ///
    /// A *refusal*, not a failure, and the only variant here that says nothing about the
    /// document: what it reports is a decision the host made about its own thread. The raster
    /// does not exist, so a caller that wanted pixels shows whatever it had before — which is
    /// `doc/todo/37`'s stale frame, already built for both windows.
    #[error("the draw was interrupted by the caller")]
    Interrupted,
    /// Transparency groups nest deeper than [`MAX_GROUP_DEPTH`].
    #[error("transparency groups nest {depth} deep, over the limit of {limit}")]
    GroupsTooDeep {
        /// Depth that was reached.
        depth: usize,
        /// Configured maximum.
        limit: usize,
    },
    /// Soft masks nest deeper than [`MAX_GROUP_DEPTH`]: each drawn through the next, which a
    /// backend evaluates by recursing ([`crate::mask_nesting`]).
    #[error("soft masks nest {depth} deep, over the limit of {limit}")]
    SoftMasksTooDeep {
        /// Depth that was reached.
        depth: usize,
        /// Configured maximum.
        limit: usize,
    },
    /// A soft mask is drawn through itself, or through a mask registered after it, which no list
    /// built by [`crate::DisplayList::add_soft_mask`]'s callers holds and which evaluating would
    /// follow for ever.
    #[error("soft mask {mask:?} is drawn through before it is defined")]
    SoftMaskOutOfOrder {
        /// The mask that was named.
        mask: crate::SoftMaskId,
    },
    /// Compositing the list's transparency groups would blit more than
    /// [`crate::group_cost::MAX_GROUP_BLIT_PIXELS`] pixels.
    ///
    /// [`GroupsTooDeep`]'s sibling one axis over: that one bounds how deeply groups nest,
    /// this one how much they cost side by side. A page 73 047 groups *wide* reaches
    /// neither the depth bound nor any of `pdf-model`'s interpretation budgets, and asks
    /// for some three hundred billion blitted pixels — see [`crate::group_cost`] for the
    /// witness and for how the constant was sized.
    ///
    /// A refusal about the *resource* and not about the document: the file is valid and
    /// says what it says. The page is not drawn, and a host reports this by name.
    ///
    /// [`GroupsTooDeep`]: BackendError::GroupsTooDeep
    #[error(
        "compositing this page's transparency groups would blit {demanded} pixels, over the limit of {limit}"
    )]
    GroupsTooCostly {
        /// Pixels the list's groups would blit.
        demanded: u64,
        /// Configured maximum, [`crate::group_cost::MAX_GROUP_BLIT_PIXELS`].
        limit: u64,
    },
    /// Rasterising one mesh shading would test more than [`crate::MAX_MESH_POINT_TESTS`] pixel
    /// centres.
    ///
    /// [`GroupsTooCostly`]'s sibling for one command: a mesh's paint tests every pixel centre in
    /// each triangle's box (ISO 32000-2 §8.7.4.5.5 to §8.7.4.5.8), so its cost is the sum of
    /// those boxes, which no count of triangles bounds — a few kilobytes repeating one large
    /// triangle ask for hundreds of billions. [`crate::MeshRaster`] has the measure.
    ///
    /// A refusal about the *resource* and not about the document, like its sibling: the page is
    /// not drawn, and a host reports this by name.
    ///
    /// [`GroupsTooCostly`]: BackendError::GroupsTooCostly
    #[error(
        "rasterising a mesh shading on this page would test {demanded} pixel centres, over the limit of {limit}"
    )]
    MeshTooCostly {
        /// Pixel centres and triangle visits the mesh would cost.
        demanded: u64,
        /// Configured maximum, [`crate::MAX_MESH_POINT_TESTS`].
        limit: u64,
    },
}

#[cfg(test)]
mod tests {
    use super::{BackendError, MAX_EXTENT, TargetSpec};
    use crate::display_list::DisplayList;
    use crate::geom::{Point, Size};

    /// A4 at 72 dpi, the size most of these cases are built from.
    fn a4() -> DisplayList {
        DisplayList::new(Size::new(595.0, 842.0))
    }

    const GENEROUS: u64 = 1 << 30;

    #[test]
    fn scale_of_one_maps_points_to_pixels() {
        let spec = TargetSpec::for_page(&a4(), 1.0, GENEROUS).unwrap();
        assert_eq!((spec.width, spec.height), (595, 842));
    }

    #[test]
    fn dimensions_round_up_so_no_content_is_clipped() {
        // 150 dpi: 595 * 150/72 = 1239.58..., which must become 1240 rather than 1239. The
        // standard says nothing of a page that is not a whole number of pixels, so rounding up is
        // `for_page`'s documented choice (ADR 0064), pinned here, not a clause's value.
        let spec = TargetSpec::for_page(&a4(), 150.0 / 72.0, GENEROUS).unwrap();
        assert_eq!(spec.width, 1240);
    }

    /// A length that is a whole number of pixels takes that many (ADR 9877): 612 by 792 units are
    /// 8.5 by 11 inches, so 816 by 1056 pixels at 96 dpi, whose scale is no `f32`, and a page a
    /// hundredth of a pixel longer still takes the row that holds it.
    #[test]
    fn a_scale_s_own_rounding_buys_no_pixel() {
        let letter = DisplayList::new(Size::new(612.0, 792.0));
        for (dpi, extent) in [
            (96.0_f32, (816, 1056)),
            (110.0, (935, 1210)),
            (192.0, (1632, 2112)),
            (72.0, (612, 792)),
        ] {
            let spec = TargetSpec::for_page(&letter, dpi / 72.0, GENEROUS).unwrap();
            assert_eq!((spec.width, spec.height), extent, "{dpi} dpi");
        }
        let longer = DisplayList::new(Size::new(612.0, 792.01));
        let spec = TargetSpec::for_page(&longer, 1.0, GENEROUS).unwrap();
        assert_eq!((spec.width, spec.height), (612, 793));
    }

    /// The y-flip is the detail most easily got wrong: PDF's origin is bottom-left,
    /// a raster's is top-left, so the page's top edge must land on pixel row zero.
    #[test]
    fn transform_flips_the_y_axis() {
        let list = a4();
        let spec = TargetSpec::for_page(&list, 1.0, GENEROUS).unwrap();

        let bottom_left = spec.transform.apply(Point::new(0.0, 0.0));
        let top_left = spec.transform.apply(Point::new(0.0, 842.0));

        assert_eq!(
            bottom_left.y, 842.0,
            "page bottom belongs at the last raster row"
        );
        assert_eq!(top_left.y, 0.0, "page top belongs at raster row zero");
    }

    /// The same rule on a page that is not a whole number of pixels tall.
    ///
    /// A4 is 842 units high and the flip is 842 whichever edge it is anchored to, so the test
    /// above passes under both conventions and passed under the wrong one for the project's
    /// whole life. `issue3694_reduced.pdf`'s crop box is 272.595 x 56.122: the raster gets 57
    /// rows because [`pixel_extent`] rounds up so the page fits, and the leftover 0.878 of a
    /// row goes to the *bottom*, because nothing flips x and the leftover 0.405 of a column
    /// already goes to the right. Anchoring y to the raster's last row instead pushed every
    /// mark on such a page down by that fraction, which was 11 of the corpus's contradicted
    /// pages. ADR 0064.
    #[test]
    fn a_fractional_page_still_starts_at_raster_row_zero() {
        let list = DisplayList::new(Size::new(272.595, 56.122));
        let spec = TargetSpec::for_page(&list, 1.0, GENEROUS).unwrap();
        assert_eq!(
            (spec.width, spec.height),
            (273, 57),
            "the raster rounds up so that it contains the page"
        );

        let top_left = spec.transform.apply(Point::new(0.0, 56.122));
        let bottom_left = spec.transform.apply(Point::new(0.0, 0.0));
        assert!(
            top_left.y.abs() < 1e-3,
            "page top belongs at raster row zero, not at {}",
            top_left.y
        );
        assert!(
            (bottom_left.y - 56.122).abs() < 1e-3,
            "the spare fraction of a row belongs below the page, not above it: {}",
            bottom_left.y
        );
    }

    #[test]
    fn total_pixel_limit_is_enforced() {
        let err = TargetSpec::for_page(&a4(), 10.0, 1000).unwrap_err();
        assert!(matches!(
            err,
            BackendError::TargetTooLarge { limit: 1000, .. }
        ));
    }

    #[test]
    fn single_dimension_limit_is_enforced_before_the_total() {
        // Scale chosen so one dimension alone exceeds MAX_EXTENT.
        let huge = f64::from(MAX_EXTENT) / 595.0 * 2.0;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "test input; the f32 value only needs to be large, not exact"
        )]
        let err = TargetSpec::for_page(&a4(), huge as f32, u64::MAX).unwrap_err();
        assert!(matches!(
            err,
            BackendError::ExtentTooLarge {
                limit: MAX_EXTENT,
                ..
            }
        ));
    }

    #[test]
    fn subpixel_pages_are_rejected_rather_than_rounded_to_zero() {
        let err = TargetSpec::for_page(&a4(), 0.0, GENEROUS).unwrap_err();
        assert!(matches!(err, BackendError::DegenerateTarget));
    }

    /// A non-finite scale must not reach the cast. This is the case that would be
    /// undefined behaviour in C and merely wrong here — it should be an error.
    #[test]
    fn non_finite_scale_is_rejected() {
        for scale in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let err = TargetSpec::for_page(&a4(), scale, GENEROUS).unwrap_err();
            assert!(
                matches!(err, BackendError::DegenerateTarget),
                "scale {scale} should be degenerate, got {err:?}"
            );
        }
    }

    #[test]
    fn negative_scale_is_rejected() {
        let err = TargetSpec::for_page(&a4(), -1.0, GENEROUS).unwrap_err();
        assert!(matches!(err, BackendError::DegenerateTarget));
    }
}
