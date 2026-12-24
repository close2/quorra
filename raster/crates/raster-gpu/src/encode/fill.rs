//! The fill arm, and the choice of lane that is the whole of what it does.
//!
//! A fill is the command a document draws almost everything with, and nothing about it
//! says which lane should draw it: the same `Command::Fill` is a glyph at nine pixels,
//! a rectangle stated as four edges (ADR 0047), a page-sized clip shape, or a gradient
//! over an outline. So this file is one decision taken in one place, in the order the
//! conditions can be asked in — visibility before the implicit group a non-`Normal`
//! blend would wrap the fill in (§11.3.5), the rectangle lane before any coverage is
//! considered, then [`Encoder::fill_solid`]'s three: the device lane for a tile the
//! cache is no use for, the atlas for one it will hold and re-read, the sheet for
//! everything left.
//!
//! [`SolidFill`] exists for the same reason the decision does: the arm asks the cache
//! one question and hands the same fill to whichever of three lanes answers, and
//! threading the fill's own description through each of them by hand is how two of them
//! come to disagree about it.

use raster_scene::{Affine, BlendMode, ClipId, Compose, FillRule, MaskId, OutlineId, Paint};

use super::clips::ResolvedClip;
use super::device_space::{apply, compose, tile_side, transform_preserves_axes};
use super::parallel::{Draw, Job};
use super::rare::{PaintLane, RarePaint};
use super::thin::ThinAxis;
use super::{ChildOp, DrawStyle, Encoder, Op};
use crate::atlas::GlyphPlacement;
use crate::error::RenderError;
use crate::raster::{self, DeviceTransform, Polyline, Rule};
use crate::startup::Coverage;

/// One solid fill, resolved as far as the lane choice needs it.
///
/// A struct rather than nine parameters: the arm that draws it asks the cache one
/// question and then hands the same fill to whichever of three lanes answers, and
/// threading the fill's own description through each of them by hand is how two of them
/// come to disagree about it.
///
/// The lifetime is the **resource store's**, not the encoder's borrow: it carries the
/// outline the caller already looked up, which is what keeps the hottest walk in the
/// tree to one hash probe per solid fill instead of two ([`Encoder::fill_solid`]).
///
/// `Copy`, so that a repeat of a queued atlas key can carry its fill to the commit and be
/// walked again there where the atlas still lacks the key (ADR 1409).
#[derive(Clone, Copy)]
pub(super) struct SolidFill<'a> {
    outline: OutlineId,
    /// The outline's resident geometry, looked up once by [`Encoder::encode_fill`].
    ///
    /// `&'a StoredOutline` and not a second `OutlineId` lookup: this is a borrow of the
    /// store, which the encoder holds as `&'a ResourceStore` for the whole frame, so it
    /// is independent of the `&mut self` the three lanes below need. Measured on the
    /// caller's 58 009-mark page (callgrind, `raster/doc/notes-fill-solid-lookup.md`): the
    /// second probe was **9.5 M instructions, 2.3 % of that page's `recording`**, and
    /// **5.8 % of the dense-text archetype's**.
    stored: &'a crate::resources::StoredOutline,
    /// The scene's transform, which is what the census counted by.
    transform: Affine,
    /// The same transform composed with the viewport, which is what the tile is
    /// rasterised and keyed by.
    to_device: DeviceTransform,
    pub(super) rule: Rule,
    pub(super) color: raster_scene::Color,
    /// Device bounds: min x, min y, max x, max y.
    bounds: (f32, f32, f32, f32),
    pub(super) style: DrawStyle,
    pub(super) mask: Option<u32>,
}

/// One §10.7.4 mark's ink: the command's own paint, resolved as far as a mark needs.
#[derive(Clone, Copy)]
pub(super) enum MarkInk {
    /// A solid colour, which may take the analytic rectangle lane.
    Solid(raster_scene::Color),
    /// A resolved rare paint, which goes over a coverage quad.
    Rare(RarePaint),
}

/// The snapped mark: the run of whole device pixels the collapsed axis passes
/// through, as a device rectangle — the caller's `snapped_span` without the
/// round-trip through the placement's inverse, since this side's output is already
/// device geometry.
///
/// `None` where the device box is degenerate in neither axis or in both, which an
/// axis-preserving placement of a subpath collapsed along exactly one axis cannot
/// produce — the same guard as theirs, kept because reading it off the arithmetic is
/// cheaper than trusting the table's, and a mark on the wrong axis would be a line
/// across the page. The caller then falls back to the band, and so does this side.
#[expect(
    clippy::float_cmp,
    reason = "exactness identifies the collapsed axis, as in the caller's snapped_span: an \
              axis-preserving placement carries a shared coordinate to a shared coordinate \
              through the same arithmetic"
)]
fn snapped_mark(
    mark: &crate::resources::CollapsedMark,
    to_device: &DeviceTransform,
) -> Option<raster_scene::Rect> {
    let a = apply(to_device, mark.min);
    let b = apply(to_device, mark.max);
    let (x0, x1) = (a.x.min(b.x), a.x.max(b.x));
    let (y0, y1) = (a.y.min(b.y), a.y.max(b.y));
    let (lo, hi) = if x0 == x1 && y0 != y1 {
        let column = x0.floor();
        (
            raster_scene::Point::new(column, y0),
            raster_scene::Point::new(column + 1.0, y1),
        )
    } else if y0 == y1 && x0 != x1 {
        let row = y0.floor();
        (
            raster_scene::Point::new(x0, row),
            raster_scene::Point::new(x1, row + 1.0),
        )
    } else {
        return None;
    };
    if !lo.x.is_finite() || !lo.y.is_finite() || !hi.x.is_finite() || !hi.y.is_finite() {
        return None;
    }
    Some(raster_scene::Rect::new(lo, hi))
}

