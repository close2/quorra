//! Smooth colour transitions, resolved to a device-independent form.
//!
//! PDF defines seven shading types. They arrive here with their colour spaces already
//! resolved to RGB and their functions already evaluated, for the same reason [`Color`]
//! does: colour management belongs in one place, upstream, so that the backends cannot
//! disagree about it.
//!
//! What survives that resolution is *geometry* — where a colour transition starts and
//! ends — plus the colours it passes through. That is what a backend needs and all it
//! needs.
//!
//! # Why the types collapse into four
//!
//! The specification's seven types describe three different things. Axial (2) and radial
//! (3) are the two the underlying rasterisers implement natively, so they stay distinct.
//! Function-based shadings (1) are an arbitrary function of two variables and reduce to a
//! grid of samples — on a grid the *device* chooses, through [`DeferredColours`], because
//! the function machinery lives above this crate and the resolution question has no answer
//! until something says how large the domain will be drawn. The four mesh types (4, 5, 6, 7)
//! all describe the same thing — patches of smoothly varying colour — and differ only in how
//! the file writes them down; Coons and tensor patches are subdivided into the triangles
//! that types 4 and 5 give directly, so all four arrive here as triangles.
//!
//! Nothing is lost by that grouping except the name of the type, which no backend needs.

use std::ops::Range;
use std::sync::Arc;

use rayon::prelude::*;

use crate::backend::BackendError;
use crate::geom::{Point, Transform};
use crate::paint::{Color, Grid};

/// A colour transition, together with the space it is defined in.
#[derive(Debug, Clone, PartialEq)]
pub struct Shading {
    /// The geometry of the transition, in the shading's own coordinates.
    ///
    /// Shared rather than owned because one shading object is commonly painted many times —
    /// a pattern filling every cell of a chart, or an `sh` inside a form invoked once per
    /// data point — and each of those is the same colours under a different transform.
    /// `bug1721218_reduced.pdf` paints 3576 of them from three function objects, which is
    /// why this is an `Arc` and `pdf_model::shading::Cache` exists: building the kind again
    /// per use was 14% of that page (ADR 0069).
    pub kind: Arc<ShadingKind>,
    /// Maps the shading's own coordinates into the space the command is drawn in.
    ///
    /// Separate from the drawn path's transform because they are genuinely different: a
    /// shading used as a pattern is positioned by the *pattern* matrix relative to the
    /// page, not by the transform in force when the path was filled.
    pub transform: Transform,
    /// ISO 32000-2 §8.7.4.3 Table 77's `/Background`, resolved through the shading's own
    /// colour space — the colour this shading answers where its geometry answers nothing.
    ///
    /// > ( Optional ) An array of colour components appropriate to the colour space,
    /// > specifying a single background colour value. If present, this colour shall be used,
    /// > before any painting operation involving the shading, to fill those portions of the
    /// > area to be painted that lie outside the bounds of the shading object.
    ///
    /// # Why it is a colour on the paint rather than a second fill under it
    ///
    /// Table 77's NOTE 1 describes the two-operation construction — "the effect is as if the
    /// painting operation were performed twice" — and says which model it holds in: *the
    /// opaque imaging model*. §11.6.7 states the construction for the transparent one, and
    /// this field is that sentence:
    ///
    /// > If the shading dictionary has a Background entry, the pattern's imp licit
    /// > transparency group shall be filled with the specified background colour before the
    /// > sh operator is invoked.
    ///
    /// The wash goes *inside* the pattern's implicit group, so the object's shape, its
    /// §11.6.4.4 constant alpha and its blend mode apply once to the two of them together.
    /// Filling the path twice on this device would instead put the background into every
    /// boundary pixel's anti-aliased coverage a second time — `(1 − c)²` where the clause
    /// leaves `1 − c` — and apply `ca` twice inside the bounds.
    ///
    /// # Why only a pattern carries one
    ///
    /// Table 77 confines it: "applied only when the shading is used as part of a shading
    /// pattern, not when painted directly with the sh operator". §8.7.4.2 says the same of the
    /// operator, and §11.6.4.2 a third time of the shape a `sh` contributes. So the
    /// interpreter sets this where a `/PatternType 2` pattern is resolved and nowhere else,
    /// and [`Shading::painting_bounds`] is unaffected by it.
    pub background: Option<Color>,
    /// ISO 32000-2 §8.7.4.3 Table 77's `/AntiAlias`, true where the shading has a function to
    /// filter: types 1, 2 and 3, and a mesh whose corners carry a parametric value.
    ///
    /// > ( Optional ) A flag indicating whether to filter the shading function to prevent
    /// > aliasing artifacts.
    ///
    /// The entry names no filter, so the filter is a choice and ADR 3024 records it: each device
    /// pixel is the mean of the shading at a [`FILTER_SAMPLES`] × [`FILTER_SAMPLES`] lattice of
    /// sub-pixel centres — a box over the pixel's footprint, carried into shading space by the
    /// inverse of the drawing transform. [`ShadingRaster`] draws it, because every backend
    /// already draws that raster for `/Background`, and the filter is then one function rather
    /// than three that could disagree (trap 2).
    ///
    /// A type 1 shading's colours are made upstream on a lattice the device chooses, so its
    /// producer evaluates the same sub-pixel lattice over each lattice cell and the raster reads
    /// the filtered cells as it reads any other.
    pub anti_alias: bool,
}

/// How many sub-pixel samples [`ShadingRaster`] takes along each device axis of a pixel whose
/// shading states `/AntiAlias true` (ISO 32000-2 §8.7.4.3 Table 77), and how many a type 1
/// shading's producer takes along each axis of a lattice cell.
///
/// Four, so sixteen samples per pixel: a step in the function then lands in one of seventeen
/// levels of the edge pixel, which is finer than the 8-bit channel can show only at its
/// steepest — and sixteen evaluations is the most this costs, paid only by a shading that asked.
/// ADR 3024 has the choice and its price.
pub const FILTER_SAMPLES: u8 = 4;

impl Shading {
    /// Whether a fill of this shading is drawn through [`ShadingRaster`] rather than through a
    /// backend's own gradient: where it states Table 77's `/Background` or its `/AntiAlias`
    /// (ISO 32000-2 §8.7.4.3).
    ///
    /// Asked here once so that the three backends take the same door for the same shading — no
    /// gradient library pads with a colour of the shading's choosing or filters a function over
    /// a pixel's footprint, and one raster answers both (ADRs 0529 and 3024).
    #[must_use]
    pub fn is_rastered(&self) -> bool {
        self.background.is_some() || self.anti_alias
    }

    /// Whether this shading's own geometry paints nothing at all, which ISO 32000-2 states for
    /// two degenerate `/Coords` and implies for a third, whatever `/Extend` says.
    ///
    /// §8.7.4.5.3, Table 79, of an axial shading:
    ///
    /// > If the starting and ending coordinates are coincident (x 0 =x 1 and y 0 =y 1 ) nothing
    /// > shall be painted.
    ///
    /// §8.7.4.5.4, Table 80, of a radial one:
    ///
    /// > If one radius is 0 , the corresponding circle shall be treated as a point; if both are
    /// > 0 , nothing shall be painted.
    ///
    /// The third is a radial shading whose two circles are the same circle, and it is derived
    /// rather than stated. §8.7.4.5.4 builds the picture from blend circles:
    ///
    /// > The appearance of the shading shall be as if an infinite number of such circles are
    /// > painted in turn, each with an infinitely narrow stroke.
    ///
    /// With `c0 = c1` and `r0 = r1` every blend circle, for every `s` and under either
    /// extension, is that one circle, so the shading is one infinitely narrow ring: an area of
    /// zero, which covers no point of the page. [`blend_parameter`] finds no `s` for any point
    /// off the ring for the same reason; a gradient library handed the case draws its own
    /// convention instead, which is why the answer is asked here.
    ///
    /// Tables 79 and 80 each say "nothing shall be painted" of one case, and those two are the
    /// first two this answers; the third is the derivation above. The question is decided here
    /// once (trap 2), and not every backend asks it: `render-cpu`'s fill and stroke and
    /// `print-job`'s XPS gradient do, `render-gpu` hands Vello the degenerate gradient without
    /// asking (whether Vello paints it is not checked), and `render-raster` does not call it.
    /// `/Background` is not the shading's geometry and is not part of the answer: a caller that
    /// paints one decides that on Table 77's terms.
    #[must_use]
    #[expect(
        clippy::float_cmp,
        reason = "exact equality is the condition: two radii a rounding apart make a family with \
                  an interior, which `blend_parameter` draws"
    )]
    pub fn paints_nothing(&self) -> bool {
        match self.kind.as_ref() {
            ShadingKind::Axial { start, end, .. } => start == end,
            ShadingKind::Radial {
                start,
                start_radius,
                end,
                end_radius,
                ..
            } => {
                (*start_radius == 0.0 && *end_radius == 0.0)
                    || (start == end && start_radius == end_radius)
            }
            _ => false,
        }
    }

    /// Whether every colour this shading can paint is fully opaque.
    ///
    /// Asked for the same reason as [`crate::Image::is_opaque`]: §11.4.6's knockout differs
    /// from ordinary compositing only where the upper object is not opaque, and a shading's
    /// alpha lives in its colours rather than in a single field a caller can read.
    ///
    /// A shading that does not extend leaves part of its region unpainted, which is a shape
    /// of zero rather than an opacity, so it is not what this answers. A `/Background` is the
    /// one thing that turns such a region into a colour, so it is one of the colours asked
    /// about here.
    #[must_use]
    pub fn is_opaque(&self) -> bool {
        let opaque = |colour: &Color| colour.a >= 1.0;
        if self.background.is_some_and(|colour| !opaque(&colour)) {
            return false;
        }
        match self.kind.as_ref() {
            ShadingKind::Axial { ramp, .. } | ShadingKind::Radial { ramp, .. } => {
                ramp.stops.iter().all(|stop| opaque(&stop.colour))
            }
            ShadingKind::Sampled { source, .. } => source.is_opaque(),
            // A parametric mesh's colours are all in its ramp, and its corners hold none.
            ShadingKind::Mesh {
                triangles,
                patches,
                ramp,
            } => match ramp {
                Some(ramp) => ramp.stops.iter().all(|stop| opaque(&stop.colour)),
                None => {
                    triangles.iter().all(|triangle| match &triangle.corners {
                        Corners::Colours(colours) => colours.iter().all(opaque),
                        Corners::Parameters(_) => false,
                    }) && patches
                        .iter()
                        .flat_map(|mesh| mesh.patches.iter())
                        .all(|patch| match &patch.corners {
                            PatchCorners::Colours(colours) => colours.iter().all(opaque),
                            PatchCorners::Grid(lattice) => lattice.colours().iter().all(opaque),
                            PatchCorners::Parameters(_) => false,
                        })
                }
            },
        }
    }

    /// The rectangle, in the shading's own coordinates, outside which it paints nothing.
    ///
    /// ISO 32000-2 §11.6.4.2 states what a `sh` marks, and it is a property of the shading
    /// rather than of the path that stands in for one:
    ///
    /// > For objects painted with the sh operator (8.7.4.2, "Shading operator"), the shape
    /// > shall be 1.0 inside and 0.0 outside the bounds of the shading's painti ng geometry,
    /// > disregarding the Background entry in the shading dictionary (see 8.7.4.3, "Shading
    /// > dictionaries").
    ///
    /// `None` where those bounds are not a rectangle in this space. An axial shading paints
    /// an infinite strip either side of its axis and a radial one an expanding cone, both
    /// unbounded whatever `/Extend` says, so neither has one; a type 1 shading's is its
    /// `/Domain`, which the interpreter already applies as §8.7.4.5.2's clip. What is left is
    /// the mesh types, whose geometry is exactly the triangles the file states.
    ///
    /// # Why a caller wants it rather than the page
    ///
    /// A `sh` has no path — §8.7.4.2: "This operator does not require the creation of a
    /// pattern dictionary or a path and works without reference to the current colour in the
    /// graphics state" — so a display list has to fill *something*, and a page-sized rectangle
    /// is the obvious stand-in. It is the wrong one inside a tiling pattern's cell, because
    /// [`crate::Cell::repeat`] displaces every command's geometry and the page is not part of
    /// the figure being moved: the site whose shading lands on the page is the site whose
    /// stand-in rectangle has just left it. A rectangle taken from the shading's own
    /// coordinates travels with the shading and is therefore over it at every site.
    #[must_use]
    pub fn painting_bounds(&self) -> Option<[f32; 4]> {
        let ShadingKind::Mesh {
            triangles, patches, ..
        } = self.kind.as_ref()
        else {
            return None;
        };
        // A Bézier surface lies inside the convex hull of its control net, so the net's own
        // bounding box is over every point §8.7.4.5.7's mapping can reach — which is what this
        // has to be, since the triangles a device will draw the patch as do not exist yet.
        let net = patches
            .iter()
            .flat_map(|mesh| mesh.patches.iter())
            .flat_map(|patch| patch.net.into_iter().flatten());
        let mut bounds: Option<[f32; 4]> = None;
        for point in triangles
            .iter()
            .flat_map(|triangle| triangle.points)
            .chain(net)
        {
            if !point.x.is_finite() || !point.y.is_finite() {
                return None;
            }
            bounds = Some(match bounds {
                None => [point.x, point.y, point.x, point.y],
                Some([x0, y0, x1, y1]) => [
                    x0.min(point.x),
                    y0.min(point.y),
                    x1.max(point.x),
                    y1.max(point.y),
                ],
            });
        }
        bounds
    }

    /// Returns this shading with every colour's alpha scaled by `alpha`.
    ///
    /// A shading is the one paint whose colours are not a single [`Color`] the caller can
    /// modify, so a constant alpha has to reach *every* colour it carries or reach none of
    /// them. ISO 32000-2 §11.6.4.4 makes it every: the alpha constants are a property of the
    /// graphics state applied to "all other painting operations" — a path filled with a
    /// shading pattern and an `sh` alike — rather than of the colour being painted.
    ///
    /// The clone is deliberate and paid for only where `alpha` is below 1: shadings are
    /// shared behind an `Arc` because one pattern commonly paints many paths, and a
    /// half-transparent fill of that pattern is a different paint from an opaque one.
    ///
    /// The program goes, and it has to: a device evaluating it produces the colour and
    /// nothing else, so §11.6.4.4's constant alpha has nowhere to be applied on that path.
    /// The producer carries it (`DeferredColours::faded`) and the producer is what draws.
    #[must_use]
    pub fn with_alpha(&self, alpha: f32) -> Self {
        self.with_colours(
            |colour| Color {
                a: colour.a * alpha,
                ..*colour
            },
            |source| source.faded(alpha),
            false,
        )
    }

    /// Returns this shading with every colour fully opaque: the *shape* of what it paints
    /// (ISO 32000-2 §11.6.4.2).
    ///
    /// A shading's colours carry two things a rasteriser reads as one alpha. The constant
    /// [`Self::with_alpha`] folded into every colour is §11.6.4.4's, and it is opacity; where
    /// the shading paints at all is shape, and §11.6.4.2 says so of the operator:
    ///
    /// > For objects painted with the sh operator (8.7.4.2, "Shading operator"), the shape
    /// > shall be 1.0 inside and 0.0 outside the bounds of the shading's painti ng geometry,
    /// > disregarding the Background entry in the shading dictionary (see 8.7.4.3, "Shading
    /// > dictionaries").
    ///
    /// The geometry is not in the colours — an axial or radial ramp that does not extend, a
    /// mesh's triangles and a sampled shading's [`ColourGrid::covers`] each leave their
    /// unpainted region unpainted whatever the colours say — so a shading whose every colour
    /// is opaque marks exactly its painting geometry at alpha 1.0, which is the shape.
    /// §11.4.6's knockout is the one reader of a shape apart from an opacity, and
    /// `pdf-model` states a knockout element's shape as a second command whose drawn alpha is
    /// that shape; this is that command's paint for an element painted with a shading.
    ///
    /// A `/Background` is made opaque with the rest: Table 77 confines it to a shading
    /// *pattern*, where §11.6.7 fills the pattern's implicit group with it before the `sh`,
    /// so inside the filled path the pattern paints everywhere and the shape is the path.
    /// The clause's "disregarding the Background entry" is about the `sh` operator, which
    /// never carries one ([`Self::background`]).
    ///
    /// The program stays: it is `None` wherever a constant was folded in, and where it is
    /// not, the colours it evaluates to are drawn opaque already.
    #[must_use]
    pub fn opaque(&self) -> Self {
        self.with_colours(
            |colour| Color { a: 1.0, ..*colour },
            DeferredColours::opaque,
            true,
        )
    }

    /// This shading with `map` applied to every colour it carries and `sampled` to a
    /// producer of colours that do not exist yet — the one traversal [`Self::with_alpha`]
    /// and [`Self::opaque`] share.
    ///
    /// `keep_program` says whether a sampled shading's device program survives; see the two
    /// callers for why one keeps it and the other cannot.
    fn with_colours(
        &self,
        map: impl Fn(&Color) -> Color,
        sampled: impl Fn(&DeferredColours) -> DeferredColours,
        keep_program: bool,
    ) -> Self {
        let ramp = |ramp: &Ramp| Ramp {
            stops: ramp
                .stops
                .iter()
                .map(|stop| Stop {
                    at: stop.at,
                    colour: map(&stop.colour),
                })
                .collect(),
        };
        let kind = match self.kind.as_ref() {
            ShadingKind::Axial {
                start,
                end,
                ramp: colours,
                extend,
            } => ShadingKind::Axial {
                start: *start,
                end: *end,
                ramp: ramp(colours),
                extend: *extend,
            },
            ShadingKind::Radial {
                start,
                start_radius,
                end,
                end_radius,
                ramp: colours,
                extend,
            } => ShadingKind::Radial {
                start: *start,
                start_radius: *start_radius,
                end: *end,
                end_radius: *end_radius,
                ramp: ramp(colours),
                extend: *extend,
            },
            // A sampled shading's colours do not exist yet, so the map travels with the
            // producer and reaches each colour as it is produced.
            ShadingKind::Sampled {
                domain,
                source,
                program,
            } => ShadingKind::Sampled {
                domain: *domain,
                source: sampled(source),
                program: keep_program.then(|| program.clone()).flatten(),
            },
            // A parametric mesh carries its colours in the ramp, so that is where the map
            // goes; a corner holding a parameter has none to map.
            ShadingKind::Mesh {
                triangles,
                patches,
                ramp: colours,
            } => ShadingKind::Mesh {
                triangles: triangles
                    .iter()
                    .map(|triangle| Triangle {
                        points: triangle.points,
                        corners: match triangle.corners {
                            Corners::Colours(corners) => {
                                Corners::Colours(corners.map(|colour| map(&colour)))
                            }
                            parameters @ Corners::Parameters(_) => parameters,
                        },
                    })
                    .collect(),
                patches: patches.as_ref().map(|mesh| mesh.with_colours(&map)),
                ramp: colours.as_ref().map(ramp),
            },
        };
        Self {
            kind: Arc::new(kind),
            transform: self.transform,
            // §11.6.4.4's constant applies to the painting operation, and §11.6.7 puts the
            // wash inside the group that operation paints — so it is mapped with everything
            // else the shading answers rather than exempted from it.
            background: self.background.as_ref().map(map),
            anti_alias: self.anti_alias,
        }
    }

    /// For a [`ShadingKind::Sampled`] shading: its colours, resolved for the device.
    ///
    /// `page_to_device` maps the space [`Self::transform`] targets onto the device, and
    /// `target` is that device's extent in pixels. The grid is [`Grid::for_placement`]'s
    /// answer for the placement carrying the unit square onto the transformed domain
    /// rectangle — derived here and nowhere else, because a resolution decision made per
    /// backend is a decision the backends can disagree about, which is the same reason
    /// [`Grid::for_placement`] itself lives in this crate — and the *block* of it worth
    /// producing is [`Patch::for_target`]'s, for the same reason and in the same place.
    ///
    /// `None` for every other kind, which is how a backend that draws sampled shadings its
    /// own way (as a pattern, as a clipped image) shares the one grid while keeping its own
    /// drawing.
    #[must_use]
    pub fn sampled_at(&self, page_to_device: Transform, target: (u32, u32)) -> Option<ColourGrid> {
        let ShadingKind::Sampled { domain, source, .. } = self.kind.as_ref() else {
            return None;
        };
        // The unit square onto the domain rectangle, then the shading's own matrix and the
        // caller's map carry it to the device — the same composition every backend draws
        // the resolved grid under, so the cells asked for are the pixels covered.
        let [x0, x1, y0, y1] = *domain;
        let onto_domain = Transform::new(x1 - x0, 0.0, 0.0, y1 - y0, x0, y0);
        let placement = onto_domain.then(self.transform).then(page_to_device);
        let grid = Grid::for_placement(placement);
        Some(source.colours(Patch::for_target(grid, placement, target)))
    }

    /// For a [`ShadingKind::Sampled`] shading: the program a device may evaluate instead of
    /// asking [`Self::sampled_at`] for a grid, where one was built.
    ///
    /// `None` for every other kind, and for a sampled shading `pdf_model::shading` found no
    /// device statement of — a function of another type, a colour space whose components are
    /// not the device's, or a `/Domain` the two paths would read differently. The backend that
    /// gets `None` draws the grid, which is what every backend did before ADR 0376 and what
    /// the correctness oracle still does.
    #[must_use]
    pub fn device_program(&self) -> Option<&crate::ShadingProgram> {
        match self.kind.as_ref() {
            ShadingKind::Sampled { program, .. } => program.as_ref(),
            _ => None,
        }
    }
}

/// Colours on a grid, standing in for §8.7.4.5.2's function of two variables.
///
/// Row-major with row zero at the `y_min` edge of [`Self::covers`], which is where the
/// shading's own coordinates put it: a backend stretches the grid over that rectangle —
/// [`Self::onto_shading`] is the transform — and the shading's transform carries any flip the
/// page states.
#[derive(Debug, Clone, PartialEq)]
pub struct ColourGrid {
    /// Cells across [`Self::covers`], at least one.
    pub width: u32,
    /// Cells down [`Self::covers`], at least one.
    pub height: u32,
    /// Row-major colours, `width * height` of them.
    pub pixels: Arc<[Color]>,
    /// The part of the domain these cells cover, in the shading's own coordinates and in
    /// Table 78's `/Domain` order `[x_min, x_max, y_min, y_max]`.
    ///
    /// The whole domain wherever the target reaches all of it, which is every page drawn at
    /// a magnification that fits. Past that it is the block [`Patch::for_target`] asked for,
    /// and a backend that reads this instead of the shading's `/Domain` draws the same
    /// picture at a fraction of the evaluation. ADR 0408.
    pub covers: [f32; 4],
}

impl ColourGrid {
    /// The transform carrying this grid's own unit square onto the shading's coordinates.
    ///
    /// What a backend places the cells with, so that neither of them derives it from the
    /// shading's `/Domain` and a clipped block and a whole grid are drawn by one expression.
    #[must_use]
    pub fn onto_shading(&self) -> Transform {
        let [x0, x1, y0, y1] = self.covers;
        Transform::new(x1 - x0, 0.0, 0.0, y1 - y0, x0, y0)
    }
}

/// Which cells of a [`Grid`] a target can actually sample.
///
/// [`Grid`] says how *finely* a producer is asked for colours; this says which of them are
/// worth producing. A viewer past the magnification at which a page fits its window does not
/// rasterise the page — it rasterises the **window**, at a transform that scales the page and
/// translates the region of interest into view (`viewer-ui`'s own surface, and
/// `render-raster/examples/zoom_ladder.rs`) — so a shading's domain grows with the zoom while
/// the target does not, and the share of the grid anybody can see falls as the square of the
/// magnification. Measured rather than reasoned: over the four corpus documents that state a
/// type 1 shading, `pdf-model/examples/shading_grid_census.rs` reads 55.7% of the resolved
/// cells inside a 900×1100 window at 1× and **5.5%** at 8×.
///
/// # Why this is exact
///
/// **The lattice is [`Self::grid`] whatever [`Self::within`] names.** A cell's colour is the
/// function at the cell's centre, and the centre is decided by the cell's index in the *full*
/// grid — so a cell inside the block carries the colour it would have carried had the block
/// been the whole grid, bit for bit rather than to a tolerance. Producing a smaller grid over
/// a smaller domain instead would move every sample by whatever the arithmetic rounded to,
/// and §8.7.4.5.2's function "need not be smooth or continuous": ADR 0406's own witness draws
/// digits through a `truncate`, where an ulp is a whole unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Patch {
    /// The lattice the colours sit on — one cell per device pixel of the *whole* domain.
    pub grid: Grid,
    /// The part of the domain's unit square the target's own pixels reach, as
    /// `[u_min, u_max, v_min, v_max]`, each in `0.0..=1.0`.
    ///
    /// A producer answers for every cell this touches **and one more cell on each side**,
    /// because both backends read the grid with a bilinear filter: a device pixel just inside
    /// the target reads the cell either side of it, and a block cut exactly to the target
    /// would show the block's own edge colour there instead of the domain's. That margin is
    /// the whole of what the clip is conservative about.
    pub within: [f32; 4],
}

impl Patch {
    /// The whole grid: what a caller with no target to clip against asks for.
    #[must_use]
    pub fn whole(grid: Grid) -> Self {
        Self {
            grid,
            within: [0.0, 1.0, 0.0, 1.0],
        }
    }

    /// The part of `grid` a `target`-sized device can sample under `placement`.
    ///
    /// `placement` carries the domain's unit square onto the device, so the target's own
    /// rectangle mapped back through it is the part of the domain that can be seen. The four
    /// corners are mapped and their bounding box taken, which is exact under the scale and
    /// translation a viewer's zoom produces and conservative under a rotation or a skew — a
    /// clip that is too generous costs evaluations and a clip that is too tight costs
    /// pixels, so the box errs in the only direction that is safe.
    ///
    /// The whole grid where the placement cannot be inverted, which is a domain collapsed to
    /// a line: there is no back-mapping to take, and the producer's own answer for a
    /// degenerate placement is what it always was.
    #[must_use]
    pub fn for_target(grid: Grid, placement: Transform, target: (u32, u32)) -> Self {
        let Some(to_unit) = placement.invert() else {
            return Self::whole(grid);
        };
        #[expect(
            clippy::cast_precision_loss,
            reason = "a target extent, bounded by MAX_EXTENT = 2^24, which f32 holds exactly"
        )]
        let (width, height) = (target.0 as f32, target.1 as f32);
        let mut box_ = [f32::MAX, f32::MIN, f32::MAX, f32::MIN];
        for (x, y) in [(0.0, 0.0), (width, 0.0), (0.0, height), (width, height)] {
            let unit = to_unit.apply(Point { x, y });
            if !unit.x.is_finite() || !unit.y.is_finite() {
                return Self::whole(grid);
            }
            box_[0] = box_[0].min(unit.x);
            box_[1] = box_[1].max(unit.x);
            box_[2] = box_[2].min(unit.y);
            box_[3] = box_[3].max(unit.y);
        }
        Self {
            grid,
            within: [
                box_[0].clamp(0.0, 1.0),
                box_[1].clamp(0.0, 1.0),
                box_[2].clamp(0.0, 1.0),
                box_[3].clamp(0.0, 1.0),
            ],
        }
    }
}

