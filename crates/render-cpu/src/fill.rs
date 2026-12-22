//! The fill kernel — ISO 32000-2 §8.5.3.3's filled area, painted with a colour, a shading or a
//! paint no shader expresses.
//!
//! The scan conversion itself is `crate::scan`'s and `crate::area`'s; this module decides what is
//! drawn into it.

use pdf_render::{CollapsedFill, Paint, Path, Transform};

use crate::compose::carries_coverage_as_alpha;
use crate::mask_cache::crop_to_mask;
use crate::surface::{Placed, ToDevice};
use crate::{CpuRasterError, CpuRasterizer, convert, one_object, scan, shading};

/// What a fill's paint is, once it has been asked whether a shader expresses it.
enum Raster {
    /// One does, or the paint is no shading.
    No,
    /// None does, and the shading paints no pixel of the surface.
    Empty,
    /// None does, and these are the shading's samples there.
    Samples(shading::Samples),
}

/// The marks one fill is drawn as: ISO 32000-2 §10.7.4's for the subpaths that enclose no area,
/// and the rest of the path.
struct Portions {
    /// One device pixel of thickness for each subpath of no extent along an axis, filled under the
    /// non-zero rule whatever the command's own is.
    marks: Option<tiny_skia::Path>,
    /// What encloses an area.
    rest: Rest,
}

/// The part of a fill that encloses an area.
enum Rest {
    /// Every subpath collapsed.
    Nothing,
    /// Rectangles thinner than this converter's quantum, each as the pixel line it lies in and the
    /// coverage its area implies there.
    Bands(Vec<(tiny_skia::Path, f32)>),
    /// The path, the rectangles it is where it is some, and the command's own rule.
    Area(tiny_skia::Path, scan::Exact, tiny_skia::FillRule),
}

/// A brush and whether it is positioned on the surface already, as [`shading::Samples`] are, or
/// stated in the path's own space, as a colour and a gradient are.
struct Brush<'a> {
    /// What the marks are filled with.
    paint: tiny_skia::Paint<'a>,
    /// Whether the marks alone are to be placed.
    on_surface: bool,
}

impl Portions {
    /// The marks of `source` under `fill_rule`, `split` its collapsed subpaths taken out of it and
    /// `whole` the converted path where there are none.
    ///
    /// `faint` says whether a coverage may be carried as the paint's alpha, and `exact` whether the
    /// closed form for rectangles may be asked for.
    fn of(
        (source, whole): (&Path, tiny_skia::Path),
        split: Option<&CollapsedFill>,
        fill_rule: pdf_render::FillRule,
        placed: Placed,
        (faint, exact): (bool, bool),
    ) -> Result<Self, CpuRasterError> {
        let marks = split
            .filter(|split| !split.marks.is_empty())
            .and_then(|split| convert::path(&split.marks));
        let remaining = match split {
            // Every subpath collapsed, so the marks are the whole of the drawing.
            Some(split) if split.filled.is_empty() => {
                return Ok(Self {
                    marks,
                    rest: Rest::Nothing,
                });
            }
            Some(split) => &split.filled,
            None => source,
        };
        // §10.7.4 again, for a shape this rasteriser's coverage quantum would round to nothing.
        if faint && let Some(bands) = pdf_render::sub_pixel_bands(remaining, placed.page, fill_rule)
        {
            let bands = bands
                .iter()
                .map(|band| Some((convert::path(&band.shape)?, band.coverage)))
                .collect::<Option<Vec<_>>>()
                .ok_or(CpuRasterError::InvalidPath)?;
            return Ok(Self {
                marks,
                rest: Rest::Bands(bands),
            });
        }
        // §10.7.4 a third time, for the *edge* of a shape thicker than a pixel: an axis-aligned
        // rectangle's coverage is the product of its two overlaps, which `pdf_render::edge`
        // derives from the clause's own definition of a pixel and `scan::fill_rectangles` draws
        // exactly where this converter would round it to a quarter. §11.6.2 is what admits a path
        // stating *several* — they are portions of one object, so they may be drawn one at a time
        // only while no device pixel receives two of them (ADR 0583).
        // Stated on the page's grid and moved by the surface's corner, so a strip's or a window's
        // closed form is the page's (ADR 2133).
        let exact = if exact {
            rectangular_mark(remaining, placed.page).moved(placed.corner)
        } else {
            scan::Exact::Unknown
        };
        let path = match split {
            Some(split) => convert::path(&split.filled).ok_or(CpuRasterError::InvalidPath)?,
            None => whole,
        };
        Ok(Self {
            marks,
            rest: Rest::Area(path, exact, convert::fill_rule(fill_rule)),
        })
    }