/// The band of one device pixel along a line across the axes, as four device corners: the
/// segment between the images of `from` and `to`, widened by half a device pixel each side
/// along its own normal — the caller's `append_band_across`, stated directly in device space
/// where theirs round-trips through the placement's inverse (ulps, inside ADR 0082's
/// contract). `None` where the two ends land on one device point.
fn band_across(
    to_device: &DeviceTransform,
    from: raster_scene::Point,
    to: raster_scene::Point,
) -> Option<[raster_scene::Point; 4]> {
    let (p, q) = (apply(to_device, from), apply(to_device, to));
    let (dx, dy) = (
        f64::from(q.x) - f64::from(p.x),
        f64::from(q.y) - f64::from(p.y),
    );
    let length = dx.hypot(dy);
    if length == 0.0 || !length.is_finite() {
        return None;
    }
    let (nx, ny) = (-dy / length / 2.0, dx / length / 2.0);
    let corner = |at: raster_scene::Point, side: f64| {
        raster_scene::Point::new(
            narrow(f64::from(at.x) + side * nx),
            narrow(f64::from(at.y) + side * ny),
        )
    };
    Some([
        corner(p, 1.0),
        corner(q, 1.0),
        corner(q, -1.0),
        corner(p, -1.0),
    ])
}

/// An `f64` device coordinate carried back to `f32`.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a device coordinate computed in f64 from f32 inputs and half a pixel, rounded \
              once; a non-finite result is declined by push_mark_corners"
)]
fn narrow(value: f64) -> f32 {
    value as f32
}

/// Whether drawing a fill's §10.7.4 marks and its area one after another leaves what their
/// union drawn once would: an opaque colour under a composite that keeps `1 − coverage` of what
/// is there, or adds to the `1 − alpha` the backdrop left, so that a second opaque pass over a
/// whole pixel finds nothing left to change. `Compose::Plus` sums, and is not one of them.
fn composites_as_one(paint: Paint, compose_mode: Compose) -> bool {
    matches!(paint, Paint::Solid(color) if color.a >= 1.0) && compose_mode != Compose::Plus
}

/// The most pairs of marks [`portions_may_meet`] asks about before it answers that they may.
///
/// A ruled page is one fill of hundreds of rulings, and a pair is four comparisons; past this many
/// the layer the answer costs is cheaper than the question.
const MOST_MARK_PAIRS: usize = 1 << 14;

/// Whether two of a fill's portions — its §10.7.4 marks, and the area of the subpaths that have
/// one — may put coverage in one device pixel under `to_device`.
///
/// Asked of whole-pixel boxes, so a `false` is certain. A mark reaches half a device pixel either
/// side of the line it stands for, or fills the pixels that line passes through, and the box
/// here covers both.
fn portions_may_meet(
    stored: &crate::resources::StoredOutline,
    to_device: &DeviceTransform,
) -> bool {
    let pixels = |held: [f32; 4], reach: f32| {
        let (x0, y0, x1, y1) = corner_bounds(held, to_device);
        [
            (x0 - reach).floor(),
            (y0 - reach).floor(),
            (x1 + reach).ceil(),
            (y1 + reach).ceil(),
        ]
    };
    let meet =
        |a: &[f32; 4], b: &[f32; 4]| a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3];
    let marks: Vec<[f32; 4]> = stored
        .marks
        .iter()
        .map(|mark| pixels([mark.min.x, mark.min.y, mark.max.x, mark.max.y], 0.5))
        .collect();
    if let Some(area) = stored.area_box {
        let area = pixels(area, 0.0);
        if marks.iter().any(|mark| meet(mark, &area)) {
            return true;
        }
    }
    marks.len().saturating_mul(marks.len()) / 2 > MOST_MARK_PAIRS
        || marks
            .iter()
            .enumerate()
            .any(|(i, a)| marks.iter().skip(i.saturating_add(1)).any(|b| meet(a, b)))
}

/// The linear part of a transform as the bits a census counts by.
///
/// The *scene's* transform, not the device's: the two differ by the viewport, which is
/// one affine for the whole frame, so equal scene linear parts compose to equal device
/// ones and the census can be taken before a viewport is in hand.
fn linear_bits(transform: Affine) -> [u32; 4] {
    [
        transform.a.to_bits(),
        transform.b.to_bits(),
        transform.c.to_bits(),
        transform.d.to_bits(),
    ]
}

