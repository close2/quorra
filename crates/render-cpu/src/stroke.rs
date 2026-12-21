//! The stroke kernel — ISO 32000-2 §8.5.3.2: a path stroked under its line width, dash, caps and
//! joins.
//!
//! A stroke that folds within its own half-width is built from pieces (`folding`, ADR 1348); a
//! rule thinner than a device pixel is drawn at the coverage its area implies (`sub_pixel_rule`,
//! ADRs 0226 and 0268); a segment whose ink lies in two by two pixels is `crate::thin_segment`'s.

mod folding;
mod sub_pixel_rule;

use pdf_render::{Paint, Path, Stroke, Transform};

use crate::compose::carries_coverage_as_alpha;
use crate::shading::Extent;
use crate::surface::{Placed, ToDevice};
use crate::{CpuRasterError, CpuRasterizer, convert, scan, thin_segment};
use folding::curves_may_fold;
pub use folding::folding_stroke_outline;
use sub_pixel_rule::draw_sub_pixel_rule;

impl CpuRasterizer {
    /// Turns a dash pattern's zero-length dashes into marks, ISO 32000-2 §8.5.3.2.
    ///
    /// > This rule shall apply only to zero-length subpaths of the path being stroked, and
    /// > not to zero-length dashes in a dash pattern of a non-degenerate subpath. In the
    /// > latter case, the line caps shall always be painted, since their orientation is
    /// > determined by the direction of the underlying path
    ///
    /// Errata Collection 3 qualifies that sentence — "In the opaque imaging model, this"
    /// for "This", Issue #103 — and `pdf_render::degenerate`'s module comment carries the
    /// reading; the quotation above is `doc/md/`'s, which is what the quotation gate reads.
    ///
    /// `tiny-skia` paints such a cap, so a dotted line is *drawn* here without this — but it
    /// faces a square cap upright, because Skia's dasher loses the direction and its stroker
    /// says so: "since the zero length segment has no direction, set the orientation to
    /// upright as the default orientation". The clause says the direction is the path's, and
    /// on a diagonal dotted line the two answers cover different pixels. Doing the dashing
    /// here keeps the direction (see [`pdf_render::ZERO_DASH`]) and puts the answer in the
    /// crate both backends share.
    ///
    /// Returns `None` when the pattern holds no zero-length dash whose cap would show, which
    /// leaves the ordinary path untouched: `tiny-skia` does its own dashing and this
    /// allocates nothing.
    fn zero_length_dashes(
        geometry: &Path,
        stroke: &Stroke,
        (width, substitute, scale): (f32, Option<Transform>, f32),
        dots: &mut Path,
    ) -> Option<(Path, f32)> {
        let pattern = pdf_render::dashes_showing_direction(&stroke.dash_array, stroke.cap)?;
        // `tiny-skia` dispenses only while it is short of a contour's end, so a zero-length dash
        // the pattern places exactly there is dispensed only on the extension `pdf-render` adds.
        let extended = pdf_render::extended_to_a_zero_dash_at_the_end(
            geometry,
            &stroke.dash_array,
            stroke.dash_phase,
        );
        let source = convert::path(extended.as_ref().unwrap_or(geometry))?;
        let dash = tiny_skia::StrokeDash::new(pattern, stroke.dash_phase)?;
        // §8.4.3.6 places each dash by its distance along the path, and `tiny-skia` measures a
        // curve's arc length to half a unit over the resolution scale. `geometry` is in the
        // path's own space, so the scale is the device's, the one `draw_stroked_outline` dashes
        // every other pattern at: at one, a circle 100 pixels across under a magnifying matrix is
        // measured by its chords and every dot after the first lands early (ADR 7893).
        let dashed = source.dash(&dash, scale)?;
        let split = pdf_render::split_dash_marks(
            &convert::from_skia_path(&dashed),
            &stroke.dash_array,
            stroke.cap,
            width,
            substitute,
        );
        dots.extend(split.dots.commands());
        Some((split.stroked, split.coverage))
    }

