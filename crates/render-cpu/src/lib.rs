//! CPU rasteriser backend; the correctness oracle for the GPU backend.
//!
//! Implements [`pdf_render::Rasterizer`] on the CPU, over its own scan converter with
//! `tiny-skia` beneath it. Page one goes to the graphics device by default (`CLAUDE.md`
//! principle 2), and this backend has the jobs that principle leaves it:
//!
//! 1. It is the **reference** against which the device backends, `render-raster` and
//!    `render-gpu`, are validated. Every backend consumes the same
//!    [`pdf_render::DisplayList`], so any difference between their outputs is a backend
//!    defect rather than a difference in how the document was interpreted — a far tighter
//!    test than comparing against another PDF viewer, where antialiasing and colour handling
//!    differ for legitimate reasons.
//! 2. It draws a frame the device refuses — a coverage or budget refusal, not a swapchain
//!    state — said out loud.
//! 3. It draws a page past what a frame was budgeted to be where it is predicted the faster
//!    lane, page one included (ADR 1831); never a frame drawn only to cover the device's
//!    bring-up.
//!
//! A window started with `--cpu` makes no device and draws every frame here, which is a
//! person's diagnostic and the answer to a driver that will not load (ADR 0221).
//!
//! Correctness outranks speed in this crate: where the two conflict, this backend takes the
//! clearer construction, because every cross-backend comparison rests on it. See
//! `doc/adr/0002-cpu-rasteriser-first.md`.
//!
//! # Where each part is
//!
//! [`CpuRasterizer`] and its [`Rasterizer`] implementation are this file. A target is cut into
//! strips by `strips`, each strip walks the list in `encode`, and each command is drawn by a
//! kernel: `fill`, `stroke` (with `stroke::folding` and `stroke::sub_pixel_rule`), `thin_segment`
//! and `image`, scan-converted by `scan` and `area`, shaded by `shading`. Groups are `groups`,
//! soft masks `soft_mask`, and the masks a strip keeps `mask_cache`; how an element composites is
//! `compose` and `blend`, and the rows a draw may mark are `surface`. `glimpse` shows a page as it
//! is built and hands a page drawn ahead over to the window, and `reduced_images` shares an
//! image's reduction across strips and redraws. ADR 1914 records the division.

#![forbid(unsafe_code)]

mod area;
mod blend;
mod buffer;
mod compose;
mod composited;
mod convert;
mod encode;
mod fill;
mod glimpse;
mod groups;
mod image;
mod live_surfaces;
mod mask_cache;
mod one_object;
mod press;
mod reduced_images;
mod scan;
mod shading;
mod soft_mask;
mod strips;
mod stroke;
mod surface;
mod thin_segment;
pub mod video;

use std::sync::Arc;

pub use area::{UnionCondition, UnionDecline};
pub use glimpse::{Finished, Glance, Glimpse, Underway};
pub use image::centres::{DeviceSamples, unsmoothed_on_device};
pub use press::PressRaster;
pub use strips::MAX_STRIPS;
use strips::{drawn_row_by_row, plan_strips};
pub use stroke::folding_stroke_outline;
pub use surface::Shown;
use surface::Surface;

use pdf_render::{
    BackendError, ClipId, DisplayList, Interrupt, MAX_EXTENT, Medium, Paint, Raster, RasterFormat,
    Rasterizer, Selection, SoftMaskId, TargetSpec, Transform,
};

/// Every paint this backend hands `tiny-skia` asks for its high-precision pipeline, ISO 32000-2
/// §11.3.6.
///
/// `tiny-skia` compiles a raster pipeline twice over: a *lowp* one that carries a pixel as four
/// `u16`s in 0..=255, and a *highp* one that carries it as `f32`. It picks the first whenever
/// every stage of the pipeline has a lowp implementation, which for a solid colour drawn through
/// a mask is always — and the lowp arithmetic is not this clause's:
///
/// > the compositing formula collapses to a simple weighted average of the backdrop and source
/// > colours, controlled by the backdrop and source alpha values
///
/// A weighted average by `α` needs a division by 255 to get back from two byte factors to one,
/// and lowp's is `div255(v) = (v + 255) >> 8`. That is an *upper* bound on `v ÷ 255` rather than
/// its rounding — `255·(v + 255) ≥ 256·v` for every `v ≤ 255²` — and this path spends two of
/// them per pixel, one scaling the source by the mask and one scaling the destination by
/// `1 − α`. Both biases point the same way, so a masked mark comes out **up to two levels of 255
/// too close to the backdrop**, always in that direction.
///
/// Measured, on the whole range a mask value can take: `smask_luminosity_oob_transfer.pdf`'s
/// page composites `0.85 0.2 0.1 rg` over `0.95 0.95 0.95 rg` at a mask of `191`, whose closed
/// form is `(223, 99, 80)`; the lowp pipeline gives `(223, 100, 81)` and the highp pipeline gives
/// the closed form. Swept over all 256 mask values the highp pipeline reproduces the closed form
/// **exactly at every one of them** and the lowp pipeline departs by up to two levels. The
/// eight-bit mask is not the cause; ADR 0418.
///
/// # What it costs, because a correctness fix still has to be priced
///
/// Nothing measurable, and on two pages of three it is cheaper —
/// `examples/callgrind_rasterise`, A/B in one sitting: ISO 32000-2 page 101 **5568.7 M → 5454.1 M**
/// instructions (−2.1%), `alphatrans.pdf` **1977.3 M → 1949.7 M** (−1.4%), `firefox_logo.pdf`
/// **855.2 M → 860.0 M** (+0.6%). The lowp pipeline processes sixteen pixels a stage against the
/// highp one's eight, and pays for it in the `u16` packing and in `div255` itself.
const HIGH_PRECISION_PIPELINE: bool = true;