impl<'a> Encoder<'a> {
    /// The fill arm of the command walk: pick the glyph or path lane by device size
    /// and residue state; route non-Normal blends through an implicit child layer;
    /// mark `Compose::Src` for the knockout two-pass (brief section 4.1).
    #[expect(clippy::too_many_arguments)] // one command's fields, destructured once
    pub(super) fn encode_fill(
        &mut self,
        outline: OutlineId,
        transform: Affine,
        rule: FillRule,
        paint: Paint,
        clip: Option<ClipId>,
        blend: BlendMode,
        compose_mode: Compose,
        mask: Option<MaskId>,
    ) -> Result<(), RenderError> {
        let mask = self.use_mask(mask)?;
        // ISO 32000-2 §11.3.6: "An alpha value of αs = 0.0 or αb = 0.0 results in no blend
        // mode effect". An element of a knockout group composites with the group's initial
        // backdrop, which is transparent here — the builder refuses a non-isolated knockout
        // group — so §11.7.4.3's mode computes Normal's arithmetic in that position, and the
        // element takes the group's knockout pass like any other (`doc/adr/1295`).
        let compose_mode = if self.style == DrawStyle::Knockout && compose_mode.overprints() {
            Compose::SrcOver
        } else {
            compose_mode
        };
        let stored = self
            .resources
            .outline(outline)
            .ok_or(RenderError::UnknownOutline { outline })?;
        let to_device = compose(transform, self.viewport);
        let resolved = self.resolve_clip(clip)?;
        // A residue clip meets every tile from frame-wide rasterisations,
        // and it also routes a compute-lane fill back through the cache lanes: no
        // record rebuilds either, so the frame re-walks (`replay.rs`).
        if resolved.residues.is_some() {
            self.unreplayable();
        }
        self.record_fill(outline, stored, transform, rule, paint, clip, compose_mode);
        // The compute lane bounds by the resident control box's corners — for an
        // axis-preserving transform the same box to the bit, for a rotated one a
        // superset whose extra pixels read zero coverage (ADR 0083) — because the
        // direct hull walks every control point per placement, and on a page of
        // distinct outlines that walk *was* the encode.
        let bounds = if self.coverage == Coverage::Compute
            && matches!(paint, Paint::Solid(_))
            && resolved.residues.is_none()
        {
            Some(corner_bounds(stored.control_box, &to_device))
        } else {
            self.hulls.bounds(outline, &stored.segments, &to_device)
        };
        // A *solid* fill's visibility follows from its outline alone, so it is decided
        // here — before the implicit group a non-Normal blend would otherwise wrap it
        // in, which is the expensive half of an off-screen blended fill. A shaded fill
        // waits until `shaded_geometry` has resolved its paint: an unknown ramp or mesh
        // id must refuse by name wherever the fill happens to land, and a refusal that
        // depended on the viewport would be a worse defect than the work it saved.
        if matches!(paint, Paint::Solid(_)) && bounds.is_none_or(|b| self.culled(b, &resolved)) {
            return Ok(());
        }
        if blend != BlendMode::Normal && self.style == DrawStyle::Over {
            return self.fill_through_blend_group(
                outline,
                transform,
                rule,
                paint,
                clip,
                blend,
                compose_mode,
                mask,
            );
        }
        // §11.7.4.3's mode in a proper subset of the channels has no blend state of its
        // own, and draws through a layer (`doc/adr/1295`); the builder refused it beside
        // any other blend mode, so the arm above cannot also have taken it.
        if let Compose::DestOverIn(kept) = compose_mode {
            return self
                .fill_through_overprint_group(outline, transform, rule, paint, clip, kept, mask);
        }
        let style = self.style_of(compose_mode);
        if self.draws_a_portion_twice(stored, style, (paint, compose_mode, mask), &to_device) {
            return self.fill_as_one_object(
                outline,
                transform,
                rule,
                paint,
                clip,
                compose_mode,
                mask,
            );
        }
        self.distinct_outlines.insert(outline.0);
        self.segments = self.segments.saturating_add(stored.segments.len() as u64);
        let rule = match rule {
            FillRule::NonZero => Rule::NonZero,
            FillRule::EvenOdd => Rule::EvenOdd,
        };
        let source = match PaintLane::from(paint) {
            PaintLane::Rare(source) => source,
            PaintLane::Solid(color) => {
                let Some(bounds) = bounds else {
                    return Ok(()); // no geometry: draws nothing
                };
                let placement = SolidFill {
                    outline,
                    stored,
                    transform,
                    to_device,
                    rule,
                    color,
                    bounds,
                    style,
                    mask,
                };
                return self.fill_solid_lanes(&placement, &resolved);
            }
        };
        // Shading, mesh or function paint (§8.7.4.5): one quad over a coverage source.
        // The rect-hinted case needs no scratch tile — analytic coverage, mirroring the
        // rectangle lane (ADR 0011).
        let Some(rare) = self.rare_paint(source)? else {
            return Ok(());
        };
        // The paint is resolved, so the fill may now be dropped for being out of
        // sight — the half of the solid lane's test that had to wait.
        if bounds.is_none_or(|b| self.culled(b, &resolved)) {
            return Ok(());
        }
        // §10.7.4's marks again, with the command's own paint — the clause names the
        // shape, not the ink (the caller's `pdf_render::collapsed` fills its marks
        // with the command's paint for the same reason).
        let ink = MarkInk::Rare(rare);
        self.encode_collapsed_marks(&stored.marks, &to_device, &resolved, ink, style, mask)?;
        if resolved.residues.is_none()
            && transform_preserves_axes(&to_device)
            && let Some(rect) = stored.rect_hint
        {
            return self.push_rare_rect(rare, rect, &to_device, &resolved, style, mask);
        }
        let span = self.clock.start();
        let polylines = raster::flatten_within(&stored.segments, to_device, self.max_path_edges)?;
        self.clock.geometry(span);
        self.push_rare_coverage(rare, &polylines, rule, &resolved, style, mask)
    }

    /// The fill's replay record, before any viewport question is asked: a fill culled
    /// at *this* viewport may be visible at the one the records are replayed for, so
    /// the cull must not decide whether it is remembered (`replay.rs`, ADR 0087). The
    /// style is the same expression the solid arm computes; a blended fill re-enters
    /// through a child layer, which takes the whole frame off the replay road before
    /// the copy could lie.
    #[expect(clippy::too_many_arguments)] // the fill's own fields, forwarded once
    fn record_fill(
        &mut self,
        outline: OutlineId,
        stored: &crate::resources::StoredOutline,
        transform: Affine,
        rule: FillRule,
        paint: Paint,
        clip: Option<ClipId>,
        compose_mode: Compose,
    ) {
        let style = self.style_of(compose_mode);
        if let Paint::Solid(color) = paint {
            self.record(super::ReplayRecord::SolidFill {
                outline: outline.0,
                control_box: stored.control_box,
                rect_hint: stored.rect_hint,
                marks: stored.marks.clone(),
                transform,
                even_odd: rule == FillRule::EvenOdd,
                color,
                clip,
                style,
            });
        } else {
            // A rare paint re-resolves per frame; the replay re-dispatches the whole
            // command, in order.
            self.record_slow();
        }
    }

    /// Whether a fill drawn in `style` as its marks and then its area would lay its paint down
    /// twice in some pixel, which [`Self::fill_as_one_object`] is for.
    fn draws_a_portion_twice(
        &mut self,
        stored: &crate::resources::StoredOutline,
        style: DrawStyle,
        (paint, compose_mode, mask): (Paint, Compose, Option<u32>),
        to_device: &DeviceTransform,
    ) -> bool {
        // A soft mask's value multiplies each portion's coverage, so through one an opaque
        // colour is laid down twice like a translucent one (their ADR 9879).
        if stored.marks.is_empty()
            || style == DrawStyle::Knockout
            || (mask.is_none() && composites_as_one(paint, compose_mode))
        {
            return false;
        }
        // Whether two portions share a pixel is this viewport's answer, so no record of the fill
        // holds at another (`replay.rs`).
        self.unreplayable();
        portions_may_meet(stored, to_device)
    }