/// A sampled shading's colours, produced once the device grid is known.
///
/// The same contract as [`crate::ImageAtDeviceScale`], one paint over: [`Self::colours`] is
/// asked for a [`Patch`] — a lattice, and the block of it a target can sample — and answers
/// with colours **no finer than that lattice** in either axis. A producer bounding its own
/// work (§10.7.3 permits "internal limits") answers coarser, and the caller draws whatever
/// grid comes back stretched over [`ColourGrid::covers`]. It is infallible for the same reason
/// that trait is: everything checkable without evaluating was checked and reported by the
/// interpreter, and what remains is drawn as well as it can be.
///
/// Implementations are `Send + Sync` because a display list is drawn on every core.
pub trait ColoursAtDeviceScale: std::fmt::Debug + Send + Sync {
    /// The colours of `patch`'s block, on a lattice no finer than `patch.grid` in either axis.
    fn colours(&self, patch: Patch) -> ColourGrid;

    /// Whether every colour [`Self::colours`] can produce is fully opaque, answered without
    /// producing any.
    ///
    /// A method rather than the pessimistic constant [`crate::ImageSource::is_opaque`]
    /// returns for a deferred image, because the two facts differ: a deferred image exists
    /// *because* a second raster contributes per-sample alpha, while a sampled shading's
    /// colours are almost always opaque — and §11.4.6's knockout question, which
    /// [`Shading::is_opaque`] answers with this, would otherwise report a difference on
    /// every page a function-based shading touches.
    fn is_opaque(&self) -> bool;
}

/// A shared [`ColoursAtDeviceScale`], so that a shading carrying one stays cloneable.
#[derive(Clone)]
pub struct DeferredColours(Arc<dyn ColoursAtDeviceScale>);

impl DeferredColours {
    /// Wraps a producer of colours.
    #[must_use]
    pub fn new(source: Arc<dyn ColoursAtDeviceScale>) -> Self {
        Self(source)
    }

    /// The colours of `patch`'s block, on a lattice no finer than `patch.grid`.
    #[must_use]
    pub fn colours(&self, patch: Patch) -> ColourGrid {
        self.0.colours(patch)
    }

    /// Whether every colour this can produce is fully opaque, without producing any.
    #[must_use]
    pub fn is_opaque(&self) -> bool {
        self.0.is_opaque()
    }

    /// This source with every produced colour's alpha scaled by `alpha`.
    ///
    /// How [`Shading::with_alpha`] reaches colours that do not exist yet: §11.6.4.4's
    /// constant alpha travels with the producer and is applied to each colour as it is
    /// produced.
    fn faded(&self, alpha: f32) -> Self {
        Self(Arc::new(Faded {
            source: self.clone(),
            alpha,
        }))
    }

    /// This source with every produced colour fully opaque.
    ///
    /// How [`Shading::opaque`] reaches colours that do not exist yet, by the same route
    /// [`Self::faded`] takes: the producer is wrapped, and the wrapper answers §11.6.4.2's
    /// shape — 1.0 wherever the inner producer paints, which [`ColourGrid::covers`] and the
    /// grid's extent still bound.
    fn opaque(&self) -> Self {
        Self(Arc::new(Opaque {
            source: self.clone(),
        }))
    }
}

impl std::fmt::Debug for DeferredColours {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("DeferredColours").field(&self.0).finish()
    }
}

impl PartialEq for DeferredColours {
    /// Two deferred sources are the same one when they are the same object.
    ///
    /// [`crate::paint::DeferredImage`]'s argument, unchanged: comparing the colours would
    /// mean producing them, and identity is what the display list's own `PartialEq` — which
    /// exists so a test can say a list was rebuilt unchanged — needs.
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// A deferred source with a constant alpha applied to whatever it produces.
#[derive(Debug)]
struct Faded {
    source: DeferredColours,
    alpha: f32,
}

impl ColoursAtDeviceScale for Faded {
    fn colours(&self, patch: Patch) -> ColourGrid {
        let inner = self.source.colours(patch);
        ColourGrid {
            width: inner.width,
            height: inner.height,
            pixels: inner
                .pixels
                .iter()
                .map(|colour| Color {
                    a: colour.a * self.alpha,
                    ..*colour
                })
                .collect(),
            covers: inner.covers,
        }
    }

    fn is_opaque(&self) -> bool {
        self.alpha >= 1.0 && self.source.is_opaque()
    }
}

/// A deferred source with every produced colour made opaque: [`Shading::opaque`]'s shape.
#[derive(Debug)]
struct Opaque {
    source: DeferredColours,
}

impl ColoursAtDeviceScale for Opaque {
    fn colours(&self, patch: Patch) -> ColourGrid {
        let inner = self.source.colours(patch);
        ColourGrid {
            width: inner.width,
            height: inner.height,
            pixels: inner
                .pixels
                .iter()
                .map(|colour| Color { a: 1.0, ..*colour })
                .collect(),
            covers: inner.covers,
        }
    }

    fn is_opaque(&self) -> bool {
        true
    }
}

/// The geometry of a colour transition.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum ShadingKind {
    /// Colour varies along a line, perpendicular to it (PDF type 2).
    Axial {
        /// Where the ramp's first colour sits.
        start: Point,
        /// Where its last colour sits.
        end: Point,
        /// The colours passed through.
        ramp: Ramp,
        /// Whether the shading continues beyond `start` and beyond `end`.
        ///
        /// Where it does not, nothing is painted there at all — which is not the same as
        /// painting the end colour, and is the difference between a band and a wash.
        extend: (bool, bool),
    },
    /// Colour varies between two circles (PDF type 3).
    Radial {
        /// Centre of the circle carrying the ramp's first colour.
        start: Point,
        /// Its radius.
        start_radius: f32,
        /// Centre of the circle carrying the ramp's last colour.
        end: Point,
        /// Its radius.
        end_radius: f32,
        /// The colours passed through.
        ramp: Ramp,
        /// Whether the shading continues beyond each circle.
        extend: (bool, bool),
    },
    /// Colour is an arbitrary function of position, resolved on the device's grid (PDF type 1).
    ///
    /// ISO 32000-2 §8.7.4.5.2:
    ///
    /// > In Type 1 (function-based) shadings, the colour at every point in the domain is
    /// > defined by a specified mathematical function. The function need not be smooth or
    /// > continuous.
    ///
    /// *Every point* is finer than any grid, and the function itself cannot travel: the
    /// function machinery lives above this crate, and the interpreter deliberately does not
    /// know the device scale — a display list is re-rasterisable at any zoom without being
    /// interpreted again. So the display list carries a *producer* instead, the same shape
    /// [`crate::ImageAtDeviceScale`] gives a raster the file does not hold (ADR 0210), and a
    /// backend resolves it through [`Shading::sampled_at`] once it knows how many device
    /// pixels the domain covers. Until the display list carried this, the grid was fixed at
    /// 128 cells per axis when the list was built — the one place in the display list where
    /// resolution was baked in, and exactly the interpret-time decision the deferred image
    /// removed for a soft mask.
    Sampled {
        /// The rectangle the function is defined over, as Table 78's `/Domain` order
        /// `[x_min, x_max, y_min, y_max]`.
        domain: [f32; 4],
        /// The colours, produced once a device has said how many cells the domain covers.
        source: DeferredColours,
        /// The *same* colours stated as the program that computes them, where the shading is
        /// one a device can be handed (ADR 0376) — a §7.10.5 type 4 function over a colour
        /// space whose components are the device's own.
        ///
        /// **An alternative statement, never a replacement.** `source` answers for every
        /// shading and is what the correctness oracle draws; this is present only where a
        /// backend has somewhere to put it, and a backend with nowhere ignores it. Where both
        /// are drawn the two are the same picture within a difference *of colour*, which is
        /// the currency §10.7.3 already measures a shading's accuracy in — never a difference
        /// of *branch*, which is what `pdf_model::shading`'s conditions on this field and the
        /// device's own admission between them keep out.
        program: Option<crate::ShadingProgram>,
    },
    /// Colour varies smoothly across triangles (PDF types 4, 5, 6 and 7).
    Mesh {
        /// The triangles, each carrying a colour or a parametric value per corner.
        ///
        /// Empty exactly where `patches` is `Some`: a mesh is drawn from one or the other, so
        /// that §8.7.4.5.7's "\[i]f one patch overlaps another, the patch that appears later in
        /// the data stream shall paint over the earlier one" is the order of one sequence
        /// rather than an interleaving two producers would have to agree on.
        triangles: Arc<[Triangle]>,
        /// Types 6 and 7, where the interpreter left the fineness to the device.
        ///
        /// `None` for the triangle meshes (types 4 and 5), whose geometry is exactly the
        /// triangles the file states and has no fineness to choose. A patch whose colours
        /// §8.7.4.4 requires be interpolated in a space no backend holds travels too, its colours
        /// converted at a lattice ([`PatchCorners::Grid`], ADR 2546). [`PatchMesh`] has the whole
        /// of why patches travel.
        patches: Option<PatchMesh>,
        /// The shading's `/Function`, sampled — present exactly where the corners carry
        /// [`Corners::Parameters`], because that is the entry whose presence makes them
        /// parameters. `None` where they carry colours.
        ramp: Option<Ramp>,
    },
}

/// A colour ramp: positions along a shading's parameter, each with a colour.
///
/// PDF states a shading's colours as a function of one parameter. Sampling it is what lets a
/// backend hand the result to a gradient implementation, which is how both rasterisers draw
/// these natively and quickly.
///
/// # Why the positions are carried rather than implied
///
/// An evenly spaced array cannot express a *step*. §8.7.4.5.3's colour at a point is whatever
/// the function says, and a type 3 stitching function with two equal `/Bounds` says green up to
/// one point and blue after it — a discontinuity, exactly representable by two stops at the
/// same position and not representable at all by samples that are averaged between.
/// `issue10572.pdf` is the page that made the difference visible: 24 hard stripes drawn as
/// seven-pixel gradients, because 256 even samples over an 1800-unit axis put a sample every
/// seven pixels and every step landed inside one interval.
#[derive(Debug, Clone, PartialEq)]
pub struct Ramp {
    /// The stops, in ascending position order, spanning `0.0..=1.0`. Never empty.
    pub stops: Arc<[Stop]>,
}

/// How far a dropped stop may sit from the line its neighbours draw, per channel.
///
/// Both rasterisers interpolate a gradient linearly between consecutive stops and deliver eight
/// bits per channel, so a stop within **half a level** of the line through the stops either side
/// of it produces the same byte whether it is there or not. `1.0 / 512.0` is that half level in
/// the `0.0..=1.0` this crate's [`Color`] uses.
///
/// It is a *lossless* bound rather than a quality knob: raising it would start changing pixels,
/// which is why it is stated as a fraction of a level and not as a tolerance.
const COLLINEAR: f32 = 1.0 / 512.0;

/// How many samples [`Ramp::sample_across_at`] takes across an interval `span` of the unit
/// domain wide, at a ramp's `resolution`.
///
/// As many as keep the interval's spacing at or under the `1 / (resolution - 1)` an unbroken ramp
/// has, so a ramp of one interval is sampled exactly as before and an interval twice as wide as
/// another gets twice its samples. Three at least: the interval's two ends and its middle.
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a resolution bounded by Ramp::MAX_RESOLUTION, exact in an f32, and a span in the \
              unit interval, so the product is a non-negative number no larger than it"
)]
fn samples_across(span: f32, resolution: usize) -> usize {
    let gaps = resolution.saturating_sub(1).max(1);
    let wanted = (span.clamp(0.0, 1.0) * gaps as f32).ceil() as usize;
    wanted.min(gaps).saturating_add(1).max(3)
}

/// Drops the stops a rasteriser would have computed anyway.
///
/// [`Ramp::sample_across`] samples a colour function at [`Ramp::RESOLUTION`] positions because
/// that is the resolution at which a *function* has to be believed. What a gradient needs is
/// something else: the positions where the colour stops being a straight line. A shading whose
/// function is an exponential with `/N 1` — which is most of them, and every `/FunctionType 2`
/// interpolation between two colours — is one straight line and needs **two** stops, not 256.
///
/// The cost of the difference is not in building the ramp. `tiny-skia` walks a gradient's stop
/// list per pixel batch, so 256 stops is 128 times the search 2 stops is, and on
/// `bug1721218_reduced.pdf` `tiny_skia::pipeline::lowp::gradient` was **68% of a 144 G
/// instruction page**. Vello's shader does the same walk on the GPU.
///
/// The rule is exact rather than approximate: a stop is dropped only where every dropped stop
/// lies within [`COLLINEAR`] of the line the surviving neighbours draw, and both backends
/// interpolate linearly between those neighbours — so the colour a rasteriser computes at every
/// position is the same to eight bits. Two stops at one position, which is how
/// [`Ramp::sample_across`] expresses a discontinuity, are never collapsed into one: a vertical
/// segment fails the test at once.
fn simplify(stops: &[Stop]) -> Vec<Stop> {
    let Some(first) = stops.first().copied() else {
        return Vec::new();
    };
    let mut out = vec![first];
    let mut anchor = 0usize;
    let mut index = 1usize;
    while index < stops.len() {
        // Extend the run while every stop between the anchor and the candidate lies on the
        // line the two of them draw. Checking *all* of them, rather than only the one being
        // dropped, is what stops the error accumulating over a long run.
        let mut end = index;
        // The last stop of the run from the anchor in which every stop is the anchor's own
        // colour (`uniform_with`): a candidate inside it is straight without asking each middle,
        // which on a constant ramp is the whole quadratic walk (ADR 1632).
        let mut uniform = anchor;
        while end.saturating_add(1) < stops.len() {
            let next = end.saturating_add(1);
            let (Some(&start), Some(&finish)) = (stops.get(anchor), stops.get(next)) else {
                break;
            };
            while uniform < next
                && stops
                    .get(uniform.saturating_add(1))
                    .is_some_and(|stop| uniform_with(start, *stop))
            {
                uniform = uniform.saturating_add(1);
            }
            let straight = (uniform >= next && spans(start, finish))
                || stops
                    .get(anchor.saturating_add(1)..next)
                    .unwrap_or_default()
                    .iter()
                    .all(|middle| on_the_line(start, finish, *middle));
            if !straight {
                break;
            }
            end = next;
        }
        if let Some(&keep) = stops.get(end) {
            out.push(keep);
        }
        anchor = end;
        index = end.saturating_add(1);
    }
    out
}

/// Whether `stop` is `anchor`'s colour at a finite position, every channel finite — the case in
/// which [`on_the_line`] answers yes without its arithmetic deciding anything.
///
/// **Exact rather than a tolerance**, and the argument is the arithmetic's own. Between two stops
/// of one finite colour every channel's `b − a` is a zero, so the interpolated value is `a` plus a
/// zero times a fraction the clamp keeps finite, which is `a`; and a middle of that colour is `a`
/// again, so each channel's distance from the line is zero, which [`COLLINEAR`] admits. A
/// non-finite channel or position is the one way that arithmetic produces a NaN, and is left to
/// [`on_the_line`] to refuse. [`spans`] is the one test of the two ends that remains.
#[expect(
    clippy::float_cmp,
    reason = "the equality is the condition: the argument above holds for equal channels and \
              for nothing within a tolerance of them"
)]
fn uniform_with(anchor: Stop, stop: Stop) -> bool {
    let colour = |stop: Stop| [stop.colour.r, stop.colour.g, stop.colour.b, stop.colour.a];
    anchor.at.is_finite()
        && stop.at.is_finite()
        && colour(anchor) == colour(stop)
        && colour(anchor).iter().all(|channel| channel.is_finite())
}

/// Whether [`on_the_line`]'s first test passes for a run from `start` to `finish`: a finite,
/// positive width.
fn spans(start: Stop, finish: Stop) -> bool {
    let span = finish.at - start.at;
    span.is_finite() && span > 0.0
}

/// Whether `middle` is what linear interpolation between `start` and `finish` would give.
fn on_the_line(start: Stop, finish: Stop, middle: Stop) -> bool {
    // A zero-width span is a discontinuity, and a stop inside one has no line to lie on. A
    // NaN position is neither, and `<=` answers false for it, which is the same refusal.
    if !spans(start, finish) {
        return false;
    }
    let span = finish.at - start.at;
    let fraction = ((middle.at - start.at) / span).clamp(0.0, 1.0);
    let between = |a: f32, b: f32| a + (b - a) * fraction;
    (middle.colour.r - between(start.colour.r, finish.colour.r)).abs() <= COLLINEAR
        && (middle.colour.g - between(start.colour.g, finish.colour.g)).abs() <= COLLINEAR
        && (middle.colour.b - between(start.colour.b, finish.colour.b)).abs() <= COLLINEAR
        && (middle.colour.a - between(start.colour.a, finish.colour.a)).abs() <= COLLINEAR
}

/// One entry of a [`Ramp`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stop {
    /// Where along the shading's parameter this colour applies, in `0.0..=1.0`.
    pub at: f32,
    /// The colour there.
    pub colour: Color,
}

impl Ramp {
    /// How many samples a ramp carries.
    ///
    /// Enough that a full-page gradient has more samples than it has pixels of gradient
    /// axis at ordinary magnifications, so the sampling is not what limits fidelity. The
    /// cost is one array of this length per shading, built once.
    pub const RESOLUTION: usize = 256;

    /// The most samples a ramp will carry, whatever a document asks for.
    ///
    /// ISO 32000-2 §10.7.3 lets a document state a smoothness tolerance and says in the same
    /// breath that "each output device may have internal limits". This is that limit, and it
    /// is a bound on *work* rather than a fidelity choice: a tolerance of 1/4096 already
    /// samples sixteen times more finely than the eight bits a channel is drawn with.
    pub const MAX_RESOLUTION: usize = 4096;

    /// How many samples §10.7.3's smoothness tolerance asks for.
    ///
    /// > Smoothness is the allowable colour error between a shading approximated by
    /// > piecewise linear interpolation and the true value of a (possibly nonlinear) shading
    /// > function.
    ///
    /// The tolerance is "expressed as a fraction of the range of the colour component, from
    /// 0.0 to 1.0", so a tolerance of `t` is honoured by sampling the colour function at
    /// least `1/t` times. This device's
    /// own limit is [`Self::RESOLUTION`], and it applies in one direction only:
    ///
    /// - A **coarser** tolerance than that — 0.02 is what the corpus states most often, five
    ///   times coarser — asks for a *maximum* error and is met by a finer answer. Coarsening
    ///   would trade fidelity for work on a page nobody measured, so it is not taken, and
    ///   §10.7.3's own sentence about internal limits is what permits keeping ours.
    /// - A **finer** one is honoured up to [`Self::MAX_RESOLUTION`]. 5 corpus documents state
    ///   0.002, which is finer than 1/256, and before this they got 1/256 and nothing said so.
    ///
    /// What the finer sampling buys is *detail*, not smoothness: ADR 0068 drops every stop
    /// that lies within half an eight-bit level of the line its neighbours draw, so extra
    /// samples of a smooth function are discarded again immediately. It is a feature narrower
    /// than 1/256 of the domain — a type 0 function with thousands of samples, a stitching
    /// function with narrow sub-domains — that a coarser sampling misses altogether.
    ///
    /// A tolerance outside `0.0..=1.0` is not a tolerance: Table 57 makes it a fraction, and
    /// one corpus document writes `/SM 6`. It is ignored, which is the same answer as absent.
    #[must_use]
    pub fn resolution_for(tolerance: Option<f32>) -> usize {
        /// [`Ramp::MAX_RESOLUTION`] as the float the comparison needs, written out because
        /// `usize as f32` is a lossy cast on a 64-bit target and this number is neither.
        const MAX_AS_FLOAT: f32 = 4096.0;

        let Some(tolerance) = tolerance.filter(|t| t.is_finite() && *t > 0.0 && *t <= 1.0) else {
            return Self::RESOLUTION;
        };
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the reciprocal of a positive fraction, clamped to MAX_RESOLUTION before \
                      it is narrowed"
        )]
        let wanted = (1.0 / tolerance).ceil().min(MAX_AS_FLOAT) as usize;
        wanted.max(Self::RESOLUTION)
    }

    /// Builds a ramp by sampling a colour function evenly over `0.0..=1.0`.
    ///
    /// The function is called [`Self::RESOLUTION`] times and never afterwards, which is
    /// what keeps PDF functions out of the display list.
    #[must_use]
    pub fn sample(colour_at: impl FnMut(f32) -> Color) -> Self {
        Self::sample_across(&[], colour_at)
    }

    /// The same, with positions at which the function is known to be discontinuous.
    ///
    /// `breaks` are positions in `0.0..=1.0` — for a PDF shading, a type 3 function's
    /// `/Bounds` mapped onto the shading's own domain. Each gets **two** stops at the same
    /// position, taken from just below and just above it, which is how a gradient expresses a
    /// step; the samples between two breaks are spread evenly over the interval, so a ramp
    /// with no breaks is exactly what [`Self::sample`] used to build.
    ///
    /// Each interval is sampled as finely as a ramp with no breaks is, its samples in proportion
    /// to its width, so that §10.7.3's tolerance is met in a wide interval beside narrow ones as
    /// it is in a ramp of one interval. The total stays near [`Self::RESOLUTION`], with at most
    /// three more for each interval — the floor of its two ends and its middle — because the
    /// stops are what a rasteriser walks per pixel batch.
    #[must_use]
    pub fn sample_across(breaks: &[f32], colour_at: impl FnMut(f32) -> Color) -> Self {
        Self::sample_across_at(Self::RESOLUTION, breaks, colour_at)
    }

    /// The same, at a resolution §10.7.3's smoothness tolerance chose.
    ///
    /// `resolution` comes from [`Self::resolution_for`]; every other caller wants
    /// [`Self::sample_across`], which is this at the device's own.
    #[must_use]
    pub fn sample_across_at(
        resolution: usize,
        breaks: &[f32],
        mut colour_at: impl FnMut(f32) -> Color,
    ) -> Self {
        /// How far either side of a break the two stops are sampled.
        ///
        /// Small enough that a continuous function's two values are the same colour to eight
        /// bits, and large enough to be a distinct `f32` anywhere in the unit interval.
        const NUDGE: f32 = 1e-5;

        let mut edges: Vec<f32> = breaks
            .iter()
            .copied()
            .filter(|at| at.is_finite() && *at > 0.0 && *at < 1.0)
            .collect();
        edges.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        edges.dedup();

        let intervals = edges.len().saturating_add(1);
        let mut stops: Vec<Stop> =
            Vec::with_capacity(resolution.saturating_add(intervals.saturating_mul(3)));
        let mut low = 0.0f32;
        for index in 0..intervals {
            let high = edges.get(index).copied().unwrap_or(1.0);
            let span = high - low;
            let per_interval = samples_across(span, resolution);
            for step in 0..per_interval {
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "step and per_interval are bounded by MAX_RESOLUTION"
                )]
                let fraction = step as f32 / (per_interval.saturating_sub(1).max(1)) as f32;
                let at = low + span * fraction;
                // The last sample of an interval belongs to the function *below* the break,
                // and the first of the next to the function above it: two stops at one
                // position, which is the step.
                let sampled = if step.saturating_add(1) == per_interval && high < 1.0 {
                    (high - NUDGE).max(low)
                } else if step == 0 && low > 0.0 {
                    (low + NUDGE).min(high)
                } else {
                    at
                };
                stops.push(Stop {
                    at: at.clamp(0.0, 1.0),
                    colour: colour_at(sampled),
                });
            }
            low = high;
        }

        Self {
            stops: simplify(&stops).into(),
        }
    }

    /// Returns the colour at a position in `0.0..=1.0`, interpolating between stops.
    #[must_use]
    pub fn colour_at(&self, t: f32) -> Color {
        let t = t.clamp(0.0, 1.0);
        let Some(first) = self.stops.first() else {
            return Color::BLACK;
        };
        if t <= first.at {
            return first.colour;
        }
        let mut previous = *first;
        for stop in self.stops.iter().skip(1) {
            if t <= stop.at {
                let span = stop.at - previous.at;
                let fraction = if span > 0.0 {
                    (t - previous.at) / span
                } else {
                    1.0
                };
                let (a, b) = (previous.colour, stop.colour);
                return Color {
                    r: a.r + (b.r - a.r) * fraction,
                    g: a.g + (b.g - a.g) * fraction,
                    b: a.b + (b.b - a.b) * fraction,
                    a: a.a + (b.a - a.a) * fraction,
                };
            }
            previous = *stop;
        }
        previous.colour
    }
}

/// A mesh shading rasterised into device pixels, ISO 32000-2 §8.7.4.5.5.
///
/// # Why a raster rather than a pile of flat triangles
///
/// §8.7.4.5.5 states it in one sentence, of which the load-bearing half is:
///
/// > The colour at each vertex of the triangles is specified, and a technique known as
/// > Gouraud interpolation is used to colour the interiors.
///
/// Neither `tiny-skia` nor Vello has a Gouraud primitive, so both backends used to subdivide
/// a triangle until its corner colours agreed to within 1/512 and then fill the piece flat.
/// That produced three defects at once, and `issue2948.pdf` showed all three: a visible
/// lattice where the flat pieces meet, a *bias* — a piece takes the mean of its corners,
/// which on a ramp is not the colour at any of its pixels — and, because two abutting
/// antialiased edges do not sum to full coverage, seams that had to be closed by growing
/// every piece by 0.8 pixels, which is itself a departure nobody could derive.
///
/// Rasterising the mesh once, at device resolution, removes all three. A pixel's colour is
/// the clause's own interpolation at that pixel's centre; adjacent triangles tile exactly
/// under point sampling, so there are no seams to repair; and the arithmetic is the same on
/// both backends because it is this function.
///
/// # What is given up, and to what
///
/// The mesh's own outer boundary is point-sampled and therefore *not* antialiased. In every
/// case that matters it does not show: a mesh is painted through the path being filled, and
/// that path's edge is antialiased by the backend as it always was — so the hard edge appears
/// only where a mesh ends *inside* its own shape, which is a mesh that does not cover the
/// region its document asked it to fill. That is a real, small departure and it buys the
/// removal of a larger one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeshRaster {
    /// Device x of the raster's first column.
    pub left: i32,
    /// Device y of the raster's first row.
    pub top: i32,
    /// Straight-alpha RGBA8 samples, one per device pixel.
    pub image: crate::Image,
}