    /// Draws a stroked path, including the marks its own geometry has no length to make.
    ///
    /// Split out of [`CpuRasterizer::draw`] because ISO 32000-2 §8.5.3.2 turns one command
    /// into two draws — the subpaths that span a distance are stroked, and the ones that do
    /// not are *filled*, as circles `pdf-render` states rather than as whatever `tiny-skia`'s
    /// caps would have produced.
    ///
    /// # Errors
    ///
    /// Returns [`CpuRasterError`] for a path the rasteriser rejects or a paint this backend
    /// does not implement.
    #[expect(
        clippy::too_many_arguments,
        reason = "the fields of one display list command, passed through rather than \
                  regrouped: a struct here would be a second spelling of `Command::Stroke`"
    )]
    pub(crate) fn draw_stroke(
        &self,
        pixmap: &mut tiny_skia::PixmapMut<'_>,
        path: &Path,
        transform: Transform,
        stroke: &Stroke,
        paint: &Paint,
        blend: tiny_skia::BlendMode,
        to_device: ToDevice,
        clip: scan::Clip<'_>,
    ) -> Result<(), CpuRasterError> {
        // §8.3.4 NOTE 3: a matrix with no inverse carries this path onto a line or a point, so
        // the *mark* is refused and the rest of the page is drawn. Asked before any geometry is
        // built, because none of it would be used, and asked through `pdf-render` so that all
        // three backends refuse the same marks (trap 2). `pdf_model` reports the count.
        let Some(page_to_path) = pdf_render::paint_space(transform) else {
            return Ok(());
        };
        // Table 79's coincident axis and Table 80's two zero radii paint nothing, a stroke's
        // marks included (`pdf_render::Shading::paints_nothing`).
        if let Paint::Shading(shading) = paint
            && shading.background.is_none()
            && shading.paints_nothing()
        {
            return Ok(());
        }
        let at = to_device.of(transform);
        // §10.7.5's first requirement, where `/SA` asks for it and the caller has not turned the
        // fit off (it is on by default, ADR 2553): a stroke along the device axes is drawn a whole
        // number of pixels wide with its edges on pixel boundaries, and everything below strokes
        // the fitted path as though the document had stated it (ADRs 2530 and 3729). The pixel
        // boundaries are the page's (§10.7.4), so the fit is asked under the page's own matrix and
        // not the surface's, whose corner would round every fitted vertex at another magnitude
        // and could move the mark to another construction in a strip or a window (ADR 5701).
        let fitted = self
            .stroke_adjustment
            .then(|| pdf_render::grid_fit(path, stroke, transform.then(to_device.page)))
            .flatten();
        let (path, stroke) = fitted
            .as_ref()
            .map_or((path, stroke), |f| (&f.path, &f.stroke));
        // A pattern past the dashes `pdf-render` lets a stroke be cut into is cut over the part of
        // the path the page's grid can show where that is within the bound, and drawn solid at
        // the coverage it implies where not, decided there for all three backends (trap 2, ADRs
        // 3334 and 3495): never `tiny-skia`'s refusal, which returned no dashed path and drew the
        // stroke as nothing.
        let (cut, rest_coverage) = dashing_on_the_page(path, stroke, transform, to_device);
        let path = cut.as_ref().unwrap_or(path);
        // §8.4.3.5's zero mitre length of the thinnest line, stated once in `pdf-render` (ADR
        // 3333), so every route below — the long mitres and the outline among them — sees a bevel.
        let drawn = stroke.as_drawn(at);
        let solid;
        let stroke: &Stroke = if rest_coverage.is_some() {
            solid = Stroke {
                dash_array: Vec::new(),
                dash_phase: 0.0,
                ..(*drawn).clone()
            };
            &solid
        } else {
            &drawn
        };
        let rest_coverage = rest_coverage.unwrap_or(1.0);
        // A straight stroke whose ink lies in two by two pixels — §8.5.3.2's round dot among them,
        // the same set at length zero, so it never reaches `split_degenerate` below — is painted
        // from its closed-form area before any outline, edge or pipeline is built for it. The
        // population and the reason are `pdf_render::thin_segment`'s, one copy for every backend
        // (trap 2), and the composition `thin_segment::draw`'s, on the page's own grid as the strip
        // planner asks (ADRs 1829, 1847, 1857).
        let (mark, site) = ((path, stroke, paint), (transform, to_device));
        // The closed forms paint a mark at its whole coverage, so a stroke drawn at a pattern's
        // coverage takes the general route.
        let closed_form =
            self.anti_alias && blend == tiny_skia::BlendMode::SourceOver && rest_coverage >= 1.0;
        if closed_form && thin_segment::draw(pixmap, mark, site, clip) {
            return Ok(());
        }
        // A dot inside a longer path is the same disc where it is the only mark in its pixels, and
        // `pdf_render::thin_dots` takes such dots out of the path: the rest is stroked below and the
        // dots painted after it, the order `split_degenerate`'s rest and circles are drawn in (ADR
        // 1875).
        let thin_dots = closed_form.then(|| thin_segment::dots(pixmap, mark, site, clip));
        let thin_dots = thin_dots.flatten();
        let path = thin_dots.as_ref().map_or(path, |thin| &thin.rest);
        let width = stroke.device_width(at);
        let scale = tiny_skia::PathStroker::compute_resolution_scale(&convert::transform(at));
        // §8.5.3.2's marks are circles and squares of the line's width, so a width under the
        // device's coverage quantum makes each of them a shape whose *area* is under the square
        // of it — a 0.2-unit dot is 0.03 of a pixel at scale 1 and this rasteriser drew nothing
        // at all for it. §10.7.4 forbids that by name, and `pdf_render::point_mark` is where the
        // substitution is decided, for all three backends at once (trap 2). Handing it the
        // transform is what asks for it; it is withheld on the same question as every other use
        // of the coverage-as-alpha identity.
        let substitute = carries_coverage_as_alpha(self.anti_alias, blend).then_some(at);
        // ISO 32000-2 §8.5.3.2's two rules about a stroke with no length. Neither is
        // Skia's answer: it paints a projecting square cap where the clause asks for
        // no output, it refuses a path that is only a `m` rather than drawing
        // nothing, and it faces a zero-length dash's square cap upright rather than
        // along the path. Both are decided in `pdf-render` so that the two backends
        // cannot answer them differently.
        let split = pdf_render::split_degenerate(path, stroke.cap, width, substitute);
        let geometry = split.as_ref().map_or(path, |s| &s.stroked);
        // §8.4.3.6's "the end cap is painted before the corner" at the vertex a closed subpath's
        // own close makes, decided in `pdf-render` for all three backends (trap 2). Skia's dasher
        // merges the first and last dash of a closed contour whenever both are on, which is
        // §8.4.3.4's answer for a dash the close cuts short and the wrong one for a dash that
        // finishes there.
        let opened = pdf_render::opened_where_a_dash_ends_at_the_close(
            geometry,
            &stroke.dash_array,
            stroke.dash_phase,
        );
        let geometry = opened.as_ref().unwrap_or(geometry);
        let mut dots = split.as_ref().map_or_else(Path::new, |s| s.dots.clone());
        // The two rules make marks of one width under one cap, so they are stated at one
        // coverage; whichever produced marks answers for both.
        let mut coverage = split.as_ref().map_or(1.0, |s| s.coverage);
        let (geometry, dashed) =
            match Self::zero_length_dashes(geometry, stroke, (width, substitute, scale), &mut dots)
            {
                Some((remainder, dashed_coverage)) => {
                    coverage = dashed_coverage;
                    (remainder, true)
                }
                None => (geometry.clone(), false),
            };

        let placed = to_device.placed(transform);
        let marks = Marks {
            rest: (!geometry.is_empty()).then_some(&geometry),
            dashed,
            dots: if dots.is_empty() {
                None
            } else {
                convert::path(&dots)
            },
            coverage,
            rest_coverage,
        };
        let site_of_marks = ((transform, page_to_path, to_device), (at, site, placed));
        // A rest drawn at a pattern's coverage carries it in its own brush, which only the
        // separate draw has.
        if marks.rest.is_some()
            && marks.dots.is_some()
            && rest_coverage >= 1.0
            && !Self::composites_as_one(paint, blend)
        {
            self.draw_once(
                pixmap,
                (path, &marks, stroke),
                (paint, blend),
                site_of_marks,
                clip,
            )?;
        } else {
            self.draw_apart(
                pixmap,
                (&marks, stroke),
                (paint, blend),
                site_of_marks,
                clip,
            )?;
        }
        thin_segment::paint_dots(pixmap, thin_dots, paint, to_device, clip);
        Ok(())
    }

    /// Draws `marks` so that the paint meets the backdrop once over the union of their shapes:
    /// ISO 32000-2 §11.6.2's "\[p]ortions of an object shall not be composited with one another"
    /// where the rest of a stroke and its dots would otherwise overlap (ADR 3006).
    fn draw_once(
        &self,
        pixmap: &mut tiny_skia::PixmapMut<'_>,
        (path, marks, stroke): (&Path, &Marks<'_>, &Stroke),
        (paint, blend): (&Paint, tiny_skia::BlendMode),
        ((transform, page_to_path, to_device), (at, site, placed)): MarkSite,
        clip: scan::Clip<'_>,
    ) -> Result<(), CpuRasterError> {
        // §11.6.2: "\[p]ortions of an object shall not be composited with one another", and
        // the rest of the path and its dots are portions of one stroke. Each is drawn in
        // opaque white onto a buffer of its own, which leaves the union of their shapes in
        // that buffer's alpha, and the paint goes through that union once (ADR 3006).
        let mut own = tiny_skia::Pixmap::new(pixmap.width(), pixmap.height())
            .ok_or(CpuRasterError::InvalidPath)?;
        let white = tiny_skia::Paint {
            shader: tiny_skia::Shader::SolidColor(tiny_skia::Color::WHITE),
            anti_alias: self.anti_alias,
            ..tiny_skia::Paint::default()
        };
        let unclipped = scan::Clip::Unclipped {
            scratch: clip.scratch(),
        };
        Self::draw_marks(
            &mut own.as_mut(),
            marks,
            (stroke, at, site, placed),
            (&white, &white),
            unclipped,
        )?;
        let Some(shape) = scan::own_coverage(&own, clip) else {
            return Ok(());
        };
        let (mut levels, mut scratch) = (None, None);
        let mut brush = self.mark_brush(
            (paint, blend),
            || ink_extent(path, stroke, placed),
            (transform, page_to_path, to_device),
            (pixmap.width(), pixmap.height()),
            (&mut levels, &mut scratch),
        )?;
        // The step `fill_path` takes with the surface's matrix before it draws (trap 2): the
        // rectangle below is stated on the surface already.
        brush.shader.transform(convert::transform(placed.at));
        #[expect(
            clippy::cast_precision_loss,
            reason = "`rasterize` refuses a surface beyond MAX_EXTENT = 2^24, which f32 holds exactly"
        )]
        let surface =
            tiny_skia::Rect::from_xywh(0.0, 0.0, pixmap.width() as f32, pixmap.height() as f32);
        if let Some(surface) = surface {
            pixmap.fill_rect(
                surface,
                &brush,
                tiny_skia::Transform::identity(),
                Some(&shape),
            );
        }
        Ok(())
    }

    /// Draws the rest of a stroke and its dots one after the other, each with its own brush: what
    /// [`Self::draw_once`] would draw wherever [`Self::composites_as_one`] holds, and the one
    /// construction where only one of the two is present.
    fn draw_apart(
        &self,
        pixmap: &mut tiny_skia::PixmapMut<'_>,
        (marks, stroke): (&Marks<'_>, &Stroke),
        (paint, blend): (&Paint, tiny_skia::BlendMode),
        ((transform, page_to_path, to_device), (at, site, placed)): MarkSite,
        clip: scan::Clip<'_>,
    ) -> Result<(), CpuRasterError> {
        let (mut levels, mut scratch) = (None, None);
        let rest_brush = match marks.rest {
            Some(geometry) => {
                let mut brush = self.mark_brush(
                    (paint, blend),
                    || ink_extent(geometry, stroke, placed),
                    (transform, page_to_path, to_device),
                    (pixmap.width(), pixmap.height()),
                    (&mut levels, &mut scratch),
                )?;
                // A dash pattern past `pdf_render::MAX_DASHES`, drawn solid at the share of the
                // line its dashes cover (ADR 3334).
                if marks.rest_coverage < 1.0 {
                    brush.shader.apply_opacity(marks.rest_coverage);
                }
                Some(brush)
            }
            None => None,
        };
        let (mut dot_levels, mut dot_scratch) = (None, None);
        let dot_brush = match &marks.dots {
            Some(converted) => {
                let mut brush = self.mark_brush(
                    (paint, blend),
                    || Some(Extent::Filled(converted)),
                    (transform, page_to_path, to_device),
                    (pixmap.width(), pixmap.height()),
                    (&mut dot_levels, &mut dot_scratch),
                )?;
                // The marks were stated by `pdf-render` above, so this is the area they gave
                // up.
                brush.shader.apply_opacity(marks.coverage);
                Some(brush)
            }
            None => None,
        };
        let unused = tiny_skia::Paint::default();
        Self::draw_marks(
            pixmap,
            marks,
            (stroke, at, site, placed),
            (
                rest_brush.as_ref().unwrap_or(&unused),
                dot_brush.as_ref().unwrap_or(&unused),
            ),
            clip,
        )?;
        Ok(())
    }

    /// Whether drawing a stroke's portions one after another composites them exactly as drawing
    /// their union once would: an opaque colour under the normal blend, for which
    /// `(1 − a)(1 − b)` of the backdrop survives either way.
    fn composites_as_one(paint: &Paint, blend: tiny_skia::BlendMode) -> bool {
        blend == tiny_skia::BlendMode::SourceOver
            && matches!(paint, Paint::Solid(colour) if colour.a >= 1.0)
    }

    /// Draws a stroke's ordinary part with `rest_brush` and its §8.5.3.2 dots with `dot_brush`,
    /// the order `pdf_render::split_degenerate`'s rest and circles are drawn in (ADR 1875).
    fn draw_marks(
        pixmap: &mut tiny_skia::PixmapMut<'_>,
        marks: &Marks<'_>,
        (stroke, at, site, placed): (&Stroke, Transform, (Transform, ToDevice), Placed),
        (rest_brush, dot_brush): (&tiny_skia::Paint<'_>, &tiny_skia::Paint<'_>),
        clip: scan::Clip<'_>,
    ) -> Result<(), CpuRasterError> {
        if let Some(geometry) = marks.rest {
            let converted = convert::path(geometry).ok_or(CpuRasterError::InvalidPath)?;
            let mut style = convert::stroke(stroke, at);
            // The dashes have already been dispensed, so what is left is solid.
            if marks.dashed {
                style.dash = None;
            }
            // §8.4.3.2's thinnest line under unequal scales is one device pixel in every
            // direction, which no path-space width is (`Stroke::strokes_in_device_space`, ADR
            // 3333): it is the library's hairline, which `tiny-skia` strokes on the device's own
            // grid after dashing in the path's space, with no join to mitre.
            if stroke.strokes_in_device_space(at) {
                style.width = 0.0;
                scan::stroke(pixmap, &converted, rest_brush, &style, placed, clip)?;
                Self::draw_dots(pixmap, marks, placed, dot_brush, clip)?;
                return Ok(());
            }
            let outline = SolidOutline::of(&converted, &style, at);
            let outlined = (&converted, &outline);
            if !draw_sub_pixel_rule(
                pixmap,
                (geometry, &converted),
                (&style, stroke.cap),
                (placed, &outline),
                rest_brush,
                clip,
            )? && !draw_long_mitres(
                pixmap,
                (geometry, &converted),
                (stroke, &style),
                placed,
                rest_brush,
                clip,
            )? && !draw_stroked_outline(pixmap, outlined, &style, site, rest_brush, clip)?
            {
                scan::stroke(pixmap, &converted, rest_brush, &style, placed, clip)?;
            }
        }
        Self::draw_dots(pixmap, marks, placed, dot_brush, clip)?;
        Ok(())
    }

    /// Fills §8.5.3.2's dots of `marks`, after its rest.
    fn draw_dots(
        pixmap: &mut tiny_skia::PixmapMut<'_>,
        marks: &Marks<'_>,
        placed: Placed,
        dot_brush: &tiny_skia::Paint<'_>,
        clip: scan::Clip<'_>,
    ) -> Result<(), CpuRasterError> {
        // The marks are *filled*, not stroked: §8.5.3.2 asks for "a filled circle
        // centred at the single point", and the stroking paint is what fills it.
        if let Some(converted) = &marks.dots {
            // Measured on the page's grid, so a window's or a strip's discs are the page's (ADR
            // 2148).
            scan::fill_stated(
                pixmap,
                (converted, &scan::Exact::Unknown),
                dot_brush,
                tiny_skia::FillRule::Winding,
                placed,
                clip,
            )?;
        }
        Ok(())
    }

    /// The brush one of a stroke's marks is painted with: a filtered shading's raster where
    /// [`crate::shading::raster_shader`] draws it (ADR 3074), an opaque axial or radial ramp's own
    /// levels where [`crate::shading::ramp_shader`] draws the paint, each one cell per device pixel
    /// over every pixel `ink` says the mark can reach (ADRs 2356, 2404), and
    /// [`CpuRasterizer::paint`]'s brush otherwise.
    ///
    /// `ink` is asked only of a shading, because a solid paint has no cells to bound and a stroke's
    /// extent walks its path. `levels` holds the ramp's cells and `scratch` a sampled shading's,
    /// each lent for as long as the brush.
    fn mark_brush<'a, 'e>(
        &self,
        (paint, blend): (&Paint, tiny_skia::BlendMode),
        ink: impl FnOnce() -> Option<Extent<'e>>,
        (transform, page_to_path, to_device): (Transform, Transform, ToDevice),
        target: (u32, u32),
        (levels, scratch): (
            &'a mut Option<tiny_skia::Pixmap>,
            &'a mut Option<tiny_skia::Pixmap>,
        ),
    ) -> Result<tiny_skia::Paint<'a>, CpuRasterError> {
        // Table 77's `/AntiAlias` asks for the shading function filtered whichever operator
        // paints it, and the stroke takes the raster a fill takes, over its own ink (ADR 3074).
        // A raster that reaches no pixel of this surface is a stroke that paints nothing here.
        if let Paint::Shading(shading) = paint
            && shading.is_rastered()
        {
            let raster = ink().map(|extent| {
                crate::shading::raster_shader(
                    shading,
                    extent,
                    (
                        to_device.placed(transform),
                        to_device.placed(Transform::IDENTITY),
                    ),
                    target,
                    levels,
                )
            });
            let shader = raster
                .transpose()?
                .flatten()
                .unwrap_or(tiny_skia::Shader::SolidColor(tiny_skia::Color::TRANSPARENT));
            return Ok(self.brush(shader, blend));
        }
        let ramp = match paint {
            // A mesh is no gradient a brush can state, so the stroke takes the raster a fill of
            // the mesh takes, over its own ink (ADR 3095); a mesh it reaches none of is a stroke
            // that paints nothing here, and is never handed to `paint`, which refuses a mesh.
            Paint::Shading(shading)
                if matches!(shading.kind.as_ref(), pdf_render::ShadingKind::Mesh { .. }) =>
            {
                let mesh = ink().map(|extent| {
                    crate::shading::mesh_shader(
                        shading,
                        extent,
                        (
                            to_device.placed(transform),
                            to_device.placed(shading.transform),
                        ),
                        target,
                        levels,
                    )
                });
                Some(
                    mesh.transpose()?
                        .flatten()
                        .unwrap_or(tiny_skia::Shader::SolidColor(tiny_skia::Color::TRANSPARENT)),
                )
            }
            Paint::Shading(shading) => ink().and_then(|extent| {
                crate::shading::ramp_shader(
                    shading,
                    extent,
                    (
                        to_device.placed(transform),
                        to_device.placed(shading.transform),
                    ),
                    target,
                    levels,
                )
            }),
            _ => None,
        };
        match ramp {
            Some(shader) => Ok(self.brush(shader, blend)),
            None => self.paint(
                paint,
                blend,
                page_to_path,
                to_device.of(Transform::IDENTITY),
                target,
                scratch,
            ),
        }
    }
}