/// Renders display lists on the CPU.
#[derive(Debug, Clone)]
pub struct CpuRasterizer {
    medium: Medium,
    anti_alias: bool,
    /// Whether a stroke whose `/SA` enables ISO 32000-2 §10.7.5's adjustment is fitted to the
    /// device grid — [`Self::with_stroke_adjustment`].
    stroke_adjustment: bool,
    strips: Option<u32>,
    /// The rows a caller stated the target is cut at, in place of the planner's — [`Self::with_cuts`].
    cuts: Option<Arc<[u32]>>,
    interrupt: Option<Interrupt>,
    /// Where the page as it is being built goes when somebody asks for a look — [`Self::showing`].
    showing: Option<glimpse::Showing>,
    /// Deeply reduced image samples, so that the strips of one draw — and the draws of one
    /// rasteriser — pay for a reduction once between them. See [`reduced_images`] for what is
    /// shared and why an address is a sound key for it.
    ///
    /// **Held here rather than made per draw, and that is the liveness rule**: a rasteriser
    /// kept across frames keeps its reductions, which is what `viewer-confined`'s worker does,
    /// and one made per job keeps nothing, which is what `viewer_host::drawing` does
    /// deliberately. Behind an `Arc` because `Clone` on this type means another handle on the
    /// same rasteriser rather than a second one that has to warm up again.
    reduced_images: Arc<reduced_images::ReducedImages>,
    /// What the last draw declined to the library's converter — [`Self::declined`].
    declined: Vec<UnionDecline>,
    /// What the draw under way, or the last one, has composited — [`Self::composited`]. A new
    /// counter for each draw, shared by its strips and its nested masks (`composited`'s module).
    composited: Arc<composited::Composited>,
    /// The surface-sized buffers the draw under way holds at once. A new ledger for each draw,
    /// shared by its strips and its nested masks (`live_surfaces`'s module).
    live_surfaces: Arc<live_surfaces::LiveSurfaces>,
}