/// Most pixel centres one mesh shading's rasterisation may test, with one more for each visit
/// of a triangle, before [`MeshRaster`] or [`ShadingRaster`] refuses it as
/// [`BackendError::MeshTooCostly`].
///
/// ISO 32000-2 §8.7.4.5.5 to §8.7.4.5.8 bound neither how many triangles a mesh holds nor how
/// much of the page each covers, and §C.1 says what a processor does past a limit of its own:
/// "an error occurs". `pdf_colour::mesh::MAX_TRIANGLES` and [`MAX_PATCH_TRIANGLES`] bound the
/// count, and this bounds the product, which is the cost: a triangle's paint tests every
/// centre of its box, so 2^18 triangles each spanning a 1000 by 1000 target ask for 2.6 × 10^11
/// tests from a stream of a few kilobytes. The figure is this project's, a choice where the
/// standard states none, and it is a time: a thousand such triangles over that target, 10^9
/// tests, drew in under four seconds on this machine's 32 threads (the test below, built for
/// release), so 2^32 is some fifteen seconds of one command — 4 096 repaints of a megapixel
/// target, where a patch mesh tessellated to the pixel costs two to four. ADR 8512 has the
/// reading and the measurement.
pub const MAX_MESH_POINT_TESTS: u64 = 1 << 32;

/// What painting `device` into `placed` in `bands` bands costs: the centres of each triangle's
/// box that fall in `placed` — exactly the loop [`Triangle::paint`] runs — and one visit of each
/// triangle in each band, which a band pays whether or not the triangle reaches it.
///
/// An upper bound, like [`crate::group_cost`]'s demand: a triangle of no area is counted and
/// painted not at all.
fn mesh_demand(device: &[Triangle], placed: Placed, bands: u32) -> u64 {
    let visits = u64::try_from(device.len())
        .unwrap_or(u64::MAX)
        .saturating_mul(u64::from(bands.max(1)));
    device.iter().fold(visits, |sum, triangle| {
        let (rows, columns) = (triangle.rows(placed), triangle.columns(placed));
        let width = u64::from(columns.end.saturating_sub(columns.start));
        let height = u64::from(rows.end.saturating_sub(rows.start));
        sum.saturating_add(width.saturating_mul(height))
    })
}

/// Refuses a mesh whose [`mesh_demand`] passes [`MAX_MESH_POINT_TESTS`].
fn admit_mesh(demanded: u64) -> Result<(), BackendError> {
    if demanded > MAX_MESH_POINT_TESTS {
        return Err(BackendError::MeshTooCostly {
            demanded,
            limit: MAX_MESH_POINT_TESTS,
        });
    }
    Ok(())
}

/// Device pixels of a mesh raster above which [`MeshRaster::build`] divides its rows across
/// rayon's pool rather than walking them.
///
/// **Four thousand and ninety-six — a 64 by 64 raster — and it is deliberately far below
/// [`crate::paint`]'s `PARALLEL_FLOOR`, which is the figure a first version of this took.** A
/// reduced image is one raster the size of a photograph; a mesh shading is *many* rasters the
/// size of the shape it fills, and `personwithdog.pdf` states fifteen of them between 1 430 and
/// 141 728 pixels. At 65 536 not one of them divided and the frame was the serial frame to
/// within its noise; dividing every one of them took the page's scene walk from 6.50 ms to
/// 3.35 (`examples/frame_budget`, the zoom step's `scene`, minimum of three devices, four
/// alternating pairs, every divided sample below every serial one). So the floor belongs where
/// a raster is plainly worth a fork and join rather than where a photograph is, and the page of
/// very small meshes keeps the serial walk. ADR 1259 has the table.
const MESH_PARALLEL_FLOOR: u64 = 4_096;

/// How a raster's rows are divided between the workers that will paint them.
#[derive(Clone, Copy)]
struct Bands {
    /// Rows in every band but the last, which holds whatever is left.
    rows: u32,
    /// How many bands that makes.
    count: usize,
}

/// One band per worker, which is the coarsest division that still uses the whole pool.
///
/// Coarse on purpose: a band pays for the triangles that *reach* it, so twice the bands is
/// twice the bucketing and no more parallelism than the pool can take up.
fn rows_per_band(rows: u32) -> Bands {
    let workers = u32::try_from(rayon::current_num_threads())
        .unwrap_or(1)
        .max(1);
    let per = rows.div_ceil(workers).max(1);
    Bands {
        rows: per,
        count: usize::try_from(rows.div_ceil(per)).unwrap_or(1),
    }
}

/// Where a [`MeshRaster`] sits on the target and how wide it is, in device pixels.
///
/// One value rather than four arguments, because every one of them is read by both halves of
/// the rasterisation — which rows a triangle marks, and where a pixel of it goes.
#[derive(Clone, Copy)]
struct Placed {
    /// Device x of the raster's first column.
    left: u32,
    /// Device y of the raster's first row.
    top: u32,
    /// Columns in the raster.
    span: u32,
    /// Rows in the raster.
    rows: u32,
}

impl Placed {
    /// A raster at `(left, top)`, `span` columns by `rows` rows.
    fn new(left: u32, top: u32, span: u32, rows: u32) -> Self {
        Self {
            left,
            top,
            span,
            rows,
        }
    }
}

/// One contiguous run of a [`MeshRaster`]'s rows, and the bytes of exactly those rows.
///
/// A band is what makes the rasterisation divisible (ADR 1259): every pixel's colour is the
/// last triangle covering *its own centre*, so which thread computes which row cannot change a
/// byte — and within a band the triangles are still painted in the file's order, which is what
/// §8.7.4.5.5's overlap rule needs. That is the property ADR 0138's strip experiment did not
/// have: a coverage-antialiasing rasteriser reads geometry that crosses the cut, and this one
/// samples points.
struct Band<'a> {
    /// The raster row this band's first row is.
    first: u32,
    /// One past the raster row this band's last row is.
    last: u32,
    /// The bytes of rows [`Self::first`] to [`Self::last`], and no others.
    data: &'a mut [u8],
}

impl<'a> Band<'a> {
    /// The whole raster as one band, which is what a caller that is not dividing it paints.
    fn whole(data: &'a mut [u8], rows: u32) -> Self {
        Self {
            first: 0,
            last: rows,
            data,
        }
    }
}

/// Paints `device`'s triangles into a raster of `placed`, dividing the rows across rayon's pool
/// when `divided`.
///
/// **The two arms produce the same bytes, and that is a property rather than a hope.** Every
/// pixel's colour is decided by the triangles covering *its own centre*, in the order they are
/// painted, and a band holds whole rows and the triangles that reach them in that same order —
/// so which thread paints which row cannot change a byte. It is the property ADR 0138's strip
/// experiment did not have, where a coverage-antialiasing rasteriser read geometry that crossed
/// the cut and moved 3 982 bytes by as much as 64 of 255. `divided` is a parameter rather than a
/// branch inside so that `both_arms_of_the_division_paint_the_same_bytes` can hold the two
/// against each other; [`MeshRaster::build`] decides it from [`MESH_PARALLEL_FLOOR`]. ADR 1259.
fn rasterise(device: &[Triangle], ramp: Option<&Ramp>, placed: Placed, divided: bool) -> Vec<u8> {
    let Placed { span, rows, .. } = placed;
    let row_bytes = (span as usize).saturating_mul(4);
    let mut data = vec![0u8; row_bytes.saturating_mul(rows as usize)];
    if divided {
        // Asked inside the branch: `rayon::current_num_threads` brings the global pool up, and a
        // raster under the floor has no use for one.
        let bands = rows_per_band(rows);
        // Which band each triangle reaches, decided once here. The alternative — every band
        // asking every triangle — is work that grows with the pool, and a patch mesh
        // tessellates into hundreds of triangles per shading.
        let mut buckets: Vec<Vec<&Triangle>> = vec![Vec::new(); bands.count];
        for triangle in device {
            let marks = triangle.rows(placed);
            // `Bands::rows` is at least one, so neither division can fail; a zero would put
            // every triangle in the first band, which is the serial walk rather than a wrong
            // picture.
            let band_of = |row: u32| usize::try_from(row.checked_div(bands.rows).unwrap_or(0));
            let first = band_of(marks.start).unwrap_or(usize::MAX);
            let last = band_of(marks.end.saturating_sub(1))
                .unwrap_or(usize::MAX)
                .min(bands.count.saturating_sub(1));
            // An empty range — a triangle above or below the raster — leaves `first` past
            // `last`, and `get_mut` answers such a range with `None` rather than a panic.
            for bucket in buckets.get_mut(first..=last).unwrap_or_default() {
                bucket.push(triangle);
            }
        }
        data.par_chunks_mut(row_bytes.saturating_mul(bands.rows as usize))
            .enumerate()
            .for_each(|(index, chunk)| {
                let first = u32::try_from(index)
                    .unwrap_or(u32::MAX)
                    .saturating_mul(bands.rows);
                let mut band = Band {
                    first,
                    last: first.saturating_add(bands.rows).min(rows),
                    data: chunk,
                };
                // Painted in the file's own order, which is what §8.7.4.5.5's overlap
                // rule needs; a band holds its triangles in the order they were bucketed.
                for triangle in buckets.get(index).into_iter().flatten() {
                    triangle.paint(&mut band, ramp, placed);
                }
            });
    } else {
        let mut band = Band::whole(&mut data, rows);
        for triangle in device {
            triangle.paint(&mut band, ramp, placed);
        }
    }

    data
}

impl MeshRaster {
    /// Rasterises a mesh into the part of a `width` by `height` target it covers.
    ///
    /// [`Self::build_within`] over the whole target, whose first pixel is the grid's origin.
    ///
    /// # Errors
    ///
    /// As [`Self::build_within`].
    pub fn build(
        triangles: &[Triangle],
        patches: Option<&PatchMesh>,
        ramp: Option<&Ramp>,
        to_device: Transform,
        width: u32,
        height: u32,
    ) -> Result<Option<Self>, BackendError> {
        Self::build_within(triangles, patches, ramp, to_device, (0, 0, width, height))
    }

    /// Rasterises a mesh into the part of `within` it covers, `within` a rectangle of the grid
    /// `to_device` maps onto, as `(left, top, right, bottom)` in its pixels.
    ///
    /// `triangles` and `patches` are [`ShadingKind::Mesh`]'s, and exactly one of them is
    /// non-empty: a patch mesh is tessellated here, at the fineness `to_device` says its
    /// patches need, and a triangle mesh is drawn as the file states it.
    ///
    /// `to_device` carries the mesh's own coordinates onto the grid. `ramp` is
    /// [`ShadingKind::Mesh`]'s, and is what turns a [`Corners::Parameters`] corner into a
    /// colour *after* the interpolation §8.7.4.5.5 requires be done on the parameter.
    ///
    /// **Why a region of the grid rather than a target at its origin**: a pixel's colour is the
    /// triangle containing its centre, decided in the grid's own coordinates, so a raster of the
    /// page's grid confined to a window of it holds the page's pixels there — the triangles mapped
    /// at the page's magnitude and every centre the page's — where a target at the origin would
    /// map them at the window's and hold every pixel above and left of it as well (ADR 2167). The
    /// raster's [`Self::left`] and [`Self::top`] are on the grid; the caller moves them onto its
    /// surface.
    ///
    /// Returns `None` when the mesh covers no pixel of it, which a clipped-away or degenerate
    /// mesh does — and when a triangle carries parameters with no ramp to resolve them, which
    /// [`ShadingKind::Mesh`]'s own invariant rules out and which would otherwise be painted as
    /// though a parameter were a colour.
    ///
    /// # Errors
    ///
    /// [`BackendError::MeshTooCostly`] where painting the triangles would test more than
    /// [`MAX_MESH_POINT_TESTS`] pixel centres, decided from the triangles' boxes before any is
    /// painted.
    pub fn build_within(
        triangles: &[Triangle],
        patches: Option<&PatchMesh>,
        ramp: Option<&Ramp>,
        to_device: Transform,
        within: (u32, u32, u32, u32),
    ) -> Result<Option<Self>, BackendError> {
        let Some((device, placed)) = Self::place(triangles, patches, ramp, to_device, within)
        else {
            return Ok(None);
        };
        admit_mesh(mesh_demand(&device, placed, 1))?;
        // The paint is what a mesh page's frame is made of — 6.50 ms of `personwithdog.pdf`'s
        // 15.19 ms zoom step, which is 78% of a 120 Hz refresh for its shadings alone — so it
        // is divided across rayon's pool once the raster is worth the fork ([`rasterise`] for
        // why the two arms are the same bytes, [`MESH_PARALLEL_FLOOR`] for where the line is).
        let divided =
            u64::from(placed.span).saturating_mul(u64::from(placed.rows)) >= MESH_PARALLEL_FLOOR;
        let data = rasterise(&device, ramp, placed, divided);
        Ok(Self::of(placed, data))
    }

    /// The device triangles of [`Self::build_within`]'s mesh and the raster they reach, or
    /// `None` for the cases it answers with nothing.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "every cast below is of a device coordinate to its pixel index, floored or \
                  ceiled first and clamped to the region, which `MAX_EXTENT` keeps under 2^24"
    )]
    fn place(
        triangles: &[Triangle],
        patches: Option<&PatchMesh>,
        ramp: Option<&Ramp>,
        to_device: Transform,
        within: (u32, u32, u32, u32),
    ) -> Option<(Vec<Triangle>, Placed)> {
        let (region_left, region_top, region_right, region_bottom) = within;
        if region_right <= region_left || region_bottom <= region_top {
            return None;
        }
        // §8.7.4.5.7's patches are evaluated here rather than by the interpreter, because how
        // finely is a question in device pixels and `to_device` is where they are known:
        // [`SurfacePatch`] has the reading.
        let tessellated = patches.map(|mesh| mesh.tessellate(to_device));
        let triangles: &[Triangle] = match tessellated.as_deref() {
            Some(triangles) => triangles,
            None => triangles,
        };
        if triangles.is_empty() {
            return None;
        }
        if ramp.is_none()
            && triangles
                .iter()
                .any(|triangle| matches!(triangle.corners, Corners::Parameters(_)))
        {
            return None;
        }
        let device: Vec<Triangle> = triangles
            .iter()
            .map(|triangle| Triangle {
                points: triangle.points.map(|point| to_device.apply(point)),
                corners: triangle.corners,
            })
            .collect();

        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for triangle in &device {
            for point in triangle.points {
                if !point.x.is_finite() || !point.y.is_finite() {
                    return None;
                }
                x0 = x0.min(point.x);
                y0 = y0.min(point.y);
                x1 = x1.max(point.x);
                y1 = y1.max(point.y);
            }
        }
        // Half a pixel of margin on each side, because a pixel is sampled at its centre and a
        // triangle ending at x = 10.0 still covers the sample at 9.5.
        let left = ((x0 - 0.5).floor().max(0.0) as u32).max(region_left);
        let top = ((y0 - 0.5).floor().max(0.0) as u32).max(region_top);
        let right = ((x1 + 0.5).ceil().max(0.0) as u32).min(region_right);
        let bottom = ((y1 + 0.5).ceil().max(0.0) as u32).min(region_bottom);
        let (span, rows) = (right.checked_sub(left)?, bottom.checked_sub(top)?);
        if span == 0 || rows == 0 {
            return None;
        }

        Some((device, Placed::new(left, top, span, rows)))
    }

    /// The raster `data` holds, placed at `placed`.
    fn of(placed: Placed, data: Vec<u8>) -> Option<Self> {
        let Placed {
            left,
            top,
            span,
            rows,
        } = placed;
        Some(Self {
            left: i32::try_from(left).ok()?,
            top: i32::try_from(top).ok()?,
            image: crate::Image {
                width: span,
                height: rows,
                data: data.into(),
                // Nearest sampling: the raster is already at device resolution and is drawn
                // at 1:1, so no filter can be reached — and asking for one would let a
                // backend blur the mesh against the transparent pixels outside it.
                interpolate: false,
                // A shading's own raster is not a document's image: its alpha is where
                // the shading paints, which is §11.6.4.2's shape (ADR 1017's reading,
                // `SampleAlpha`'s own doc comment).
                sample_alpha: crate::SampleAlpha::Shape,
                layout: crate::SampleLayout::Rgba,
            },
        })
    }
}

/// The blend circle that paints a point, ISO 32000-2 §8.7.4.5.4.
///
/// # What the clause states, and what a gradient library states instead
///
/// §8.7.4.5.4 builds a *family* of circles indexed by a parameter `s`, with centre
/// `c(s) = c0 + s(c1 - c0)` and radius `r(s) = r0 + s(r1 - r0)`, and says how they compose:
///
/// > Conceptually, all of the blend circles shall be painted in order of increasing values of
/// > s , from smallest to largest. … The painting is opaque, with the colour of each circle
/// > completely overlaying those preceding it. Therefore, if a point lies on more than one
/// > blend circle, its final colour shall be that of the last of the enclosing circles to be
/// > painted, corresponding to the greatest value of s .
///
/// A point lies on `c(s)` exactly when `|p − c(s)| = r(s)`, which squares to a quadratic in
/// `s` with at most two roots. The clause therefore asks for **the greatest root that is
/// actually painted** — and *painted* is the second half of it, because `/Extend` decides
/// whether the family exists outside `[0, 1]` at all:
///
/// > If the first of the two elements is true , the shading shall be extended beyond the
/// > defined starting circle to values of s less than 0.0; if the second element is true , the
/// > shading shall be extended beyond the defined ending circle to s values greater than 1.0
/// > unless radii r 0 and r 1 in the Coords array are both zero.
///
/// So a root outside `[0, 1]` that `/Extend` does not admit is not "clamped" and is not
/// "transparent": it is **not a circle**, and the other root — if it is admissible — is the
/// one that paints the point. That fallback is what no two-point conical gradient expresses,
/// because a conical gradient solves for one root and clamps it with a spread mode. It is
/// why `radial_gradients.pdf` pages 4 and 5 draw a crescent under `tiny_skia::RadialGradient`
/// where four other renderers draw a filled disc with a cone on it.
///
/// NOTE 1's two limits need no separate handling. "\[T]he family of blend circles continues as
/// far as that value of s for which the radius of the blend circle r(s) = 0" is
/// `r(s) >= 0` below, and "as far as that s value for which r(s) is large enough to encompass
/// the shading's entire bounding box" is a statement about *where painting stops being
/// visible*, not about which circle passes through a given point — solving for the root
/// answers that directly and needs no bounding box.
///
/// # Returns
///
/// The greatest admissible `s`, or `None` where no blend circle passes through the point —
/// which is a point the shading leaves unpainted, not a point painted with an end colour.
/// The caller clamps to `[0, 1]` before reading the ramp, because the clause paints an
/// extended circle "in the same colour defined […] for the starting circle" and likewise for
/// the ending one.
#[must_use]
pub fn blend_parameter(
    point: Point,
    start: Point,
    start_radius: f32,
    end: Point,
    end_radius: f32,
    extend: (bool, bool),
) -> Option<f32> {
    let (dx, dy, dr) = (end.x - start.x, end.y - start.y, end_radius - start_radius);
    let (px, py) = (point.x - start.x, point.y - start.y);

    // |p − c(s)|² = r(s)² expanded and collected in s.
    let a = dr.mul_add(-dr, dx.mul_add(dx, dy * dy));
    let b = -2.0 * start_radius.mul_add(dr, px.mul_add(dx, py * dy));
    let c = start_radius.mul_add(-start_radius, px.mul_add(px, py * py));

    // Both radii zero: r(s) is zero everywhere, so no circle has an interior and the
    // clause's own proviso withdraws the upper extension. Nothing is painted.
    if start_radius == 0.0 && end_radius == 0.0 {
        return None;
    }

    let admits = |s: f32| -> Option<f32> {
        if !s.is_finite() || start_radius.mul_add(1.0, s * dr) < 0.0 {
            return None;
        }
        if (s < 0.0 && !extend.0) || (s > 1.0 && !extend.1) {
            return None;
        }
        Some(s)
    };

    // The centres are |dr| apart, so the quadratic degenerates to a line: the two circles are
    // internally tangent, and one root has gone to infinity. Circles a file writes as touching are
    // rounded to `f32` before they are here, which leaves the coefficient a remainder of either
    // sign, so one no larger than that rounding is none (ADR 9947).
    let rounding = 2.0
        * f32::EPSILON
        * (dx.abs() * (start.x.abs() + end.x.abs())
            + dy.abs() * (start.y.abs() + end.y.abs())
            + dr.abs() * (start_radius.abs() + end_radius.abs()));
    if a.abs() <= rounding {
        if b == 0.0 {
            return None;
        }
        return admits(-c / b);
    }

    let discriminant = b.mul_add(b, -4.0 * a * c);
    if discriminant < 0.0 {
        return None;
    }
    // The stable form of the quadratic formula: adding the root of the discriminant to the
    // coefficient of like sign avoids the cancellation that costs the smaller root its
    // significant figures, and the smaller root is the one this function falls back to.
    let sign: f32 = if b < 0.0 { -1.0 } else { 1.0 };
    let q = -0.5 * sign.mul_add(discriminant.sqrt(), b);
    let first = q / a;
    let second = if q == 0.0 { first } else { c / q };
    let (lower, upper) = if first <= second {
        (first, second)
    } else {
        (second, first)
    };

    admits(upper).or_else(|| admits(lower))
}

/// A radial shading rasterised into device pixels, ISO 32000-2 §8.7.4.5.4.
///
/// The same construction as [`MeshRaster`] and for the same reason: the clause states an
/// algorithm no rasteriser's native primitive implements, so it is evaluated once here, at
/// device resolution, and both backends draw the result as an image confined to the shape
/// being painted. The *colour* is this crate's and identical everywhere; the *edge* is the
/// shape's, antialiased by the backend as every other fill's is.
///
/// [`blend_parameter`] is why it cannot be a gradient. What is given up is the same thing
/// [`MeshRaster`] gives up — the shading's own boundary is point-sampled rather than
/// antialiased — and §10.7.4 asks for a hard edge there in any case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RadialRaster {
    /// Device x of the raster's first column.
    pub left: i32,
    /// Device y of the raster's first row.
    pub top: i32,
    /// Straight-alpha RGBA8 samples, one per device pixel.
    pub image: crate::Image,
}

/// A radial shading's geometry and colours, as [`ShadingKind::Radial`] carries them.
///
/// A parameter list rather than six arguments, because [`RadialRaster::build`] would
/// otherwise take nine and the six travel together everywhere they appear.
#[derive(Debug, Clone, Copy)]
pub struct Radial<'a> {
    /// Centre of the circle carrying the ramp's first colour.
    pub start: Point,
    /// Its radius.
    pub start_radius: f32,
    /// Centre of the circle carrying the ramp's last colour.
    pub end: Point,
    /// Its radius.
    pub end_radius: f32,
    /// The colours passed through.
    pub ramp: &'a Ramp,
    /// Whether the shading continues beyond each circle.
    pub extend: (bool, bool),
}

impl RadialRaster {
    /// Rasterises a radial shading over the device pixels of `within`.
    ///
    /// `to_device` carries the shading's own coordinates onto the target. `within` is the
    /// region worth evaluating, in device pixels as `(left, top, right, bottom)` — the
    /// caller's shape bounds intersected with the target, because an extended shading covers
    /// everything and a raster the size of the page per shading is not a cost worth paying
    /// on a sheet of twenty-four of them.
    ///
    /// Returns `None` when the region is empty or the transform cannot be inverted.
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss,
        reason = "every cast is between a device pixel index and its f32, and `MAX_EXTENT` keeps \
                  the target's extent to 2^24, under which an f32 holds every index exactly — \
                  the pixel's centre, that index plus a half, is exact only below 2^23 — \
                  except the channel quantisation, whose argument is clamped to [0, 1] \
                  one expression earlier and so cannot be negative"
    )]
    pub fn build(
        radial: Radial<'_>,
        to_device: Transform,
        within: (u32, u32, u32, u32),
    ) -> Option<Self> {
        let (left, top, right, bottom) = within;
        let (span, rows) = (right.checked_sub(left)?, bottom.checked_sub(top)?);
        if span == 0 || rows == 0 {
            return None;
        }
        let to_shading = to_device.invert()?;

        let mut data = vec![
            0u8;
            (span as usize)
                .saturating_mul(rows as usize)
                .saturating_mul(4)
        ];
        let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        for (row, line) in data
            .chunks_exact_mut((span as usize).saturating_mul(4))
            .enumerate()
        {
            let y = top.saturating_add(u32::try_from(row).unwrap_or(u32::MAX)) as f32 + 0.5;
            for (column, pixel) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                // A pixel's colour is the shading's value at the pixel's centre, which is
                // the sampling `MeshRaster` uses and the one §10.7.4 describes for images.
                let device = Point {
                    x: left.saturating_add(u32::try_from(column).unwrap_or(u32::MAX)) as f32 + 0.5,
                    y,
                };
                let Some(s) = blend_parameter(
                    to_shading.apply(device),
                    radial.start,
                    radial.start_radius,
                    radial.end,
                    radial.end_radius,
                    radial.extend,
                ) else {
                    continue;
                };
                let colour = radial.ramp.colour_at(s.clamp(0.0, 1.0));
                pixel[0] = channel(colour.r);
                pixel[1] = channel(colour.g);
                pixel[2] = channel(colour.b);
                pixel[3] = channel(colour.a);
            }
        }

        Some(Self {
            left: i32::try_from(left).ok()?,
            top: i32::try_from(top).ok()?,
            image: crate::Image {
                width: span,
                height: rows,
                data: data.into(),
                // Nearest sampling, for `MeshRaster`'s reason: the raster is already at
                // device resolution and drawn at 1:1, so no filter can be reached.
                interpolate: false,
                // A shading's own raster is not a document's image: its alpha is where
                // the shading paints, which is §11.6.4.2's shape (ADR 1017's reading,
                // `SampleAlpha`'s own doc comment).
                sample_alpha: crate::SampleAlpha::Shape,
                layout: crate::SampleLayout::Rgba,
            },
        })
    }
}