/// Where a stroke's marks are drawn: the command's transform, page-to-path map and device placement
/// that a brush is built from, and the device transform, outline site and grid placement the marks
/// are drawn under.
type MarkSite = (
    (Transform, Transform, ToDevice),
    (Transform, (Transform, ToDevice), Placed),
);

/// The marks one stroke is drawn as, once `pdf_render` has taken §8.5.3.2's degenerate subpaths out
/// of it: the ordinary rest, and the dots filled beside it at `coverage`.
struct Marks<'g> {
    /// The path stroked under the line's width, caps and joins, if any of it is left.
    rest: Option<&'g Path>,
    /// Whether `rest`'s dashes were dispensed already.
    dashed: bool,
    /// The filled circles of zero-length round-capped subpaths and dashes.
    dots: Option<tiny_skia::Path>,
    /// The opacity the dots carry for the area a substituted mark gave up.
    coverage: f32,
    /// The opacity the rest carries: below one only for a dash pattern past
    /// `pdf_render::MAX_DASHES`, drawn solid at the coverage it implies (ADR 3334).
    rest_coverage: f32,
}

/// The pixels a ramp's cells cover for a stroke of `path` under `stroke`, placed by `placed` (ADR
/// 2404): the stroked outline's device bounds on the page's grid, `pdf_render::stroked_bounds`'s,
/// which ISO 32000-2 §8.4.3's width, caps, joins and dashes bound term by term, and a reach past
/// them for the marks no outline at the stated width holds.
///
/// Those are the marks drawn one device pixel wide — §10.7.4's band under [`draw_sub_pixel_rule`]
/// and the library's hairline under `scan::stroke` — whose ink lies within the same multiple of
/// half *that* width that the clause's joins and caps allow at the stated one: half a width along
/// the path, `√2` halves at a projecting square cap's corner (§8.4.3.3), and the mitre limit's
/// halves at a mitre's tip (§8.4.3.5). The half pixel inside which a centre lies is added to it,
/// as [`Extent::Filled`]'s bounds add it. `None` for a path that names no point, which keeps the
/// gradient's answer.
fn ink_extent(path: &Path, stroke: &Stroke, placed: Placed) -> Option<Extent<'static>> {
    /// A projecting square cap's far corner sits `√2` half-widths from the endpoint.
    const SQUARE_CAP_CORNER: f32 = std::f32::consts::SQRT_2;
    let half_widths = match stroke.join {
        pdf_render::LineJoin::Miter => stroke.miter_limit.max(SQUARE_CAP_CORNER),
        pdf_render::LineJoin::Round | pdf_render::LineJoin::Bevel => SQUARE_CAP_CORNER,
    };
    Some(Extent::Stroked {
        ink: pdf_render::stroked_bounds(path, stroke, placed.page)?,
        reach: 0.5 + half_widths / 2.0,
    })
}