impl CpuRasterizer {
    /// Creates a rasteriser whose whole target is the page, painted on §11.4.7's white 𝑊.
    ///
    /// White rather than transparent because a PDF page is conceptually opaque white
    /// unless the document paints otherwise, and because the reference renderers used
    /// by the comparison harness (`pdftoppm`, `mutool draw`) do the same. Matching
    /// them removes an entire class of spurious differences.
    ///
    /// [`Medium::PAGE_ONLY`] rather than [`Medium::WINDOW`] because a rasteriser is handed one
    /// display list and a target for it: every target this tree builds for a single page is the
    /// page's own extent, and a caller drawing into something *larger* than the page says so
    /// with [`Self::with_medium`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            medium: Medium::PAGE_ONLY,
            anti_alias: true,
            stroke_adjustment: true,
            strips: None,
            cuts: None,
            interrupt: None,
            showing: None,
            reduced_images: Arc::default(),
            declined: Vec::new(),
            composited: Arc::new(composited::Composited::new(composited::COMPOSITED_LIMIT)),
            live_surfaces: Arc::new(live_surfaces::LiveSurfaces::new(
                live_surfaces::LIVE_SURFACE_BYTES,
            )),
        }
    }

    /// Hands the rasteriser a flag another thread can raise to abandon the draw.
    ///
    /// **This is what a host taking display lists across the confinement owns.** Since ADR 0633 a
    /// page usually crosses `viewer-confined` as marks and the host draws them, so the drawing of
    /// a document written to be expensive happens in the *unconfined* process — where the
    /// worker's cancel, which is a kill, reaches nothing (`doc/todo/34` §3). Without this there
    /// is no way to get that thread back at all.
    ///
    /// # What it is worth, and what it costs
    ///
    /// The flag is read once per command in `CpuRasterizer::encode`, which is the loop nothing
    /// bounds: 1567 bytes of PDF amplify to ten thousand page-covering fills, 990 kB of marks and
    /// **27.6 s** of drawing at a 900x1165 window, and raising it returns the thread in 1.3 to
    /// 2.1 ms. What it cannot interrupt is one command's own scan conversion and the per-pixel
    /// pass after the drawing, both bounded by the target's area — see [`Interrupt`].
    ///
    /// The load is `Relaxed`, and what it costs was counted rather than assumed. Under callgrind,
    /// ISO 32000-2 page 101 — the densest page in this tree, 3007 commands — drawn twenty times:
    /// **5 441 579 467** instruction references before this method existed, **5 441 596 808** with
    /// no interrupt handed over, and **5 451 627 652** with one handed over and never raised. So
    /// the path every gate in this tree runs is unchanged and a caller that asks to be able to
    /// stop pays **0.18%**. ADR 0650 section 5.
    #[must_use]
    pub fn interruptible(mut self, interrupt: Interrupt) -> Self {
        self.interrupt = Some(interrupt);
        self
    }

    /// Hands the rasteriser a flag another thread raises to see the page as it is being built, and
    /// where to send what it sees.
    ///
    /// Each time `glance` is asked, every strip of the page answers at its next command with its
    /// rows as they stand, finished the way the page will be, and a strip that ends while anybody
    /// has asked answers once more with its final rows. The draw itself is the same draw: a look
    /// copies rows out and writes nothing back. A page this cannot show truthfully is drawn
    /// without answering — the `glimpse` module's comment says which, and ADR 1825 why the unit is
    /// painting order rather than a tile.
    #[must_use]
    pub fn showing(mut self, glance: Glance, to: impl Fn(Glimpse) + Send + Sync + 'static) -> Self {
        self.showing = Some(glimpse::Showing::new(glance, to));
        self
    }

    /// Asks for a fixed number of horizontal strips instead of one per thread of the pool.
    ///
    /// **This changes how long a page takes and almost nothing about what it looks like**, which
    /// is `Surface`'s claim and is the reason this method exists: the property is only
    /// checkable by rendering one page several ways and comparing the bytes, which is what
    /// `strip_parallelism.rs` does — over six scenes here, and over three real pages in
    /// `pdf-model`, which is where the exception the six scenes could not hold was found. What
    /// "almost" covers is `tiny-skia`'s own arithmetic at a shifted origin, worth one supersample
    /// on an edge that lands on one: ADR 0219 measures it and says why it cannot be removed.
    ///
    /// **One** is the value a caller with no filesystem must pass, because asking the machine
    /// reads `/proc` (ADR 0218). A page still gets fewer strips than asked for where its curves
    /// forbid the cuts.
    #[must_use]
    pub fn with_strips(mut self, strips: u32) -> Self {
        self.strips = Some(strips);
        self
    }

    /// The rows this rasteriser cuts `target` at for `list`: the first `0`, the last the target's
    /// height, and a single pair where it draws the page as one strip.
    ///
    /// The plan [`Rasterizer::rasterize`] draws by, for an instrument or a test that has to know
    /// whether a page it compares was cut at all — a comparison of a page drawn whole and in
    /// strips that were never made says nothing (ADR 1819).
    #[must_use]
    pub fn strip_plan(&self, list: &DisplayList, target: TargetSpec) -> Vec<u32> {
        self.selection_plan(Selection::whole(list), target)
    }

    /// [`Self::strip_plan`] of a selection of a list's commands — a window's, which the planner
    /// reads as a list of those commands alone (ADR 1980).
    pub(crate) fn selection_plan(&self, drawn: Selection<'_>, target: TargetSpec) -> Vec<u32> {
        match self.stated_cuts(target) {
            Some(cuts) => cuts.to_vec(),
            None => plan_strips(drawn, target, self.strips, self.anti_alias),
        }
    }

    /// Cuts every target of `cuts`'s height at exactly these rows instead of the rows the planner
    /// would choose: the first `0`, the last the target's height, each above the one before.
    ///
    /// **For a drawing that has to be compared with one made at the same rows**: a page drawn
    /// ahead in strips while it is read ([`Underway::in_strips`]) is the page drawn whole at its
    /// cuts byte for byte, and this is how the whole page is drawn at them. The rows are taken as
    /// stated, whether or not a mark forbids one — the planner's question is the caller's to have
    /// asked. A target of another height, or rows that are not such a list, are cut by the
    /// planner as though nothing had been stated.
    #[must_use]
    pub fn with_cuts(mut self, cuts: &[u32]) -> Self {
        self.cuts = Some(cuts.into());
        self
    }

    /// The rows [`Self::with_cuts`] stated, where they are a division of `target`.
    fn stated_cuts(&self, target: TargetSpec) -> Option<&[u32]> {
        self.cuts.as_deref().filter(|cuts| {
            cuts.first() == Some(&0)
                && cuts.last() == Some(&target.height)
                && cuts.len() >= 2
                && cuts.windows(2).all(|pair| pair.first() < pair.get(1))
        })
    }

    /// Whether this rasteriser draws `mark` a row at a time on `target`, so that it forbids no
    /// cut — its answer to [`pdf_render::unsplittable_rows_where`]'s question, which
    /// [`CpuRasterizer::strip_plan`] asks of every mark.
    ///
    /// For an instrument that has to say which marks forbid a page's rows, and why (ADR 1837).
    #[must_use]
    pub fn draws_row_by_row(&self, mark: pdf_render::PlannedMark<'_>, target: TargetSpec) -> bool {
        drawn_row_by_row(mark, self.anti_alias, target)
    }

    /// Sets what the page is imposed on: §11.4.7's 𝑊, and what lies outside the page.
    ///
    /// [`Medium::NONE`] is the right choice when compositing a page over something else — an
    /// overlay, or another page of the same arrangement — and [`Medium::WINDOW`] when the target
    /// is a window rather than a page. See [`pdf_render::medium`] for which of the two colours
    /// the standard states and which is this program's.
    #[must_use]
    pub fn with_medium(mut self, medium: Medium) -> Self {
        self.medium = medium;
        self
    }

    /// Enables or disables antialiasing.
    ///
    /// Disabling it is useful when diffing against a reference renderer that was
    /// itself run without antialiasing, since it makes exact pixel comparison
    /// meaningful rather than merely approximate.
    #[must_use]
    pub fn with_anti_alias(mut self, anti_alias: bool) -> Self {
        self.anti_alias = anti_alias;
        self
    }

    /// Enables or disables the grid fit of ISO 32000-2 §10.7.5's first requirement for the
    /// strokes whose graphics state enables stroke adjustment; on by default.
    ///
    /// On, such a stroke along the device axes is drawn a whole number of pixels wide with its
    /// edges on pixel boundaries (`pdf_render::grid_fit`, ADRs 2530 and 3729), which every lane
    /// of raster draws alike at its own encode, as the owner chose (A714, ADR 2553). Off draws
    /// such a stroke at its own coordinates and its coverage-weighted width (ADR 0848), for
    /// the measurements that compare the two; the clause's second requirement, a stroke under half
    /// a pixel drawn one pixel wide, holds either way, because it is `Stroke::device_width`'s.
    #[must_use]
    pub fn with_stroke_adjustment(mut self, stroke_adjustment: bool) -> Self {
        self.stroke_adjustment = stroke_adjustment;
        self
    }

    /// The marks the last draw — [`Rasterizer::rasterize`] or [`Self::rasterize_window`] — left to
    /// the library's converter because the exact measure of their area declined them: which
    /// condition, how many pieces and where, each mark once (ADR 2280).
    ///
    /// **Drawn, and said**: the library's converter draws such a mark at its own sixteenths, so the
    /// page looks finished, and nothing but this says it is not measured as §10.7.4's area is —
    /// the silent fallback `CLAUDE.md`'s first principle forbids. Empty after a draw that declined
    /// nothing and after one that failed. [`UnionDecline`]'s `Display` is the sentence a host
    /// says it with; [`UnionCondition::is_defect`] names the two that no input should reach.
    #[must_use]
    pub fn declined(&self) -> &[UnionDecline] {
        &self.declined
    }

    /// The pixels the last draw composited: each mark's rectangle — the rows its clip admits by
    /// the columns its marks reach — and each transparency group's band of the surface, summed
    /// over the draw's strips and the masks drawn inside it.
    ///
    /// The measure a draw is refused by once it passes the backend's limit
    /// ([`CpuRasterError::CompositedArea`]), readable here so that a census can size that limit
    /// from the pages that finish. It counts up to the refusal on a draw that is refused.
    #[must_use]
    pub fn composited(&self) -> u64 {
        self.composited.spent()
    }

    /// Pixels a draw of `list` onto `target` cannot composite fewer than, read off the list
    /// without drawing it: what [`CpuRasterError::CompositedDemand`] refuses a draw by, readable
    /// here so that a census can hold it under [`CpuRasterizer::composited`]'s spend page by page
    /// (ADR 5462).
    #[must_use]
    pub fn least_composited(&self, list: &DisplayList, target: TargetSpec) -> u64 {
        let window = list.reaching(target);
        let drawn = Selection::drawn(list, window.as_ref());
        composited::least_spend(drawn, Surface::whole(target), u64::MAX)
    }

    /// The most one draw of this rasteriser may composite before it is refused.
    #[must_use]
    pub fn composited_limit(&self) -> u64 {
        self.composited.limit()
    }

    /// The same rasteriser, refusing a draw past `limit` composited pixels rather than the
    /// backend's own bound — a test's way to stand either side of it without drawing that much.
    #[cfg(test)]
    pub(crate) fn with_composited_limit(mut self, limit: u64) -> Self {
        self.composited = Arc::new(composited::Composited::new(limit));
        self
    }

    /// The same rasteriser, refusing a draw that would hold more than `limit` bytes of
    /// surface-sized buffers at once rather than the backend's own bound — a test's way to stand
    /// either side of it without holding that much.
    #[cfg(test)]
    pub(crate) fn with_live_surfaces_limit(mut self, limit: u64) -> Self {
        self.live_surfaces = Arc::new(live_surfaces::LiveSurfaces::new(limit));
        self
    }

    /// Whether a caller has asked for this draw to be abandoned.
    ///
    /// `None` where no interrupt was handed over, which is every gate in this tree — and where the
    /// question costs 867 instructions a page rather than one check per command, which is the
    /// middle figure in [`CpuRasterizer::interruptible`]'s costing.
    fn interrupted(&self) -> bool {
        self.interrupt.as_ref().is_some_and(Interrupt::raised)
    }

    /// Builds the `tiny-skia` paint for a resolved paint and blend mode.
    ///
    /// `page_to_path` maps page space into the space the path is stated in — the
    /// inverse of the command's own transform. See [`shading::shader`] for why a paint
    /// is positioned in the path's space rather than the device's; getting this wrong
    /// draws a gradient in the right shape and the wrong place, which no metric
    /// short of looking at the page detects.
    ///
    /// `page_to_device` is the other direction and answers the other question: how many
    /// device pixels a sampled shading's domain covers, which is where its colours are
    /// produced (`Shading::sampled_at`). `target` is the extent of the pixmap being drawn
    /// into — the *band's*, where a page is banded, which clips a shading's grid tighter
    /// still and stays exact because a band's transform differs from the page's by a
    /// translation and its lattice is therefore the same one. Only the sampled kind reads
    /// either.
    ///
    /// # Errors
    ///
    /// Returns [`CpuRasterError::UnsupportedPaint`] for a paint variant this backend
    /// does not implement yet. [`Paint`] is `#[non_exhaustive]`, so shadings and
    /// patterns will be added to it before this backend handles them; failing loudly
    /// in the interim is deliberate, because a silent fallback colour would give the
    /// comparison harness a plausible-looking wrong image.
    fn paint<'a>(
        &self,
        paint: &Paint,
        blend: tiny_skia::BlendMode,
        page_to_path: Transform,
        page_to_device: Transform,
        target: (u32, u32),
        scratch: &'a mut Option<tiny_skia::Pixmap>,
    ) -> Result<tiny_skia::Paint<'a>, CpuRasterError> {
        let shader = match paint {
            Paint::Solid(colour) => tiny_skia::Shader::SolidColor(convert::solid(*colour, blend)),
            Paint::Shading(shading) => {
                shading::shader(shading, page_to_path, page_to_device, target, scratch)
                    .ok_or_else(|| CpuRasterError::UnsupportedPaint(format!("{shading:?}")))?
            }
            other => return Err(CpuRasterError::UnsupportedPaint(format!("{other:?}"))),
        };
        Ok(self.brush(shader, blend))
    }

    /// The `tiny-skia` paint for a shader under a blend mode, drawn as every paint of this backend
    /// is: antialiased as this rasteriser is set, through the high-precision pipeline.
    fn brush<'a>(
        &self,
        shader: tiny_skia::Shader<'a>,
        blend: tiny_skia::BlendMode,
    ) -> tiny_skia::Paint<'a> {
        tiny_skia::Paint {
            shader,
            blend_mode: blend,
            anti_alias: self.anti_alias,
            force_hq_pipeline: HIGH_PRECISION_PIPELINE,
            ..tiny_skia::Paint::default()
        }
    }
}