/// A shading of any kind rasterised into device pixels, with ISO 32000-2 §8.7.4.3 Table 77's
/// `/Background` wherever its own geometry paints nothing.
///
/// # Why the wash is a raster rather than each backend's own gradient
///
/// §11.6.7 states the construction: the pattern's implicit transparency group "shall be filled
/// with the specified background colour before the sh operator is invoked", and the group's
/// colour, shape and opacity are then the object's source colour and shape. So the two are one
/// painting operation — one coverage at the path's edge, one §11.6.4.4 constant alpha, one
/// blend — and what the backends need is a single answer per device pixel: the shading's colour
/// inside its bounds and the background outside them.
///
/// All three backends already draw exactly that shape for a mesh and for §8.7.4.5.4's cone: a
/// straight-alpha raster at device resolution, placed at whole pixels and confined to the path
/// being filled ([`MeshRaster`], [`RadialRaster`], and `raster_scene::Paint::Mesh`). Sending a
/// background-carrying shading of *any* kind down that same lane costs no new lane in any
/// backend, needs nothing of a gradient library that no gradient library has, and puts the
/// colour in one place — which is what trap 2 asks for and what the alternative, a stop or a
/// spread mode per rasteriser, would have spread across three.
///
/// The pricing this replaced went the other way round — a background-carrying stop for the two
/// gradient kinds, a clear colour for the two raster kinds, and an upstream ask for raster's
/// gradient lane. Three of those four rows were wrong, and ADR 0529 has the derivation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShadingRaster {
    /// Device x of the raster's first column.
    pub left: i32,
    /// Device y of the raster's first row.
    pub top: i32,
    /// Straight-alpha RGBA8 samples, one per device pixel.
    pub image: crate::Image,
}

impl ShadingRaster {
    /// Rasterises `shading` over the device pixels of `within`, washed with its `/Background`
    /// and filtered where it states `/AntiAlias true` ([`Shading::anti_alias`]).
    ///
    /// `page_to_device` maps page space onto the target and `target` is that target's extent;
    /// `within` is the region worth evaluating, in device pixels as
    /// `(left, top, right, bottom)` — the caller's shape bounds intersected with the target,
    /// because Table 77's wash covers "the area to be painted" and that area is the path.
    ///
    /// Returns `None` where the shading states neither a background nor a filter — the
    /// backends draw such a shading their own way — where the region is empty, or where the
    /// placement cannot be inverted.
    ///
    /// # Errors
    ///
    /// [`BackendError::MeshTooCostly`] for a mesh shading whose triangles would test more than
    /// [`MAX_MESH_POINT_TESTS`] centres of the region, counted on the finer lattice where it is
    /// filtered and before any is painted.
    pub fn build(
        shading: &Shading,
        page_to_device: Transform,
        within: (u32, u32, u32, u32),
        target: (u32, u32),
    ) -> Result<Option<Self>, BackendError> {
        let (left, top, right, bottom) = within;
        let (Some(span), Some(rows)) = (right.checked_sub(left), bottom.checked_sub(top)) else {
            return Ok(None);
        };
        if span == 0 || rows == 0 {
            return Ok(None);
        }
        // §11.6.7's first act: the group is filled with the background, and the shading is
        // painted into it afterwards. A filtered shading that states none starts transparent,
        // which is what its own geometry leaves wherever it paints nothing.
        let wash = match (shading.background, shading.anti_alias) {
            (Some(background), _) => background,
            (None, true) => Color::TRANSPARENT,
            (None, false) => return Ok(None),
        };
        let to_device = shading.transform.then(page_to_device);
        let region = Placed::new(left, top, span, rows);
        // A type 1 shading's producer filtered its own lattice (`FILTER_SAMPLES`), so reading
        // that lattice at sub-pixel centres as well would filter it twice.
        let data = if shading.anti_alias
            && !matches!(shading.kind.as_ref(), ShadingKind::Sampled { .. })
        {
            let scale = f32::from(FILTER_SAMPLES);
            let Some(painter) = Painter::new(
                shading,
                to_device.then(Transform::scale(scale, scale)),
                (page_to_device, target),
            ) else {
                return Ok(None);
            };
            // `filtered` paints the finer lattice one band of `FILTER_ROWS` device rows at a
            // time, each band visiting every triangle.
            let n = u32::from(FILTER_SAMPLES);
            let fine = Placed::new(
                left.saturating_mul(n),
                top.saturating_mul(n),
                span.saturating_mul(n),
                rows.saturating_mul(n),
            );
            admit_mesh(painter.demand(fine, rows.div_ceil(FILTER_ROWS)))?;
            filtered(&painter, wash, region)
        } else {
            let Some(painter) = Painter::new(shading, to_device, (page_to_device, target)) else {
                return Ok(None);
            };
            admit_mesh(painter.demand(region, 1))?;
            let mut data = washed(wash, span, rows);
            painter.paint(&mut data, region);
            data
        };

        let (Ok(left), Ok(top)) = (i32::try_from(left), i32::try_from(top)) else {
            return Ok(None);
        };
        Ok(Some(Self {
            left,
            top,
            image: crate::Image {
                width: span,
                height: rows,
                data: data.into(),
                // Nearest sampling, for [`MeshRaster`]'s reason: the raster is already at
                // device resolution and drawn at 1:1, so no filter can be reached.
                interpolate: false,
                // A shading's own raster is not a document's image: its alpha is where
                // the shading paints, which is §11.6.4.2's shape (ADR 1017's reading,
                // `SampleAlpha`'s own doc comment).
                sample_alpha: crate::SampleAlpha::Shape,
                layout: crate::SampleLayout::Rgba,
            },
        }))
    }
}

/// Writes one straight-alpha RGBA8 pixel.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "each channel is clamped to [0, 1] before it is scaled, so the product is in \
              [0, 255] and cannot be negative"
)]
fn write_colour(pixel: &mut [u8], colour: Color) {
    for (slot, value) in pixel
        .iter_mut()
        .zip([colour.r, colour.g, colour.b, colour.a])
    {
        *slot = (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
}

/// A buffer of `span` × `rows` straight-alpha pixels, each `wash`.
fn washed(wash: Color, span: u32, rows: u32) -> Vec<u8> {
    let mut data = vec![
        0u8;
        (span as usize)
            .saturating_mul(rows as usize)
            .saturating_mul(4)
    ];
    for pixel in data.as_chunks_mut::<4>().0 {
        write_colour(pixel, wash);
    }
    data
}

/// A shading's colour at each pixel of a region, prepared once so that [`ShadingRaster`] can ask
/// it for the region whole or for one band of a finer lattice after another.
enum Painter<'a> {
    /// Types 1, 2 and 3: a colour, or none, at each point of the shading's own space.
    Pointwise {
        /// Carries a device point into the shading's own coordinates.
        to_shading: Transform,
        /// The shading's answer there; `None` leaves the wash.
        colour_at: Box<dyn Fn(Point) -> Option<Color> + Send + Sync + 'a>,
    },
    /// Types 4 to 7, whose triangles are already in device coordinates.
    Mesh {
        /// The triangles, in the file's order (§8.7.4.5.5's overlap rule).
        triangles: Vec<Triangle>,
        /// The function a parametric corner is read through.
        ramp: Option<&'a Ramp>,
    },
}

impl<'a> Painter<'a> {
    /// Prepares `shading` under `to_device`; `page` is the page-to-device map and the target's
    /// extent, which a type 1 shading's lattice is chosen for.
    ///
    /// `None` where the placement cannot be inverted, a type 1 lattice cannot be made, or a
    /// mesh's parametric corners have no function to read them through.
    fn new(
        shading: &'a Shading,
        to_device: Transform,
        (page_to_device, target): (Transform, (u32, u32)),
    ) -> Option<Self> {
        let to_shading = to_device.invert()?;
        let colour_at: Box<dyn Fn(Point) -> Option<Color> + Send + Sync + 'a> =
            match shading.kind.as_ref() {
                ShadingKind::Axial {
                    start,
                    end,
                    ramp,
                    extend,
                } => {
                    // §8.7.4.5.3 reads the colour from the point's projection onto the axis,
                    // and an axis of zero length has no projection to take — so nothing is
                    // inside the shading's bounds and the whole region keeps the wash.
                    let (dx, dy) = (end.x - start.x, end.y - start.y);
                    let length = dx.mul_add(dx, dy * dy);
                    Box::new(move |point: Point| {
                        if length <= 0.0 {
                            return None;
                        }
                        let along = (point.x - start.x).mul_add(dx, (point.y - start.y) * dy);
                        admitted(along / length, *extend).map(|t| ramp.colour_at(t))
                    })
                }
                ShadingKind::Radial {
                    start,
                    start_radius,
                    end,
                    end_radius,
                    ramp,
                    extend,
                } => Box::new(move |point: Point| {
                    // §8.7.4.5.4's greatest admissible blend circle, or no circle at all —
                    // which is precisely a point outside the shading's bounds.
                    blend_parameter(point, *start, *start_radius, *end, *end_radius, *extend)
                        .map(|s| ramp.colour_at(s.clamp(0.0, 1.0)))
                }),
                ShadingKind::Sampled { domain, .. } => {
                    let grid = shading.sampled_at(page_to_device, target)?;
                    let to_grid = grid.onto_shading().invert()?;
                    // Table 78's order is [x min x max y min y max] and a file may write either
                    // bound first, so the rectangle is taken by extent rather than by position.
                    let [x0, x1, y0, y1] = *domain;
                    let (xs, ys) = ((x0.min(x1), x0.max(x1)), (y0.min(y1), y0.max(y1)));
                    Box::new(move |point: Point| {
                        // §8.7.4.5.2: points that "fall outside this transformed domain
                        // rectangle shall be painted with the shading's background colour".
                        if point.x < xs.0 || point.x > xs.1 || point.y < ys.0 || point.y > ys.1 {
                            return None;
                        }
                        let cell = to_grid.apply(point);
                        Some(sample_grid(&grid, cell.x, cell.y))
                    })
                }
                ShadingKind::Mesh {
                    triangles,
                    patches,
                    ramp,
                } => {
                    // The mesh's own rasterisation, over this region rather than over the mesh's
                    // bounding box: every pixel no triangle covers keeps the wash it was filled
                    // with, which is the whole difference the background makes.
                    let drawn = match patches {
                        Some(mesh) => std::borrow::Cow::Owned(mesh.tessellate(to_device)),
                        None => std::borrow::Cow::Borrowed(&**triangles),
                    };
                    if ramp.is_none()
                        && drawn
                            .iter()
                            .any(|triangle| matches!(triangle.corners, Corners::Parameters(_)))
                    {
                        return None;
                    }
                    return Some(Self::Mesh {
                        triangles: drawn
                            .iter()
                            .map(|triangle| Triangle {
                                points: triangle.points.map(|point| to_device.apply(point)),
                                corners: triangle.corners,
                            })
                            .collect(),
                        ramp: ramp.as_ref(),
                    });
                }
            };
        Some(Self::Pointwise {
            to_shading,
            colour_at,
        })
    }

    /// What [`Self::paint`] costs over `placed` in `bands` bands: nothing past the region's own
    /// pixels for a pointwise shading, and [`mesh_demand`] for a mesh.
    fn demand(&self, placed: Placed, bands: u32) -> u64 {
        match self {
            Self::Pointwise { .. } => 0,
            Self::Mesh { triangles, .. } => mesh_demand(triangles, placed, bands),
        }
    }

    /// Paints the region `placed` names into `data`, whose first pixel is its `(left, top)`.
    fn paint(&self, data: &mut [u8], placed: Placed) {
        match self {
            Self::Pointwise {
                to_shading,
                colour_at,
            } => paint_pixels(
                data,
                (placed.left, placed.top, placed.span),
                *to_shading,
                colour_at,
            ),
            Self::Mesh { triangles, ramp } => {
                // One band over the whole buffer: this path paints a region a caller already
                // bounded, and dividing it would wake threads for a loop
                // [`MeshRaster::build`]'s own floor is the measurement for.
                let mut band = Band::whole(data, placed.rows);
                for triangle in triangles {
                    triangle.paint(&mut band, *ramp, placed);
                }
            }
        }
    }
}

/// Device rows one band of a filtered raster holds, so that the finer lattice is
/// `FILTER_SAMPLES`² times one band rather than the whole region — a page-sized region at
/// sixteen samples a pixel would otherwise ask for a quarter of a gigabyte at once.
const FILTER_ROWS: u32 = 16;

/// ISO 32000-2 §8.7.4.3 Table 77's `/AntiAlias`, under ADR 3024's filter: `painter` was prepared
/// on a lattice [`FILTER_SAMPLES`] times finer than the device along each axis, and each device
/// pixel of `region` is the mean of the [`FILTER_SAMPLES`]² sub-pixel centres it holds.
///
/// The mean is taken of premultiplied colour, so a sample the shading leaves transparent
/// lightens a pixel's coverage rather than darkening its colour.
fn filtered(painter: &Painter<'_>, wash: Color, region: Placed) -> Vec<u8> {
    let n = u32::from(FILTER_SAMPLES);
    let Placed {
        left,
        top,
        span,
        rows,
    } = region;
    let row_bytes = (span as usize).saturating_mul(4);
    let mut data = vec![0u8; row_bytes.saturating_mul(rows as usize)];
    let band = |(index, out): (usize, &mut [u8])| {
        let first = top.saturating_add(
            u32::try_from(index)
                .unwrap_or(u32::MAX)
                .saturating_mul(FILTER_ROWS),
        );
        let lines = u32::try_from(out.len().checked_div(row_bytes).unwrap_or(0)).unwrap_or(0);
        let fine = Placed::new(
            left.saturating_mul(n),
            first.saturating_mul(n),
            span.saturating_mul(n),
            lines.saturating_mul(n),
        );
        let mut samples = washed(wash, fine.span, fine.rows);
        painter.paint(&mut samples, fine);
        box_down(&samples, out, span);
    };
    let chunk = row_bytes.saturating_mul(FILTER_ROWS as usize).max(1);
    // The parallel floor is [`MeshRaster`]'s, counted in samples: below it the pool's wake-up
    // costs more than the loop.
    let samples = u64::from(span)
        .saturating_mul(u64::from(rows))
        .saturating_mul(u64::from(n.saturating_mul(n)));
    if samples < MESH_PARALLEL_FLOOR {
        data.chunks_mut(chunk).enumerate().for_each(band);
    } else {
        data.par_chunks_mut(chunk).enumerate().for_each(band);
    }
    data
}

/// Averages each [`FILTER_SAMPLES`]² block of `samples` — straight-alpha pixels,
/// `span × FILTER_SAMPLES` to a row — into one pixel of `out`, `span` to a row.
fn box_down(samples: &[u8], out: &mut [u8], span: u32) {
    let n = usize::from(FILTER_SAMPLES);
    let span = span as usize;
    let fine_row = span.saturating_mul(n).saturating_mul(4);
    // Squared by one multiplication, which IEEE 754 rounds correctly and is exact here: `powi`
    // is not an IEEE operation and Rust does not promise it exact (Miri perturbs it), and a
    // weight a unit in the last place under 1/16 turns a half-covered pixel's 127.5 into 127
    // (ADR 3129).
    let samples_per_axis = f32::from(FILTER_SAMPLES);
    let weight = 1.0 / (samples_per_axis * samples_per_axis);
    for (row, line) in out
        .chunks_exact_mut(span.saturating_mul(4).max(1))
        .enumerate()
    {
        for (column, pixel) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let mut sum = [0.0f32; 4];
            for sub_row in 0..n {
                let start = (row.saturating_mul(n).saturating_add(sub_row))
                    .saturating_mul(fine_row)
                    .saturating_add(column.saturating_mul(n).saturating_mul(4));
                let block = samples
                    .get(start..start.saturating_add(n.saturating_mul(4)))
                    .unwrap_or_default();
                for sample in block.as_chunks::<4>().0 {
                    let alpha = f32::from(sample[3]) / 255.0;
                    sum[0] += f32::from(sample[0]) / 255.0 * alpha;
                    sum[1] += f32::from(sample[1]) / 255.0 * alpha;
                    sum[2] += f32::from(sample[2]) / 255.0 * alpha;
                    sum[3] += alpha;
                }
            }
            let alpha = sum[3] * weight;
            let colour = if sum[3] > 0.0 {
                Color {
                    r: sum[0] / sum[3],
                    g: sum[1] / sum[3],
                    b: sum[2] / sum[3],
                    a: alpha,
                }
            } else {
                Color::TRANSPARENT
            };
            write_colour(pixel, colour);
        }
    }
}

/// Whether a shading's parameter is one `/Extend` admits, clamped into `0.0..=1.0` where it is.
///
/// ISO 32000-2 §8.7.4.5.3 states both halves: outside `[0, 1]` the shading is extended only
/// where the corresponding element of `/Extend` is true, and where it is, the boundary colour
/// continues. `None` is a point outside the shading's bounds — the points Table 77's
/// `/Background` is about.
fn admitted(t: f32, extend: (bool, bool)) -> Option<f32> {
    if !t.is_finite() || (t < 0.0 && !extend.0) || (t > 1.0 && !extend.1) {
        return None;
    }
    Some(t.clamp(0.0, 1.0))
}

/// A [`ColourGrid`] read at a position in its own unit square, bilinearly.
///
/// The same filter the backends apply to a sampled shading's grid when they draw it as a
/// pattern, written here so that a background-carrying type 1 shading is the same picture
/// inside its domain as one without — and the same picture on all three backends, since this is
/// now the only place any of them samples one.
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "grid extents are bounded by MAX_FUNCTION_CELLS, well inside f32's exact integer \
              range, and each index is clamped into the grid before it is narrowed"
)]
fn sample_grid(grid: &ColourGrid, u: f32, v: f32) -> Color {
    let at = |cells: u32, position: f32| -> (usize, usize, f32) {
        let last = cells.saturating_sub(1);
        // A cell's colour is the function at the cell's *centre*, so the sample position in
        // cell coordinates is half a cell behind the fraction of the domain.
        let scaled = position.mul_add(cells as f32, -0.5);
        let low = scaled.floor().clamp(0.0, f32::from(u16::MAX));
        let fraction = (scaled - low).clamp(0.0, 1.0);
        let low = (low as u32).min(last);
        let high = low.saturating_add(1).min(last);
        (low as usize, high as usize, fraction)
    };
    let (x0, x1, fx) = at(grid.width, u);
    let (y0, y1, fy) = at(grid.height, v);
    let cell = |x: usize, y: usize| -> Color {
        grid.pixels
            .get(y.saturating_mul(grid.width as usize).saturating_add(x))
            .copied()
            .unwrap_or(Color::BLACK)
    };
    let mix = |a: Color, b: Color, f: f32| Color {
        r: a.r + (b.r - a.r) * f,
        g: a.g + (b.g - a.g) * f,
        b: a.b + (b.b - a.b) * f,
        a: a.a + (b.a - a.a) * f,
    };
    let top = mix(cell(x0, y0), cell(x1, y0), fx);
    let bottom = mix(cell(x0, y1), cell(x1, y1), fx);
    mix(top, bottom, fy)
}

/// Writes `colour_at`'s answer into every pixel of a buffer it has one for.
///
/// The buffer's first pixel is device `(left, top)` and `to_shading` carries a device point
/// into the shading's own coordinates. A pixel's colour is the shading's value at the pixel's
/// *centre*, which is [`MeshRaster`]'s and [`RadialRaster`]'s sampling and the one §10.7.4
/// describes; a `None` leaves the background the caller filled the buffer with.
#[expect(
    clippy::cast_precision_loss,
    reason = "a device pixel index, bounded by the target's extent, which MAX_EXTENT keeps \
              under 2^24, where an f32 holds every integer; the centre it is given, a half \
              more, is exact only below 2^23"
)]
fn paint_pixels(
    data: &mut [u8],
    (left, top, span): (u32, u32, u32),
    to_shading: Transform,
    colour_at: impl Fn(Point) -> Option<Color>,
) {
    for (row, line) in data
        .chunks_exact_mut((span as usize).saturating_mul(4))
        .enumerate()
    {
        let y = top.saturating_add(u32::try_from(row).unwrap_or(u32::MAX)) as f32 + 0.5;
        for (column, pixel) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let device = Point {
                x: left.saturating_add(u32::try_from(column).unwrap_or(u32::MAX)) as f32 + 0.5,
                y,
            };
            if let Some(colour) = colour_at(to_shading.apply(device)) {
                write_colour(pixel, colour);
            }
        }
    }
}

/// One triangle of a mesh shading, with what each corner carries.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Triangle {
    /// The corners, in the shading's own coordinates.
    pub points: [Point; 3],
    /// What each corner carries, in the same order.
    pub corners: Corners,
}

/// What a mesh triangle's corners carry, which is what gets interpolated across it.
///
/// ISO 32000-2 §8.7.4.5.5 gives a mesh shading two ways of stating colour, and the difference
/// between them is an *order of operations* rather than a format:
///
/// > If the shading dictionary contains a Function entry, the colour data for each vertex
/// > shall be specified by a single parametric value t rather than by n separate colour
/// > components. All linear interpolation within the triangle mesh shall be done using the t
/// > values. After interpolation, the results shall be passed to the function(s) specified in
/// > the Function entry to determine the colour at each point.
///
/// So a mesh with a `/Function` interpolates the parameter and colours afterwards; evaluating
/// the function at each corner and interpolating the *colours* is a different picture wherever
/// the function is not a straight line, and no report would name it. The distinction is in the
/// type because it cannot be recovered from a colour once one has been computed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Corners {
    /// A colour per corner: the mesh states its components and no `/Function`.
    Colours([Color; 3]),
    /// §8.7.4.5.5's parametric value per corner, as a fraction of the range `/Decode` gives
    /// it. The colour is [`ShadingKind::Mesh`]'s ramp at the interpolated value.
    Parameters([f32; 3]),
}

/// One Bézier patch of a type 6 or type 7 shading, carried to the device that draws it.
///
/// # Why the patch travels rather than its triangles
///
/// ISO 32000-2 §8.7.4.5.7 defines a patch's geometry as a *mapping*, not as a polygon —
///
/// > Coordinates are mapped from the unit square into a four-sided patch whose sides are not
/// > necessarily linear
///
/// — and says the same again of what a reader sees: "NOTE The patch is a control surface
/// rather than a painting geometry." A triangulation stands in for that mapping, and how fine
/// it must be is a question in **device pixels**. §10.7.3's NOTE 2 is the clause that separates
/// the two tolerances a patch answers to:
///
/// > The effect of the smoothness tolerance is similar to that of the flatness tolerance.
/// > However, that flatness is measured in device-dependent units of pixel width, whereas
/// > smoothness is measured as a fraction of colour component range.
///
/// The interpreter holds the second and cannot hold the first: a display list is re-rasterised
/// at any zoom without being interpreted again, so the pixels a patch will cover are not known
/// where it is read. So the patch itself travels — the same answer [`ShadingKind::Sampled`]
/// gives §8.7.4.5.2's function — and [`Self::steps`] derives the fineness where the device
/// transform is known. ADR 1217.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfacePatch {
    /// The 4×4 control net of the bicubic surface, in the shading's own coordinates, the first
    /// index running with `u` and the second with `v`.
    ///
    /// A Coons patch states twelve boundary points and §8.7.4.5.7 defines its interior from
    /// them, so both types arrive here as the sixteen a tensor-product surface is evaluated
    /// over: §8.7.4.5.8's own sentence is that a type 7 shading is "identical to Type 6, except
    /// that they are based on a bicubic tensor-product patch defined by 16 control points".
    pub net: [[Point; 4]; 4],
    /// What the four corners carry, at `(u, v)` of (0,0), (0,1), (1,1) and (1,0) — the order
    /// §8.7.4.5.7 states them in, "in the same order as the control points corresponding to the
    /// corners".
    pub corners: PatchCorners,
}

/// What a [`SurfacePatch`]'s four corners carry, which is what is interpolated across it.
///
/// [`Corners`] one dimension up: §8.7.4.5.7 makes a patch's interior a bilinear interpolation
/// of these four — "\[c]olours are specified for each corner of the unit square, and bilinear
/// interpolation is used to fill in colours over the entire unit square" — and §8.7.4.5.5's
/// choice of *what* is interpolated is the same choice a triangle's corners make.
#[derive(Debug, Clone, PartialEq)]
pub enum PatchCorners {
    /// A colour per corner: the mesh states its components and no `/Function`.
    Colours([Color; 4]),
    /// §8.7.4.5.5's parametric value per corner. The colour is [`ShadingKind::Mesh`]'s ramp at
    /// the interpolated value.
    Parameters([f32; 4]),
    /// Colours converted at a lattice of the unit square rather than at its four corners alone.
    ///
    /// The one patch a device cannot draw from four colours: its components are in a space
    /// §8.7.4.4 requires the interpolation be performed in — of a CIE-based space, "all gradient
    /// fill calculations shall be performed in that space", and a `Separation` or `DeviceN`
    /// space's are performed in it "before conversion to the alternate space" — and the
    /// conversion out of it is not linear across the patch to §10.7.3's tolerance, so the bilinear mix of the four converted corners is
    /// not the conversion of the bilinear mix of the four stated ones. The interpreter, which
    /// holds the space, converts the mix at every lattice point and stops refining where the
    /// bilinear mix of each cell's four converted corners is within that tolerance of the
    /// conversion; the device, which holds the pixels, derives the silhouette's fineness as it
    /// does for every other patch, and draws each lattice cell from its own four corners. ADR
    /// 2546.
    Grid(PatchGrid),
}

/// Most cells a [`PatchGrid`] may have along either axis.
///
/// Half of `MAX_PATCH_STEPS`, so that the fineness [`SurfacePatch::steps`] derives for a patch
/// can always place a whole number of steps in each lattice cell — the condition under which
/// every cell a device draws lies inside one cell of the lattice and is coloured from that
/// cell's corners alone. The triangle budget's cap is rounded down to a multiple of the cells as
/// well, except where a share is under two triangles for each lattice cell along an axis squared
/// (2 x 32^2 for the largest lattice, which a mesh of more than 128 patches shares out): no
/// multiple fits, the axis is drawn at the cap, a drawn cell spans lattice boundaries and is
/// linear across them, and [`PatchMesh::outgrows_its_share`] says so for the reader to report.
/// §10.7.3 licenses a bound of this kind: "\[e]ach output device may have internal limits on the
/// maximum and minimum tolerances attainable".
pub const MAX_PATCH_GRID_CELLS: u32 = MAX_PATCH_STEPS / 2;