/// The verbs an axis-aligned rectangle's outline can take, above which [`draw_stroked_outline`]
/// stops asking whether it is one.
///
/// A **cost guard and not a condition**: `pdf_render::device_rectangle` decides whether a shape is
/// a rectangle, and this only decides whether asking is worth a path conversion. `tiny-skia`'s
/// stroker closes a butt-capped straight rule with a move, three lines and a close — five verbs —
/// and `the_outline_of_a_straight_rule_is_a_rectangle` pins that count, so the margin here is for a
/// stroker that spells the same rectangle a verb or two differently rather than for a shape with
/// more corners.
const RECTANGULAR_OUTLINE_VERBS: usize = 8;

/// One stroke's undashed outline, built by the stroker at most once however many constructions ask
/// for it.
///
/// `sub_pixel_rule::draw_rule_as_bands` and [`draw_stroked_outline`] both measure the outline `tiny_skia`'s
/// stroker makes of the same path, under the same style and at the same resolution, and the first
/// declines whenever the outline has an arc in it — every round-capped rule. Stroking it twice
/// was the largest single waste on the owner's `demo_heavy_engineering_A1.pdf`, a drawing of
/// 4 400 060 round-capped strokes each under a device pixel: `tiny_skia::Path::stroke` was 39.3 G
/// of the 217.6 G instructions `examples/callgrind_rasterise` counted for the page at 150 dpi,
/// half of them a second build of an outline already in hand (ADR 1813). The stroker is a pure
/// function of its three inputs, so the outline handed out is the one each construction built
/// before, and the pixels are those it drew.
struct SolidOutline<'a> {
    /// The path, in the space `at` maps from.
    path: &'a tiny_skia::Path,
    /// The stroke's style with its dashes withdrawn: both constructions stroke a dash-free path.
    solid: tiny_skia::Stroke,
    /// The resolution the stroker offsets curves at, `PathStroker::compute_resolution_scale`'s.
    scale: f32,
    /// The outline, once asked for; `None` inside where the stroker refuses the path.
    built: std::cell::OnceCell<Option<tiny_skia::Path>>,
}