    /// A fill whose §10.7.4 marks and area share pixels, met with its backdrop once
    /// (ISO 32000-2 §11.6.2, ADR 9686).
    ///
    /// > Portions of an object shall not be composited with one another, even if they are
    /// > described in a way that would seem to cause overlaps
    ///
    /// The marks and the area are portions of one fill, drawn through
    /// different lanes. Under a translucent paint two draws would apply it twice where they
    /// overlap, so both go into a layer in the knockout style, where the later replaces the
    /// earlier within its own coverage (§11.4.6), and the layer meets the backdrop once, under
    /// the fill's own compose operator and soft mask. The clip stays with the portions, as
    /// [`Self::fill_through_blend_group`]'s does.
    #[expect(clippy::too_many_arguments)] // the fill's own parameters, forwarded once
    fn fill_as_one_object(
        &mut self,
        outline: OutlineId,
        transform: Affine,
        rule: FillRule,
        paint: Paint,
        clip: Option<ClipId>,
        compose_mode: Compose,
        mask: Option<u32>,
    ) -> Result<(), RenderError> {
        let outer = std::mem::replace(&mut self.style, DrawStyle::Knockout);
        let child = self.plan_child(|encoder| {
            encoder.encode_fill(
                outline,
                transform,
                rule,
                paint,
                clip,
                BlendMode::Normal,
                Compose::SrcOver,
                None,
            )
        });
        self.style = outer;
        self.push_op(Op::Child(ChildOp::implicit_object_group(
            child?,
            compose_mode,
            mask,
        )))
    }

    /// The marks ISO 32000-2 §10.7.4 asks for, one per collapsed subpath, placed on
    /// this viewport's pixel grid from the resident collapse table
    /// ([`StoredOutline::marks`](crate::resources::StoredOutline)).
    ///
    /// > A shape shall be scan-converted by painting any pixel whose half-open square
    /// > region intersects the shape, no matter how small the intersection is. This
    /// > ensures that no shape ever disappears as a result of unfavourable placement
    /// > relative to the device pixel grid […] A zero-width or zero-height rectangle
    /// > paints a line 1 pixel wide.
    ///
    /// The arithmetic mirrors the caller's `pdf_render::collapsed` statement for
    /// statement, as [`raster::resolve_width`] mirrors their width resolution
    /// (ADR 0085) — their CPU oracle keeps the original and the cross-lane gates
    /// compare the two continuously:
    ///
    /// - Under an **axis-preserving, invertible** placement, the mark is the run of
    ///   whole device pixels the collapsed axis passes through: the axis's device
    ///   coordinate `v` lies in row or column `floor(v)`, and the mark spans
    ///   `floor(v)` to `floor(v) + 1` while the other axis keeps the subpath's own
    ///   extent (their `snapped_span` — stated here directly in device space, where
    ///   they round-trip through the placement's inverse because their output is path
    ///   geometry; the difference is ulps on coordinates that are exact integers
    ///   here, inside ADR 0082's contract).
    /// - Otherwise — a rotation, a shear, a placement with no inverse left to name a
    ///   grid — the mark is a **band** one device pixel thick about the subpath's own
    ///   line, stated in outline space as `1 / max_stretch` (their `thinnest_line`)
    ///   and carried through the placement (their `band_span`).
    ///
    /// - A **point** is the device pixel under it and a **line across the axes** the band
    ///   of one device pixel along it, each placed in device space under any invertible
    ///   placement (their `append_pixel_under` and `append_band_across`, their ADR 2330).
    ///
    /// No stretch at all — a placement that lengthens nothing — leaves no space for a
    /// mark to be stated in, and makes none: their `split_collapsed_fill` returns
    /// nothing on the same test.
    pub(super) fn encode_collapsed_marks(
        &mut self,
        marks: &[crate::resources::CollapsedMark],
        to_device: &DeviceTransform,
        resolved: &ResolvedClip,
        ink: MarkInk,
        style: DrawStyle,
        mask: Option<u32>,
    ) -> Result<(), RenderError> {
        // Empty for almost every outline, and first so the hottest walk pays one
        // branch: the collapse table is resident precisely so this costs nothing
        // where there is nothing.
        if marks.is_empty() {
            return Ok(());
        }
        let stretch = to_device.max_stretch();
        if !stretch.is_finite() || stretch <= 0.0 {
            return Ok(());
        }
        // The grid exists where a device axis is an outline axis and the placement
        // has an inverse — the same two conditions as the caller's, though only the
        // first is arithmetic this side needs: a singular placement has flattened
        // the page onto a line, so there is no pixel grid for the snap to be right
        // about, and the band draws what the oracle draws.
        let determinant = to_device.a * to_device.d - to_device.b * to_device.c;
        let invertible = determinant.is_finite() && determinant != 0.0;
        let snappable = transform_preserves_axes(to_device) && invertible;
        for mark in marks {
            // A point and a line across the axes are placed in device space under any
            // invertible placement, as the caller's `append_pixel_under` and
            // `append_band_across` place them (their ADR 2330); without an inverse there
            // is no grid to name a pixel of, and they make no mark.
            match mark.lies {
                crate::resources::Lies::AtPoint => {
                    if invertible {
                        let device = apply(to_device, mark.min);
                        let (column, row) = (device.x.floor(), device.y.floor());
                        let pixel = raster_scene::Rect::new(
                            raster_scene::Point::new(column, row),
                            raster_scene::Point::new(column + 1.0, row + 1.0),
                        );
                        self.push_device_rect(pixel, resolved, ink, style, mask)?;
                    }
                    continue;
                }
                crate::resources::Lies::Across { from, to } => {
                    if invertible && let Some(corners) = band_across(to_device, from, to) {
                        self.push_mark_corners(corners, resolved, ink, style, mask)?;
                    }
                    continue;
                }
                crate::resources::Lies::Vertical | crate::resources::Lies::Horizontal => {}
            }
            let device_rect = if snappable {
                snapped_mark(mark, to_device)
            } else {
                None
            };
            if let Some(rect) = device_rect {
                self.push_device_rect(rect, resolved, ink, style, mask)?;
                continue;
            }
            // The band: half the thinnest line each side of the collapsed axis, in
            // outline space, carried through the placement (their `band_span`).
            let half = (1.0 / stretch) / 2.0;
            let (lo, hi) = if mark.lies == crate::resources::Lies::Vertical {
                (
                    raster_scene::Point::new(mark.min.x - half, mark.min.y),
                    raster_scene::Point::new(mark.min.x + half, mark.max.y),
                )
            } else {
                (
                    raster_scene::Point::new(mark.min.x, mark.min.y - half),
                    raster_scene::Point::new(mark.max.x, mark.min.y + half),
                )
            };
            self.push_mark_corners(
                [
                    apply(to_device, lo),
                    apply(to_device, raster_scene::Point::new(hi.x, lo.y)),
                    apply(to_device, hi),
                    apply(to_device, raster_scene::Point::new(lo.x, hi.y)),
                ],
                resolved,
                ink,
                style,
                mask,
            )?;
        }
        Ok(())
    }