/// A patch's colours at the points of a lattice over its unit square, `(u, v)` running from
/// `(0, 0)` to `(1, 1)` in [`Self::cells`] uniform steps along each axis — [`PatchCorners::Grid`].
///
/// The lattice is the patch's own parameter space and not the device's, which is why it can be
/// decided where the shading is read: §8.7.4.5.7 fills a patch "over the entire unit square", and
/// how far apart the lattice points must be is a question about the colour space's conversion
/// alone, answered in the fraction of a component's range §10.7.3 states its tolerance in.
#[derive(Debug, Clone, PartialEq)]
pub struct PatchGrid {
    /// Cells along `u` and along `v`, each at least one and at most [`MAX_PATCH_GRID_CELLS`].
    cells: (u32, u32),
    /// `(cells.0 + 1) · (cells.1 + 1)` colours, `u`-major: the colour at lattice point `(i, j)`,
    /// which is `(u, v) = (i / cells.0, j / cells.1)`, is at `i · (cells.1 + 1) + j`.
    colours: Arc<[Color]>,
}

impl PatchGrid {
    /// A lattice of `cells` along `u` and `v`, or `None` where either count is zero or past
    /// [`MAX_PATCH_GRID_CELLS`], or `colours` is not one colour per lattice point.
    #[must_use]
    pub fn new(cells: (u32, u32), colours: Arc<[Color]>) -> Option<Self> {
        let within = |count: u32| (1..=MAX_PATCH_GRID_CELLS).contains(&count);
        let points = usize::try_from(cells.0.checked_add(1)?)
            .ok()?
            .checked_mul(usize::try_from(cells.1.checked_add(1)?).ok()?)?;
        (within(cells.0) && within(cells.1) && colours.len() == points)
            .then_some(Self { cells, colours })
    }

    /// Cells along `u` and along `v`.
    #[must_use]
    pub const fn cells(&self) -> (u32, u32) {
        self.cells
    }

    /// The colours, `u`-major, one per lattice point.
    #[must_use]
    pub fn colours(&self) -> &[Color] {
        &self.colours
    }

    /// The colour at lattice point `(i, j)`; [`Self::new`] made every such index valid.
    fn at(&self, i: u32, j: u32) -> Color {
        let stride = self.cells.1.saturating_add(1) as usize;
        let index = (i.min(self.cells.0) as usize)
            .saturating_mul(stride)
            .saturating_add(j.min(self.cells.1) as usize);
        self.colours
            .get(index)
            .copied()
            .unwrap_or(Color::TRANSPARENT)
    }

    /// The lattice cell holding `t` along an axis of `cells` cells, and where in it `t` falls.
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a cell count bounded by MAX_PATCH_GRID_CELLS, exact in an f32, and a floor \
                  clamped into it"
    )]
    fn locate(cells: u32, t: f32) -> (u32, f32) {
        let scaled = (t.clamp(0.0, 1.0) * cells as f32).max(0.0);
        let cell = (scaled.floor() as u32).min(cells.saturating_sub(1));
        (cell, scaled - cell as f32)
    }

    /// The colour at `(u, v)`: §8.7.4.5.7's bilinear interpolation, over the lattice cell that
    /// holds the point, of that cell's four converted corners.
    #[must_use]
    pub fn colour_at(&self, u: f32, v: f32) -> Color {
        let (row, along_u) = Self::locate(self.cells.0, u);
        let (column, along_v) = Self::locate(self.cells.1, v);
        let (next_row, next_column) = (row.saturating_add(1), column.saturating_add(1));
        let top = mix_colours(self.at(row, column), self.at(row, next_column), along_v);
        let bottom = mix_colours(
            self.at(next_row, column),
            self.at(next_row, next_column),
            along_v,
        );
        mix_colours(top, bottom, along_u)
    }

    /// The largest bilinear cross term over the lattice's cells, per channel — the colour
    /// question [`SurfacePatch::steps`] asks of four corners, asked of each cell.
    fn largest_cross_term(&self) -> f32 {
        let mut largest = 0.0_f32;
        for i in 0..self.cells.0 {
            for j in 0..self.cells.1 {
                let (i1, j1) = (i.saturating_add(1), j.saturating_add(1));
                largest = largest.max(cross_term([
                    self.at(i, j),
                    self.at(i, j1),
                    self.at(i1, j1),
                    self.at(i1, j),
                ]));
            }
        }
        largest
    }

    /// The lattice cell holding `(u, v)`, with what its corners carry.
    fn cell_at(&self, u: f32, v: f32) -> ColourCell {
        let (row, along_u) = Self::locate(self.cells.0, u);
        let (column, along_v) = Self::locate(self.cells.1, v);
        let (next_row, next_column) = (row.saturating_add(1), column.saturating_add(1));
        ColourCell {
            corners: [
                self.at(row, column),
                self.at(row, next_column),
                self.at(next_row, next_column),
                self.at(next_row, column),
            ]
            .map(channels),
            within: (along_u, along_v),
        }
    }

    /// This lattice with `map` applied to every colour.
    fn map(&self, map: &impl Fn(&Color) -> Color) -> Self {
        Self {
            cells: self.cells,
            colours: self.colours.iter().map(map).collect(),
        }
    }
}

/// The colour `t` of the way from `a` to `b`, channel by channel.
fn mix_colours(a: Color, b: Color, t: f32) -> Color {
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

/// The bilinear cross term of four corners in [`SurfacePatch::corners`]' order — `(0,0)`,
/// `(0,1)`, `(1,1)`, `(1,0)` — alternately added and subtracted, and the largest over the
/// channels: §10.7.3's "maximum independent error".
fn cross_term([c1, c2, c3, c4]: [Color; 4]) -> f32 {
    let cross = |a: f32, b: f32, c: f32, d: f32| (a - b + c - d).abs();
    cross(c1.r, c2.r, c3.r, c4.r)
        .max(cross(c1.g, c2.g, c3.g, c4.g))
        .max(cross(c1.b, c2.b, c3.b, c4.b))
        .max(cross(c1.a, c2.a, c3.a, c4.a))
}

/// A colour as the four numbers a rasteriser interpolates.
const fn channels(colour: Color) -> [f32; 4] {
    [colour.r, colour.g, colour.b, colour.a]
}

/// How far apart the largest and the smallest of `values` are, channel by channel.
fn ranges(values: impl Iterator<Item = [f32; 4]>) -> [f32; 4] {
    let (low, high) = values.fold(
        ([f32::INFINITY; 4], [f32::NEG_INFINITY; 4]),
        |(low, high), value| {
            (
                std::array::from_fn(|channel| low[channel].min(value[channel])),
                std::array::from_fn(|channel| high[channel].max(value[channel])),
            )
        },
    );
    std::array::from_fn(|channel| (high[channel] - low[channel]).max(0.0))
}

/// The cell of a patch's colours that holds one point of the unit square: the whole square where
/// the patch states four corners, and one cell of its lattice where it carries a [`PatchGrid`].
struct ColourCell {
    /// What the cell's corners carry, in [`SurfacePatch::corners`]' order; a parameter is the
    /// first of the four numbers and the others are zero.
    corners: [[f32; 4]; 4],
    /// Where in the cell the point falls, along `u` and along `v`.
    within: (f32, f32),
}

/// How one channel of a [`ColourCell`] changes at its point, over the whole cell's extent.
struct ColourSlope {
    /// The change along `u`.
    along_u: f32,
    /// The change along `v`.
    along_v: f32,
    /// The bilinear cross term, which is the mixed derivative of a bilinear mix everywhere.
    cross: f32,
}

impl ColourCell {
    /// The derivatives of §8.7.4.5.7's bilinear mix at the cell's point, channel by channel.
    fn slopes(&self) -> [ColourSlope; 4] {
        let [c1, c2, c3, c4] = self.corners;
        let (u, v) = self.within;
        std::array::from_fn(|channel| {
            let cross = c1[channel] - c2[channel] + c3[channel] - c4[channel];
            ColourSlope {
                along_u: c4[channel] - c1[channel] + v * cross,
                along_v: c2[channel] - c1[channel] + u * cross,
                cross,
            }
        })
    }
}

impl PatchCorners {
    /// How many cells of its own the unit square's colours are stated in, along `u` and `v`.
    const fn cells(&self) -> (u32, u32) {
        match self {
            Self::Colours(_) | Self::Parameters(_) => (1, 1),
            Self::Grid(grid) => grid.cells(),
        }
    }

    /// The cell holding `(u, v)`.
    fn cell_at(&self, u: f32, v: f32) -> ColourCell {
        match self {
            Self::Colours(corners) => ColourCell {
                corners: corners.map(channels),
                within: (u, v),
            },
            Self::Parameters(corners) => ColourCell {
                corners: corners.map(|parameter| [parameter, 0.0, 0.0, 0.0]),
                within: (u, v),
            },
            Self::Grid(grid) => grid.cell_at(u, v),
        }
    }

    /// The largest bilinear cross term of a cell, over the channels: §10.7.3's "maximum
    /// independent error".
    fn largest_cross_term(&self) -> f32 {
        match self {
            Self::Colours(corners) => cross_term(*corners),
            Self::Parameters([t1, t2, t3, t4]) => (t1 - t2 + t3 - t4).abs(),
            Self::Grid(grid) => grid.largest_cross_term(),
        }
    }

    /// How much of each channel's range the whole patch spans.
    fn ranges(&self) -> [f32; 4] {
        match self {
            Self::Colours(corners) => ranges(corners.iter().copied().map(channels)),
            Self::Parameters(corners) => {
                ranges(corners.iter().map(|parameter| [*parameter, 0.0, 0.0, 0.0]))
            }
            Self::Grid(grid) => ranges(grid.colours().iter().copied().map(channels)),
        }
    }
}

/// A patch's surface at one point of the unit square, as its derivatives in device pixels.
struct SurfaceSlope {
    /// ∂S/∂u and ∂S/∂v.
    first: (Point, Point),
    /// ∂²S/∂u² and ∂²S/∂v².
    second: (Point, Point),
    /// ∂²S/∂u∂v: nought everywhere for a parallelogram evenly controlled, and the only one of the
    /// three second derivatives a trapezoid evenly controlled has.
    mixed: Point,
}

impl SurfaceSlope {
    /// The derivatives of the bicubic surface over the device net `net` at `(u, v)`.
    fn at(net: &[[Point; 4]; 4], u: f32, v: f32) -> Self {
        // Every sum below is of weights that add up to nought, so the net is taken from its own
        // first point and a patch far from the grid's origin loses nothing to that distance.
        let origin = net[0][0];
        let blend = |across: [f32; 4], down: [f32; 4]| {
            let mut sum = Point::new(0.0, 0.0);
            for (row, weight_u) in net.iter().zip(across) {
                for (control, weight_v) in row.iter().zip(down) {
                    sum.x += (control.x - origin.x) * weight_u * weight_v;
                    sum.y += (control.y - origin.y) * weight_u * weight_v;
                }
            }
            sum
        };
        let (value_u, value_v) = (bernstein(u), bernstein(v));
        let (slope_u, slope_v) = (bernstein_slope(u), bernstein_slope(v));
        Self {
            first: (blend(slope_u, value_v), blend(value_u, slope_v)),
            second: (
                blend(bernstein_bend(u), value_v),
                blend(value_u, bernstein_bend(v)),
            ),
            mixed: blend(slope_u, slope_v),
        }
    }

    /// The device-space gradient of a quantity whose derivatives along `u` and `v` are given, or
    /// `None` where the surface has no area at the point and so shows no colour there.
    fn gradient(&self, along_u: f32, along_v: f32) -> Option<Point> {
        let (across, down) = self.first;
        let area = across.x * down.y - across.y * down.x;
        let gradient = Point::new(
            (along_u * down.y - along_v * across.y) / area,
            (along_v * across.x - along_u * down.x) / area,
        );
        (area != 0.0 && gradient.x.is_finite() && gradient.y.is_finite()).then_some(gradient)
    }
}

/// How finely one patch is drawn: the steps of its grid, and of each of its sides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PatchSteps {
    /// Steps of the grid along `u`.
    pub across: u32,
    /// Steps of the grid along `v`.
    pub down: u32,
    /// Straight pieces of each side: the two along `u`, at `v` of nought and one, then the two
    /// along `v`, at `u` of nought and one.
    pub sides: ([u32; 2], [u32; 2]),
}

impl PatchSteps {
    /// A grid of `across` by `down` steps whose sides have a piece for each.
    #[must_use]
    pub const fn even(across: u32, down: u32) -> Self {
        Self {
            across,
            down,
            sides: ([across; 2], [down; 2]),
        }
    }
}

/// How far the third and the first of four control points, and the fourth and the second, stand
/// from continuing one another: the larger of a cubic's two second differences.
fn bend_of(points: &[Point; 4]) -> f32 {
    let second =
        |a: Point, b: Point, c: Point| (a.x - 2.0 * b.x + c.x).hypot(a.y - 2.0 * b.y + c.y);
    let [p0, p1, p2, p3] = *points;
    second(p0, p1, p2).max(second(p1, p2, p3))
}

/// The first and the second derivative of the cubic over `points` at `t`.
fn curve_slopes(points: &[Point; 4], t: f32) -> (Point, Point) {
    let blend = |weights: [f32; 4]| {
        points
            .iter()
            .zip(weights)
            .fold(Point::new(0.0, 0.0), |sum, (point, weight)| {
                Point::new(
                    (point.x - points[0].x).mul_add(weight, sum.x),
                    (point.y - points[0].y).mul_add(weight, sum.y),
                )
            })
    };
    (blend(bernstein_slope(t)), blend(bernstein_bend(t)))
}

/// The steps `n`, at most [`MAX_PATCH_STEPS`], for which an `error` that falls as `1/n²` is within
/// `tolerance`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the ceiling of a finite non-negative f32, clamped to MAX_PATCH_STEPS at once"
)]
fn steps_for(error: f32, tolerance: f32) -> u32 {
    if error <= 0.0 && tolerance > 0.0 {
        return 1;
    }
    let steps = (error / tolerance).sqrt().ceil();
    if tolerance > 0.0 && steps.is_finite() {
        (steps as u32).clamp(1, MAX_PATCH_STEPS)
    } else {
        MAX_PATCH_STEPS
    }
}

/// Where along each axis of the unit square [`SurfacePatch::colour_errors`] asks how fast the
/// colour moves across the device.
///
/// The slope is a quotient with the surface's area under it, so no bound over the control net
/// holds it where a side is short or the surface folds; it is asked at the places a patch is
/// steepest and between them. The outer two are the middles of the first and the last cell of the
/// finest grid a patch is drawn in, 1/(2 · [`MAX_PATCH_STEPS`]) from the edge: two triangles stand
/// furthest from the surface in the middle of a cell and nowhere on its corners, and on an edge
/// that has collapsed to a point the slope is infinite and there is nothing to draw.
const SLOPE_SAMPLES: [f32; 5] = [1.0 / 128.0, 0.25, 0.5, 0.75, 127.0 / 128.0];

/// How far a patch's flattened boundary may sit from the surface §8.7.4.5.7 defines, in device
/// pixels.
///
/// ISO 32000-2 §10.7.2 is where a number of this kind is stated — "the maximum permitted
/// distance in device pixels between the mathematically correct path and an approximation
/// constructed from straight line segments" — and Table 52 gives the graphics state's initial
/// flatness as 1.0. Half of that, for a reason of this rasteriser's own rather than the file's:
/// [`Triangle::paint`] decides a pixel by its *centre*, so a boundary displaced by less than
/// half a pixel cannot carry the surface past the nearest sample, and §10.7.2's NOTE 1 says
/// which direction is the safe one to err in ("\[s]maller values yield greater precision at the
/// cost of more computation"). The file's own `/FL` is not read here: §10.7.2 permits that
/// outright — "PDF processors may choose to ignore any flatness tolerance specified within a
/// PDF file" — and this tree flattens every ordinary curve at `render_cpu::area`'s own constant
/// for the same reason. ADR 1217.
const SILHOUETTE: f32 = 0.5;

/// How far the straight pieces of a patch's side may stand from the side, in device pixels.
///
/// A quarter of [`SILHOUETTE`], and a choice. The tolerance of an isoparametric curve inside a
/// patch moves a colour by what the slope allows, which is counted apart; a side is where the
/// shading's paint ends, and a pixel whose centre is on the wrong side of a piece is wrong by the
/// whole colour. Half a pixel left some three hundred such pixels on a page of small patches and
/// an eighth leaves about seventy (ADR 9685).
const SIDE: f32 = 0.125;

/// Most steps one patch's surface is evaluated in along either axis.
///
/// 64 is 8192 triangles for one patch, which is [`MAX_PATCH_TRIANGLES`]'s whole budget shared
/// between 32 of them. A patch needing more than this has a boundary curving by some four
/// thousand device pixels between its control points, which is a patch drawn far larger than
/// any screen. §10.7.3 licenses a bound of this kind — "\[e]ach output device may have internal
/// limits on the maximum and minimum tolerances attainable".
const MAX_PATCH_STEPS: u32 = 64;

/// Most triangles one patch mesh is drawn with, shared equally between its patches.
///
/// The same figure `pdf_colour::mesh::MAX_TRIANGLES` bounds a mesh's own triangles by, and
/// under the same sentence of §10.7.3. It is shared *equally* rather than spent in order, so a
/// mesh past the bound is drawn coarsely everywhere instead of finely at the front and dropped
/// at the back: a patch mesh past this bound has every patch it states, which is what
/// §8.7.4.5.7's "\[i]f one patch overlaps another, the patch that appears later in the data
/// stream shall paint over the earlier one" needs.
pub const MAX_PATCH_TRIANGLES: usize = 1 << 18;

impl SurfacePatch {
    /// The point of the surface at `(u, v)`, ISO 32000-2 §8.7.4.5.7's mapping from the unit
    /// square.
    ///
    /// The bicubic tensor-product surface over [`Self::net`]: the clause's own construction for
    /// a type 7 patch, and the surface a type 6 patch's `S` describes once its interior control
    /// points are derived from its boundary curves.
    #[must_use]
    pub fn point_at(&self, u: f32, v: f32) -> Point {
        let (bu, bv) = (bernstein(u), bernstein(v));
        let mut point = Point::new(0.0, 0.0);
        for (row, weight_u) in self.net.iter().zip(bu) {
            for (control, weight_v) in row.iter().zip(bv) {
                point.x += control.x * weight_u * weight_v;
                point.y += control.y * weight_u * weight_v;
            }
        }
        point
    }

    /// How finely this patch has to be evaluated along `u` and along `v` to be drawn on the
    /// device `to_device` maps it onto.
    ///
    /// Three terms, each derived from the clause that states it. The silhouette asks for a
    /// fineness of its own, the other two are errors of one colour and are added, and the answer
    /// is the larger of the two finenesses:
    ///
    /// - **The silhouette.** A cubic Bézier's distance from its own chord is at most three
    ///   quarters of the larger of its two second differences, and subdividing it into `n`
    ///   uniform pieces divides that by `n²`; so `n` is the square root of the bound over
    ///   `SILHOUETTE`. An isoparametric curve of the surface is the Bernstein blend of the
    ///   net's rows (or columns), and Bernstein weights are non-negative and sum to one, so the
    ///   largest second difference over the four of them bounds every curve in that direction.
    /// - **The colour's own bend.** §8.7.4.5.7 fills a patch's interior by bilinear interpolation, and a
    ///   rasteriser draws each cell as two triangles, each *linear*. Over a cell of `1/n_u` by
    ///   `1/n_v` the two differ by at most a quarter of the bilinear cross term — the corners
    ///   alternately added and subtracted — divided by `n_u · n_v`, which is §10.7.3's
    ///   "allowable colour error between a shading approximated by piecewise linear
    ///   interpolation and the true value of a (possibly nonlinear) shading function" measured
    ///   "for each colour component" with "the maximum independent error" used. `smoothness` is
    ///   that tolerance, already "expressed as a fraction of the range of the colour component"
    ///   by the graphics state the shading was read under. Where the corners carry §8.7.4.5.5's
    ///   parameter it is the parameter that is interpolated (ADR 0292), and the tolerance is the
    ///   same number: the ramp is sampled from the same `/SM`, so a parameter resolved finer
    ///   than that buys no colour.
    /// - **The colour the surface's bend moves.** The clause colours a device point by the
    ///   `(u, v)` the surface maps there, and a triangle is affine, so wherever the surface is not
    ///   the triangle shows the colour of a point some distance away: the distance times the
    ///   colour's slope across the device is the error, and it is §10.7.3's too. The distance is
    ///   an eighth of the surface's second derivative along each axis over `n_u²` and `n_v²`, and
    ///   a quarter of its mixed one over `n_u · n_v` — which a trapezoid has and its rows and
    ///   columns do not show. A parallelogram evenly controlled has none of the three and is drawn
    ///   as two triangles. ADR 9685.
    ///
    /// `budget` is how many triangles this patch may spend, which caps both. For a
    /// [`PatchCorners::Grid`] patch the cap is rounded down to a whole number of steps in each
    /// lattice cell; a budget under two triangles for each lattice cell squared has no such
    /// number, and gives an axis of fewer steps than the lattice has cells, which
    /// [`PatchMesh::outgrows_its_share`] answers for the whole mesh.
    ///
    /// **A side is divided as the side alone asks** (`Self::side_steps`), so that two patches
    /// sharing one draw the same broken line for it whatever their insides need, and the steps
    /// along each axis are a multiple of its two sides' own.
    #[must_use]
    pub fn steps(&self, to_device: Transform, smoothness: f32, budget: usize) -> PatchSteps {
        let net = self.net.map(|row| row.map(|point| to_device.apply(point)));
        // A row of `net` is a curve in `v` and a row of its transpose one in `u`, so one
        // measurement serves both directions.
        let columns: [[Point; 4]; 4] = std::array::from_fn(|v| std::array::from_fn(|u| net[u][v]));
        let along_u = columns.iter().map(bend_of).fold(0.0_f32, f32::max);
        let along_v = net.iter().map(bend_of).fold(0.0_f32, f32::max);
        // Steps in each cell the colours are stated in: one cell for four corners, and each cell
        // of a lattice otherwise.
        let lattice = self.corners.cells();
        let (error_u, error_v) = self.colour_errors(&net);

        let cap = steps_within(budget);
        // A whole number of steps in each lattice cell, so that every cell drawn lies inside
        // one cell of the lattice and its corners are mixed from that cell's four colours alone;
        // a lattice of one cell is the four corners, and the rounding is then the identity. The
        // cap is rounded down to a multiple of the cells too, and only a share under one step a
        // lattice cell — [`PatchMesh::outgrows_its_share`], which the mesh's reader reports — is
        // drawn at the cap itself, in cells that cross lattice cells.
        // It is a multiple of the sides' own steps as well where the cap leaves room for one, and
        // the sides', being powers of two, both divide the larger.
        let sides = self.side_steps(&net, smoothness, cap);
        let axis = |silhouette: u32, smooth: u32, cells: u32, side: u32| {
            let cells = cells.max(1);
            let wanted = silhouette.max(smooth.saturating_mul(cells)).max(side);
            let within = |unit: u32| {
                let whole = |steps: u32| steps.checked_div(unit).unwrap_or(0).saturating_mul(unit);
                let most = whole(MAX_PATCH_STEPS).min(whole(cap));
                (most > 0).then(|| wanted.div_ceil(unit).max(1).saturating_mul(unit).min(most))
            };
            // Each doubling of the cells reaches the next power of two its count lacks.
            let mut both = cells;
            while !both.is_multiple_of(side) && both <= MAX_PATCH_STEPS {
                both = both.saturating_mul(2);
            }
            within(both).or_else(|| within(cells)).unwrap_or(cap)
        };
        let ([left, right], [near, far]) = sides;
        PatchSteps {
            across: axis(
                steps_for(0.75 * along_u, SILHOUETTE),
                steps_for(error_u, smoothness),
                lattice.0,
                left.max(right),
            ),
            down: axis(
                steps_for(0.75 * along_v, SILHOUETTE),
                steps_for(error_v, smoothness),
                lattice.1,
                near.max(far),
            ),
            sides,
        }
    }