/// Refuses what is shown where its far edge lies past `MAX_EXTENT`.
///
/// Checked rather than assumed, because [`surface::Band`] and [`surface::ToDevice`] convert a row
/// or a column index to `f32` and that is lossless only below 2^24. `TargetSpec::for_page` already
/// enforces this for a page, but the struct's fields are public, so a hand-built spec can violate
/// it and would misplace every banded command if it did; and a window's far edge is its corner
/// and its extent together (ADR 2132). For a page, whose corner is the origin, that is its extent.
fn within_extent(shown: Shown) -> Result<(), CpuRasterError> {
    for (first, extent) in [(shown.left, shown.width), (shown.top, shown.height)] {
        let far = u64::from(first).saturating_add(u64::from(extent));
        if far > u64::from(MAX_EXTENT) {
            return Err(BackendError::ExtentTooLarge {
                extent: far,
                limit: MAX_EXTENT,
            }
            .into());
        }
    }
    Ok(())
}

impl Default for CpuRasterizer {
    fn default() -> Self {
        Self::new()
    }
}

impl Rasterizer for CpuRasterizer {
    type Error = CpuRasterError;

    fn name(&self) -> &'static str {
        "cpu"
    }

    fn rasterize(&mut self, list: &DisplayList, target: TargetSpec) -> Result<Raster, Self::Error> {
        self.draw_shown(list, Surface::whole(target), ScreenTransfers::Applied)
    }
}

