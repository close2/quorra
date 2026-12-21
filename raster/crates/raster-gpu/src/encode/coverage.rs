//! Where a mark's coverage comes from, and the one place that decides.
//!
//! Everything that is neither the analytic rectangle lane nor the atlas ends up here
//! with a shape in device space and needs an R8 tile for it. There are two ways to get
//! one and they are not alternatives a caller picks: the CPU rasteriser computes the
//! tile ([`Encoder::coverage_tile`]), or the device draws it from the outline's
//! triangles into the same sheet ([`Encoder::push_gpu_tile`]) — and
//! [`Encoder::take_gpu_lane`] is the conditions that choose between them, each one
//! a measurement rather than a taste.
//!
//! The choice and both of its branches are one module deliberately. Splitting the
//! chooser from what it chooses is how a lane comes to be taken on one reading of the
//! cache and entered on another, which is a tile rasterised twice or not at all; and the
//! two branches have to agree, to the pixel, about the tile they produce — the same
//! `shape ∩ clip ∩ target` rounded out the same way — so both ask
//! [`Encoder::visible_tile`] for it and neither states it a second time. That is one
//! place rather than two on purpose: ADR 0057 narrowed what a clipped mark's tile is
//! bounded by, and a bound changed in one branch and not the other is a mark rasterised
//! over a region the lane that drew it thought was smaller.
//!
//! Whichever branch ran, the tile is packed onto the frame's sheet in encounter order
//! (ADR 0034) and drawn as one quad instance.

use std::sync::Arc;

use raster_scene::{Point, Rect};

use super::clips::ResolvedClip;
use super::device_space::tile_side;
use super::instance::CoverageSource;
use super::meet::{ExactMeet, Mark, MarkInputs};
use super::thin::ThinAxis;
use super::{DrawStyle, Encoder};
use crate::atlas::CacheProspect;
use crate::error::RenderError;
use crate::raster::{self, Polyline, Rule};
use crate::startup::Coverage;