    /// How many straight pieces each side of the patch is drawn in: the two along `u`, at `v` of
    /// nought and one, then the two along `v`, at `u` of nought and one. ISO 32000-2 §8.7.4.5.7:
    ///
    /// > each patch has an edge flag that indicates which edge, if any, it shares with the previous
    /// > patch
    ///
    /// Two patches that share a side and divide it differently leave slivers between their two
    /// broken lines, and a pixel whose centre falls in one is a hole in the mesh. So a side's
    /// count is a function of what both patches state of it — its four control points and the
    /// colour along it — and of no other part of either: the silhouette's tolerance, and
    /// §10.7.3's for how far along the side the pieces move its colour. A power of two, so that
    /// the grid of either patch can hold every one of the side's points whatever else it needs.
    ///
    /// The colour *across* a side is not asked: a piece stands within [`SIDE`] of its side, and
    /// what that moves there is the silhouette's error and not the interior's.
    fn side_steps(&self, net: &[[Point; 4]; 4], smoothness: f32, cap: u32) -> ([u32; 2], [u32; 2]) {
        let ranges = self.corners.ranges();
        #[expect(
            clippy::cast_precision_loss,
            reason = "cell counts no larger than MAX_PATCH_GRID_CELLS"
        )]
        let cells = {
            let (across, down) = self.corners.cells();
            (across.max(1) as f32, down.max(1) as f32)
        };
        let count = |side: [Point; 4], along_u: bool, fixed: f32| {
            let mut slide = 0.0_f32;
            for t in SLOPE_SAMPLES {
                let (first, second) = curve_slopes(&side, t);
                let speed = first.x.hypot(first.y);
                let along = (first.x * second.x + first.y * second.y) / speed;
                let (u, v) = if along_u { (t, fixed) } else { (fixed, t) };
                for (slope, range) in self.corners.cell_at(u, v).slopes().iter().zip(ranges) {
                    let change = if along_u {
                        slope.along_u * cells.0
                    } else {
                        slope.along_v * cells.1
                    };
                    // Held to the range in one pixel, as `colour_errors` holds it.
                    let moved = (change / speed).abs().min(range) * along.abs() / 8.0;
                    if moved.is_finite() {
                        slide = slide.max(moved);
                    }
                }
            }
            let wanted = steps_for(0.75 * bend_of(&side), SIDE).max(steps_for(slide, smoothness));
            let most = cap.max(1).checked_ilog2().unwrap_or(0);
            wanted
                .next_power_of_two()
                .min(1_u32.checked_shl(most).unwrap_or(1))
        };
        let column = |v: usize| [net[0][v], net[1][v], net[2][v], net[3][v]];
        (
            [count(column(0), true, 0.0), count(column(3), true, 1.0)],
            [count(net[0], false, 0.0), count(net[3], false, 1.0)],
        )
    }

    /// How far off two triangles a cell of the colours are, as the number the square of the steps
    /// along `u`, and of those along `v`, has to divide down to §10.7.3's tolerance.
    ///
    /// `net` is the control net in device pixels. Over a cell drawn in `p` by `q` steps the error
    /// at a point is at most `M/(p·q) + A/p² + B/q²`: `M` is a quarter of the colour's cross term
    /// and of the colour the surface's mixed second derivative moves, `A` and `B` an eighth of
    /// what the other two move. The two answers are `M + 2A` and `M + 2B`, which is enough: with
    /// `p²` and `q²` at least those over the tolerance `t`, and `a = A/(M + 2A)`,
    /// `b = B/(M + 2B)`, the sum is at most `t · (a + b + √((1 − 2a)(1 − 2b)))`, and a geometric
    /// mean is no more than the arithmetic one, so that is at most `t`.
    ///
    /// **The slope is held to the patch's own range of colour in one device pixel.** Beside a side
    /// collapsed to a point, and beside a fold, a colour changes without limit over no distance;
    /// one sample stands for a whole pixel, so what a pixel's width cannot show is not an error
    /// more triangles would mend. A choice: the clause's tolerance is of a colour, and says
    /// nothing of where it is looked at.
    fn colour_errors(&self, net: &[[Point; 4]; 4]) -> (f32, f32) {
        let bend = 0.25 * self.corners.largest_cross_term();
        let mut most = (bend, bend);
        let ranges = self.corners.ranges();
        if ranges.iter().all(|range| *range <= 0.0) {
            return most;
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "cell counts no larger than MAX_PATCH_GRID_CELLS"
        )]
        let cells = {
            let (across, down) = self.corners.cells();
            (across.max(1) as f32, down.max(1) as f32)
        };
        for u in SLOPE_SAMPLES {
            for v in SLOPE_SAMPLES {
                let surface = SurfaceSlope::at(net, u, v);
                let slopes = self.corners.cell_at(u, v).slopes();
                for (slope, range) in slopes.into_iter().zip(ranges) {
                    let Some(gradient) =
                        surface.gradient(slope.along_u * cells.0, slope.along_v * cells.1)
                    else {
                        continue;
                    };
                    let steepness = gradient.x.hypot(gradient.y);
                    let held = if steepness > range {
                        range / steepness
                    } else {
                        1.0
                    };
                    // The colour a displacement moves, in device pixels along the gradient.
                    let moved = |by: Point| held * (gradient.x * by.x + gradient.y * by.y).abs();
                    let mixed = slope.cross.abs() + moved(surface.mixed) / (cells.0 * cells.1);
                    let (twice_u, twice_v) = surface.second;
                    most.0 = most
                        .0
                        .max(0.25 * (mixed + moved(twice_u) / (cells.0 * cells.0)));
                    most.1 = most
                        .1
                        .max(0.25 * (mixed + moved(twice_v) / (cells.1 * cells.1)));
                }
            }
        }
        most
    }

    /// Appends the triangles this patch is drawn as at `steps` divisions along each axis.
    ///
    /// # The order the triangles come out in is the clause's, not the loop's
    ///
    /// A patch may fold over itself, and §8.7.4.5.7 says which of the parameter points landing
    /// on one device point wins:
    ///
    /// > If more than one point ( u, v ) in parameter space is mapped to the same point in
    /// > device space, the point selected shall be the one with the largest value of v . If
    /// > multiple points have the same v , the one with the largest value of u shall be
    /// > selected.
    ///
    /// Every rasteriser here paints a mesh's triangles in the order they arrive, each
    /// overwriting what is under it, so *later in this vector* is *what the reader sees*. The
    /// precedence is therefore lexicographic in `(v, u)`, so `v` is the outer loop: the last
    /// cell written over any point is the one with the largest `v`, and among equal `v` the
    /// largest `u`. Nesting them the other way round answers with the largest `u` instead,
    /// which is the clause's *tie-breaker* promoted over its rule (ADR 0778).
    pub fn tessellate(&self, steps: PatchSteps, out: &mut Vec<Triangle>) {
        match &self.corners {
            PatchCorners::Colours(corners) => self.grid(
                steps,
                out,
                |u, v| bilinear_of(*corners, u, v, mix_colours),
                Corners::Colours,
            ),
            PatchCorners::Parameters(corners) => self.grid(
                steps,
                out,
                |u, v| bilinear_of(*corners, u, v, |a, b, t| a + (b - a) * t),
                Corners::Parameters,
            ),
            PatchCorners::Grid(lattice) => {
                self.grid(steps, out, |u, v| lattice.colour_at(u, v), Corners::Colours);
            }
        }
    }

    /// The whole of [`Self::tessellate`], written once for either thing a corner carries.
    #[expect(
        clippy::cast_precision_loss,
        reason = "a step index, bounded by MAX_PATCH_STEPS"
    )]
    fn grid<T: Copy>(
        &self,
        steps: PatchSteps,
        out: &mut Vec<Triangle>,
        value_at: impl Fn(f32, f32) -> T,
        wrap: impl Fn([T; 3]) -> Corners,
    ) {
        let (across, down) = (steps.across.max(1), steps.down.max(1));
        let ([left, right], [near, far]) = steps.sides;
        let stride = (down as usize).saturating_add(1);
        let cells = (across as usize).saturating_mul(down as usize);
        let mut points = Vec::with_capacity(stride.saturating_mul(stride));
        let mut values = Vec::with_capacity(points.capacity());
        for u_step in 0..=across {
            for v_step in 0..=down {
                let (u, v) = (u_step as f32 / across as f32, v_step as f32 / down as f32);
                // A point on a side stands on the side's own broken line, which the patch beside
                // this one draws too; a corner is on two and on the curve itself.
                points.push(if v_step == 0 {
                    piecewise(u_step, (across, left), |t| self.point_at(t, 0.0))
                } else if v_step == down {
                    piecewise(u_step, (across, right), |t| self.point_at(t, 1.0))
                } else if u_step == 0 {
                    piecewise(v_step, (down, near), |t| self.point_at(0.0, t))
                } else if u_step == across {
                    piecewise(v_step, (down, far), |t| self.point_at(1.0, t))
                } else {
                    self.point_at(u, v)
                });
                values.push(value_at(u, v));
            }
        }

        out.reserve(cells.saturating_mul(2));
        let at = |u: usize, v: usize| u.saturating_mul(stride).saturating_add(v);
        for v_step in 0..down as usize {
            for u_step in 0..across as usize {
                let (u_next, v_next) = (u_step.saturating_add(1), v_step.saturating_add(1));
                let (a, b, c, d) = (
                    at(u_step, v_step),
                    at(u_step, v_next),
                    at(u_next, v_step),
                    at(u_next, v_next),
                );
                let mut triangle = |x: usize, y: usize, z: usize| {
                    out.push(Triangle {
                        points: [points[x], points[y], points[z]],
                        corners: wrap([values[x], values[y], values[z]]),
                    });
                };
                triangle(a, b, c);
                triangle(b, d, c);
            }
        }
    }
}

/// §8.7.4.5.7's bilinear interpolation of four corners at `(u, v)`: `c1` at (0,0), `c2` at
/// (0,1), `c3` at (1,1) and `c4` at (1,0), matching the order the control points visit them.
fn bilinear_of<T: Copy>(corners: [T; 4], u: f32, v: f32, mix: impl Fn(T, T, f32) -> T) -> T {
    let top = mix(corners[0], corners[1], v);
    let bottom = mix(corners[3], corners[2], v);
    mix(top, bottom, u)
}

/// The point `step` steps of `steps` along the broken line that takes a curve in `pieces` straight
/// pieces, `at` giving the curve's own.
#[expect(
    clippy::cast_precision_loss,
    reason = "step counts, bounded by MAX_PATCH_STEPS"
)]
fn piecewise(step: u32, (steps, pieces): (u32, u32), at: impl Fn(f32) -> Point) -> Point {
    let (steps, pieces) = (steps.max(1), pieces.max(1));
    let along = step.saturating_mul(pieces);
    let piece = along.checked_div(steps).unwrap_or(0);
    let within = along.checked_rem(steps).unwrap_or(0);
    let from = at(piece as f32 / pieces as f32);
    if within == 0 {
        return from;
    }
    let to = at(piece.saturating_add(1) as f32 / pieces as f32);
    let share = within as f32 / steps as f32;
    Point::new(
        (to.x - from.x).mul_add(share, from.x),
        (to.y - from.y).mul_add(share, from.y),
    )
}

/// The four cubic Bernstein basis values at `t`.
fn bernstein(t: f32) -> [f32; 4] {
    let s = 1.0 - t;
    [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t]
}

/// The derivatives of the four cubic Bernstein basis values at `t`.
fn bernstein_slope(t: f32) -> [f32; 4] {
    let s = 1.0 - t;
    [
        -3.0 * s * s,
        3.0 * s * s - 6.0 * s * t,
        6.0 * s * t - 3.0 * t * t,
        3.0 * t * t,
    ]
}

/// The second derivatives of the four cubic Bernstein basis values at `t`.
fn bernstein_bend(t: f32) -> [f32; 4] {
    let s = 1.0 - t;
    [6.0 * s, 6.0 * t - 12.0 * s, 6.0 * s - 12.0 * t, 6.0 * t]
}

/// Most steps along either axis a patch whose share of [`MAX_PATCH_TRIANGLES`] is `budget`
/// triangles is drawn in.
///
/// Two triangles a cell, so the budget is a cap on each axis of the square that fits in it — the
/// same cap both ways, because a budget cannot say which axis deserves it.
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a triangle budget no larger than MAX_PATCH_TRIANGLES = 2^18, exact in an f64, whose \
              square root is at least one where it is narrowed"
)]
fn steps_within(budget: usize) -> u32 {
    let cap = ((budget / 2) as f64).sqrt();
    if cap >= 1.0 {
        (cap as u32).min(MAX_PATCH_STEPS)
    } else {
        1
    }
}

/// A type 6 or type 7 shading's patches, with the tolerance they are to be drawn to.
///
/// The pair travels together because neither half decides anything alone: a patch says what
/// surface to draw and §10.7.3's tolerance says how closely, and a backend that had the patches
/// and guessed the tolerance would be the fixed fineness this replaced, one level down.
#[derive(Debug, Clone, PartialEq)]
pub struct PatchMesh {
    /// The patches, in the order the stream states them — which is the order they are painted
    /// in, because §8.7.4.5.7 makes that the precedence between two that overlap.
    pub patches: Arc<[SurfacePatch]>,
    /// ISO 32000-2 §10.7.3's smoothness tolerance under the graphics state the shading was read
    /// in: "\[t]he allowable error (or tolerance) shall be expressed as a fraction of the range
    /// of the colour component, from 0.0 to 1.0."
    ///
    /// The value this tree actually answers to rather than the file's `/SM`, which is the same
    /// clause's other sentence — "\[e]ach output device may have internal limits on the maximum
    /// and minimum tolerances attainable" — applied once, where the ramp's own sampling is
    /// decided, so that a mesh and a ramp under one graphics state answer to one number.
    pub smoothness: f32,
}

impl PatchMesh {
    /// The triangles these patches are drawn as on the device `to_device` maps them onto.
    ///
    /// [`MAX_PATCH_TRIANGLES`] shared equally between the patches, each asked
    /// [`SurfacePatch::steps`] for its own fineness within that share.
    #[must_use]
    pub fn tessellate(&self, to_device: Transform) -> Vec<Triangle> {
        let budget = self.share();
        let mut out = Vec::new();
        for patch in self.patches.iter() {
            patch.tessellate(patch.steps(to_device, self.smoothness, budget), &mut out);
        }
        out
    }

    /// Each patch's equal share of [`MAX_PATCH_TRIANGLES`].
    fn share(&self) -> usize {
        MAX_PATCH_TRIANGLES
            .checked_div(self.patches.len())
            .unwrap_or(MAX_PATCH_TRIANGLES)
    }

    /// Whether a [`PatchCorners::Grid`] patch's share of [`MAX_PATCH_TRIANGLES`] is too small for
    /// one step in each of its lattice cells along an axis, so that [`SurfacePatch::steps`] draws
    /// it in cells that cross the lattice's, each linear across a boundary where the colours the
    /// interpreter converted change slope.
    ///
    /// A coarsening §10.7.3 licenses — "\[e]ach output device may have internal limits on the
    /// maximum and minimum tolerances attainable" — and one the patch's own rounding cannot
    /// avoid, so the mesh's reader reports it beside the refinement bounds it already reports. It
    /// depends on the number of patches and the lattices alone, never on the device, so it is
    /// answered once for every magnification the mesh is drawn at.
    #[must_use]
    pub fn outgrows_its_share(&self) -> bool {
        let cap = steps_within(self.share());
        self.patches.iter().any(|patch| match &patch.corners {
            PatchCorners::Grid(grid) => {
                let (across, down) = grid.cells();
                across.max(down) > cap
            }
            PatchCorners::Colours(_) | PatchCorners::Parameters(_) => false,
        })
    }

    /// Returns these patches with `map` applied to every colour they carry.
    ///
    /// A patch carrying §8.7.4.5.5's parameter carries no colour: its ramp does, and that is
    /// where [`Shading::with_colours`] maps it.
    #[must_use]
    fn with_colours(&self, map: &impl Fn(&Color) -> Color) -> Self {
        Self {
            patches: self
                .patches
                .iter()
                .map(|patch| SurfacePatch {
                    net: patch.net,
                    corners: match &patch.corners {
                        PatchCorners::Colours(corners) => {
                            PatchCorners::Colours(corners.map(|colour| map(&colour)))
                        }
                        PatchCorners::Grid(lattice) => PatchCorners::Grid(lattice.map(map)),
                        parameters @ PatchCorners::Parameters(_) => parameters.clone(),
                    },
                })
                .collect(),
            smoothness: self.smoothness,
        }
    }
}