    /// A mark that is a rectangle in device space: the analytic lane where a solid
    /// rectangle would take it (ADR 0007), and the coverage quad where it cannot.
    fn push_device_rect(
        &mut self,
        rect: raster_scene::Rect,
        resolved: &ResolvedClip,
        ink: MarkInk,
        style: DrawStyle,
        mask: Option<u32>,
    ) -> Result<(), RenderError> {
        if let (MarkInk::Solid(color), None) = (ink, &resolved.residues) {
            let clipped = rect.intersection(resolved.rect).intersection(self.visible);
            if !clipped.is_empty() {
                self.push_rect_instance(clipped, color, style, mask)?;
            }
            return Ok(());
        }
        self.push_mark_corners(
            [
                rect.min,
                raster_scene::Point::new(rect.max.x, rect.min.y),
                rect.max,
                raster_scene::Point::new(rect.min.x, rect.max.y),
            ],
            resolved,
            ink,
            style,
            mask,
        )
    }

    /// One mark as four device corners through the coverage path — the route for a
    /// residue clip, a rare paint, or a band under an oblique placement. Non-finite
    /// corners make no mark, as in the caller's `append_mark`.
    fn push_mark_corners(
        &mut self,
        corners: [raster_scene::Point; 4],
        resolved: &ResolvedClip,
        ink: MarkInk,
        style: DrawStyle,
        mask: Option<u32>,
    ) -> Result<(), RenderError> {
        if corners.iter().any(|p| !p.x.is_finite() || !p.y.is_finite()) {
            return Ok(());
        }
        let polylines = vec![Polyline::polygon(corners.to_vec())];
        match ink {
            MarkInk::Solid(color) => self.push_coverage_styled(
                &polylines,
                Rule::NonZero,
                color,
                resolved,
                style,
                None,
                mask,
            ),
            MarkInk::Rare(rare) => {
                self.push_rare_coverage(rare, &polylines, Rule::NonZero, resolved, style, mask)
            }
        }
    }

    /// A solid fill's §10.7.4 marks, then the rectangle lane where its outline is one, and
    /// [`Encoder::fill_solid`]'s three lanes for everything else.
    fn fill_solid_lanes(
        &mut self,
        fill: &SolidFill<'a>,
        resolved: &ResolvedClip,
    ) -> Result<(), RenderError> {
        // ISO 32000-2 §10.7.4's marks for the subpaths that enclose no area,
        // placed per viewport from the resident collapse table — before the
        // fill itself, whose area rules paint nothing of them at any scale.
        let ink = MarkInk::Solid(fill.color);
        self.encode_collapsed_marks(
            &fill.stored.marks,
            &fill.to_device,
            resolved,
            ink,
            fill.style,
            fill.mask,
        )?;
        // A rectangle is not a path (RENDER_LIBRARY.md section 6.4) and a fill is the only
        // way a document says one: the caller's 995-page corpus emits no
        // `Command::Rect` at all, so this is the door real pages take to ADR 0007's
        // lane (ADR 0047). The three conditions are the shaded arm's in `encode_fill`, and
        // each is the same requirement seen on a different paint:
        //
        // - a **residue** clip has to meet a coverage mask, and the
        //   analytic lane has nowhere to put one;
        // - an **oblique** transform makes the four edges a parallelogram, whose
        //   coverage `rect.wgsl` cannot express;
        // - `rect_hint` is what says the outline is four axis-aligned edges at all.
        //
        // The **fill rule** is deliberately not among them. `axis_aligned_rect`
        // accepts exactly one closed subpath of four corners, and for a simple
        // closed curve §8.5.3.3.3's even-odd rule and §8.5.3.3.2's non-zero rule
        // bound the same region: a ray from an interior point crosses the boundary
        // an odd number of times, and those crossings sum to a winding of ±1
        // whichever direction the corners were given in. So `rule` cannot change
        // the mark, which is why it is not asked about here.
        if resolved.residues.is_none()
            && transform_preserves_axes(&fill.to_device)
            && let Some(hint) = fill.stored.rect_hint
        {
            match self.clipped_device_rect(hint, &fill.to_device, resolved) {
                Some(device_rect) => {
                    self.push_rect_instance(device_rect, fill.color, fill.style, fill.mask)?;
                }
                // `encode_fill`'s cull tests bounds inflated by `CULL_MARGIN`; this
                // one is exact, so it can still fire, and a command that reaches no
                // pixel is counted wherever it is discovered.
                None => self.note_culled(),
            }
            return Ok(());
        }
        self.fill_solid(fill, resolved)
    }