/// Whether a draw applies §10.5's functions to the screen's colour, where the page's channel is the
/// screen's: everywhere but a page converted into a press at the output, whose functions belong on
/// the press's components after that conversion (ADR 9206).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScreenTransfers {
    /// On the finished raster, which is the screen's: [`Rasterizer::rasterize`].
    Applied,
    /// Left for the device the raster is converted into: [`CpuRasterizer::rasterize_for_conversion`].
    LeftForTheOutput,
}

/// What [`CpuRasterizer::composite_page`] hands its callers: the page composited onto transparency,
/// and, where it composites in four components, the conversion out of them beside the black raster.
type CompositedPage<'list> = (
    tiny_skia::Pixmap,
    Option<(&'list pdf_render::BlendingSpace, tiny_skia::Pixmap)>,
);

impl CpuRasterizer {
    /// The part `window` of the page `page` is the target of — a window of a page drawn zoomed
    /// past what a toolkit copies whole (ADR 1930) — drawn on the page's own device grid: the
    /// same pixels as `page` drawn whole has there, as [`Rasterizer::rasterize`] of
    /// `window`'s own target would draw them only up to the arithmetic of another origin.
    ///
    /// §10.7.4 identifies a pixel by the device coordinates its corner has, and a window's corner
    /// is a whole number of the page's pixels; so the window's first column and row are taken off
    /// each mark's device geometry last, where that subtraction is exact, as a strip's first row
    /// is (ADRs 0219, 2132), and every converter is the one the page chooses (ADR 2116).
    ///
    /// # Errors
    ///
    /// As [`Rasterizer::rasterize`], and [`BackendError::ExtentTooLarge`] for a window whose far
    /// edge lies past `MAX_EXTENT`.
    pub fn rasterize_window(
        &mut self,
        list: &DisplayList,
        page: TargetSpec,
        window: Shown,
    ) -> Result<Raster, CpuRasterError> {
        self.draw_shown(
            list,
            Surface::showing(page, window),
            ScreenTransfers::Applied,
        )
    }