impl Triangle {
    /// The smallest and largest of one coordinate over the three corners.
    #[expect(
        clippy::many_single_char_names,
        reason = "the clause's own notation for a triangle's corners"
    )]
    fn extent(points: [Point; 3], get: fn(&Point) -> f32) -> (f32, f32) {
        let [a, b, c] = points;
        let (p, q, r) = (get(&a), get(&b), get(&c));
        (p.min(q).min(r), p.max(q).max(r))
    }

    /// The columns of `placed` this triangle can mark, with [`Self::rows`]'s half pixel of
    /// margin: read by the paint and by [`mesh_demand`], so that what is counted is what is
    /// painted.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a device column index, bounded by the caller's extent"
    )]
    fn columns(&self, placed: Placed) -> Range<u32> {
        let (x0, x1) = Self::extent(self.points, |point| point.x);
        let first = ((x0 - 0.5).floor().max(0.0) as u32).saturating_sub(placed.left);
        let last =
            (((x1 + 0.5).ceil().max(0.0) as u32).saturating_sub(placed.left)).min(placed.span);
        first..last
    }

    /// The rows of `placed` this triangle can mark.
    ///
    /// Read twice — once to decide which bands a triangle belongs to and once by the band that
    /// paints it — so it is one function rather than two copies of the same rounding. Half a
    /// pixel of margin, because a pixel is sampled at its centre.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a device row index, bounded by the caller's extent"
    )]
    fn rows(&self, placed: Placed) -> Range<u32> {
        let (y0, y1) = Self::extent(self.points, |point| point.y);
        let first = ((y0 - 0.5).floor().max(0.0) as u32).saturating_sub(placed.top);
        let last =
            (((y1 + 0.5).ceil().max(0.0) as u32).saturating_sub(placed.top)).min(placed.rows);
        first..last
    }

    /// Paints this triangle into a device-resolution buffer by §8.7.4.5.5's interpolation.
    ///
    /// The buffer's first pixel is device `(left, top)`. A pixel belongs to the triangle when
    /// its *centre* does — no antialiasing and no partial coverage — which is what makes two
    /// triangles sharing an edge tile exactly: every sample falls on one side or the other,
    /// and a sample exactly on the edge is claimed by both, the later one winning. Gaps are
    /// what a mesh cannot have; a one-pixel overlap between two nearly equal colours is
    /// invisible, which is the same property the old subdivision relied on.
    ///
    /// The interpolation itself is barycentric, which is the linear interpolation the clause
    /// asks for written in the coordinates that make it one expression per channel — and what
    /// it is applied to is [`Corners`]: a colour per channel where the mesh states colours, and
    /// the *parameter* where it states a `/Function`, whose ramp is then read at the
    /// interpolated value. Doing it the other way round makes a nonlinear function's interior
    /// a straight line between two of its values.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "indices and coordinates of device pixels, bounded by the caller's extent"
    )]
    #[expect(
        clippy::many_single_char_names,
        reason = "the clause's own notation for a triangle and its barycentric weights"
    )]
    fn paint(&self, band: &mut Band<'_>, ramp: Option<&Ramp>, placed: Placed) {
        let [a, b, c] = self.points;
        // Twice the signed area. Zero means the three corners are collinear, so the triangle
        // covers nothing and has no interior to interpolate over.
        let area = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
        if area == 0.0 || !area.is_finite() {
            return;
        }

        let marks = self.rows(placed);
        let Placed {
            left, top, span, ..
        } = placed;
        // The box [`mesh_demand`] counts, which is what keeps the two the same loop.
        let Range {
            start: first_x,
            end: last_x,
        } = self.columns(placed);
        // The rows this triangle marks, cut to the band this call owns: a band holds a
        // contiguous run of the raster's rows and nothing else, so a triangle that reaches
        // past it is painted here for the part that is here and by another band for the rest.
        let first_y = marks.start.max(band.first);
        let last_y = marks.end.min(band.last);

        for row in first_y..last_y {
            let y = top.saturating_add(row) as f32 + 0.5;
            for column in first_x..last_x {
                let x = left.saturating_add(column) as f32 + 0.5;
                // Barycentric coordinates, scaled by `area` so no division is needed to test
                // the sign — and divided once each only for a pixel that is inside.
                let w0 = (b.x - x) * (c.y - y) - (c.x - x) * (b.y - y);
                let w1 = (c.x - x) * (a.y - y) - (a.x - x) * (c.y - y);
                let w2 = (a.x - x) * (b.y - y) - (b.x - x) * (a.y - y);
                let inside = if area > 0.0 {
                    w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0
                } else {
                    w0 <= 0.0 && w1 <= 0.0 && w2 <= 0.0
                };
                if !inside {
                    continue;
                }
                let (u, v, w) = (w0 / area, w1 / area, w2 / area);
                let colour = match self.corners {
                    Corners::Colours([ca, cb, cc]) => {
                        let mix = |get: fn(&Color) -> f32| {
                            (u * get(&ca) + v * get(&cb) + w * get(&cc)).clamp(0.0, 1.0)
                        };
                        Color {
                            r: mix(|colour| colour.r),
                            g: mix(|colour| colour.g),
                            b: mix(|colour| colour.b),
                            a: mix(|colour| colour.a),
                        }
                    }
                    // §8.7.4.5.5: the interpolation is on the parameter, and the function —
                    // sampled into the ramp — is what turns the *interpolated* value into a
                    // colour. `build` has refused a parametric mesh with no ramp.
                    Corners::Parameters([ta, tb, tc]) => match ramp {
                        Some(ramp) => ramp.colour_at(u * ta + v * tb + w * tc),
                        None => continue,
                    },
                };
                let at = ((row.saturating_sub(band.first) as usize)
                    .saturating_mul(span as usize)
                    .saturating_add(column as usize))
                .saturating_mul(4);
                let Some(pixel) = band.data.get_mut(at..at.saturating_add(4)) else {
                    continue;
                };
                for (slot, value) in pixel
                    .iter_mut()
                    .zip([colour.r, colour.g, colour.b, colour.a])
                {
                    // Rounded rather than truncated, so a corner's own colour round-trips.
                    *slot = (value.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{
        Corners, MAX_PATCH_GRID_CELLS, MAX_PATCH_STEPS, MESH_PARALLEL_FLOOR, MeshRaster,
        PatchCorners, PatchGrid, PatchMesh, PatchSteps, Placed, Ramp, Stop, SurfacePatch, Triangle,
        blend_parameter, on_the_line, rasterise, simplify,
    };
    use crate::{Color, Point, Transform};

    /// `simplify` as it reads without the uniform run: every middle asked of every candidate.
    #[expect(
        clippy::arithmetic_side_effects,
        clippy::indexing_slicing,
        reason = "indices below the length of the slice they index, in a test's reference"
    )]
    fn simplify_by_every_middle(stops: &[Stop]) -> Vec<Stop> {
        let Some(first) = stops.first().copied() else {
            return Vec::new();
        };
        let mut out = vec![first];
        let mut anchor = 0usize;
        let mut index = 1usize;
        while index < stops.len() {
            let mut end = index;
            while end + 1 < stops.len() {
                let next = end + 1;
                let (start, finish) = (stops[anchor], stops[next]);
                if !stops[anchor + 1..next]
                    .iter()
                    .all(|middle| on_the_line(start, finish, *middle))
                {
                    break;
                }
                end = next;
            }
            out.push(stops[end]);
            anchor = end;
            index = end + 1;
        }
        out
    }

    /// Bits, so that a NaN compares equal to itself and a negative zero differs from a positive.
    fn bits(stops: &[Stop]) -> Vec<[u32; 5]> {
        stops
            .iter()
            .map(|stop| {
                [
                    stop.at,
                    stop.colour.r,
                    stop.colour.g,
                    stop.colour.b,
                    stop.colour.a,
                ]
                .map(f32::to_bits)
            })
            .collect()
    }

    /// **A uniform run is the run every middle would have made, stop for stop and bit for bit**
    /// (ADR 1632): constant ramps, ramps that are constant and then are not, steps at one
    /// position, negative zeros, and the non-finite channels and positions the shortcut leaves to
    /// the arithmetic — over every length below twelve and a hundred pseudo-random choices of each.
    ///
    /// A colour drawn holds until the next is drawn, so a run of each of the six, the non-finite
    /// ones included, is common at those lengths; that, not the length, is what the shortcut's
    /// refusals are found by, and each figure is the least at which every one of them dropped
    /// still fails this test (ADR 8848).
    #[test]
    #[expect(
        clippy::indexing_slicing,
        reason = "a test's pseudo-random choices: a modulus of the colours' count indexes them"
    )]
    fn a_uniform_run_is_the_run_every_middle_would_have_made() {
        let colours = [
            Color {
                r: 0.25,
                g: 0.5,
                b: 0.75,
                a: 1.0,
            },
            Color {
                r: -0.0,
                g: 0.0,
                b: 0.0,
                a: 1.0,
            },
            Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 1.0,
            },
            Color {
                r: 0.25,
                g: 0.5,
                b: 0.75 + 1.0 / 1024.0,
                a: 1.0,
            },
            Color {
                r: f32::INFINITY,
                g: 0.0,
                b: 0.0,
                a: 1.0,
            },
            Color {
                r: f32::NAN,
                g: 0.0,
                b: 0.0,
                a: 1.0,
            },
        ];
        let mut seed = 0x2545_f491_u32;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        };
        for length in 0..12usize {
            for _ in 0..100 {
                let mut at = 0.0f32;
                let mut colour = colours[0];
                let stops: Vec<Stop> = (0..length)
                    .map(|_| {
                        let draw = next();
                        // Mostly the colour before, so that uniform runs are common; a repeated
                        // position now and then, which is a step; a NaN position rarely.
                        if draw % 4 == 0 {
                            colour = colours[(draw / 4) as usize % colours.len()];
                        }
                        if draw % 7 != 0 {
                            at += 1.0 / 64.0;
                        }
                        let position = if draw % 97 == 0 { f32::NAN } else { at };
                        Stop {
                            at: position,
                            colour,
                        }
                    })
                    .collect();
                assert_eq!(
                    bits(&simplify(&stops)),
                    bits(&simplify_by_every_middle(&stops)),
                    "{stops:?}"
                );
            }
        }
    }

    /// A wide interval of a stitching function among many narrow ones is sampled as finely as a
    /// ramp of one interval, and so meets §10.7.3's tolerance — "the allowable colour error
    /// between a shading approximated by piecewise linear interpolation and the true value of a
    /// (possibly nonlinear) shading function" — at the 1/256 [`Ramp::RESOLUTION`] stands for.
    ///
    /// A hundred bounds a thousandth apart, then one interval of nine tenths. Shared equally,
    /// that interval had three samples, and a quadratic across it is some thirteen levels off.
    #[test]
    fn a_wide_interval_among_narrow_ones_is_sampled_by_its_width() {
        #[expect(
            clippy::cast_precision_loss,
            reason = "an index below a thousand, which f32 holds exactly"
        )]
        let breaks: Vec<f32> = (1..=100).map(|index| index as f32 / 1_000.0).collect();
        let curve = |t: f32| Color::rgb(t * t, 0.0, 0.0);
        let ramp = Ramp::sample_across(&breaks, curve);
        #[expect(
            clippy::cast_precision_loss,
            reason = "an index below a thousand, which f32 holds exactly"
        )]
        let worst = (0..=900)
            .map(|index| 0.1 + index as f32 / 1_000.0)
            .map(|t| (ramp.colour_at(t).r - curve(t).r).abs())
            .fold(0.0_f32, f32::max);
        assert!(
            worst <= 1.0 / 256.0,
            "the wide interval is {} levels off",
            worst * 255.0
        );
        assert!(
            ramp.stops.len() <= Ramp::RESOLUTION + 3 * 101,
            "and the ramp stays near its resolution: {} stops",
            ramp.stops.len()
        );
    }

    /// A break makes a step, and a ramp without one averages across it.
    ///
    /// The function here is green below 0.5 and blue above it, which is what a type 3
    /// stitching function with two equal `/Bounds` states. Sampled evenly, the midpoint of the
    /// ramp is a blend of the two; sampled across the break, every position is one colour or
    /// the other and the two stops that share position 0.5 are what carry the jump.
    #[test]
    fn a_break_is_a_step_and_not_a_gradient() {
        let step = |t: f32| {
            if t < 0.5 {
                Color {
                    r: 0.0,
                    g: 1.0,
                    b: 0.0,
                    a: 1.0,
                }
            } else {
                Color {
                    r: 0.0,
                    g: 0.0,
                    b: 1.0,
                    a: 1.0,
                }
            }
        };

        let even = Ramp::sample(step);
        let across = Ramp::sample_across(&[0.5], step);

        // Just to one side of the break, an evenly sampled ramp is already part-way to the
        // other colour; a ramp with the break in it is not.
        let near = 0.5 - 0.001;
        assert!(
            even.colour_at(near).b > 0.05,
            "an even ramp bleeds blue below the step: {:?}",
            even.colour_at(near)
        );
        assert!(
            across.colour_at(near).b < 0.001,
            "a ramp sampled across the break does not: {:?}",
            across.colour_at(near)
        );
        assert!(across.colour_at(0.5 + 0.001).g < 0.001);

        // Two stops share the break's position, which is what a gradient needs to draw a step.
        let at_break = across
            .stops
            .iter()
            .filter(|stop| (stop.at - 0.5).abs() < 1e-6)
            .count();
        assert_eq!(at_break, 2, "the step is two stops at one position");
    }

    /// A ramp with no breaks spans the whole interval, and a straight one is two stops.
    ///
    /// The length assertion used to be `RESOLUTION`, which was a statement about how the ramp
    /// is *built* rather than about what it says. `simplify` drops every stop a rasteriser
    /// would have computed anyway, so a linear function — every `/FunctionType 2` with `/N 1`,
    /// which is most shadings in most documents — comes out as its two endpoints. That is the
    /// whole of ADR 0068, seen from the smallest possible case.
    #[test]
    fn an_unbroken_ramp_spans_the_whole_interval() {
        let ramp = Ramp::sample(|t| Color {
            r: t,
            g: t,
            b: t,
            a: 1.0,
        });
        assert_eq!(ramp.stops.len(), 2, "a straight line needs its two ends");
        assert!(
            ramp.stops
                .first()
                .is_some_and(|stop| stop.at.abs() < f32::EPSILON)
        );
        assert!(
            ramp.stops
                .last()
                .is_some_and(|stop| (stop.at - 1.0).abs() < f32::EPSILON)
        );
        assert!((ramp.colour_at(0.5).r - 0.5).abs() < 0.01);
    }

    /// A right triangle covering the top-left twenty pixels, with the given corners.
    fn triangle(corners: Corners) -> Triangle {
        Triangle {
            points: [
                Point::new(0.0, 0.0),
                Point::new(20.0, 0.0),
                Point::new(0.0, 20.0),
            ],
            corners,
        }
    }

    /// The colour of one device pixel of a rasterised mesh, as `(r, g, b, a)`.
    ///
    /// The raster's own origin is subtracted, so the coordinates are the target's.
    fn pixel(raster: &MeshRaster, x: u32, y: u32) -> (u8, u8, u8, u8) {
        let column = x.saturating_sub(u32::try_from(raster.left).unwrap_or(0));
        let row = y.saturating_sub(u32::try_from(raster.top).unwrap_or(0));
        let at = (row
            .saturating_mul(raster.image.width)
            .saturating_add(column) as usize)
            .saturating_mul(4);
        let bytes = raster
            .image
            .data
            .get(at..at.saturating_add(4))
            .expect("in the raster");
        (bytes[0], bytes[1], bytes[2], bytes[3])
    }

    /// The pixel both mesh tests read, and the parameter the clause's interpolation gives it.
    ///
    /// Device pixel (10, 0) is sampled at its centre, (10.5, 0.5). In the triangle
    /// `(0,0), (20,0), (0,20)` that is barycentric `(0.45, 0.525, 0.025)`, so a corner set of
    /// `t = 0, 1, 0` interpolates to **0.525** there. Written down rather than assumed,
    /// because a test that takes its expected value from the code under test measures nothing.
    const PARAMETER: f32 = 0.525;

    /// A fraction of full scale as the eight-bit level [`Triangle::paint`] writes for it.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "test code: the argument is a fraction of full scale, so the rounded product \
                  is in 0..=255"
    )]
    fn level(fraction: f32) -> u8 {
        (fraction * 255.0).round() as u8
    }

    /// ISO 32000-2 §8.7.4.5.5's order: interpolate the parameter, *then* call the function.
    ///
    /// The ramp here is the square law `t²` in red, which is the simplest function that tells
    /// the two orders apart: it is the clause's answer squared where the other order's is
    /// linear. At [`PARAMETER`] the clause gives `0.525² = 0.2756` of full red — 70 — and
    /// evaluating the function at the corners first and interpolating the *colours* gives
    /// `0.525 × 1 = 0.525` — 134, which is what the next test measures on the same geometry.
    /// Both are plausible pictures and only one is the clause's.
    #[test]
    fn a_parametric_mesh_interpolates_the_parameter_and_not_the_colour() {
        let ramp = Ramp::sample(|t| Color::rgb(t * t, 0.0, 0.0));
        let mesh = [triangle(Corners::Parameters([0.0, 1.0, 0.0]))];
        let raster = MeshRaster::build(&mesh, None, Some(&ramp), Transform::IDENTITY, 32, 32)
            .expect("within the mesh budget")
            .expect("the mesh covers pixels");

        let (red, _, _, alpha) = pixel(&raster, 10, 0);
        assert_eq!(alpha, 255, "the mesh paints this pixel");
        let expected = level(PARAMETER * PARAMETER);
        assert!(
            red.abs_diff(expected) <= 1,
            "§8.7.4.5.5 puts the ramp at the interpolated parameter here, which is {expected}; \
             interpolating the corner colours would give 134. Got {red}"
        );
    }

    /// The same geometry with the function already applied at its corners is the picture the
    /// clause does *not* ask for, and this pins the difference rather than assuming it.
    #[test]
    fn interpolating_the_corner_colours_is_a_different_picture() {
        let mesh = [triangle(Corners::Colours([
            Color::rgb(0.0, 0.0, 0.0),
            Color::rgb(1.0, 0.0, 0.0),
            Color::rgb(0.0, 0.0, 0.0),
        ]))];
        let raster = MeshRaster::build(&mesh, None, None, Transform::IDENTITY, 32, 32)
            .expect("within the mesh budget")
            .expect("it covers pixels");
        let (red, _, _, _) = pixel(&raster, 10, 0);
        let expected = level(PARAMETER);
        assert!(
            red.abs_diff(expected) <= 1,
            "a colour mesh interpolates the colours, which is {expected} of full red: {red}"
        );
    }

    /// 2478-E02: a mesh repeating one large triangle costs its count times its box, which no
    /// bound on the count holds. Over a 4096 by 4096 target each copy's box is 2^24 centres, so
    /// 256 copies — a thousandth of the [`super::MAX_PATCH_TRIANGLES`] that
    /// `pdf_colour::mesh::MAX_TRIANGLES` also is — pass [`super::MAX_MESH_POINT_TESTS`] and 255 do
    /// not; the 256 are counted from their boxes and refused before one is painted, by name and by
    /// number, through both the mesh's own raster and the washed one a `/Background` takes. A
    /// thousand of the same over a 1000 by 1000 target are within the bound, and a thousand are
    /// drawn as they always were.
    ///
    /// "Before painting" is a count, not a time: the refusal's `demanded` is the sum
    /// [`super::mesh_demand`] takes over the boxes — each box's clipped area plus one visit per
    /// triangle — which a build that had painted first would have no reason to report. The
    /// thousand are painted on a 4 by 4 raster, under [`MESH_PARALLEL_FLOOR`], so the claim is
    /// proved by the serial walk and the test needs no pool, which keeps it under Miri (ADR
    /// 0450): the division's own equivalence is `both_arms_of_the_division_paint_the_same_bytes`'s
    /// claim. Every figure is the least that states its claim, because each copy placed and each
    /// centre tested is interpreted there (ADR 8821).
    #[test]
    fn a_mesh_whose_boxes_pass_the_budget_is_refused_before_it_is_painted() {
        let big = Triangle {
            points: [
                Point { x: 0.0, y: 0.0 },
                Point {
                    x: 10_000.0,
                    y: 0.0,
                },
                Point {
                    x: 0.0,
                    y: 10_000.0,
                },
            ],
            corners: Corners::Colours([Color::rgb(1.0, 0.0, 0.0); 3]),
        };
        // Each copy's box is clipped to the 4096 by 4096 target and visited once.
        let per_copy = (1_u64 << 24) + 1;
        let copies = super::MAX_MESH_POINT_TESTS / per_copy + 1;
        assert_eq!(copies, 256, "2^32 centres are 2^8 boxes of 2^24");
        let mesh = vec![big; 256];
        let (_, fewer) = mesh.split_last().expect("the mesh holds its copies");
        assert!(
            super::admit_mesh(super::mesh_demand(fewer, Placed::new(0, 0, 4096, 4096), 1)).is_ok(),
            "one copy fewer is within the budget, so the count is the least the claim needs"
        );
        let refused = MeshRaster::build(&mesh, None, None, Transform::IDENTITY, 4096, 4096);
        let counted = copies * per_copy;
        assert!(
            matches!(
                refused,
                Err(crate::BackendError::MeshTooCostly { demanded, limit })
                    if demanded == counted && limit == super::MAX_MESH_POINT_TESTS
            ),
            "refused by name, at the count of its boxes: {:?}",
            refused.as_ref().err()
        );
        let washed = super::Shading {
            kind: Arc::new(super::ShadingKind::Mesh {
                triangles: Arc::from(mesh),
                patches: None,
                ramp: None,
            }),
            transform: Transform::IDENTITY,
            background: Some(Color::rgb(0.0, 0.0, 1.0)),
            anti_alias: false,
        };
        assert!(matches!(
            super::ShadingRaster::build(
                &washed,
                Transform::IDENTITY,
                (0, 0, 4096, 4096),
                (4096, 4096)
            ),
            Err(crate::BackendError::MeshTooCostly { .. })
        ));
        let thousand = vec![big; 1000];
        assert!(
            super::admit_mesh(super::mesh_demand(
                &thousand,
                Placed::new(0, 0, 1000, 1000),
                1
            ))
            .is_ok(),
            "a thousand boxes over a 1000 by 1000 target are within the budget"
        );
        let small = Placed::new(0, 0, 4, 4);
        assert!(
            u64::from(small.span) * u64::from(small.rows) < MESH_PARALLEL_FLOOR,
            "the drawn case is one the shipped path walks serially"
        );
        let raster = MeshRaster::build(&thousand, None, None, Transform::IDENTITY, 4, 4)
            .expect("a thousand boxes are within the budget")
            .expect("the mesh covers the target");
        assert_eq!(pixel(&raster, 2, 2), (255, 0, 0, 255));
    }

    /// A parametric mesh with no ramp is not a mesh whose colours can be known, and painting
    /// the parameters as though they were colours is the plausible answer trap 5 forbids.
    #[test]
    fn a_parametric_mesh_without_its_ramp_is_refused() {
        let mesh = [triangle(Corners::Parameters([0.0, 1.0, 0.0]))];
        assert!(
            MeshRaster::build(&mesh, None, None, Transform::IDENTITY, 32, 32)
                .expect("within the mesh budget")
                .is_none()
        );
    }

    /// A raster built within a region of the grid is the raster of the whole grid there, pixel for
    /// pixel, and is placed on the grid rather than at the region's origin: a pixel is the
    /// triangle holding its own centre, which the region does not move (ADR 2167). The corners
    /// are thirds and sevenths of a pixel, so no centre lies on an edge by a dyadic accident.
    #[test]
    fn a_raster_within_a_region_is_the_whole_raster_there() {
        let corner = |x: f32, y: f32, colour: Color| (Point::new(x, y), colour);
        let mesh: Vec<Triangle> = [
            [
                corner(1.0 / 3.0, 2.0 / 7.0, Color::rgb(1.0, 0.0, 0.0)),
                corner(29.0 + 2.0 / 3.0, 3.0 / 7.0, Color::rgb(0.0, 1.0, 0.0)),
                corner(4.0 / 3.0, 27.0 + 1.0 / 7.0, Color::rgb(0.0, 0.0, 1.0)),
            ],
            [
                corner(29.0 + 2.0 / 3.0, 3.0 / 7.0, Color::rgb(0.0, 1.0, 0.0)),
                corner(
                    30.0 + 1.0 / 3.0,
                    28.0 + 5.0 / 7.0,
                    Color::rgb(1.0, 1.0, 0.0),
                ),
                corner(4.0 / 3.0, 27.0 + 1.0 / 7.0, Color::rgb(0.0, 0.0, 1.0)),
            ],
        ]
        .into_iter()
        .map(|points| Triangle {
            points: points.map(|(point, _)| point),
            corners: Corners::Colours(points.map(|(_, colour)| colour)),
        })
        .collect();
        let whole = MeshRaster::build(&mesh, None, None, Transform::IDENTITY, 32, 32)
            .expect("within the mesh budget")
            .expect("the mesh covers the target");
        let within = (5, 7, 21, 26);
        let part = MeshRaster::build_within(&mesh, None, None, Transform::IDENTITY, within)
            .expect("within the mesh budget")
            .expect("the mesh covers the region");
        assert_eq!(
            (part.left, part.top, part.image.width, part.image.height),
            (5, 7, 16, 19),
            "the raster is the region, placed on the grid"
        );
        for y in within.1..within.3 {
            for x in within.0..within.2 {
                assert_eq!(pixel(&part, x, y), pixel(&whole, x, y), "pixel ({x}, {y})");
            }
        }
    }

    /// §10.7.3's smoothness tolerance moves the sampling in one direction only.
    ///
    /// The clause states a *maximum* error and says "each output device may have internal
    /// limits", so a request coarser than this device's own is met by keeping ours — a
    /// tolerance is not an instruction to be less accurate. A finer one is honoured, which
    /// is what 5 corpus documents asking for 0.002 were not getting.
    #[test]
    fn a_smoothness_tolerance_only_ever_asks_for_more_samples() {
        assert_eq!(Ramp::resolution_for(None), Ramp::RESOLUTION);
        assert_eq!(
            Ramp::resolution_for(Some(0.02)),
            Ramp::RESOLUTION,
            "coarser than this device draws is met by drawing finer"
        );
        assert_eq!(
            Ramp::resolution_for(Some(0.002)),
            500,
            "finer is honoured, at the reciprocal the clause defines"
        );
        assert_eq!(
            Ramp::resolution_for(Some(1e-9)),
            Ramp::MAX_RESOLUTION,
            "and bounded, because the clause permits an internal limit"
        );
        for absurd in [Some(0.0), Some(-1.0), Some(6.0), Some(f32::NAN)] {
            assert_eq!(
                Ramp::resolution_for(absurd),
                Ramp::RESOLUTION,
                "Table 57 makes it a fraction; {absurd:?} is not one"
            );
        }
    }

    /// A finer tolerance reaches the stops only where the function has detail to find.
    ///
    /// This is the interaction between §10.7.3 and ADR 0068, and it is worth pinning because
    /// it is not obvious: `simplify` drops every stop that lies within half an eight-bit
    /// level of the line its neighbours draw, so sampling a *smooth* function a thousand
    /// times yields the same stops as sampling it 256 times — the extra samples land on the
    /// curve the survivors already describe. What a finer tolerance buys is a feature
    /// narrower than the default sampling, which is exactly what it is for: a type 0
    /// function with thousands of samples, or a stitching function with narrow sub-domains.
    #[test]
    fn a_finer_tolerance_reaches_the_stops_only_where_there_is_detail_to_find() {
        // A ramp that changes direction 400 times: features far narrower than 1/256.
        let detailed = |t: f32| Color::rgb((t * 400.0).sin().mul_add(0.5, 0.5), 0.0, 0.0);
        let coarse = Ramp::sample_across_at(Ramp::RESOLUTION, &[], detailed);
        let fine = Ramp::sample_across_at(2000, &[], detailed);
        assert!(
            fine.stops.len() > coarse.stops.len(),
            "detail below the default sampling is what a finer tolerance recovers: {} \
             against {}",
            fine.stops.len(),
            coarse.stops.len()
        );

        let smooth = |t: f32| Color::rgb(t * t * t, 0.0, 0.0);
        assert_eq!(
            Ramp::sample_across_at(2000, &[], smooth).stops.len(),
            Ramp::sample_across_at(Ramp::RESOLUTION, &[], smooth)
                .stops
                .len(),
            "and a smooth curve is already described to within half a level"
        );
    }
    /// §8.7.4.5.4's worked case, at the point the clause's own rule decides.
    ///
    /// `radial_gradients.pdf`'s cell states `/Coords [511 489 25 431 489 60]` and
    /// `/Extend [true false]`, so `c(s) = (511 − 80s, 489)` and `r(s) = 25 + 35s`: the
    /// centres are 80 apart and the radii differ by 35, which is NOTE 3's cone rather than a
    /// sphere. Take **P = (431, 489)**, the centre of the ending circle. `|P − c(s)| = 80|s − 1|`
    /// and `r(s) = 25 + 35s`, so the blend circles through P are at s = 0.478 and s = 2.333.
    ///
    /// The greater root is out of range and `/Extend[1]` is false, so it is not a circle at
    /// all — and the clause's "greatest value of s" is then the other one. A two-point conical
    /// gradient has no way to say that, which is why the point is painted here rather than left
    /// with nothing.
    #[test]
    fn the_greatest_root_a_cone_admits_is_not_always_the_greater_root() {
        let (start, end) = (Point { x: 511.0, y: 489.0 }, Point { x: 431.0, y: 489.0 });
        let s = blend_parameter(end, start, 25.0, end, 60.0, (true, false))
            .expect("the lower root is admissible and paints the point");
        assert!(
            (s - 0.478_260_9).abs() < 1e-4,
            "the clause's arithmetic gives 0.478, not {s}"
        );

        // And with the upper end extended, the greater root wins — same geometry, same point.
        let extended = blend_parameter(end, start, 25.0, end, 60.0, (true, true))
            .expect("both roots are admissible now");
        assert!(
            (extended - 2.333_333).abs() < 1e-4,
            "the greater root is 2.333, not {extended}"
        );
    }

    /// A point no blend circle passes through is unpainted, which is not the end colour.
    ///
    /// Two concentric circles of radius 10 and 20 with neither end extended paint the annulus
    /// and nothing else: the centre lies on no circle of the family, and §8.7.4.5.4 gives it
    /// no colour rather than the starting one.
    #[test]
    fn a_point_outside_every_admissible_circle_is_left_unpainted() {
        let centre = Point { x: 0.0, y: 0.0 };
        assert_eq!(
            blend_parameter(centre, centre, 10.0, centre, 20.0, (false, false)),
            None,
            "the centre is inside the starting circle and on none of them"
        );
        assert_eq!(
            blend_parameter(
                Point { x: 30.0, y: 0.0 },
                centre,
                10.0,
                centre,
                20.0,
                (false, false)
            ),
            None,
            "and so is a point beyond the ending circle"
        );
        let inside = blend_parameter(centre, centre, 10.0, centre, 20.0, (true, false))
            .expect("extending the smaller end reaches r(s) = 0 at s = −1");
        assert!(
            (inside - (-1.0)).abs() < 1e-5,
            "r(s) = 10 + 10s is zero at s = −1, not at {inside}"
        );
    }

    /// The clause's own proviso: both radii zero means the upper end does not extend.
    ///
    /// "[T]he shading shall be extended beyond the defined ending circle to s values greater
    /// than 1.0 unless radii r 0 and r 1 in the Coords array are both zero". A family of
    /// circles of radius zero has no interior at any s, so nothing is painted anywhere — which
    /// is what the proviso exists to prevent a processor from extending forever.
    #[test]
    fn a_family_of_zero_radius_circles_paints_nothing() {
        let start = Point { x: 0.0, y: 0.0 };
        let end = Point { x: 100.0, y: 0.0 };
        for point in [start, end, Point { x: 50.0, y: 0.0 }] {
            assert_eq!(
                blend_parameter(point, start, 0.0, end, 0.0, (true, true)),
                None,
                "no circle of the family has an interior"
            );
        }
    }

    /// Two identical circles make one blend circle for every `s`, an infinitely narrow ring
    /// (§8.7.4.5.4), so the shading covers no area under any `/Extend`, and both the exact
    /// evaluation and [`super::Shading::paints_nothing`] say so. The controls are the same
    /// circle's neighbours: a second circle one unit away, or one unit larger, is a family with
    /// an interior.
    #[test]
    fn two_identical_circles_paint_nothing_under_every_extension() {
        let centre = Point { x: 50.0, y: 50.0 };
        let radial = |end: Point, end_radius: f32, extend: (bool, bool)| super::Shading {
            kind: Arc::new(super::ShadingKind::Radial {
                start: centre,
                start_radius: 20.0,
                end,
                end_radius,
                ramp: step(),
                extend,
            }),
            transform: Transform::IDENTITY,
            background: None,
            anti_alias: false,
        };
        for extend in [(false, false), (true, false), (false, true), (true, true)] {
            assert!(radial(centre, 20.0, extend).paints_nothing(), "{extend:?}");
            for point in [centre, Point { x: 70.0, y: 50.0 }, Point { x: 5.0, y: 5.0 }] {
                assert_eq!(
                    blend_parameter(point, centre, 20.0, centre, 20.0, extend),
                    None,
                    "{point:?} under {extend:?}"
                );
            }
            assert!(!radial(Point { x: 51.0, y: 50.0 }, 20.0, extend).paints_nothing());
            assert!(!radial(centre, 21.0, extend).paints_nothing());
        }
    }

    /// A radius the family never reaches is not admissible, however the extension is set.
    ///
    /// NOTE 1: "[i]f the shading is extended at the smaller end, the family of blend circles
    /// continues as far as that value of s for which the radius of the blend circle r(s) = 0."
    /// So an extension downwards stops there rather than running on into negative radii, and a
    /// root beyond it is not a circle.
    #[test]
    fn a_root_with_a_negative_radius_is_not_a_circle() {
        // c(s) = (0, 0) for all s, r(s) = 20 + 20s: zero at s = −1, negative below.
        let centre = Point { x: 0.0, y: 0.0 };
        let far = Point { x: 200.0, y: 0.0 };
        // |P − c| = 200 needs r(s) = 200, so s = 9 — admissible only when the upper end does.
        assert_eq!(
            blend_parameter(far, centre, 20.0, centre, 40.0, (true, false)),
            None
        );
        let s = blend_parameter(far, centre, 20.0, centre, 40.0, (true, true))
            .expect("extended, the family reaches it");
        assert!(
            (s - 9.0).abs() < 1e-4,
            "r(s) = 20 + 20s is 200 at s = 9, not {s}"
        );
    }

    /// The degenerate case where the quadratic is a line, and it is geometry rather than noise.
    ///
    /// When the centres are exactly `|r1 − r0|` apart the two circles are internally tangent,
    /// the `s²` coefficient vanishes and one root has gone to infinity. The remaining root is
    /// the answer and must not be discarded: this is the shape of a cone whose apex is on the
    /// axis, and `radial_gradients.pdf` has cells of it.
    #[test]
    fn internally_tangent_circles_leave_one_root_and_it_is_used() {
        let start = Point { x: 0.0, y: 0.0 };
        let end = Point { x: 10.0, y: 0.0 };
        // |c1 − c0| = 10 and r1 − r0 = 10, so a = 0 exactly.
        let s = blend_parameter(
            Point { x: 10.0, y: 0.0 },
            start,
            10.0,
            end,
            20.0,
            (true, true),
        )
        .expect("the linear root is the answer");
        // |P − c(s)| = 10|s − 1| = r(s) = 10 + 10s gives s = 0.
        assert!(s.abs() < 1e-5, "the one root is 0, not {s}");
    }

    /// Circles whose decimals touch are tangent, whichever way their rounding to `f32` leaves the
    /// `s²` coefficient (ADR 9947).
    ///
    /// Each pair's centres are as far apart as its radii differ, and the blend circle of parameter
    /// `s` crosses the line of centres at the shared point and at `c(s) + r(s)`. With the coefficient
    /// a little above zero the root that has gone to infinity would be a circle of enormous radius,
    /// and `/Extend` would have the whole inside painted in the ending circle's colour.
    #[test]
    fn circles_that_touch_as_written_blend_whatever_their_rounding() {
        for (x0, r0, x1, r1) in [
            (378.68, 0.06, 443.22, 64.6),
            (420.43, 0.92, 442.97, 23.46),
            (214.98, 12.66, 237.88, 35.56),
            (300.1, 20.0, 340.1, 60.0),
        ] {
            let (start, end) = (Point { x: x0, y: 50.0 }, Point { x: x1, y: 50.0 });
            for s in [0.1_f32, 0.5, 0.9] {
                let across = (x0 + s * (x1 - x0)) + (r0 + s * (r1 - r0));
                let point = Point { x: across, y: 50.0 };
                let found = blend_parameter(point, start, r0, end, r1, (true, true))
                    .expect("a circle passes through the point");
                assert!(
                    (found - s).abs() < 1e-4,
                    "{x0} {r0} {x1} {r1}: {found} for {s}"
                );
            }
            // Past the shared point lies no circle of the family, extended or not.
            let outside = Point {
                x: x0 - r0 - 5.0,
                y: 50.0,
            };
            assert_eq!(
                blend_parameter(outside, start, r0, end, r1, (true, true)),
                None,
                "{x0} {r0} {x1} {r1}"
            );
        }
    }

    /// Ramp positions come from the parameter clamped, because extension paints an end colour.
    ///
    /// "Blend circles extending beyond the starting circle shall be painted in the same colour
    /// defined by the shading dictionary's Function entry for the starting circle (t = t0,
    /// s = 0.0)." So a negative parameter is a real circle painted with the first colour, not a
    /// circle painted with an extrapolated one — which is what the clamp in
    /// [`super::RadialRaster::build`] states and what this checks the ramp agrees with.
    #[test]
    fn an_extended_circle_carries_the_end_colour_rather_than_an_extrapolated_one() {
        let ramp = Ramp::sample(|t| Color::rgb(t, 0.0, 0.0));
        assert_eq!(
            ramp.colour_at((-3.0f32).clamp(0.0, 1.0)),
            ramp.colour_at(0.0)
        );
        assert_eq!(ramp.colour_at(7.0f32.clamp(0.0, 1.0)), ramp.colour_at(1.0));
    }

    /// A patch whose boundary is a straight, evenly spaced net, so its second differences are
    /// zero and its corners carry one colour.
    fn flat_patch() -> SurfacePatch {
        let net = std::array::from_fn(|u| {
            std::array::from_fn(|v| {
                #[expect(clippy::cast_precision_loss, reason = "two indices below four")]
                Point::new(v as f32 * 30.0, u as f32 * 30.0)
            })
        });
        SurfacePatch {
            net,
            corners: PatchCorners::Colours([Color::BLACK; 4]),
        }
    }

    /// The same patch with one control point pulled out of the plane, which gives the net a
    /// second difference to measure.
    fn curved_patch() -> SurfacePatch {
        let mut patch = flat_patch();
        patch.net[1][1] = Point::new(30.0, 120.0);
        patch
    }

    /// A patch flat in geometry and constant in colour needs no subdivision at all.
    ///
    /// Both derivations answer zero, so ISO 32000-2 §8.7.4.5.7's surface *is* the two triangles
    /// of its own corners, and drawing more of them would be work with no picture behind it —
    /// which is what a fixed fineness spends on every patch of every mesh.
    #[test]
    fn a_flat_patch_of_one_colour_is_two_triangles() {
        let patch = flat_patch();
        assert_eq!(
            patch.steps(Transform::IDENTITY, 1.0 / 256.0, 4096),
            PatchSteps::even(1, 1)
        );
        let mut out = Vec::new();
        patch.tessellate(PatchSteps::even(1, 1), &mut out);
        assert_eq!(out.len(), 2);
    }

    /// The fineness follows the device, which is the whole of why the patch travels.
    ///
    /// §10.7.2 measures the silhouette "in device pixels", so a patch drawn four times larger
    /// is four times further from its own chords and needs twice the steps — the square root
    /// the derivation states. A tessellation chosen where the shading is *read* cannot see
    /// this, because the display list is rasterised at any magnification without being
    /// interpreted again.
    #[test]
    fn a_patch_drawn_larger_is_subdivided_finer() {
        let patch = curved_patch();
        let at = |scale: f32| {
            patch
                .steps(
                    Transform::new(scale, 0.0, 0.0, scale, 0.0, 0.0),
                    1.0 / 256.0,
                    1 << 16,
                )
                .across
        };
        let (one, four) = (at(1.0), at(4.0));
        assert!(one > 1, "a curved patch needs more than one step: {one}");
        // Twice, to the rounding up that a whole number of steps costs either end.
        assert!(
            four.abs_diff(one * 2) <= 1,
            "four times the scale is twice the steps: {one} at 1x, {four} at 4x"
        );
    }

    /// §10.7.3's tolerance decides the colour half, and it is a *fraction of the component
    /// range* rather than a length: the same patch at the same scale is subdivided further
    /// when the graphics state asks for less colour error.
    ///
    /// The corners here carry the largest bilinear cross term two colours can make — black and
    /// white at opposite corners — which is the quantity two triangles of a cell cannot
    /// reproduce.
    #[test]
    fn a_tighter_smoothness_subdivides_a_patchs_colour_further() {
        let patch = SurfacePatch {
            net: flat_patch().net,
            corners: PatchCorners::Colours([
                Color::BLACK,
                Color::WHITE,
                Color::BLACK,
                Color::WHITE,
            ]),
        };
        let at = |smoothness: f32| patch.steps(Transform::IDENTITY, smoothness, 1 << 16).across;
        let (coarse, fine) = (at(0.1), at(1.0 / 4096.0));
        assert!(
            fine > coarse,
            "a tolerance of 1/4096 asks for more than one of 0.1: {fine} against {coarse}"
        );
    }

    /// A four-sided patch with straight sides, evenly controlled: the bilinear surface over its
    /// corners at `(u, v)` of (0,0), (0,1), (1,1) and (1,0).
    fn straight_patch(corners: [Point; 4], carried: PatchCorners) -> SurfacePatch {
        let [p1, p2, p3, p4] = corners;
        let mix = |a: Point, b: Point, t: f32| {
            Point::new((b.x - a.x).mul_add(t, a.x), (b.y - a.y).mul_add(t, a.y))
        };
        let third = [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0];
        SurfacePatch {
            net: third.map(|u| third.map(|v| mix(mix(p1, p2, v), mix(p4, p3, v), u))),
            corners: carried,
        }
    }

    /// The red the last of `triangles` to hold `at` shows there, which is what every rasteriser
    /// here paints.
    fn red_at(triangles: &[Triangle], at: Point) -> Option<f32> {
        triangles.iter().rev().find_map(|triangle| {
            let [p1, p2, p3] = triangle.points;
            let Corners::Colours([c1, c2, c3]) = triangle.corners else {
                return None;
            };
            let side =
                |a: Point, b: Point| (a.x - at.x) * (b.y - at.y) - (b.x - at.x) * (a.y - at.y);
            let (w1, w2, w3) = (side(p2, p3), side(p3, p1), side(p1, p2));
            let area = w1 + w2 + w3;
            let share = [w1, w2, w3].map(|weight| weight / area);
            (area != 0.0 && share.iter().all(|weight| *weight >= -1e-5))
                .then(|| share[0] * c1.r + share[1] * c2.r + share[2] * c3.r)
        })
    }

    /// A tapered patch's colour is the clause's across it, to §10.7.3's tolerance.
    ///
    /// ISO 32000-2 §8.7.4.5.7 maps the unit square on to the patch and colours it by bilinear
    /// interpolation in `(u, v)`. This trapezoid's sides are straight and evenly controlled, so
    /// a point at height `60v` lies on a row running from `40v` to `100 - 40v`; the colour is
    /// `u`, so at `(70, 30)`, where `v` is a half and the row runs from 20 to 80, it is
    /// 50/60 = 0.8333. Two triangles split along the diagonal give 0.5 there.
    #[test]
    fn a_tapered_patchs_colour_is_the_clauses_across_it() {
        let taper = straight_patch(
            [
                Point::new(0.0, 0.0),
                Point::new(40.0, 60.0),
                Point::new(60.0, 60.0),
                Point::new(100.0, 0.0),
            ],
            PatchCorners::Colours([Color::BLACK, Color::BLACK, Color::WHITE, Color::WHITE]),
        );
        let tolerance = 1.0 / 256.0;
        for scale in [1.0_f32, 0.1, 5.0] {
            let to_device = Transform::scale(scale, scale);
            let mut triangles = Vec::new();
            taper.tessellate(taper.steps(to_device, tolerance, 1 << 16), &mut triangles);
            for (u, v) in [
                (5.0 / 6.0, 0.5),
                (0.5, 0.5),
                (0.3, 0.9),
                (0.52, 0.97),
                (0.9, 0.1),
                (0.03, 0.35),
            ] {
                let at = taper.point_at(u, v);
                let red = red_at(&triangles, at).expect("a point of the patch is covered");
                assert!(
                    (red - u).abs() <= tolerance,
                    "at {scale}x, (u, v) = ({u}, {v}) is at {at:?} and shows {red}"
                );
            }
        }
    }

    /// A patch is given no triangle its surface and its colours do not need.
    ///
    /// A parallelogram evenly controlled is an affine image of the unit square, so a colour with
    /// no cross term is affine on it and two triangles draw it exactly. So is the trapezoid
    /// coloured along its height: the taper moves a point along the row, and the colour is the
    /// same all along the row.
    #[test]
    fn an_affine_colour_takes_two_triangles() {
        let along_u =
            || PatchCorners::Colours([Color::BLACK, Color::BLACK, Color::WHITE, Color::WHITE]);
        let along_v =
            || PatchCorners::Colours([Color::BLACK, Color::WHITE, Color::WHITE, Color::BLACK]);
        let leaning = [
            Point::new(0.0, 0.0),
            Point::new(20.0, 60.0),
            Point::new(120.0, 60.0),
            Point::new(100.0, 0.0),
        ];
        let taper = [
            Point::new(0.0, 0.0),
            Point::new(40.0, 60.0),
            Point::new(60.0, 60.0),
            Point::new(100.0, 0.0),
        ];
        for (corners, carried) in [
            (leaning, along_u()),
            (leaning, along_v()),
            (taper, along_v()),
        ] {
            let patch = straight_patch(corners, carried);
            assert_eq!(
                patch.steps(Transform::IDENTITY, 1.0 / 256.0, 1 << 16),
                PatchSteps::even(1, 1),
                "{patch:?}"
            );
        }
    }

    /// Unevenly spaced control points move the colour along a straight side too, and however
    /// small the patch is drawn: at a tenth of the scale the silhouette is within its half pixel
    /// in fewer steps and the colour, a fraction of its range, is not.
    #[test]
    fn a_patchs_uneven_controls_are_counted_in_colour_at_every_size() {
        let mut patch = straight_patch(
            [
                Point::new(0.0, 0.0),
                Point::new(0.0, 60.0),
                Point::new(100.0, 60.0),
                Point::new(100.0, 0.0),
            ],
            PatchCorners::Colours([Color::BLACK, Color::BLACK, Color::WHITE, Color::WHITE]),
        );
        for (row, x) in patch.net.iter_mut().zip([0.0, 10.0, 20.0, 100.0]) {
            for point in row {
                point.x = x;
            }
        }
        let tolerance = 1.0 / 256.0;
        let to_device = Transform::scale(0.1, 0.1);
        let steps = patch.steps(to_device, tolerance, 1 << 16);
        assert_eq!(steps.down, 1, "nothing bends along v");
        let mut triangles = Vec::new();
        patch.tessellate(steps, &mut triangles);
        for u in [0.13_f32, 0.37, 0.5, 0.71, 0.96] {
            let red = red_at(&triangles, patch.point_at(u, 0.4)).expect("covered");
            assert!((red - u).abs() <= tolerance, "u = {u} shows {red}");
        }
    }

    /// Two patches that share a side leave no hole along it, however different the finenesses
    /// their insides ask for.
    ///
    /// Both hold ISO 32000-2 §8.7.4.5.7's one Bézier curve as a side, so between them every point
    /// about it is covered. The first is coloured from the side to a corner far off, and the second
    /// is one colour; the pixels are points a twentieth apart, across the band the two broken
    /// lines a patch might draw the side as can lie in.
    #[test]
    #[cfg_attr(
        miri,
        ignore = "the points have to stand closer than the hole is wide, and every one is looked for \
                  in every triangle: an hour under Miri, and arithmetic alone (ADR 6061)"
    )]
    fn two_patches_that_share_a_side_leave_no_hole_along_it() {
        let side = [(50.0, 0.0), (43.0, 20.0), (43.0, 40.0), (50.0, 60.0)];
        let net = |outer: f32| {
            [0.0_f32, 1.0, 2.0, 3.0].map(|row| {
                side.map(|(x, y): (f32, f32)| {
                    let share = row / 3.0;
                    Point::new((outer - x).mul_add(share, x), y)
                })
            })
        };
        let left = SurfacePatch {
            net: net(0.0),
            corners: PatchCorners::Colours([
                Color::BLACK,
                Color::WHITE,
                Color::BLACK,
                Color::WHITE,
            ]),
        };
        let right = SurfacePatch {
            net: net(100.0),
            corners: PatchCorners::Colours([Color::BLACK; 4]),
        };
        let fineness =
            |patch: &SurfacePatch| patch.steps(Transform::IDENTITY, 1.0 / 256.0, 1 << 16);
        assert_ne!(fineness(&left).down, fineness(&right).down, "the case");
        let mut triangles = Vec::new();
        left.tessellate(fineness(&left), &mut triangles);
        right.tessellate(fineness(&right), &mut triangles);
        for row in 1..1200_u16 {
            for column in 0..160_u16 {
                let at = Point::new(
                    f32::from(column).mul_add(0.05, 43.013),
                    f32::from(row).mul_add(0.05, 0.007),
                );
                assert!(red_at(&triangles, at).is_some(), "a hole at {at:?}");
            }
        }
    }

    /// A budget of two triangles leaves one cell, whatever either derivation asked for.
    ///
    /// §10.7.3 permits it — "[e]ach output device may have internal limits on the maximum and
    /// minimum tolerances attainable" — and the patch is still *drawn*, which is what
    /// §8.7.4.5.7's precedence between overlapping patches needs of every patch in the stream.
    #[test]
    fn a_patch_out_of_budget_is_still_drawn() {
        let patch = curved_patch();
        assert_eq!(
            patch.steps(Transform::IDENTITY, 1.0 / 4096.0, 2),
            PatchSteps::even(1, 1)
        );
    }

    /// A lattice whose counts and colours disagree, or whose counts pass the bound, is not one:
    /// the decoder on the far side of the sandbox builds it through the same constructor.
    #[test]
    fn a_patch_lattice_is_refused_where_its_counts_and_colours_disagree() {
        let colours = |count: usize| Arc::from(vec![Color::BLACK; count]);
        assert!(PatchGrid::new((0, 1), colours(2)).is_none(), "no cells");
        assert!(
            PatchGrid::new((MAX_PATCH_GRID_CELLS + 1, 1), colours(68)).is_none(),
            "past the bound"
        );
        assert!(
            PatchGrid::new((2, 1), colours(5)).is_none(),
            "a point short"
        );
        assert!(
            PatchGrid::new((2, 1), colours(6)).is_some(),
            "three by two points"
        );
        let most = MAX_PATCH_GRID_CELLS as usize + 1;
        assert!(
            PatchGrid::new(
                (MAX_PATCH_GRID_CELLS, MAX_PATCH_GRID_CELLS),
                colours(most * most)
            )
            .is_some(),
            "the bound itself is admitted"
        );
    }

    /// A lattice cell's interior is mixed from that cell's four corners and no others, which is
    /// what ISO 32000-2 §8.7.4.4 asks of a patch converted between its corners: here the colour
    /// is white at `u = ½` and black at both ends, so four corners alone would draw it black
    /// throughout, and the lattice draws white down its middle and grey halfway to it.
    #[test]
    fn a_lattice_patch_takes_each_cells_own_corners() {
        let lattice = PatchGrid::new(
            (2, 1),
            Arc::from(vec![
                Color::BLACK,
                Color::BLACK,
                Color::WHITE,
                Color::WHITE,
                Color::BLACK,
                Color::BLACK,
            ]),
        )
        .expect("three by two points");
        let middle = lattice.colour_at(0.5, 0.3);
        assert!((middle.r - 1.0).abs() < 1e-6, "white at u = ½: {middle:?}");
        let halfway = lattice.colour_at(0.25, 0.9);
        assert!((halfway.g - 0.5).abs() < 1e-6, "grey at u = ¼: {halfway:?}");
        let patch = SurfacePatch {
            net: flat_patch().net,
            corners: PatchCorners::Grid(lattice),
        };
        let mut out = Vec::new();
        patch.tessellate(PatchSteps::even(2, 1), &mut out);
        let white = out
            .iter()
            .filter(|triangle| match triangle.corners {
                Corners::Colours(colours) => colours.contains(&Color::WHITE),
                Corners::Parameters(_) => false,
            })
            .count();
        assert_eq!(white, 4, "every triangle meets the white column at u = ½");
    }

    /// A device draws a lattice patch at a whole number of its steps per lattice cell, so that
    /// every cell it draws lies inside one lattice cell — and never coarser in the silhouette
    /// than the same patch with four corners would be.
    #[test]
    fn a_lattice_patch_is_drawn_a_whole_number_of_steps_per_cell() {
        let lattice = PatchGrid::new((4, 2), Arc::from(vec![Color::BLACK; 15]))
            .expect("five by three points");
        let mut patch = curved_patch();
        let steps = |patch: &SurfacePatch| {
            let steps = patch.steps(Transform::scale(4.0, 4.0), 1.0 / 256.0, 1 << 16);
            (steps.across, steps.down)
        };
        let corners = steps(&patch);
        patch.corners = PatchCorners::Grid(lattice);
        let (across, down) = steps(&patch);
        assert_eq!(across % 4, 0, "{across} steps along u over four cells");
        assert_eq!(down % 2, 0, "{down} steps along v over two cells");
        assert!(
            across >= corners.0 && down >= corners.1,
            "the silhouette's own fineness, {corners:?}, is kept: ({across}, {down})"
        );
        assert!(across <= MAX_PATCH_STEPS && down <= MAX_PATCH_STEPS);
    }

    /// The budget's cap keeps a whole number of steps per lattice cell too: it is rounded down to
    /// a multiple of the cells, and a share too small for one step a cell is the mesh's to report
    /// ([`PatchMesh::outgrows_its_share`]).
    ///
    /// A checkerboard of 32 by 32 cells asks for as many steps as the device allows, 64 along
    /// each axis. A budget of 3 200 triangles caps an axis at 40 steps, which is drawn at 32; a
    /// mesh of 129 such patches leaves each one under 2 048 triangles, one step a cell.
    #[test]
    fn the_budgets_cap_keeps_a_whole_number_of_steps_per_lattice_cell() {
        let cells = MAX_PATCH_GRID_CELLS;
        let points = cells as usize + 1;
        let checker: Vec<Color> = (0..points * points)
            .map(|index| {
                if (index / points + index % points).is_multiple_of(2) {
                    Color::BLACK
                } else {
                    Color::WHITE
                }
            })
            .collect();
        let lattice = PatchGrid::new((cells, cells), Arc::from(checker)).expect("33 by 33 points");
        let patch = SurfacePatch {
            net: flat_patch().net,
            corners: PatchCorners::Grid(lattice),
        };
        let steps = |budget: usize| {
            let steps = patch.steps(Transform::IDENTITY, 1.0 / 256.0, budget);
            (steps.across, steps.down)
        };
        assert_eq!(
            steps(1 << 16),
            (MAX_PATCH_STEPS, MAX_PATCH_STEPS),
            "the checkerboard asks for the device's most"
        );
        assert_eq!(
            steps(3_200),
            (cells, cells),
            "a cap of 40 steps is drawn at the 32 the lattice divides"
        );

        let mesh = |count: usize| PatchMesh {
            patches: vec![patch.clone(); count].into(),
            smoothness: 1.0 / 256.0,
        };
        assert!(
            !mesh(128).outgrows_its_share(),
            "2 048 triangles a patch: one step a cell"
        );
        assert!(mesh(129).outgrows_its_share(), "fewer than one step a cell");
        assert!(
            !PatchMesh {
                patches: vec![flat_patch(); 1 << 14].into(),
                smoothness: 1.0 / 256.0,
            }
            .outgrows_its_share(),
            "a patch of four corners has no lattice to outgrow"
        );
    }

    /// The cells come out in `(v, u)` order, which is ISO 32000-2 §8.7.4.5.7's precedence for a
    /// patch that folds onto itself: "the point selected shall be the one with the largest
    /// value of v . If multiple points have the same v , the one with the largest value of u
    /// shall be selected." Every rasteriser here paints the triangles in the order they arrive,
    /// so the last one written over a point is the one that shows (ADR 0778).
    #[test]
    fn a_patchs_cells_are_emitted_in_v_then_u_order() {
        let patch = flat_patch();
        let mut out = Vec::new();
        patch.tessellate(PatchSteps::even(2, 2), &mut out);
        assert_eq!(out.len(), 8, "two by two cells, two triangles each");
        // The first corner of each cell's first triangle is its (u, v) grid point. The net's
        // control points are evenly spaced from 0 to 90 along both axes, so the surface is the
        // identity on that square and its midpoint is 45.
        let corners: Vec<(f32, f32)> = out
            .chunks(2)
            .map(|cell| (cell[0].points[0].x, cell[0].points[0].y))
            .collect();
        assert_eq!(
            corners,
            vec![(0.0, 0.0), (0.0, 45.0), (45.0, 0.0), (45.0, 45.0)],
            "v is the outer loop, so both cells at v = 0 come before either at v = 1"
        );
    }

    /// A patch mesh reaches the rasteriser as patches and is drawn, with §8.7.4.5.7's bilinear
    /// interpolation across it.
    ///
    /// The corners are black at three of them and white at the fourth, so the centre of the
    /// patch is a quarter of the way to white — the bilinear mix, which is what the clause
    /// states and what no single triangle between three corners would give.
    #[cfg_attr(
        miri,
        ignore = "crossbeam-epoch's retag under rayon, not this tree's: the raster is over \
                  MESH_PARALLEL_FLOOR, so it is divided across the pool (ADR 0450)"
    )]
    #[test]
    fn a_patch_mesh_is_rasterised_from_its_patches() {
        let patch = SurfacePatch {
            net: flat_patch().net,
            corners: PatchCorners::Colours([
                Color::BLACK,
                Color::BLACK,
                Color::WHITE,
                Color::BLACK,
            ]),
        };
        let mesh = PatchMesh {
            patches: Arc::from(vec![patch]),
            smoothness: 1.0 / 256.0,
        };
        let raster = MeshRaster::build(&[], Some(&mesh), None, Transform::IDENTITY, 128, 128)
            .expect("within the mesh budget")
            .expect("the patch covers pixels");
        // The net spans 0..90 in both axes, so the patch's centre is device (45, 45).
        let (x, y) = (
            45 - u32::try_from(raster.left).expect("in range"),
            45 - u32::try_from(raster.top).expect("in range"),
        );
        let index = ((y * raster.image.width + x) * 4) as usize;
        let red = f32::from(raster.image.data[index]) / 255.0;
        assert!(
            (red - 0.25).abs() < 0.03,
            "the bilinear mix at the centre is a quarter of white: {red}"
        );
    }

    /// Dividing the rows across the pool paints the same bytes as walking them.
    ///
    /// The one property ADR 1259's division rests on, held against the defect it would be: a
    /// band that read a triangle out of order, or dropped one that straddled its edge, shows
    /// here as a byte. The mesh is two overlapping triangles — so the later one *must* win
    /// where they cross — over a raster comfortably above [`MESH_PARALLEL_FLOOR`], and the
    /// bands are many, because `rows_per_band` divides by the pool this machine has.
    #[cfg_attr(
        miri,
        ignore = "crossbeam-epoch's retag under rayon, not this tree's: the raster is over \
                  MESH_PARALLEL_FLOOR, so it is divided across the pool (ADR 0450)"
    )]
    #[test]
    fn both_arms_of_the_division_paint_the_same_bytes() {
        let corner = |r: f32, g: f32, b: f32| Color { r, g, b, a: 1.0 };
        let over = |points: [Point; 3], colour: Color| Triangle {
            points,
            corners: Corners::Colours([colour, colour, colour]),
        };
        let device = [
            over(
                [
                    Point { x: 2.0, y: 2.0 },
                    Point { x: 250.0, y: 20.0 },
                    Point { x: 20.0, y: 250.0 },
                ],
                corner(1.0, 0.0, 0.0),
            ),
            over(
                [
                    Point { x: 30.0, y: 30.0 },
                    Point { x: 255.0, y: 90.0 },
                    Point { x: 90.0, y: 255.0 },
                ],
                corner(0.0, 0.0, 1.0),
            ),
        ];
        let placed = Placed::new(0, 0, 256, 256);
        assert!(
            u64::from(placed.span) * u64::from(placed.rows) >= MESH_PARALLEL_FLOOR,
            "the case has to be one the shipped path would divide"
        );
        let walked = rasterise(&device, None, placed, false);
        let divided = rasterise(&device, None, placed, true);
        assert!(walked.iter().any(|byte| *byte != 0), "it paints something");
        let differing = walked
            .iter()
            .zip(&divided)
            .filter(|(walked, divided)| walked != divided)
            .count();
        assert_eq!(differing, 0, "bands changed the picture");
    }

    /// Black to the middle of the parameter, white after: a stitching of two constant pieces.
    fn step() -> Ramp {
        let stop = |at: f32, colour: Color| Stop { at, colour };
        Ramp {
            stops: Arc::from(vec![
                stop(0.0, Color::BLACK),
                stop(0.5, Color::BLACK),
                stop(0.5, Color::WHITE),
                stop(1.0, Color::WHITE),
            ]),
        }
    }

    /// The red channel of each pixel of row `row` of a raster.
    fn reds(raster: &super::ShadingRaster, row: u32) -> Vec<u8> {
        let width = raster.image.width as usize;
        raster
            .image
            .data
            .as_chunks::<4>()
            .0
            .iter()
            .skip((row as usize).saturating_mul(width))
            .take(width)
            .map(|pixel| pixel[0])
            .collect()
    }

    /// ISO 32000-2 §8.7.4.3 Table 77's `/AntiAlias` under ADR 3024's filter: a step through a pixel's
    /// centre leaves eight of its sixteen sub-pixel samples on each side, so the pixel is the mean
    /// of black and white, and its neighbours — a whole pixel away — are untouched. Without the
    /// flag and without a background the shading is not this raster's at all.
    #[test]
    fn an_anti_aliased_axial_step_is_the_mean_of_its_sub_pixel_samples() {
        let mut shading = super::Shading {
            kind: Arc::new(super::ShadingKind::Axial {
                start: Point::new(0.5, 0.0),
                end: Point::new(8.5, 0.0),
                ramp: step(),
                extend: (true, true),
            }),
            transform: Transform::IDENTITY,
            background: None,
            anti_alias: true,
        };
        let raster =
            super::ShadingRaster::build(&shading, Transform::IDENTITY, (0, 0, 9, 2), (9, 2))
                .expect("within the mesh budget")
                .expect("a filtered shading is drawn through the raster");
        assert_eq!(reds(&raster, 1), [0, 0, 0, 0, 128, 255, 255, 255, 255]);
        shading.anti_alias = false;
        assert!(
            super::ShadingRaster::build(&shading, Transform::IDENTITY, (0, 0, 9, 2), (9, 2))
                .expect("within the mesh budget")
                .is_none(),
            "a shading with neither entry keeps the backend's own gradient"
        );
    }

    /// The same filter over a mesh whose corners carry §8.7.4.5.5's parametric value: the function
    /// is read through the ramp at each sub-pixel sample, and the mesh's own edge — inside the
    /// region here — is a coverage the filter averages too.
    #[test]
    fn an_anti_aliased_parametric_mesh_is_filtered_and_one_with_a_background_is_not() {
        let corner = |x: f32, y: f32| Point::new(x, y);
        let kind = Arc::new(super::ShadingKind::Mesh {
            triangles: Arc::from(vec![
                Triangle {
                    points: [corner(0.5, 0.0), corner(8.5, 0.0), corner(8.5, 4.0)],
                    corners: Corners::Parameters([0.0, 1.0, 1.0]),
                },
                Triangle {
                    points: [corner(0.5, 0.0), corner(8.5, 4.0), corner(0.5, 4.0)],
                    corners: Corners::Parameters([0.0, 1.0, 0.0]),
                },
            ]),
            patches: None,
            ramp: Some(step()),
        });
        let filtered = super::Shading {
            kind: Arc::clone(&kind),
            transform: Transform::IDENTITY,
            background: None,
            anti_alias: true,
        };
        let raster =
            super::ShadingRaster::build(&filtered, Transform::IDENTITY, (0, 0, 10, 4), (10, 4))
                .expect("within the mesh budget")
                .expect("drawn");
        let row = reds(&raster, 2);
        assert_eq!(&row[1..9], [0, 0, 0, 128, 255, 255, 255, 255]);
        // Column 0 is half inside the mesh: black, at half coverage; column 9 is outside it.
        let pixels = raster.image.data.as_chunks::<4>().0;
        let alpha = |column: usize| pixels[column.saturating_add(20)][3];
        assert_eq!((alpha(0), alpha(4), alpha(9)), (128, 255, 0));

        let washed = super::Shading {
            kind,
            transform: Transform::IDENTITY,
            background: Some(Color::WHITE),
            anti_alias: false,
        };
        let raster =
            super::ShadingRaster::build(&washed, Transform::IDENTITY, (0, 0, 10, 4), (10, 4))
                .expect("within the mesh budget")
                .expect("drawn");
        let centre = reds(&raster, 2)[4];
        assert!(
            centre == 0 || centre == 255,
            "unfiltered, the step's pixel takes one side: {centre}"
        );
    }
}