impl<'a> SolidOutline<'a> {
    /// The outline of `path` stroked under `style` and drawn under `at`, not yet built.
    fn of(path: &'a tiny_skia::Path, style: &tiny_skia::Stroke, at: Transform) -> Self {
        let mut solid = style.clone();
        solid.dash = None;
        Self {
            path,
            solid,
            scale: tiny_skia::PathStroker::compute_resolution_scale(&convert::transform(at)),
            built: std::cell::OnceCell::new(),
        }
    }

    /// The outline, built on the first call; `None` where the stroker refuses the path.
    fn get(&self) -> Option<&tiny_skia::Path> {
        self.built
            .get_or_init(|| self.path.stroke(&self.solid, self.scale))
            .as_ref()
    }
}

/// ISO 32000-2 §8.4.3's stroked outline, filled — which is the shape §10.7.4's clipping paragraph
/// can meet as a *set* where a hairline and a library-internal fill cannot.
///
/// Returns `false` for a stroke at or under the coverage quantum, which is
/// [`draw_sub_pixel_rule`]'s, and for a path the stroker or the dasher refuses.
///
/// # Why a stroke needs this
///
/// §10.7.4 states the clip as a set of pixels intersected with "the set of pixels for the region
/// to be painted", and §8.5.4 as the intersection of the clipping path with "the object's
/// intrinsic shape". Neither sentence knows which operator painted the region. This backend did:
/// a *fill* has met its clip by `min` since ADR 0355, and a stroke went through
/// `tiny_skia::PixmapMut::stroke_path`, which hands the finished mask to its own `fill_path` and
/// multiplies. A boundary pixel covered `c` by the mark and `c` by a coincident clip was painted
/// `c²` — `crates/pdf-model/examples/coincident_edge_probe` is the ladder and
/// `render-cpu/tests/all/clip_intersection.rs` is the identity.
///
/// # Why it is not a second stroker
///
/// `scan::stroke`'s comment priced this as "choosing between duplicating the library's stroker and
/// contradicting its hairline", and the first half was wrong in ADR 0476's direction: **the
/// library already contains the pieces**. `tiny_skia::Path::stroke` is the same
/// `PathStroker` `stroke_path` calls, `tiny_skia::Path::dash` the same dasher, and `stroke_path`'s
/// own non-hairline branch is exactly the two of them followed by a `fill_path` under the non-zero
/// rule. So the mark drawn here is the mark the library drew, reached one call earlier so that
/// `scan::fill` can compose it — the same move `draw_long_mitres` already makes for the paths
/// §8.4.3.5 takes out of the stroker's hands.
///
/// # The second half: the hairline boundary is not the *library's*
///
/// The remaining half of that sentence — contradicting the hairline — is answered by never letting
/// the library choose. `tiny-skia` draws every stroke at or under one device pixel as a hairline,
/// which lays one pixel per step along the longer device axis and so carries `cos θ` of a turned
/// rule's area — 29.3% short at 45°, measured by `render-raster/examples/sub_pixel_marks` at every
/// thickness. That reads directly against "\[t]he area covered by painted pixels shall always be at
/// least as large as the area of the original shape". A boundary either backend can be given by
/// its own library is a boundary neither backend chose (trap 2), so this function takes every
/// width the raster can state a coverage for — down to [`pdf_render::unmeasurable_width`] — and
/// fills the outline the library's own stroker built. The hairline is reached only through
/// `scan::stroke`, where [`carries_coverage_as_alpha`] has already withdrawn every substitution
/// this module makes.
///
/// # And what falls out of it, because a stroke's mark is now a fill's
///
/// A butt-capped straight rule along a device axis has an outline that is *one axis-aligned
/// rectangle*, so ADR 0476's exact coverage — the product of a pixel's two overlaps, from
/// §10.7.4's own definition of a pixel — applies to it and did not before. That is the same rule
/// the clip region beside it is already measured by, which is what the subclause asks for in so
/// many words: the region "consists of the set of pixels that would be included by a fill
/// operation". `a_stroke_and_the_fill_of_its_outline_are_one_mark` is the scene, and it read three
/// levels apart before this.
fn draw_stroked_outline(
    pixmap: &mut tiny_skia::PixmapMut<'_>,
    (path, solid_outline): (&tiny_skia::Path, &SolidOutline<'_>),
    style: &tiny_skia::Stroke,
    (transform, to_device): (Transform, ToDevice),
    brush: &tiny_skia::Paint<'_>,
    clip: scan::Clip<'_>,
) -> Result<bool, CpuRasterError> {
    let placed = to_device.placed(transform);
    let at = placed.at;
    // ISO 32000-2 §10.7.4's substitutions own a stroke only where the raster cannot state its
    // coverage at all, which is one level of 255 and not one device pixel (ADR 1102). Everything
    // above that is a shape this backend can measure, and its outline is what it measures.
    if pdf_render::unmeasurable_width(at).is_some_and(|floor| style.width <= floor) {
        return Ok(false);
    }
    let scale = solid_outline.scale;
    let solid = &solid_outline.solid;
    // §8.4.3.6's pattern is measured along the path and the stroker knows nothing about it, which
    // is the order `stroke_path` dispenses them in too.
    let dashed;
    let path = match style.dash.as_ref() {
        None => path,
        Some(dash) => {
            let Some(cut) = path.dash(dash, scale) else {
                return Ok(false);
            };
            dashed = cut;
            &dashed
        }
    };
    // A curve bending more tightly than the half-width is stroked piece by piece (ADR 1348). The
    // question is not asked of one straight segment, which states no curve and is most strokes:
    // `issue12295.pdf` draws 65 859 of them.
    let straight = is_one_straight_segment(path);
    if !straight && let Some(pieces) = folding_stroke_outline(path, solid, scale) {
        scan::fill_stated(
            pixmap,
            (&pieces, &scan::Exact::Pieces),
            brush,
            tiny_skia::FillRule::Winding,
            placed,
            clip,
        )?;
        return Ok(true);
    }
    // An undashed path's outline is the one [`draw_rule_as_bands`] may already have built.
    let built;
    let outline = if style.dash.is_none() {
        solid_outline.get()
    } else {
        built = path.stroke(solid, scale);
        built.as_ref()
    };
    let Some(outline) = outline else {
        return Ok(false);
    };
    // On the page's grid and moved by the surface's corner, as a fill's rectangles are (ADR 2133).
    if outline.len() <= RECTANGULAR_OUTLINE_VERBS
        && let Some(rect) =
            pdf_render::device_rectangle(&convert::from_skia_path(outline), placed.page)
        && let Some(rect) = convert::to_skia_rect(rect)
    {
        scan::fill_rectangles(
            pixmap,
            (outline, &scan::Exact::One(rect).moved(placed.corner)),
            brush,
            scan::Place::of(placed),
            clip,
        )?;
        return Ok(true);
    }
    // The outline of one straight segment is a rectangle with a cap at each end, which covers no
    // point twice; every other outline may — at a join, where the inner offsets cross, or where two
    // subpaths' outlines meet — and a thin one shows no sign of it in its own coverage (ADR 1341).
    // The outline's vertices on the page's grid, so a strip or a window draws the page's pixels
    // (ADR 2133); the non-zero rule, which is what `stroke_path` fills an outline with.
    let exact = if straight {
        scan::Exact::Unknown
    } else {
        scan::Exact::Outline
    };
    scan::fill_stated(
        pixmap,
        (outline, &exact),
        brush,
        tiny_skia::FillRule::Winding,
        placed,
        clip,
    )?;
    Ok(true)
}

/// Whether `path` is a single open subpath of one straight segment, whose stroked outline cannot
/// overlap itself.
fn is_one_straight_segment(path: &tiny_skia::Path) -> bool {
    let mut segments = path.segments();
    matches!(
        (segments.next(), segments.next(), segments.next()),
        (
            Some(tiny_skia::PathSegment::MoveTo(_)),
            Some(tiny_skia::PathSegment::LineTo(_)),
            None
        )
    )
}

/// The mitre-length ratio above which this library's stroker draws a bevel whatever `M` says.
///
/// `tiny-skia`'s stroker classifies a join before it consults the limit: `dot_to_angle_type` calls
/// a normals' dot product within `SCALAR_NEARLY_ZERO` — `1/4096` — of −1 `Nearly180` and sends it
/// to `do_blunt_or_clipped`. ISO 32000-2 §8.4.3.5's ratio is `1 / sin(φ/2)` and the library's own
/// comment gives `sin(φ/2) = sqrt((1 + dot) / 2)`, so that angle test is the ratio
/// `1 / sqrt((1/4096) / 2)` = 90.51 in disguise, and every sharper join is bevelled with the file's
/// limit unread.
///
/// **Measured as well as derived**, by `render-raster/examples/mitre_ladder`: this backend draws
/// the mitre at a ratio of 90.23 and nothing at all at 95.50, where the two graphics-device
/// backends draw the tip within a pixel of the clause's arithmetic at every rung.
const BEVELLED_BY_THE_STROKER: f32 = 90.51;

/// ISO 32000-2 §8.4.3.5's mitre, where [`BEVELLED_BY_THE_STROKER`] says the library will not draw
/// one: the outline bevelled by the stroker with `pdf-render`'s own mitres filled into it.
///
/// Returns `false` — leaving the caller's ordinary stroke to run — for every path that has no such
/// join, which is every path in the corpus bar the ones `long_mitre_census` counts. The condition
/// costs one comparison for an ordinary stroke: a join sharper than the ratio above is only drawn
/// where the file's own limit admits it, so a stroke whose `M` is under that ratio cannot have one,
/// and the comparison says so before any path is dashed or walked. Under a dash pattern the joins
/// walked are the dashes' (§8.4.3.6), cut by the dasher [`draw_stroked_outline`] uses.
///
/// # Why the two shapes are drawn as one path
///
/// A mitre join is a bevel join plus one triangle per join, and the triangle's base is the bevel's
/// own outer edge (`pdf_render::mitre`). Two draws of two shapes sharing an edge composite by
/// §11.3.7.3's union function and leave a seam along it — `doc/todo/11` item 5 — where coverage
/// accumulated inside one scan conversion adds. So the stroker's outline and the wedges go into one
/// `tiny_skia::Path` and are filled once, under the non-zero rule, which is what
/// `tiny_skia::PixmapMut::stroke_path` does with an outline anyway.
///
/// # What it declines
///
/// A stroke under one level of the raster, where §10.7.4's own substitutions
/// ([`draw_sub_pixel_rule`]) own the geometry and a wedge would be under the coverage quantum too;
/// a stroke between that and one device pixel has its joins like any other (ADR 1102), which
/// `render-raster/tests/mitre_limit.rs` holds on all three backends. And a path the stroker itself
/// refuses, or one whose wedges do not convert, both of which leave the ordinary draw to report in
/// its own way.
fn draw_long_mitres(
    pixmap: &mut tiny_skia::PixmapMut<'_>,
    geometry: (&Path, &tiny_skia::Path),
    (stroke, style): (&Stroke, &tiny_skia::Stroke),
    placed: Placed,
    brush: &tiny_skia::Paint<'_>,
    clip: scan::Clip<'_>,
) -> Result<bool, CpuRasterError> {
    let at = placed.at;
    // Asked first, and it answers a stroke whose stated limit cannot admit such a join without
    // walking or dashing the path — which is every stroke in the corpus bar eight: a join sharper
    // than the stroker's own boundary is only drawn where the file's limit admits it.
    if stroke.join != pdf_render::LineJoin::Miter || stroke.miter_limit <= BEVELLED_BY_THE_STROKER {
        return Ok(false);
    }
    // The same boundary [`draw_stroked_outline`] takes: under one level of the raster the mark is
    // §10.7.4's substitution and has no joins to draw, and above it the stroker builds the same
    // joins for a sub-pixel stroke as for any other (ADR 1102).
    if pdf_render::unmeasurable_width(at).is_some_and(|floor| style.width <= floor) {
        return Ok(false);
    }
    // §8.4.3.6: "corners within dashes shall be treated with the current line join style", and a
    // corner no dash contains is not painted. So under a pattern the joins are the dashes' own: the
    // pattern is cut first, by the dasher and at the resolution [`draw_stroked_outline`] cuts it
    // with, and the walk is over the dashes with the pattern spent. A path whose dashes were
    // already dispensed (`marks.dashed`) arrives here with `style.dash` withdrawn and is walked as
    // it is.
    let scale = tiny_skia::PathStroker::compute_resolution_scale(&convert::transform(at));
    let cut;
    let (walked, source) = match style.dash.as_ref() {
        None => (std::borrow::Cow::Borrowed(geometry.0), geometry.1),
        Some(dash) => {
            let Some(dashes) = geometry.1.dash(dash, scale) else {
                return Ok(false);
            };
            cut = dashes;
            (std::borrow::Cow::Owned(convert::from_skia_path(&cut)), &cut)
        }
    };
    let spent = Stroke {
        dash_array: Vec::new(),
        dash_phase: 0.0,
        ..stroke.clone()
    };
    // The width is the stroke's in the path's own space, which is where §8.4.3.2 states it and
    // where the stroker offsets; `convert::stroke` puts the same number in `style.width`.
    let Some(wedges) =
        pdf_render::mitre_wedges(&walked, &spent, style.width / 2.0, BEVELLED_BY_THE_STROKER)
    else {
        return Ok(false);
    };
    // A curve bending more tightly than the half-width is [`draw_stroked_outline`]'s, whose
    // pieces state §8.4.3.5's mitre themselves and have no stroker's bevel to make good.
    if curves_may_fold(source, style.width / 2.0) {
        return Ok(false);
    }
    let Some(wedges) = convert::path(&wedges) else {
        return Ok(false);
    };
    let mut bevelled = style.clone();
    bevelled.line_join = tiny_skia::LineJoin::Bevel;
    bevelled.dash = None;
    let Some(outline) = source.stroke(&bevelled, scale) else {
        return Ok(false);
    };
    let mut builder = tiny_skia::PathBuilder::new();
    builder.push_path(&outline);
    builder.push_path(&wedges);
    let Some(combined) = builder.finish() else {
        return Ok(false);
    };
    // On the page's grid, as the outline it replaces is (ADR 2148).
    scan::fill_stated(
        pixmap,
        (&combined, &scan::Exact::Unknown),
        brush,
        tiny_skia::FillRule::Winding,
        placed,
        clip,
    )?;
    Ok(true)
}

/// Whether a curved stroke reaches [`area`] as one outline, the stroker's, rather than as ADR 1348's
/// convex pieces, which `scan::mask_fill` measures from their union's boundary unless that declines
/// the mark to `tiny-skia`'s converter (ADR 2122).
///
/// [`draw_stroked_outline`] cuts a stroke into pieces only where [`curves_may_fold`] says a curve
/// may bend more tightly than the half-width, and that test reads the path in its own space and
/// the width [`convert::stroke`] resolves, neither of which a strip changes — so asked here of the
/// page it is the draw's answer in every division (ADR 1847, trap 146). A dashed stroke is not
/// asked: its dashes cut the curves, and the test is the dashed pieces', so it keeps its rows.
///
/// [`area`]: crate::area
pub(crate) fn outlined_whole(stroke: &pdf_render::PlannedStroke<'_>) -> bool {
    if !stroke.stroke.dash_array.is_empty() {
        return false;
    }
    let Some(converted) = convert::path(stroke.path) else {
        return false;
    };
    let half = convert::stroke(stroke.stroke, stroke.at).width / 2.0;
    half.is_finite() && half > 0.0 && !curves_may_fold(&converted, half)
}

/// `pdf_render::dashing` over the whole page's device grid, so that every band and window of a
/// page answers as the page does (ADR 3495): the path to stroke in place of the given one, where
/// the pattern is cut over the part the grid shows, and the coverage to draw it solid at, where it
/// is past the bound even there.
fn dashing_on_the_page(
    path: &Path,
    stroke: &Stroke,
    transform: Transform,
    to_device: ToDevice,
) -> (Option<Path>, Option<f32>) {
    #[expect(
        clippy::cast_precision_loss,
        reason = "rasterize rejects a target beyond MAX_EXTENT = 2^24, which f32 holds exactly"
    )]
    let corner = pdf_render::Point::new(to_device.extent.0 as f32, to_device.extent.1 as f32);
    let grid = pdf_render::DashRegion {
        area: pdf_render::Rect::from_corners(pdf_render::Point::new(0.0, 0.0), corner),
        from_path: transform.then(to_device.page),
    };
    let width = stroke.device_width(to_device.of(transform));
    match pdf_render::dashing(path, stroke, width, Some(grid)) {
        pdf_render::Dashing::AsStated => (None, None),
        pdf_render::Dashing::OnTheRegion(cut) => (Some(cut), None),
        pdf_render::Dashing::Coverage(coverage) => (None, Some(coverage)),
    }
}