    /// §11.4.7's four-component page put back together from its two rasters, with §10.8.3's spot
    /// planes multiplied in where the page is the simulated press's, and §10.5's functions on the
    /// press's planes before either (ADR 3769). `pixmap` is the chromatic raster, premultiplied.
    ///
    /// # Errors
    ///
    /// As [`CpuRasterizer::encode`], and an allocation refused.
    fn resolve_four_components(
        &self,
        list: &DisplayList,
        pixmap: &mut tiny_skia::Pixmap,
        space: &pdf_render::BlendingSpace,
        mut ink: tiny_skia::Pixmap,
        whole: Surface,
    ) -> Result<(), CpuRasterError> {
        let target = whole.shown.target(whole.page);
        // §10.8.3's spot planes, drawn here rather than in the arm below so that §10.5's
        // functions can reach them with the process pair's.
        let mut spots = match list.separation() {
            Some(separation) => self.spot_planes(separation, whole)?,
            None => Vec::new(),
        };
        // ISO 32000-2 §10.5 on §10.8.3's simulated press, a CMYK device: "Transfer functions
        // shall always operate in the native colour space of the output device", so each
        // plane takes its own function here, before steps b) to d) compose the planes, and
        // not on the composed colour at the end (`pdf_render::resolve_press_transfers`,
        // ADR 3769).
        if let Some(channel) = list
            .transfers()
            .filter(|channel| channel.device() == pdf_render::TransferDevice::SimulatedPress)
        {
            let mut planes: Vec<&mut [u8]> =
                spots.iter_mut().map(tiny_skia::Pixmap::data_mut).collect();
            pdf_render::resolve_press_transfers(
                channel,
                list,
                target,
                pixmap.data_mut(),
                ink.data_mut(),
                &mut planes,
                |shapes| self.coverage(shapes, target, whole),
            )?;
        }
        match list.separation() {
            // ISO 32000-2 §10.8.3, under a reader's request for the simulation on a page naming
            // a spot colourant: the pair above is the simulated press's process separation,
            // and every spot plane is drawn beside it and multiplied in by steps b) to d),
            // before the medium as the pair's own conversion is (`pdf_render::separation`,
            // ADR 1317). Each plane is a page of its own for `check_group_blit`'s budget.
            Some(separation) => {
                let spots: Vec<&[u8]> = spots.iter().map(tiny_skia::Pixmap::data).collect();
                pdf_render::resolve_separation(
                    pixmap.data_mut(),
                    ink.data(),
                    &spots,
                    space,
                    separation,
                );
            }
            None => pdf_render::resolve_blending(pixmap.data_mut(), ink.data(), space),
        }
        Ok(())
    }