    /// The solid arm of the fill walk: three lanes, and the cache decides between them.
    ///
    /// In order of preference, and each condition is stated where it is asked:
    /// [`Encoder::take_gpu_lane`] for a tile the cache is no use for, the glyph lane for
    /// one it will hold and re-read, the scratch path for everything left — a residue
    /// clip, or a tile too large for the atlas whose triangles cost more than its
    /// coverage.
    ///
    /// The outline arrives inside the [`SolidFill`] rather than being looked up again:
    /// [`Encoder::encode_fill`] has already taken the `UnknownOutline` refusal for this
    /// id, so a second lookup here could only ever succeed — and did, once per solid
    /// fill, on the hottest walk in the tree.
    pub(super) fn fill_solid(
        &mut self,
        fill: &SolidFill<'a>,
        resolved: &ResolvedClip,
    ) -> Result<(), RenderError> {
        let stored = fill.stored;
        if self.coverage == Coverage::Compute && self.compute_takes(fill, resolved) {
            return self.fill_on_compute_priced(fill, resolved);
        }
        let (bx0, by0, bx1, by1) = fill.bounds;
        let (tile_width, tile_height) = (tile_side(bx0, bx1), tile_side(by0, by1));
        // What the cache would do with this placement, asked once and answered by the
        // atlas and the census together (ADR 0029). Both lanes below read this one
        // answer: a lane chosen on one reading of the cache and taken on another is how
        // a tile ends up rasterised twice, or not at all.
        let placed_once =
            self.census
                .placed_once(fill.outline.0, linear_bits(fill.transform), fill.rule);
        let placement = GlyphPlacement::of(fill.outline, &fill.to_device, fill.rule, self.quantum);
        if self.follow_queued(fill, resolved, placement, (tile_width, tile_height))? {
            return Ok(()); // a repeat of a queued key, read at its commit (ADR 1409)
        }
        let cache = self.prospect_for(placement, tile_width, tile_height, placed_once)?;
        // The GPU lane takes the outline as quadratics, not polylines — which is the
        // whole of why its cost does not grow with the magnification: there is no
        // flattening here to be done again at a new scale, and no atlas in front of it
        // to be cold (ADR 0016).
        //
        // **The order of the three tests below is the optimisation** (ADR 0075). The
        // conversion into quadratics is the most expensive thing an outline ever costs —
        // 490 instructions per segment, 156 ms of the caller's 187.6 ms launch scene
        // phase when it ran at upload — and every test that can answer without it is
        // asked first. A host on `Coverage::Cpu` stops at `gpu_lane_admissible` and
        // converts nothing, ever; `examples/outline_upload.rs` is the measurement.
        if self.gpu_lane_admissible(
            resolved,
            cache,
            // A fill has no width of its own, so its device box is the whole measure —
            // and for a curve that box is the control hull's, which over-states a thin
            // curve's extent. Both limits are stated on [`ThinAxis`] (ADR 0070).
            ThinAxis::of(fill.bounds, None),
        ) {
            // Copied out of `self` so the borrow is the store's `'a` and not a reborrow
            // of the `&mut self` `push_gpu_tile` needs below.
            let resources = self.resources;
            let quads = stored.quads(resources.budget())?;
            // Emptiness and the triangle count were two questions of one converted form;
            // asking them in this order rather than before the conversion changes which
            // test answers first and not what the conjunction answers.
            if !quads.is_empty()
                && Self::triangles_admissible(tile_width, tile_height, quads.triangle_count())
            {
                let Some(tile) = self.visible_tile(fill.bounds, resolved) else {
                    return Ok(());
                };
                let device = fill.to_device;
                return self.push_gpu_tile(
                    tile,
                    fill.rule,
                    fill.color,
                    resolved,
                    fill.style,
                    fill.mask,
                    |out, origin, clip| {
                        quads.append_triangles(
                            |p| {
                                let q = apply(&device, p);
                                [q.x + origin[0], q.y + origin[1]]
                            },
                            clip,
                            out,
                        );
                    },
                );
            }
        }
        // Cacheable is a question for the atlas — how much of it this tile would take —
        // rather than a constant here (ADR 0024). A residue chain still takes the
        // scratch path: the clip multiplies into the tile, so the tile is not the glyph
        // and would poison the cache for every other placement of it.
        if let (None, Some((placement, entry))) = (resolved.residues.as_ref(), cache.admission()) {
            // The tile is rasterised at the *quantised* phase and drawn at the integer
            // origin: that split is the whole of what the quantum does (ADR 0009).
            let tile_transform = DeviceTransform {
                e: placement.phase[0],
                f: placement.phase[1],
                ..fill.to_device
            };
            let inserts = entry.is_none();
            self.enqueue(
                Job::glyph(
                    &stored.segments,
                    tile_transform,
                    fill.rule,
                    placement.key,
                    placement.origin,
                    entry,
                    // The tile the atlas was just asked about, which is the hull's box and so
                    // an upper bound on the one the rasteriser will make.
                    u64::from(tile_width).saturating_mul(u64::from(tile_height)),
                    Draw::new(fill.color, resolved.rect, fill.style, fill.mask),
                )
                .of_outline(stored),
            )?;
            if inserts {
                self.note_atlas_insert(tile_width, tile_height);
            }
            return Ok(());
        }
        // ADR 0090's hybrid: a tile the atlas will not hold flattens on the device
        // where one is worth using. After the atlas admission — glyphs keep the cache
        // and its replay — and gated off residues exactly as the compute lane itself
        // is. The two lanes compute the same coverage and differ only where a pixel's
        // lands on a rounding tie, by one level (`tests/compute_lane.rs`, ADR 1407), so
        // the reroute is invisible except in time — and it is taken or declined on the
        // one-threaded walk's answer (`prospect_for`), whatever the thread count.
        if self.assisted(fill, resolved)? {
            return Ok(());
        }
        if let Some(rect) = self.deferrable_bounds(resolved) {
            let bound = self.tile_bound(fill.bounds, resolved);
            let job = Job::sheet(
                &stored.segments,
                fill.to_device,
                None,
                fill.rule,
                rect,
                bound,
                Draw::new(fill.color, resolved.rect, fill.style, fill.mask).under(resolved),
            );
            // A residue-clipped fill asks the two-values question of its own tile, as the
            // walk's `coverage_tile` does, so that moving it off the thread moves no pixel
            // (ADR 1395); an unclipped one takes the outline's answer (ADR 1389).
            return self.enqueue(if resolved.residues.is_some() {
                job
            } else {
                job.of_outline(stored)
            });
        }
        let span = self.clock.start();
        let polylines =
            raster::flatten_within(&stored.segments, fill.to_device, self.max_path_edges)?;
        self.clock.geometry(span);
        self.push_coverage_styled(
            &polylines, fill.rule, fill.color, resolved, fill.style, None, fill.mask,
        )
    }