impl Encoder<'_> {
    /// The path lane: rasterise coverage for these polylines over the visible
    /// region, meet residue clips, pack into scratch, emit the quad.
    ///
    /// `stroke_width` is the mark's resolved device width where it is a stroke's
    /// expansion and `None` where it is a fill's outline — the second half of what
    /// [`ThinAxis`] is measured from, and the only thing about a stroke that survives the
    /// expansion into polylines.
    pub(super) fn push_coverage(
        &mut self,
        polylines: &[Polyline],
        rule: Rule,
        color: raster_scene::Color,
        resolved: &ResolvedClip,
        stroke_width: Option<f32>,
        mask: Option<u32>,
    ) -> Result<(), RenderError> {
        let style = self.style;
        self.push_coverage_styled(polylines, rule, color, resolved, style, stroke_width, mask)
    }

    /// As [`Encoder::push_coverage`], with the drawing style named rather than inherited.
    #[expect(clippy::too_many_arguments)] // one draw's parameters, threaded once
    #[expect(clippy::cast_precision_loss)]
    pub(super) fn push_coverage_styled(
        &mut self,
        polylines: &[Polyline],
        rule: Rule,
        color: raster_scene::Color,
        resolved: &ResolvedClip,
        style: DrawStyle,
        stroke_width: Option<f32>,
        mask: Option<u32>,
    ) -> Result<(), RenderError> {
        // Already-flattened geometry — a stroke's expansion, an oblique rectangle — has
        // one triangle per point, since `append_triangles` fans each polyline from its
        // own start.
        let flattened_triangles: usize = polylines.iter().map(|line| line.points.len()).sum();
        // **No cache is in play here**, whatever the tile's size: this geometry is
        // already flattened — a stroke's expansion, an oblique rectangle, a fill the
        // glyph lane declined — and the atlas caches outlines by key, not polylines. So
        // the lane is decided by the triangle floor alone (ADR 0026), which is the whole
        // of the comparison when neither side can cache. Asking the atlas whether it
        // *would* admit a tile it will never be offered is what ADR 0028 did here, and
        // it kept small strokes on the CPU lane for a cache that was never an option.
        if let Some(bounds) = raster::polyline_bounds(polylines)
            && self.take_gpu_lane(
                resolved,
                CacheProspect::TooLarge,
                tile_side(bounds.0, bounds.2),
                tile_side(bounds.1, bounds.3),
                // The expansion's own device box, which for an axis-aligned rule is the
                // stroke's width exactly; `stroke_width` is what carries a *turned* rule,
                // whose box says nothing about how thin it is (ADR 0070).
                ThinAxis::of(bounds, stroke_width),
                flattened_triangles,
            )
        {
            // Flattened already — a stroke was expanded on the CPU (§8.4.3) and an
            // oblique rectangle is four corners — so what moves to the device is the
            // rasterising, which is the half that costs (ADR 0015).
            let Some(tile) = self.visible_tile(bounds, resolved) else {
                return Ok(());
            };
            return self.push_gpu_tile(
                tile,
                rule,
                color,
                resolved,
                style,
                mask,
                |out, origin, clip| {
                    crate::outline::append_polyline_triangles(
                        polylines,
                        |p| [p.x + origin[0], p.y + origin[1]],
                        clip,
                        out,
                    );
                },
            );
        }
        let Some((tile, exact)) = self.coverage_tile(polylines, rule, resolved)? else {
            return Ok(());
        };
        let dest = Point::new(tile.left as f32, tile.top as f32);
        let at = self.push_scratch_quad(&tile, dest, color, resolved.rect, style, mask)?;
        if let Some(exact) = exact {
            self.place_exact(at, exact);
        }
        Ok(())
    }

    /// Rasterise the visible coverage of these polylines — shape ∩ clip ∩ target,
    /// residue clips met — or `None` when nothing is visible; beside the tile, its meet's
    /// exact pixels where they are still to be made, which the caller places where it packs
    /// the tile ([`Encoder::place_exact`], ADR 1541).
    ///
    /// **A tile the render before made is not made again** (ADR 1529): the filled and met
    /// bytes are a function of the words [`Encoder::tile_words`] lists, so a tile under the
    /// same words is handed the same bytes, neither filled nor met. The tile is charged
    /// either way, so a frame refuses where it always refused; a clipped one drains the queue
    /// first, as its meet would, so the walk's order is the same on a hit. A tile whose meet a
    /// budget decided is not kept.
    pub(super) fn coverage_tile(
        &mut self,
        polylines: &[Polyline],
        rule: Rule,
        resolved: &ResolvedClip,
    ) -> Result<Option<(raster::CoverageMask, Option<ExactMeet>)>, RenderError> {
        let Some(bounds) = raster::polyline_bounds(polylines) else {
            return Ok(None);
        };
        // The tile, from the one place that computes one — so that what is rasterised
        // here and what the GPU lane draws cannot come apart.
        let Some((left, top, width, height)) = self.visible_tile(bounds, resolved) else {
            return Ok(None);
        };
        self.charge_tile(width, height)?;
        if resolved.residues.is_some() {
            self.drain_queue()?;
        }
        let words = self.tile_words((left, top, width, height), polylines, rule, resolved)?;
        if let Some(kept) = words
            .as_deref()
            .and_then(|words| self.kept.find_tile(words))
        {
            let tile = raster::CoverageMask {
                left,
                top,
                width,
                height,
                coverage: kept.to_vec(),
            };
            return Ok(Some((tile, None)));
        }
        let span = self.clock.start();
        let mut tile = raster::fill_mask(polylines, rule, left, top, width, height);
        self.clock.geometry(span);

        let mut met = self.meet_residue(
            &mut tile,
            resolved,
            MarkInputs::Borrowed(Mark {
                polylines,
                rule,
                edges: None,
            }),
            false,
        )?;
        if let Some(words) = words
            && met.unbounded
        {
            match met.exact.as_mut() {
                Some(exact) => exact.keep_as_tile(words),
                None => self.kept.keep_tile(
                    words.into_boxed_slice(),
                    &Arc::from(tile.coverage.as_slice()),
                ),
            }
        }
        Ok(Some((tile, met.exact)))
    }

    /// The tile a shape with these device bounds occupies: shape ∩ clip ∩ target,
    /// rounded out to whole pixels.
    ///
    /// **The one place a coverage tile's extent is decided**, for both lanes: the CPU
    /// lane rasterises exactly this rectangle and the GPU lane draws into exactly this
    /// reservation, and the module comment above says why the two may not come apart.
    ///
    /// `clip` here is [`ResolvedClip::mark_bounds`] and not `rect`: a residue link is
    /// not a rectangle, but the box its control hull traces bounds every pixel it can
    /// admit, and outside that box the chain's coverage — and so this mark's — is zero
    /// (ADR 0057).
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    #[expect(clippy::arithmetic_side_effects, clippy::cast_precision_loss)]
    pub(super) fn visible_tile(
        &self,
        bounds: (f32, f32, f32, f32),
        resolved: &ResolvedClip,
    ) -> Option<(i32, i32, u32, u32)> {
        let (x0, y0, x1, y1) = bounds;
        let clip = resolved.mark_bounds();
        let vx0 = x0.max(clip.min.x).max(0.0);
        let vy0 = y0.max(clip.min.y).max(0.0);
        let vx1 = x1.min(clip.max.x).min(self.viewport.width as f32);
        let vy1 = y1.min(clip.max.y).min(self.viewport.height as f32);
        if vx0 >= vx1 || vy0 >= vy1 {
            return None;
        }
        let left = vx0.floor() as i32;
        let top = vy0.floor() as i32;
        let width = (vx1.ceil() as i32 - left).max(0) as u32;
        let height = (vy1.ceil() as i32 - top).max(0) as u32;
        (width > 0 && height > 0).then_some((left, top, width, height))
    }

    /// Whether this command takes the GPU lane.
    ///
    /// Five conditions. Four are a measurement rather than a taste, and the fifth is a
    /// clause — which is the one asymmetry in this list and is stated where it is asked.
    ///
    /// **The caller asked for it.** [`Coverage::Gpu`] is a request; the rest decides
    /// where honouring it is a win.
    ///
    /// **No residue clip.** A non-rectangular clip meets the coverage bytes on the CPU
    /// ([`Encoder::meet_residue`]), and there is no pass yet that does the same on the device
    /// (ADR 0016).
    ///
    /// **The tile is worth more than its triangles.** The GPU lane costs an outline's
    /// triangles *per placement, whatever the tile's size* — a nine-pixel glyph is
    /// 12.4 KB of them against ~150 bytes of coverage — so a page of small glyphs asked
    /// for 821 MB of vertices and was refused (ADR 0026).
    ///
    /// **And the cache is not worth using for this placement.** This is the condition
    /// ADR 0027 stated as a measured constant, ADR 0028 replaced with what the atlas
    /// *allows*, and ADR 0029 sharpened to what the atlas will *do* —
    /// [`CacheProspect::worth_caching`], which is the atlas's admission rule and the
    /// scene's census of placements in one answer. What the CPU lane has that the device
    /// has not is the cache: a tile rasterised once and read by every later placement and
    /// every later frame, which nothing this lane can do competes with. A tile the atlas
    /// refuses is rasterised into the scratch sheet again on every frame, and one the
    /// scene places a single time is rasterised, uploaded and read once — the cache's
    /// whole cost and none of its benefit. In both of those the device wins at every
    /// size measured.
    ///
    /// **And the sample lattice can still find the mark** (ADR 0070). This one is not a cost
    /// comparison, and it is deliberately allowed to overrule one: a mark whose thin axis
    /// is below the lattice's vanishing width can fall between its samples and read zero,
    /// which is the disappearance ISO 32000-2 §10.7.4 forbids by name —
    ///
    /// > This ensures that no shape ever disappears as a result of unfavourable placement
    /// > relative to the device pixel grid, as might happen with other possible scan
    /// > conversion rules.
    ///
    /// — so such a mark keeps the processor lane, whose coverage is the shape's exact
    /// area, whatever the four costs above would have said. [`ThinAxis`] is what "thin"
    /// means here and what that measure misses;
    /// [`vanishing_width`](super::thin::vanishing_width) is where the threshold comes from
    /// and why it is not a constant. The price is that those marks are rasterised on the
    /// CPU, each of them under a third of a pixel across and so among the smallest tiles
    /// the sheet ever holds; ADR 2296 counts them on the corpus at the lattice's width.
    ///
    /// Measured on RADV at sixteen samples by `tests/lane_crossover.rs`, with the lane
    /// forced either way — a page of star outlines at 3 600 × 3 600, drawn to a texture
    /// target, milliseconds for the fastest of nine frames (a readback is excluded: its
    /// 15-20 ms of copy-out is paid identically by both lanes and hides the comparison):
    ///
    /// | tile | texels | atlas holds it | atlas refuses it |
    /// |---|---|---|---|
    /// | | | CPU / GPU | CPU / GPU |
    /// | 50 × 65 | 3 250 | **1.0** / 20.2 | 54.8 / **21.2** |
    /// | 200 × 260 | 52 000 | **0.4** / 16.0 | 35.5 / **15.0** |
    /// | 500 × 650 | 325 000 | **0.3** / 9.9 | 32.8 / **13.7** |
    /// | 700 × 910 | 637 000 | **0.2** / 11.1 | 26.0 / **12.6** |
    /// | 900 × 1170 | 1 053 000 | **0.4** / 13.3 | 33.9 / **15.0** |
    /// | 1 200 × 1 560 | 1 872 000 | — | 32.1 / **9.6** |
    ///
    /// The left column is one outline placed many times on the default atlas, the right
    /// the same page on an atlas too small to hold any of it. Twenty to sixty times the
    /// wrong answer on the left, two to three times the wrong answer on the right — and
    /// **no tile area distinguishes the columns**: the same 52 000-texel tile is in
    /// both, answered by different lanes. So the criterion is not a size at all.
    /// ADR 0027's 512 KiB sat below the atlas's admission threshold on the default
    /// budget, which is how one constant managed to be wrong in both directions at once.
    ///
    /// [`CacheProspect::worth_caching`]: crate::atlas::CacheProspect::worth_caching
    pub(super) fn take_gpu_lane(
        &self,
        resolved: &ResolvedClip,
        cache: CacheProspect,
        width: u32,
        height: u32,
        thin: ThinAxis,
        triangles: usize,
    ) -> bool {
        self.gpu_lane_admissible(resolved, cache, thin)
            && Self::triangles_admissible(width, height, triangles)
    }

    /// The two tests a shape's triangle count answers: whether every partial sum of its fan
    /// stays exact in the winding texture, which is [`crate::winding::EXACT_TRIANGLES`]'s bound
    /// and its argument, and whether the triangles cost less than the coverage
    /// ([`Encoder::triangles_under_coverage`]).
    ///
    /// The first is a correctness test rather than a price: a shape past it is drawn by the
    /// processor, never by a sum that has rounded.
    pub(super) fn triangles_admissible(width: u32, height: u32, triangles: usize) -> bool {
        triangles <= crate::winding::EXACT_TRIANGLES
            && Self::triangles_under_coverage(width, height, triangles)
    }

    /// The four tests a lane choice can make **before any geometry exists**.
    ///
    /// Split from [`Encoder::take_gpu_lane`] by ADR 0075, because the fifth test needs a
    /// triangle count and an outline's triangle count needs its quadratics: this is the
    /// gate that decides whether that conversion is paid for at all. Under
    /// [`Coverage::Cpu`] — the caller's default, and what their viewer draws with below
    /// ten times magnification — it answers `false` here and no outline is ever
    /// converted.
    ///
    /// Ordered by what each costs to ask, not by which matters most: the setting is one
    /// comparison and answers `false` for the caller's default configuration on sight,
    /// and the thin-axis test is one float compare against a width the frame computed
    /// once ([`Encoder::vanishing_width`]).
    pub(super) fn gpu_lane_admissible(
        &self,
        resolved: &ResolvedClip,
        cache: CacheProspect,
        thin: ThinAxis,
    ) -> bool {
        self.coverage == Coverage::Gpu
            && resolved.residues.is_none()
            && !cache.worth_caching()
            && !thin.can_miss_every_sample(self.vanishing_width)
    }

    /// Whether this shape's triangles cost the device less than its coverage would cost
    /// the processor (ADR 0026).
    ///
    /// One placement's triangles are three vertices each at
    /// [`WindingVertex::STRIDE`](crate::outline::WindingVertex::STRIDE) bytes; the same
    /// placement's coverage is its tile's area in bytes. Both are bytes and the
    /// comparison is between them directly.
    pub(super) fn triangles_under_coverage(width: u32, height: u32, triangles: usize) -> bool {
        let area = u64::from(width).saturating_mul(u64::from(height));
        let triangle_bytes = (triangles as u64)
            .saturating_mul(3)
            .saturating_mul(crate::outline::WindingVertex::STRIDE);
        area >= triangle_bytes
    }

    /// Reserve a tile on the sheet and emit the quad that will sample it.
    ///
    /// `triangles` appends the shape's geometry in sheet space; it is handed the map
    /// from device pixels to sheet pixels, which is a translation and nothing else —
    /// the shape was already transformed into device space by the caller.
    #[expect(clippy::too_many_arguments)] // one draw's parameters, threaded once
    #[expect(clippy::cast_precision_loss)]
    #[expect(clippy::arithmetic_side_effects)] // a reserved tile fits the sheet, and the
    // sheet fits the device dimension: a corner cannot leave u32
    pub(super) fn push_gpu_tile(
        &mut self,
        tile: (i32, i32, u32, u32),
        rule: Rule,
        color: raster_scene::Color,
        resolved: &ResolvedClip,
        style: DrawStyle,
        mask: Option<u32>,
        triangles: impl FnOnce(&mut Vec<crate::outline::WindingVertex>, [f32; 2], [f32; 4]),
    ) -> Result<(), RenderError> {
        // A reservation is a shelf, and shelves are taken in encounter order (ADR 0034),
        // so anything queued takes its place first (`parallel`).
        self.drain_queue()?;
        let (left, top, width, height) = tile;
        let seat = self.scratch.reserve(width, height);
        let (sx, sy) = seat.ok_or_else(|| self.scratch.exhausted(width, height))?;
        let origin = [sx as f32 - left as f32, sy as f32 - top as f32];
        let clip = [
            sx as f32,
            sy as f32,
            (sx + width) as f32,
            (sy + height) as f32,
        ];
        let mut vertices = Vec::new();
        triangles(&mut vertices, origin, clip);
        self.winding
            .push_tile(clip, rule == Rule::EvenOdd, &vertices);
        self.push_quad_instance(
            Point::new(left as f32, top as f32),
            width as f32,
            height as f32,
            sx as f32,
            sy as f32,
            CoverageSource::Sheet, // whichever lane drew it
            color,
            resolved.rect,
            style,
            mask,
        )
    }

    /// Pack into scratch, charging is the caller's; splits from `push_scratch_quad`
    /// so residue planning can pack without emitting a quad.
    pub(super) fn pack_scratch(
        &mut self,
        tile: &raster::CoverageMask,
    ) -> Result<(u32, u32), RenderError> {
        // The sheet is packed in encounter order and ADR 0034 made that order
        // load-bearing, so anything queued takes its shelf first (`parallel`).
        self.drain_queue()?;
        // Its own refusal, not the frame budget's: this one is about texture
        // capacity, and a message whose arithmetic contradicts itself costs the
        // reader the diagnosis (QUORRA_FEEDBACK.md section 3 was exactly that report).
        let span = self.clock.start();
        let packed = self.scratch.pack(tile);
        self.clock.staging(span);
        packed.ok_or_else(|| self.scratch.exhausted(tile.width, tile.height))
    }

    /// Pack `tile` on the sheet and draw it at `dest`, answering where on the sheet it lies.
    #[expect(clippy::cast_precision_loss)]
    // one draw's parameters, threaded once
    pub(super) fn push_scratch_quad(
        &mut self,
        tile: &raster::CoverageMask,
        dest: Point,
        color: raster_scene::Color,
        clip: Rect,
        style: DrawStyle,
        mask: Option<u32>,
    ) -> Result<(u32, u32), RenderError> {
        let (sx, sy) = self.pack_scratch(tile)?;
        self.push_quad_instance(
            dest,
            tile.width as f32,
            tile.height as f32,
            sx as f32,
            sy as f32,
            CoverageSource::Sheet,
            color,
            clip,
            style,
            mask,
        )?;
        Ok((sx, sy))
    }
}