    /// Fills every one of them with `brush`, one after another.
    fn draw(
        &self,
        pixmap: &mut tiny_skia::PixmapMut<'_>,
        brush: &Brush<'_>,
        placed: Placed,
        clip: scan::Clip<'_>,
    ) -> Result<(), CpuRasterError> {
        // Every vertex on the page's grid, so a strip or a window draws the page's pixels (ADR
        // 2133).
        let mut fill = |path: &tiny_skia::Path, paint: &tiny_skia::Paint<'_>, rule| {
            if brush.on_surface {
                scan::fill_positioned(pixmap, path, paint, rule, placed, clip)
            } else {
                scan::fill_stated(
                    pixmap,
                    (path, &scan::Exact::Unknown),
                    paint,
                    rule,
                    placed,
                    clip,
                )
            }
        };
        if let Some(marks) = &self.marks {
            fill(marks, &brush.paint, tiny_skia::FillRule::Winding)?;
        }
        match &self.rest {
            Rest::Nothing => {}
            Rest::Bands(bands) => {
                for (shape, coverage) in bands {
                    let mut faint = brush.paint.clone();
                    faint.shader.apply_opacity(*coverage);
                    fill(shape, &faint, tiny_skia::FillRule::Winding)?;
                }
            }
            Rest::Area(path, exact, _) if exact.is_some() => {
                scan::fill_rectangles(
                    pixmap,
                    (path, exact),
                    &brush.paint,
                    scan::Place::of(placed),
                    clip,
                )?;
            }
            Rest::Area(path, _, rule) => fill(path, &brush.paint, *rule)?,
        }
        Ok(())
    }
}

/// Whether a mark of `split` and the area of the rest may fall in one device pixel, `page` mapping
/// the path onto the page's grid: whether the pixels their boxes reach meet. It errs to `true`,
/// which costs a buffer and changes no pixel.
fn may_share_a_pixel(split: &CollapsedFill, page: Transform) -> bool {
    let pixels = |path: &Path| {
        path.bounds(page).map(|on| {
            (
                (on.min.x.floor(), on.min.y.floor()),
                (on.max.x.ceil(), on.max.y.ceil()),
            )
        })
    };
    match (pixels(&split.marks), pixels(&split.filled)) {
        (Some((marks, marks_end)), Some((rest, rest_end))) => {
            marks.0 < rest_end.0
                && rest.0 < marks_end.0
                && marks.1 < rest_end.1
                && rest.1 < marks_end.1
        }
        _ => false,
    }
}

impl CpuRasterizer {
    /// Evaluates a paint no shader can express over `path`, and says whether it is one.
    ///
    /// Three of them, and each is a *paint* that becomes pixels rather than a gradient:
    ///
    /// - **A shading stating ISO 32000-2 §8.7.4.3 Table 77's `/Background`** answers a colour
    ///   outside its own bounds, which no spread mode expresses. §11.6.7 makes the wash and the
    ///   shading one painting operation — the pattern's implicit group is "filled with the
    ///   specified background colour before the sh operator is invoked" — so
    ///   [`pdf_render::ShadingRaster`] answers both per device pixel and the shape's own edge
    ///   does the compositing once. It is asked first because it holds for every kind.
    ///
    /// - **A mesh** carries a colour — or §8.7.4.5.5's parametric value — per triangle corner,
    ///   so it is rasterised by [`pdf_render::MeshRaster`] and drawn inside the shape rather
    ///   than as a paint over it.
    /// - **A radial whose two circles do not contain one another** is ISO 32000-2 §8.7.4.5.4's
    ///   cone, where a point can lie on two blend circles and the clause's "greatest value of
    ///   s" decides between them — including the case where the greater root is one `/Extend`
    ///   refuses. No two-point conical gradient expresses that, so the cone is evaluated
    ///   exactly and drawn as a raster; every other radial keeps the native gradient, which
    ///   [`shading::is_a_cone`] proves is enough there.
    ///
    /// The samples are a paint like any other from there on, so §10.7.4's marks and bands are
    /// drawn in them as in a colour: "no shape ever disappears" is said of the shape and not of
    /// what fills it (ADR 9687). `path` is therefore every mark the fill makes.
    fn raster(
        path: &tiny_skia::Path,
        paint: &Paint,
        to_device: ToDevice,
        transform: Transform,
        target: (u32, u32),
    ) -> Result<Raster, CpuRasterError> {
        let Paint::Shading(shading) = paint else {
            return Ok(Raster::No);
        };
        // The shape's edge is measured on the page's grid and written at the surface's corner,
        // as every other fill's is (ADR 2148).
        let at = to_device.placed(transform);
        // Table 77's `/Background` and `/AntiAlias` are both answered by one shared raster
        // (`pdf_render::Shading::is_rastered`, ADRs 0529 and 3024). An empty one is a shape
        // covering no device pixel, and never falls through to a shader, which refuses this paint
        // (see `shading::shader`) and would turn that into an error on the page.
        if shading.is_rastered() {
            let samples = shading::background_samples(
                path,
                shading,
                to_device.placed(Transform::IDENTITY),
                at,
                target,
            )?;
            return Ok(samples.map_or(Raster::Empty, Raster::Samples));
        }
        // Table 79's coincident axis and Table 80's two zero radii paint nothing, and a gradient
        // library handed either draws a solid colour or refuses it.
        if shading.paints_nothing() {
            return Ok(Raster::Empty);
        }
        match shading.kind.as_ref() {
            pdf_render::ShadingKind::Mesh {
                triangles,
                patches,
                ramp,
            } => {
                let samples = shading::mesh_samples(
                    triangles,
                    patches.as_ref(),
                    ramp.as_ref(),
                    to_device.placed(shading.transform),
                    target,
                )?;
                Ok(samples.map_or(Raster::Empty, Raster::Samples))
            }
            pdf_render::ShadingKind::Radial {
                start,
                start_radius,
                end,
                end_radius,
                ramp,
                extend,
            } if shading::is_a_cone(*start, *start_radius, *end, *end_radius) => {
                let samples = shading::cone_samples(
                    path,
                    pdf_render::Radial {
                        start: *start,
                        start_radius: *start_radius,
                        end: *end,
                        end_radius: *end_radius,
                        ramp,
                        extend: *extend,
                    },
                    to_device.placed(shading.transform),
                    at,
                    target,
                );
                Ok(samples.map_or(Raster::No, Raster::Samples))
            }
            _ => Ok(Raster::No),
        }
    }