    /// The compute lane's route for one solid fill (ADR 0080, ADR 0081): no job and
    /// no flattening — the device holds the outline's segments resident and flattens
    /// them itself. The tile is the control hull's, a superset of the flattened
    /// geometry's, whose extra pixels read zero coverage. Taken before the cache is
    /// consulted, because there is no atlas in front of this lane.
    /// ADR 0090's reroute, taken or declined: `Ok(true)` where the hybrid flattened
    /// this fill on the device, `Ok(false)` where the scratch lane keeps it.
    fn assisted(
        &mut self,
        fill: &SolidFill<'a>,
        resolved: &ResolvedClip,
    ) -> Result<bool, RenderError> {
        if !(self.compute_assist
            && self.coverage == Coverage::Cpu
            && self.compute_takes(fill, resolved)
            && self.processor_would_flatten(fill)
            && self.reroute_keeps_time(fill, resolved))
        {
            return Ok(false);
        }
        self.fill_on_compute(fill, resolved)?;
        Ok(true)
    }

    /// Whether the scratch lane's flattening of this fill stays inside the bound on one path's
    /// edges. The reroute is invisible except in time (ADR 0090), and a refusal is not a time:
    /// a fill the processor would refuse by [`RenderError::PathEdges`] is left to it, so a frame
    /// on [`Coverage::Cpu`] has one verdict whether or not the adapter takes the reroute
    /// (ADR 6317). [`raster::flattens_within`] answers by the cheapest of its bounds that can
    /// (ADR 6518), and counts only where none does.
    fn processor_would_flatten(&self, fill: &SolidFill<'a>) -> bool {
        fill.stored
            .flattens_within(fill.to_device, self.max_path_edges)
    }

    /// Whether the reroute is the lane to take on time (ADR 6469): its tile predicted inside the
    /// bound on one tile's time, or past it and still predicted sooner on the device than on the
    /// processor. The processor's verdict stands either way, so this decides a frame's time and
    /// nothing else (ADR 0090).
    fn reroute_keeps_time(&self, fill: &SolidFill<'a>, resolved: &ResolvedClip) -> bool {
        let Some((_, _, width, height)) = self.visible_tile(fill.bounds, resolved) else {
            return true;
        };
        self.tile_within_time(fill.stored, &fill.to_device, width, height)
            || !self.tile_price.processor_sooner_past(width, height)
    }

    /// Whether the compute lane's tile of `width` × `height` for `stored` under `to_device` is
    /// predicted inside the bound on one tile's time (ADR 6469): its flattening's edges held to the
    /// most the bound leaves the tile by [`raster::flattens_within`] — the outline's own figures,
    /// each curve's halving depth, and the count, the first that answers (ADRs 6518, 6861).
    fn tile_within_time(
        &self,
        stored: &crate::resources::StoredOutline,
        to_device: &DeviceTransform,
        width: u32,
        height: u32,
    ) -> bool {
        let most = self.tile_price.most_edges(width, height);
        stored.flattens_within(*to_device, most)
    }

    /// Under [`Coverage::Compute`], the refusal of a frame whose tile for `stored` is predicted
    /// past the bound on one tile's time (ADR 6469) — before the tile is seated, so that no device
    /// time is spent on a frame the caller draws elsewhere. A tile the view culls costs nothing.
    pub(super) fn refuse_past_time(
        &self,
        stored: &crate::resources::StoredOutline,
        to_device: &DeviceTransform,
        bounds: (f32, f32, f32, f32),
        resolved: &ResolvedClip,
    ) -> Result<(), RenderError> {
        match self.visible_tile(bounds, resolved) {
            Some((_, _, width, height))
                if !self.tile_within_time(stored, to_device, width, height) =>
            {
                Err(RenderError::TileTime {
                    bound: self.tile_price.bound(),
                })
            }
            _ => Ok(()),
        }
    }

    /// Whether the compute lane may draw this fill: no residue clip to meet, and an
    /// outline that winds every point two neighbouring values — the lane integrates the
    /// winding, and an outline that can wind more stays on the scratch lane, which asks
    /// the set (ADR 1389). The device's bound on one path's edges bounds the outline's own
    /// flattening for the question (ADR 6317).
    fn compute_takes(&self, fill: &SolidFill<'a>, resolved: &ResolvedClip) -> bool {
        resolved.residues.is_none() && fill.stored.winds_two_values(self.max_path_edges)
    }

    /// One solid fill onto the compute lane under [`Coverage::Compute`]: refused first where its
    /// tile is predicted past the bound on one tile's time (ADR 6469), which the hybrid's reroute
    /// asks in `assisted` and answers by declining instead.
    fn fill_on_compute_priced(
        &mut self,
        fill: &SolidFill<'a>,
        resolved: &ResolvedClip,
    ) -> Result<(), RenderError> {
        self.refuse_past_time(fill.stored, &fill.to_device, fill.bounds, resolved)?;
        self.fill_on_compute(fill, resolved)
    }

    /// One solid fill onto the compute lane, by [`Encoder::fill_compute`].
    fn fill_on_compute(
        &mut self,
        fill: &SolidFill<'a>,
        resolved: &ResolvedClip,
    ) -> Result<(), RenderError> {
        self.fill_compute(
            fill.outline,
            &fill.to_device,
            fill.bounds,
            fill.rule == Rule::EvenOdd,
            fill.color,
            fill.style,
            fill.mask,
            resolved,
        )
    }