    /// The compositing half of a draw, which [`Rasterizer::rasterize`] and
    /// [`Self::rasterize_press`] share: the page's marks composited onto transparency in the
    /// page's blending colour space, and, where that space has four components, the black raster
    /// beside it (§11.4.7, `pdf_render::blending`). Nothing is converted out of the blending
    /// space here; each caller ends the page its own way.
    ///
    /// # Errors
    ///
    /// As [`Rasterizer::rasterize`].
    fn composite_page<'list>(
        &mut self,
        list: &'list DisplayList,
        whole: Surface,
    ) -> Result<CompositedPage<'list>, CpuRasterError> {
        let target = whole.shown.target(whole.page);
        self.declined.clear();
        // A new count for every draw, at the limit this rasteriser was given; a clone that is
        // still drawing keeps the counter it started with.
        self.composited = Arc::new(composited::Composited::new(self.composited.limit()));
        self.live_surfaces = Arc::new(live_surfaces::LiveSurfaces::new(self.live_surfaces.limit()));
        // Before the pixmap, because a target may be a gibibyte and an interrupt already raised
        // is an allocation nobody wants the answer to.
        if self.interrupted() {
            return Err(BackendError::Interrupted.into());
        }

        within_extent(whole.shown)?;

        // ISO 32000-2 §10.7.4 paints a pixel a shape's area meets, and a mark whose bound misses
        // every pixel of the target meets none: a target that shows part of a page — a window
        // at a zoom — is drawn from the commands that reach it, and is the same pixels as the
        // page's whole list drawn there. What changes is what the strip planner below is told,
        // which no longer counts the rows a mark outside the window would have forbidden
        // (ADR 1841). `None` where every command reaches, which is every page-sized target. The
        // window names the list's own commands, so every pass below reads the list (ADR 1980).
        let window = list.reaching(target);
        let drawn = Selection::drawn(list, window.as_ref());

        // Before the pixmap for the same reason the interrupt is: refusing a page that would
        // spend minutes inside `draw_group` is worth nothing if the refusal is paid for after
        // the allocation. `pdf_render::check_group_blit` reads the list and draws nothing —
        // see `pdf_render::group_cost` for the measure, the census that sized it and the page
        // that made it necessary.
        pdf_render::check_selected_blit(drawn, target)?;
        // And for the same reason the composited bound is asked of the list before it is spent:
        // a draw whose least spend is already past it is refused in the time a walk of the list
        // takes, rather than after minutes of compositing (`composited::least_spend`, ADR 5462).
        let limit = self.composited.limit();
        if composited::may_pass(drawn, whole, limit) {
            let demanded = composited::least_spend(drawn, whole, limit);
            if demanded > limit {
                return Err(CpuRasterError::CompositedDemand { demanded, limit });
            }
        }

        let mut pixmap = buffer::pixmap(target.width, target.height)?;
        // Not filled with the background: §11.4.7 makes the page group *isolated*, so the
        // page's elements composite onto transparency and the medium's colour is applied to
        // the result — see `impose_on_medium`, which both backends end with.

        let showing = self
            .showing
            .as_ref()
            .filter(|_| glimpse::Showing::admits(list));
        // A four-component page is drawn twice over one geometry (`DisplayList::set_blending`), so
        // what its first half walks is kept for its second (ADR 6421).
        let kept = list.black().map(|_| Arc::new(area::Kept::default()));
        let mut declined =
            self.encode_in_strips_watched(&mut pixmap, drawn, whole, showing, kept.as_ref())?;
        // One mark crosses one strip's rows at most where it is a folding stroke's (ADR 2253),
        // but a soft mask's group is drawn once for each surface that reads it.
        declined.sort_unstable();
        declined.dedup();
        self.declined = declined;

        // §11.4.7 puts a colour space under the whole page — "[a]ll page-level compositing
        // shall be done in the default blending colour space of the page, and the entire
        // result shall then ... be converted to the native colour space of the output device
        // before being composited with the context-dependent backdrop". Where that space has
        // four components the interpreter hands over a second page whose colours carry the
        // fourth, drawn on the same geometry under the same shapes and opacities, and the two
        // rasters are put back together here — *before* `impose_on_medium`, which is where
        // the clause puts the conversion. See `pdf_render::blending`.
        //
        // §10.8.3 on a page whose group composites in one or three components: §11.7.4.2 converts
        // the group's result "to the device colour space", the simulated press's, and from there
        // it is the same pair, in place of the curve or the cube below (ADR 3857).
        let onto_press = list
            .press_conversion()
            .filter(|_| list.blending().is_none());
        let empty_plane = || buffer::pixmap(target.width, target.height);
        let pair = match (list.blending(), list.black(), onto_press) {
            (Some(space), Some(black), _) => {
                let mut ink = empty_plane()?;
                self.encode_in_strips(&mut ink, black, whole, kept.as_ref())?;
                Some((space, ink))
            }
            (_, _, Some(conversion)) => {
                let mut ink = empty_plane()?;
                let split = pdf_render::split_onto_press(pixmap.data_mut(), conversion.inks());
                ink.data_mut().copy_from_slice(&split);
                Some((conversion.space(), ink))
            }
            _ => None,
        };
        drop(kept);
        Ok((pixmap, pair))
    }

    /// [`Rasterizer::rasterize`] of what `whole` shows: the page, or a window of it. `target` below
    /// is what that is to everything but a mark's geometry — the page's own target, for a page.
    fn draw_shown(
        &mut self,
        list: &DisplayList,
        whole: Surface,
        screen_transfers: ScreenTransfers,
    ) -> Result<Raster, CpuRasterError> {
        let target = whole.shown.target(whole.page);
        let (mut pixmap, pair) = self.composite_page(list, whole)?;
        if let Some((space, ink)) = pair {
            self.resolve_four_components(list, &mut pixmap, space, ink, whole)?;
        }
        let onto_press = list
            .press_conversion()
            .filter(|_| list.blending().is_none());
        // The same clause for a space of one component that reaches the device through a
        // curve (`CalGray`, an `ICCBased` 'GRAY' profile): the page composited its component
        // in every channel, and the curve is applied here, at the same point — before the
        // medium. See `pdf_render::blending::GreyCurve`.
        if let Some(curve) = list.grey_curve().filter(|_| onto_press.is_none()) {
            pdf_render::resolve_grey(pixmap.data_mut(), curve);
        }
        // And for a space of three CIE-based components (`CalRGB`, an `ICCBased` 'RGB '
        // profile): the page composited the space's components, and the cube they leave by
        // is applied at the same point. See `pdf_render::blending::ColourCube`.
        if let Some(cube) = list.colour_cube().filter(|_| onto_press.is_none()) {
            pdf_render::resolve_cube(pixmap.data_mut(), cube);
        }

        // §11.4.7's page group is isolated, so the medium's colour is composited with the
        // finished page rather than being the backdrop its blend modes saw. Before the
        // conversion below, because `tiny-skia`'s pixels are premultiplied here and that is
        // where the composite is exact. `strips::finish_rows` holds the crop, the medium and
        // the rows they are divided across.
        strips::finish_rows(pixmap.data_mut(), list, target, self.medium);

        let mut data = pixmap.take_demultiplied();

        // ISO 32000-2 §11.7.5.2's transfer function, last of all because §11.7.5.3's NOTE puts it
        // there: "the current halftone and transfer function, whose values are used only when all
        // colour compositing has been completed and rasterization is being performed". The clause
        // chooses the function by the topmost elementary object covering a point rather than by
        // the colour under it, so `pdf_model` leaves it off the colours and hands the marks'
        // shapes over on the list instead; `pdf_render::resolve_transfers` is the one statement of
        // what that means, which is what keeps the two backends from answering it apart (trap 2).
        //
        // Nothing runs here on a list that states no transfer, which is all but one of the corpus
        // (`pdf-model`'s `examples/transfer_function_census`).
        //
        // On §10.8.3's simulated press the functions were applied to the planes above instead,
        // and a page bound for a conversion into a press at the output takes them after it
        // (`Self::rasterize_for_conversion`, ADR 9206).
        if let Some(channel) = list.transfers().filter(|channel| {
            channel.device() == pdf_render::TransferDevice::Screen
                && screen_transfers == ScreenTransfers::Applied
        }) {
            pdf_render::resolve_transfers(channel, list, target, &mut data, |shapes| {
                self.coverage(shapes, target, whole)
            })?;
        }

        Ok(Raster {
            width: target.width,
            height: target.height,
            format: RasterFormat::Rgba8,
            // `tiny-skia` stores premultiplied alpha internally; `Raster` is documented
            // as straight alpha, so the conversion happens here at the backend boundary
            // rather than being left to every consumer to remember.
            data,
        })
    }
}