    /// Draws a filled path, including the marks a shape with no area cannot make itself.
    ///
    /// Split out of [`CpuRasterizer::draw`] because ISO 32000-2 §10.7.4 turns one command into
    /// two draws: a subpath with no extent along one axis has zero area, so this rasteriser
    /// computes zero coverage for it at every placement and every scale, and the clause says
    /// no shape may disappear. What it marks instead is `pdf-render`'s geometry rather than
    /// this backend's hairline, so that the two backends cannot answer it differently — and
    /// the marks are filled under the non-zero rule whatever the command's own rule is,
    /// because a mark is a shape in its own right rather than part of the path's winding.
    ///
    /// The two are still one object, which §11.6.2 forbids compositing with itself: where a mark
    /// may fall in a pixel the area reaches and the paint would show it, both are united first and
    /// the paint is laid down once ([`one_object`], ADR 9686).
    ///
    /// # Errors
    ///
    /// Returns [`CpuRasterError`] for a path the rasteriser rejects or a paint this backend
    /// does not implement.
    #[expect(
        clippy::too_many_arguments,
        reason = "the fields of one display list command, passed through rather than \
                  regrouped: a struct here would be a second spelling of `Command::Fill`"
    )]
    pub(crate) fn draw_fill(
        &self,
        pixmap: &mut tiny_skia::PixmapMut<'_>,
        (source, fill_rule): (&Path, pdf_render::FillRule),
        transform: Transform,
        paint: &Paint,
        blend: tiny_skia::BlendMode,
        to_device: ToDevice,
        (clip, admits): (scan::Clip<'_>, Option<tiny_skia::Rect>),
    ) -> Result<(), CpuRasterError> {
        // §8.3.4 NOTE 3: a matrix with no inverse carries this path onto a line or a point, so
        // the *mark* is refused and the rest of the page is drawn — see `pdf_render::paint_space`,
        // which states that for all three backends (trap 2). Before any geometry, because none of
        // it would be used and because the raster route below would otherwise answer separately.
        let Some(page_to_path) = pdf_render::paint_space(transform) else {
            return Ok(());
        };
        let cropped = crop_to_mask(source, transform, to_device, admits);
        let source = cropped.as_ref().unwrap_or(source);
        let target = (pixmap.width(), pixmap.height());

        // §10.7.4's marks and bands are decided on the page's grid, under the page's own matrix,
        // and measured there with only their write moved by the surface's corner: so a window's
        // or a strip's are the page's (ADR 2148).
        let placed = to_device.placed(transform);
        let split = pdf_render::split_collapsed_fill(source, placed.page);
        // Every mark the fill makes, which is what a shading's samples have to reach: a mark is up
        // to a pixel wider than the subpath it stands for.
        let whole = match &split {
            Some(split) => {
                let mut marks = split.filled.clone();
                marks.extend(split.marks.commands());
                if marks.is_empty() {
                    return Ok(());
                }
                convert::path(&marks)
            }
            None => convert::path(source),
        };
        let whole = whole.ok_or(CpuRasterError::InvalidPath)?;

        let raster = Self::raster(&whole, paint, to_device, transform, target)?;
        // A sampled shading's pixels, and an axial or radial ramp's levels, are borrowed by the
        // shader, so they need somewhere to live for exactly as long as this call.
        let (mut levels, mut scratch) = (None, None);
        let mut brush = match &raster {
            Raster::Empty => return Ok(()),
            Raster::Samples(samples) => Brush {
                paint: self.brush(samples.shader(), blend),
                on_surface: true,
            },
            Raster::No => Brush {
                paint: self.fill_brush(
                    (paint, blend),
                    &whole,
                    (transform, page_to_path, to_device),
                    target,
                    (&mut levels, &mut scratch),
                )?,
                on_surface: false,
            },
        };

        let faint = carries_coverage_as_alpha(self.anti_alias, blend);
        // A raster's shape is measured by the general converter, which takes a paint positioned on
        // the surface.
        let portions = Portions::of(
            (source, whole),
            split.as_ref(),
            fill_rule,
            placed,
            (faint, !brush.on_surface),
        )?;
        let overlapping = split
            .as_ref()
            .is_some_and(|split| may_share_a_pixel(split, placed.page));
        if !overlapping || one_object::composites_as_one(paint, blend) {
            return portions.draw(pixmap, &brush, placed, clip);
        }
        let shape = one_object::united(pixmap, self.anti_alias, clip, |own, white, unclipped| {
            let white = Brush {
                paint: white.clone(),
                on_surface: false,
            };
            portions.draw(own, &white, placed, unclipped)
        })?;
        if let Some(shape) = shape {
            if !brush.on_surface {
                // The step `fill_path` takes with the surface's matrix before it draws (trap 2).
                brush.paint.shader.transform(convert::transform(placed.at));
            }
            one_object::paint_through(pixmap, &brush.paint, &shape);
        }
        Ok(())
    }

    /// The brush of a fill a shader expresses: an axial or radial ramp's own levels, one cell per
    /// device pixel through every converter (ADR 2356), and [`CpuRasterizer::paint`]'s otherwise.
    /// `levels` and `scratch` hold what it borrows.
    fn fill_brush<'a>(
        &self,
        (paint, blend): (&Paint, tiny_skia::BlendMode),
        path: &tiny_skia::Path,
        (transform, page_to_path, to_device): (Transform, Transform, ToDevice),
        target: (u32, u32),
        (levels, scratch): (
            &'a mut Option<tiny_skia::Pixmap>,
            &'a mut Option<tiny_skia::Pixmap>,
        ),
    ) -> Result<tiny_skia::Paint<'a>, CpuRasterError> {
        let ramp = match paint {
            Paint::Shading(shading) => shading::ramp_shader(
                shading,
                shading::Extent::Filled(path),
                (
                    to_device.placed(transform),
                    to_device.placed(shading.transform),
                ),
                target,
                levels,
            ),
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

/// Which device rectangles a fill's path is, if any — ISO 32000-2 §10.7.4 and §11.6.2.
///
/// One walk answers both questions: `pdf_render::device_rectangles` returns its one-rectangle
/// variant without allocating, which is the great majority of every corpus here
/// (`pdf-model/examples/rectangular_path_census`), and a `Vec` only for the paths that state
/// several. Asking two functions instead cost +0.18% of the rasteriser on a page of text, which is
/// the second walk over every fill the first one declined.
///
/// **The second half is `DeviceRectangles::share_a_device_pixel`**: §11.6.2 makes a path's subpaths
/// portions of one object and forbids compositing portions with one another, so a pixel reached by
/// two of them may not receive two compositing steps. That question decides which of the two
/// multi-rectangle variants the mark is rather than whether it is one at all — the portions'
/// coverages are summed into one buffer and blitted once (ADR 0590) where they may not be drawn
/// separately. Both questions live in the shared crate because both are decisions about the device,
/// which is trap 2's rule and [`scan::Exact`]'s own comment. ADR 0583.
pub(crate) fn rectangular_mark(path: &Path, at: Transform) -> scan::Exact {
    let Some(rectangles) = pdf_render::device_rectangles(path, at) else {
        return scan::Exact::Unknown;
    };
    let shared = rectangles.share_a_device_pixel();
    match rectangles {
        pdf_render::DeviceRectangles::One(rect) => {
            convert::to_skia_rect(rect).map_or(scan::Exact::Unknown, scan::Exact::One)
        }
        pdf_render::DeviceRectangles::Several(rects) => rects
            .into_iter()
            .map(convert::to_skia_rect)
            .collect::<Option<Vec<_>>>()
            .map_or(scan::Exact::Unknown, |rects| {
                if shared {
                    scan::Exact::Shared(rects)
                } else {
                    scan::Exact::Several(rects)
                }
            }),
    }
}