#[cfg(test)]
mod tests {

    use super::RECTANGULAR_OUTLINE_VERBS;

    use crate::convert;

    use pdf_render::Transform;

    /// What [`RECTANGULAR_OUTLINE_VERBS`] is a margin above, read off the library rather than
    /// assumed — and that the shape it spells really is the rectangle §10.7.4's closed form is
    /// about.
    ///
    /// A stroker that started spelling this outline with more verbs than the constant admits
    /// would take every axis-aligned rule back to the supersampled converter's quarter with no
    /// gate failing anywhere else, because the mark would still be the right shape.
    #[test]
    fn the_outline_of_a_straight_rule_is_a_rectangle() {
        let mut builder = tiny_skia::PathBuilder::new();
        builder.move_to(10.0, 20.0);
        builder.line_to(30.0, 20.0);
        let rule = builder.finish().expect("a two-point path");
        let stroke = tiny_skia::Stroke {
            width: 4.0,
            line_cap: tiny_skia::LineCap::Butt,
            ..tiny_skia::Stroke::default()
        };
        let outline = rule.stroke(&stroke, 1.0).expect("a stroked rule");
        assert!(
            outline.len() <= RECTANGULAR_OUTLINE_VERBS,
            "the outline takes {} verbs, above the constant's {RECTANGULAR_OUTLINE_VERBS}",
            outline.len()
        );
        let rect =
            pdf_render::device_rectangle(&convert::from_skia_path(&outline), Transform::IDENTITY)
                .expect("a butt-capped axis-aligned rule outlines to one rectangle");
        assert_eq!(
            (rect.min.x, rect.min.y, rect.max.x, rect.max.y),
            (10.0, 18.0, 30.0, 22.0)
        );
    }
}