    /// The compute lane's tile for one solid fill: cull to the visible tile, charge,
    /// seat, record for the dispatch, and emit the quad that samples the result.
    ///
    /// Explicit arguments rather than the [`SolidFill`] bundle, because the record
    /// replay (`replay.rs`, ADR 0087) reaches here with every input denormalised — the
    /// bundle's `stored` borrow is the one thing a probe-free replay must not need.
    #[expect(clippy::too_many_arguments)] // one tile's inputs, from two callers
    pub(super) fn fill_compute(
        &mut self,
        outline: OutlineId,
        to_device: &DeviceTransform,
        bounds: (f32, f32, f32, f32),
        even_odd: bool,
        color: raster_scene::Color,
        style: DrawStyle,
        mask: Option<u32>,
        resolved: &ResolvedClip,
    ) -> Result<(), RenderError> {
        // Behind a queued mark the tile queues too, and is seated at its commit: a drain
        // here would cut a zoom step's strokes into runs too short to divide (ADR 1409).
        if !self.queue.is_empty() {
            return self.enqueue(Job::compute(
                outline,
                *to_device,
                bounds,
                even_odd,
                resolved.clone(),
                Draw::new(color, resolved.rect, style, mask),
            ));
        }
        let Some((left, top, width, height)) = self.visible_tile(bounds, resolved) else {
            return Ok(());
        };
        self.charge_tile(width, height)?;
        // The lane's per-tile device bytes: the accumulator floats. The edge buffer is
        // counted by the device and checked there (ADR 0081), and the row jobs stopped
        // existing when the deposit pass learned to search (ADR 0083).
        let acc = u64::from(width.saturating_add(1))
            .saturating_mul(u64::from(height))
            .saturating_mul(4);
        self.charge(acc)?;
        let seat = self
            .scratch
            .reserve(width, height)
            .ok_or_else(|| self.scratch.exhausted(width, height))?;
        #[expect(clippy::cast_precision_loss)] // the corner is a device pixel, the
        // same cast the CPU rasteriser makes on the same value
        let corner = (left as f32, top as f32);
        if !self.compute.push_tile(
            seat,
            (corner.0, corner.1, width, height),
            even_odd,
            [
                to_device.a,
                to_device.b,
                to_device.c,
                to_device.d,
                to_device.e,
                to_device.f,
            ],
            outline.0,
        ) {
            // Only reachable when a host stated a budget past what the lane's u32
            // counters can address; the refusal is the budget's shape because that
            // is what ran out.
            return Err(RenderError::FrameBudgetExceeded {
                needed: u64::from(u32::MAX),
                budget: self.budget,
            });
        }
        #[expect(clippy::cast_precision_loss)] // seats and extents are texels
        return self.push_quad_instance(
            raster_scene::Point::new(corner.0, corner.1),
            width as f32,
            height as f32,
            seat.0 as f32,
            seat.1 as f32,
            super::instance::CoverageSource::Sheet,
            color,
            resolved.rect,
            style,
            mask,
        );
    }
}

/// The box of a box under an affine: the four corners transformed and min/maxed —
/// exact for an axis-preserving transform by `hull.rs`'s monotonicity argument, a
/// superset under rotation (ADR 0083).
pub(super) fn corner_bounds(
    control_box: [f32; 4],
    to_device: &DeviceTransform,
) -> (f32, f32, f32, f32) {
    let corners = [
        apply(
            to_device,
            raster_scene::Point::new(control_box[0], control_box[1]),
        ),
        apply(
            to_device,
            raster_scene::Point::new(control_box[2], control_box[1]),
        ),
        apply(
            to_device,
            raster_scene::Point::new(control_box[0], control_box[3]),
        ),
        apply(
            to_device,
            raster_scene::Point::new(control_box[2], control_box[3]),
        ),
    ];
    let mut bounds = (corners[0].x, corners[0].y, corners[0].x, corners[0].y);
    for corner in &corners[1..] {
        bounds = (
            bounds.0.min(corner.x),
            bounds.1.min(corner.y),
            bounds.2.max(corner.x),
            bounds.3.max(corner.y),
        );
    }
    bounds
}

impl Encoder<'_> {
    /// The pass a fill under `compose` draws in.
    ///
    /// A staged operator names its own pass, and so does §11.7.4.3's destination-over;
    /// anything else inherits the enclosing group's style, which is knockout or over
    /// (ADR 0025 refuses the staged combination at the builder, and [`Encoder::encode_fill`]
    /// takes §11.7.4.3's mode as source-over inside a knockout group, where §11.3.6 gives it
    /// Normal's arithmetic, so these cases cannot overlap). [`Compose::DestOverIn`] never reaches a
    /// pass of its own — [`Encoder::fill_through_overprint_group`] draws it through a
    /// layer — so it is the enclosing style here only for the replay record written
    /// before that route is taken, which the route then abandons.
    pub(super) fn style_of(&self, compose: Compose) -> DrawStyle {
        match compose {
            Compose::Src => DrawStyle::Knockout,
            Compose::DestOut => DrawStyle::DestOut,
            Compose::Plus => DrawStyle::Plus,
            Compose::DestOver => DrawStyle::DestOver,
            Compose::SrcOver | Compose::DestOverIn(_) => self.style,
        }
    }

    /// §11.3.5 for a single element: the implicit one-element group a blended fill
    /// draws through, so the blend function sees the element's own colour rather than
    /// the accumulated layer's.
    ///
    /// Inside a knockout group the element composites with the transparent initial
    /// backdrop, where every blend mode degenerates to Normal — §11.4.6 with §11.3.6's
    /// αb = 0 — so knockout draws never come here.
    #[expect(clippy::too_many_arguments)] // the fill's own parameters, forwarded once
    pub(super) fn fill_through_blend_group(
        &mut self,
        outline: OutlineId,
        transform: Affine,
        rule: FillRule,
        paint: Paint,
        clip: Option<ClipId>,
        blend: BlendMode,
        compose_mode: Compose,
        mask: Option<u32>,
    ) -> Result<(), RenderError> {
        let child = self.plan_child(|encoder| {
            encoder.encode_fill(
                outline,
                transform,
                rule,
                paint,
                clip,
                BlendMode::Normal,
                compose_mode,
                None,
            )
        })?;
        self.push_op(Op::Child(ChildOp::implicit_blend_group(child, blend, mask)))
    }
}