/// Failures specific to the CPU backend.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum CpuRasterError {
    /// The memory of a `width` × `height` buffer could not be reserved: the system refused the
    /// reservation, or its byte count passes `usize`.
    ///
    /// Every pixmap and mask this backend makes is reserved fallibly before it is written
    /// (`buffer.rs`, ADR 8564), so a request the system will not commit is this error rather than
    /// the process aborting inside an allocation. What this crate cannot see is a reservation the
    /// system grants and later cannot back — an overcommitting kernel's choice, made after the
    /// reservation returned. How large a target a caller may ask for is that caller's pixel budget
    /// ([`TargetSpec::for_page`]'s `max_pixels`); this crate bounds each side by [`MAX_EXTENT`] and
    /// the product by what can be reserved.
    #[error(
        "could not reserve the {} bytes of a {width}x{height} buffer",
        buffer::bytes(*width, *height)
    )]
    Allocation {
        /// Requested width in pixels.
        width: u32,
        /// Requested height in pixels.
        height: u32,
    },
    /// A buffer or window this backend sized or placed is empty, or does not lie where it was
    /// put: a window outside the surface it is cut from, a band past the pixmap it is drawn into.
    ///
    /// A defect of this backend's own arithmetic, never of the document; it is returned rather
    /// than written past an end, and it names the size so that the defect can be found.
    #[error("a {width}x{height} buffer is empty or does not lie where this backend placed it")]
    Misplaced {
        /// Width in pixels.
        width: u32,
        /// Height in pixels.
        height: u32,
    },
    /// A page asked of [`CpuRasterizer::rasterize_press`] that it does not draw as a press's
    /// ink, and why: the caller converts the screen's drawing instead (ADR 9142).
    #[error("the page is not drawn in the press's components: {0}")]
    NotInPress(&'static str),
    /// A path was empty or contained non-finite coordinates.
    ///
    /// Reported rather than skipped: silently drawing nothing would hand the
    /// comparison harness a plausible-looking wrong image instead of a failure.
    #[error("path is empty or contains non-finite coordinates")]
    InvalidPath,
    /// A command referenced a clip that is not present in the display list.
    #[error("clip {0:?} is not present in this display list")]
    UnknownClip(ClipId),
    /// A command referenced a soft mask that is not present, or was never evaluated.
    #[error("soft mask {0:?} is not present in this display list")]
    UnknownSoftMask(SoftMaskId),
    /// A clip's parent chain forms a cycle.
    #[error("clip {0:?} is part of a cyclic parent chain")]
    CyclicClip(ClipId),
    /// A command variant this backend does not implement yet.
    #[error("command not supported by the CPU backend: {0}")]
    UnsupportedCommand(String),
    /// A paint variant this backend does not implement yet.
    #[error("paint not supported by the CPU backend: {0}")]
    UnsupportedPaint(String),
    /// An image's dimensions and buffer length disagree.
    #[error("image is {width}x{height} but holds {bytes} bytes")]
    InvalidImage {
        /// Declared width.
        width: u32,
        /// Declared height.
        height: u32,
        /// Actual buffer length.
        bytes: usize,
    },
    /// The draw composited more pixels than this backend allows one draw.
    ///
    /// Said rather than cut short: a page drawn partly would be a plausible wrong image. What the
    /// measure is, the census that sized the limit and the page that made it necessary are in
    /// `composited`'s module.
    #[error(
        "the draw composited {spent} pixels, past this backend's bound of {limit} for one draw"
    )]
    CompositedArea {
        /// Pixels composited, the charge that passed the limit included.
        spent: u64,
        /// The most one draw may composite.
        limit: u64,
    },
    /// The draw would composite more pixels than [`CpuRasterError::CompositedArea`]'s bound
    /// allows, which the list says before anything is drawn: `demanded` is a number of pixels
    /// the draw cannot come in under, so a draw refused here is one that bound would refuse
    /// later, after spending it (ADR 5462). See `composited`'s module.
    #[error(
        "the draw would composite at least {demanded} pixels, past this backend's bound of \
         {limit} for one draw"
    )]
    CompositedDemand {
        /// Pixels the draw cannot composite fewer than, read off the display list.
        demanded: u64,
        /// The most one draw may composite.
        limit: u64,
    },
    /// A path drawn aliased on the page's grid would be flattened into more edges than this
    /// backend converts for one path.
    ///
    /// Said rather than drawn without: a page missing the mark would be a plausible wrong image.
    /// What is counted, the bound and the pages that made it necessary are in `scan::aliased`'s
    /// module (ADR 6285).
    #[error(
        "a path would be flattened into {edges} edges, past this backend's bound of {limit} for one path"
    )]
    PathEdges {
        /// The edges the path states on the page's grid: one for each straight segment and each
        /// subpath's closing segment, and each curve's chords.
        edges: u64,
        /// The most edges one path may be flattened into.
        limit: u64,
    },
    /// The transparency groups and soft masks being drawn at once would hold more bytes of
    /// surface-sized buffers than this backend allows one draw.
    ///
    /// A refusal about the *resource* and not about the document, said rather than left to an
    /// overcommitting kernel: each reservation would be granted and the process killed once the
    /// pages were touched. What is held, the bound and why it never refuses a screen-sized draw
    /// are in `live_surfaces`'s module (ADR 9151).
    #[error(
        "the draw's nested transparency groups would hold {demanded} bytes of buffers at once, \
         past this backend's bound of {limit} for one draw"
    )]
    LiveSurfaces {
        /// Bytes the buffers would hold, the ones refused included.
        demanded: u64,
        /// The most one draw may hold.
        limit: u64,
    },
    /// A failure originating in the shared backend layer.
    #[error(transparent)]
    Target(#[from] BackendError),
}
