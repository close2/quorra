//! §8.7.4.5.5 to §8.7.4.5.8's mesh shadings as triangles and bands each filled by ECMA-388's
//! `LinearGradientBrush` (section 13.5) or a solid colour, inside a `VisualBrush` whose canvas is
//! drawn without anti-aliasing (ADRs 4702 to 4704 and 4846).
//!
//! # Why a triangle is a linear gradient
//!
//! §8.7.4.5.5 interpolates linearly within a triangle, so the value it interpolates is an affine
//! function of position. Where a mesh states a `/Function`, that value is one parameter `t`, and
//! the colour is the function of it: every line of constant `t` across a triangle is parallel to
//! every other, which is exactly a linear gradient brush whose offsets are `t` (section 18.3.2
//! step 8 colours a point by "the closest point on the line" between its start and end points).
//! The brush's stops are the mesh's ramp, re-stopped once for the whole mesh within
//! [`STOP_TOLERANCE`] as an axial shading's are (ADR 4509), so the bound is that module's.
//!
//! Where the mesh states colours instead, each channel is its own affine function, and a linear
//! brush states the three only where they vary along one direction: where the triangle's colours
//! lie on one line in colour space. A triangle whose colours lie on a line within
//! [`STOP_TOLERANCE`] is written as a two-stop brush along it.
//!
//! # Bands, for three colours off a line
//!
//! Section 17's composition is source-over alone, so no stack of brushes sums two directions of
//! change without averaging them: a triangle whose corners are red, green and blue has no exact
//! statement (ADR 4846). It is cut instead into bands across the direction `u` in which its
//! channels change least — the direction minimising the largest `|g · u|` over the channels'
//! gradients `g` — each band a two-stop brush along its own middle line, coloured by the clause's
//! function there. A point of a band is then off the clause's colour by at most half the band's
//! width times that rate, and holding the brush's ends to `0.0..=1.0` moves them toward colours
//! the triangle holds by at most as much again; bands `STOP_TOLERANCE / rate` wide spend the
//! tolerance exactly. Their number is the change across the triangle in quarter levels, whatever
//! its size — at most about a thousand for a triangle of primaries — where cutting by midpoints
//! grew as the square of the fineness. The job's [`MOST_MESH_ELEMENTS`] still says where a mesh
//! must have ended.
//!
//! # Why the canvas is aliased
//!
//! The oracle colours a pixel from the triangle containing its centre, and a mesh has no seams:
//! two triangles sharing an edge share every pixel along it between them (`pdf_render`'s
//! `MeshRaster`). Triangles written as anti-aliased paths would each cover an edge pixel in part,
//! and the two partial covers compose to less than one — a seam on every edge. Section 10.2's
//! `RenderOptions.EdgeMode="Aliased"` asks a consumer to "render the contents of the `<Canvas>` and
//! all child and descendant elements without performing anti-aliasing", section 18.1.4 [S11.3] to
//! "turn on each pixel whose center (at x+0.5) is covered by the shape", and section 18.1.7 [S11.5]
//! that "abutting shapes that share the same device coordinates for the end-points ... SHOULD be
//! rendered without overlap and without gaps": the oracle's own rule, stated. The shape the
//! shading fills keeps its anti-aliased edge, since the triangles are the fill of a `VisualBrush`
//! on the shading's own path, as they are the paint of the oracle's.
//!
//! # Shared sides
//!
//! Two triangles of a mesh that share a side are cut along it at different points: a banded
//! triangle at each of its band edges, its neighbour at its own or not at all. Section 18.1.7's
//! promise covers only shapes "that share the same device coordinates for the end-points" [S11.5],
//! so a side stated as one segment by one triangle and as a chain of points a unit in the last
//! place off it by the other leaves the pixel centres between the two no shape's. So every cut is
//! planned before anything is written, recorded against its side with the side's corners in one
//! fixed order, and every polygon that runs along a side states every point any triangle cut it
//! at: the two triangles then meet at the same points, to the bit (ADR 4967).
//!
//! # Patches
//!
//! A type 6 or 7 patch is a mapping, not a polygon, and the oracle tessellates it where it knows
//! the device's pixels (`PatchMesh::tessellate`, ADR 1217). The writer knows the job's pixels and
//! asks the same question, so the triangles written are the ones the oracle drew (ADR 4703).

use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;
use std::fmt::Write as _;

use pdf_render::{Color, Corners, Point, Ramp, Shading, ShadingKind, Transform, Triangle};

use super::classify::Construct;
use super::gradient::{self, Brush, STOP_TOLERANCE, Written};
use super::markup::{self, representable};

/// The most elements one mesh may add to its page: all of section 18.2's Table 18–1 "Total number
/// of elements per page", since a mesh past it is markup no page holds. Past it the mesh is the
/// oracle's region; a page whose meshes together pass it gives up its largest meshes as their
/// regions until it holds (`write`, ADR 4878, which replaces ADR 4702 point 4's tenth).
pub(crate) const MOST_MESH_ELEMENTS: usize = markup::MOST_ELEMENTS;

/// How many corners may be tried against a side, on average over a mesh's sides, while its sides
/// are joined ([`MeshCanvas::join_corners_on_sides`]); past it the mesh is the oracle's region. A
/// choice, not a clause's number: a triangulation tries a handful of corners a side however many
/// triangles meet at one point, and only a mesh whose sides lie along each other by the thousand
/// reaches it (ADR 10410).
const MOST_TRIED_A_SIDE: usize = 64;

/// The elements a path filled by a solid colour adds.
const SOLID_ELEMENTS: usize = 1;

/// The elements a path filled by a linear gradient adds before its stops: the path, its fill
/// property, the brush and its stops property.
const GRADIENT_ELEMENTS: usize = 4;

/// The elements a band adds: [`GRADIENT_ELEMENTS`] and its two stops.
const BAND_ELEMENTS: usize = GRADIENT_ELEMENTS + 2;

/// The brush that fills a path, drawn under `command`, with the mesh `shading`; `device` maps the
/// list's space onto the job's pixels, where a patch's fineness is decided.
pub(crate) fn brush(
    shading: &Shading,
    command: Transform,
    device: Transform,
) -> Result<Brush, Construct> {
    let ShadingKind::Mesh {
        triangles,
        patches,
        ramp,
    } = shading.kind.as_ref()
    else {
        return Err(Construct::Shading);
    };
    let onto_list = shading.transform.then(command);
    let tessellated;
    let triangles: &[Triangle] = match patches {
        Some(mesh) => {
            tessellated = mesh.tessellate(onto_list.then(device));
            &tessellated
        }
        None => triangles,
    };
    let undo = command.invert().ok_or(Construct::Shading)?;
    let alpha = one_alpha(triangles, ramp.as_ref())?;
    let ramp_stops = match ramp {
        Some(ramp) => Some(gradient::stops(ramp, (0.0, 1.0), (true, true), false)?.0),
        None => None,
    };
    let mut canvas = MeshCanvas::new(onto_list, undo);
    canvas.ramp = ramp.as_ref().zip(ramp_stops.as_deref());
    let plans = canvas.plan(triangles)?;
    for (triangle, bands) in triangles.iter().zip(&plans) {
        canvas.triangle(triangle, bands.as_ref())?;
    }
    canvas.finish(alpha)
}

/// The mesh's one alpha, which crosses as the path's `Opacity`: every corner colour's and every
/// stop's of a ramp a corner names, exactly. A mesh whose alpha varies is the oracle's region, as
/// a ramp's is (`super::gradient`'s module comment).
fn one_alpha(triangles: &[Triangle], ramp: Option<&Ramp>) -> Result<f32, Construct> {
    let mut alpha: Option<f32> = None;
    let mut agree = |value: f32| -> bool {
        if let Some(held) = alpha {
            return held.to_bits() == value.to_bits();
        }
        alpha = Some(value);
        true
    };
    let mut parametric = false;
    for triangle in triangles {
        match triangle.corners {
            Corners::Colours(colours) => {
                if !colours.iter().all(|colour| agree(colour.a)) {
                    return Err(Construct::Shading);
                }
            }
            Corners::Parameters(_) => parametric = true,
        }
    }
    if parametric {
        let ramp = ramp.ok_or(Construct::Shading)?;
        if !ramp.stops.iter().all(|stop| agree(stop.colour.a)) {
            return Err(Construct::Shading);
        }
    }
    alpha
        .filter(|alpha| (0.0..=1.0).contains(alpha))
        .ok_or(Construct::Shading)
}

/// The pieces written so far — triangles and their bands — and what they need to be written.
struct MeshCanvas<'a> {
    /// The mesh's coordinates onto the list's space.
    onto_list: Transform,
    /// The list's space onto the path's own, where the markup states its points.
    undo: Transform,
    /// The mesh's ramp and its stops as written, where it has a `/Function`.
    ramp: Option<(&'a Ramp, &'a [Written])>,
    out: String,
    elements: usize,
    /// The path-space box of every point written, as `[x0, y0, x1, y1]`.
    bounds: Option<[f32; 4]>,
    /// Every point at which a band's edge crosses a side of the mesh's triangles, by the side, in
    /// order along it from its first corner (ADR 4967).
    cuts: HashMap<SideKey, Vec<(f32, Point)>>,
    /// How many corners were tried against a side so far, which [`MOST_TRIED_A_SIDE`] bounds.
    tried: usize,
}

impl MeshCanvas<'_> {
    /// An empty canvas whose pieces are stated in the list's space and written in the path's.
    fn new(onto_list: Transform, undo: Transform) -> Self {
        Self {
            onto_list,
            undo,
            ramp: None,
            out: String::new(),
            elements: 0,
            bounds: None,
            cuts: HashMap::new(),
            tried: 0,
        }
    }

    /// The triangle's corners in the list's space and twice its signed area there, or `None` for
    /// collinear corners, which cover no pixel centre and for which the oracle paints nothing.
    fn placed(&self, triangle: &Triangle) -> Result<Option<([Point; 3], f32)>, Construct> {
        let list = triangle.points.map(|point| self.onto_list.apply(point));
        let [a, b, c] = list;
        let area = (b.x - a.x).mul_add(c.y - a.y, -((c.x - a.x) * (b.y - a.y)));
        if !area.is_finite() {
            return Err(Construct::Shading);
        }
        Ok((area != 0.0).then_some((list, area)))
    }

    /// The bands of every triangle that is cut into them, and each point where a band's edge
    /// crosses a triangle's side recorded against that side, before anything is written: a
    /// neighbour sharing the side then writes the same points along it (ADR 4967).
    ///
    /// Every triangle's elements are counted here, so a mesh past [`MOST_MESH_ELEMENTS`] is the
    /// region before any of its sides is joined to another (ADR 10410).
    fn plan(&mut self, triangles: &[Triangle]) -> Result<Vec<Option<Bands>>, Construct> {
        let mut plans = Vec::with_capacity(triangles.len());
        let mut elements = 0_usize;
        let mut placed = Vec::with_capacity(triangles.len());
        for triangle in triangles {
            let at = self.placed(triangle)?;
            if let Some((list, _)) = at {
                placed.push(list);
            }
            let bands = match (triangle.corners, at) {
                (_, None) => None,
                (Corners::Parameters(values), Some(_)) => {
                    let own = if one_value(values) {
                        SOLID_ELEMENTS
                    } else {
                        let stops = self.ramp.map_or(0, |(_, stops)| stops.len());
                        GRADIENT_ELEMENTS.saturating_add(stops)
                    };
                    elements = count_elements(elements, own)?;
                    None
                }
                (Corners::Colours(colours), Some((list, area))) => {
                    let own = match on_a_line(colours) {
                        Some(Line::Point(_)) => Some(SOLID_ELEMENTS),
                        // Its two stops are a band's.
                        Some(Line::Between { .. }) => Some(BAND_ELEMENTS),
                        None => None,
                    };
                    if let Some(own) = own {
                        elements = count_elements(elements, own)?;
                        plans.push(None);
                        continue;
                    }
                    let bands = Bands::across(list, colours, area)?;
                    elements =
                        count_elements(elements, bands.count().saturating_mul(BAND_ELEMENTS))?;
                    for side in Side::of(list) {
                        let (s0, s1) = (dot(side.start, bands.across), dot(side.end, bands.across));
                        let cuts = self.cuts.entry(side.key()).or_default();
                        for edge in &bands.edges {
                            if (s0 < *edge && *edge < s1) || (s1 < *edge && *edge < s0) {
                                cuts.push(side.crossing(bands.across, *edge));
                            }
                        }
                    }
                    Some(bands)
                }
            };
            plans.push(bands);
        }
        self.join_corners_on_sides(&placed)?;
        for cuts in self.cuts.values_mut() {
            cuts.sort_by(|x, y| x.0.total_cmp(&y.0));
            cuts.dedup_by(|x, y| same(x.1, y.1));
        }
        Ok(plans)
    }

    /// ADR 5047: a corner of one triangle that lies on another's side — patches tessellated at
    /// different fineness meet so — recorded as a point that side is cut at, with every point the
    /// side and each piece of it that is itself a triangle's side were cut at given to the other.
    /// The coarse triangle then states its side through the fine triangles' corners and crossings,
    /// and each fine triangle its piece through the coarse one's crossings, so every pair meets at
    /// the same end-points, which is section 18.1.7's condition for no gap \[S11.5].
    ///
    /// The corners on a side are found by walking from its ends along the sides that leave them:
    /// a T-junction's pieces are joined end to end, so a piece's far end is the next corner on the
    /// side, and no corner of the mesh is compared with a side it does not reach. Of the sides that
    /// leave a corner only those in the walked side's own direction are tried ([`Leaving`]), so a
    /// fan about one point costs no more than a strip of as many triangles; and the corners tried
    /// and the points given are bounded, past which the mesh is the region (ADR 10410).
    fn join_corners_on_sides(&mut self, placed: &[[Point; 3]]) -> Result<(), Construct> {
        let mut keys: HashSet<SideKey> = HashSet::new();
        let sides: Vec<Side> = placed
            .iter()
            .flat_map(|list| Side::of(*list))
            .filter(|side| keys.insert(side.key()))
            .collect();
        let leaving = Leaving::new(&sides);
        let most_tried = sides.len().saturating_mul(MOST_TRIED_A_SIDE);
        let mut joins: Vec<(SideKey, (f32, Point))> = Vec::new();
        for side in &sides {
            let mut on = Vec::new();
            let mut seen = HashSet::from([bits(side.low), bits(side.high)]);
            let mut frontier = vec![side.low, side.high];
            while let Some(at) = frontier.pop() {
                for next in leaving.along(at, side) {
                    self.tried = self.tried.saturating_add(1);
                    if self.tried > most_tried {
                        return Err(Construct::Shading);
                    }
                    if let Some(fraction) = side.through(next)
                        && seen.insert(bits(next))
                    {
                        on.push((fraction, next));
                        frontier.push(next);
                    }
                }
            }
            if on.is_empty() {
                continue;
            }
            on.sort_by(|x, y| x.0.total_cmp(&y.0));
            joins.extend(on.iter().map(|cut| (side.key(), *cut)));
            let chain: Vec<(f32, Point)> = std::iter::once((0.0, side.low))
                .chain(on)
                .chain(std::iter::once((1.0, side.high)))
                .collect();
            // In order along the side, so that each piece takes its own run of them rather than
            // reading them all.
            let mut own = self.cuts.get(&side.key()).cloned().unwrap_or_default();
            own.sort_by(|x, y| x.0.total_cmp(&y.0));
            for pair in chain.windows(2) {
                let [(from, low), (to, high)] = pair else {
                    continue;
                };
                let piece = Side::new(*low, *high);
                if !keys.contains(&piece.key()) {
                    continue;
                }
                let first = own.partition_point(|(at, _)| at <= from);
                let last = own.partition_point(|(at, _)| at < to);
                for (_, point) in own.get(first..last).unwrap_or_default() {
                    joins.push((piece.key(), (piece.fraction_of(*point), *point)));
                }
                for (_, point) in self.cuts.get(&piece.key()).into_iter().flatten() {
                    joins.push((side.key(), (side.fraction_of(*point), *point)));
                }
            }
            // A point given to a side is a point its triangles state, so a mesh given more of them
            // than it may have elements is past what a page holds.
            if joins.len() > MOST_MESH_ELEMENTS {
                return Err(Construct::Shading);
            }
        }
        for (key, cut) in joins {
            self.cuts.entry(key).or_default().push(cut);
        }
        Ok(())
    }

    /// `vertices`, a convex polygon of the triangle whose sides are `sides`, with every point a
    /// neighbour cut a side at inserted where the polygon runs along that side, in order: two
    /// triangles sharing a side then state it by the same points, as section 18.1.7 asks of
    /// abutting shapes (ADR 4967).
    fn filled_in(&self, sides: &[Side; 3], vertices: &[Vertex]) -> Vec<Point> {
        let mut out = Vec::with_capacity(vertices.len());
        let next = vertices.iter().cycle().skip(1);
        for (vertex, following) in vertices.iter().zip(next) {
            out.push(vertex.point);
            let Some((side, from, to)) = vertex.side_shared_with(following) else {
                continue;
            };
            let Some(cuts) = sides.get(side).and_then(|side| self.cuts.get(&side.key())) else {
                continue;
            };
            let (low, high) = (from.min(to), from.max(to));
            let first = cuts.partition_point(|(at, _)| *at <= low);
            let last = cuts.partition_point(|(at, _)| *at < high);
            let between = cuts
                .get(first..last)
                .unwrap_or_default()
                .iter()
                .map(|(_, point)| *point)
                .filter(|point| !same(*point, vertex.point) && !same(*point, following.point));
            if from <= to {
                out.extend(between);
            } else {
                out.extend(between.rev());
            }
        }
        out
    }

    /// The `VisualBrush` whose aliased canvas holds every piece written, under the shading's one
    /// `alpha`.
    fn finish(self, alpha: f32) -> Result<Brush, Construct> {
        let Some([x0, y0, x1, y1]) = self.bounds.filter(|[x0, y0, x1, y1]| x1 > x0 && y1 > y0)
        else {
            return Err(Construct::Shading);
        };
        let (width, height) = (x1 - x0, y1 - y0);
        if ![width, height].into_iter().all(representable) {
            return Err(Construct::Shading);
        }
        let box_ = format!("{x0},{y0},{width},{height}");
        let markup = format!(
            "<VisualBrush Viewbox=\"{box_}\" ViewboxUnits=\"Absolute\" Viewport=\"{box_}\" \
             ViewportUnits=\"Absolute\" TileMode=\"None\"><VisualBrush.Visual>\
             <Canvas RenderOptions.EdgeMode=\"Aliased\">{}</Canvas></VisualBrush.Visual></VisualBrush>",
            self.out
        );
        Ok(Brush {
            markup,
            alpha,
            // The fill property, the brush, its visual property and the canvas.
            elements: self.elements.saturating_add(4),
        })
    }

    /// Writes `triangle`, cut into `bands` where it has been planned so (ADR 4846).
    fn triangle(&mut self, triangle: &Triangle, bands: Option<&Bands>) -> Result<(), Construct> {
        let Some((list, area)) = self.placed(triangle)? else {
            return Ok(());
        };
        let sides = Side::of(list);
        let whole = self.filled_in(&sides, &Vertex::corners(&sides));
        match triangle.corners {
            Corners::Parameters(values) => {
                let (ramp, stops) = self.ramp.ok_or(Construct::Shading)?;
                if one_value(values) {
                    return self.solid(&whole, ramp.colour_at(values[0]));
                }
                self.gradient((list, &whole), values, area, stops)
            }
            Corners::Colours(colours) => match (bands, on_a_line(colours)) {
                (Some(bands), _) => self.bands(&sides, bands),
                (None, Some(Line::Point(colour))) => self.solid(&whole, colour),
                (None, Some(Line::Between { from, to, at })) => {
                    let stops = [
                        Written {
                            offset: 0.0,
                            colour: from,
                            opaque: true,
                        },
                        Written {
                            offset: 1.0,
                            colour: to,
                            opaque: true,
                        },
                    ];
                    self.gradient((list, &whole), at, area, &stops)
                }
                (None, None) => Err(Construct::Shading),
            },
        }
    }

    /// A colour triangle whose colours lie on no line, as its planned bands across the direction
    /// its colour varies least in, each a two-stop brush along its own middle (the module's
    /// comment): every point is then within [`STOP_TOLERANCE`] of §8.7.4.5.5's colour.
    fn bands(&mut self, sides: &[Side; 3], bands: &Bands) -> Result<(), Construct> {
        if bands
            .count()
            .saturating_mul(BAND_ELEMENTS)
            .saturating_add(self.elements)
            > MOST_MESH_ELEMENTS
        {
            return Err(Construct::Shading);
        }
        let across = bands.across;
        let along = Point::new(-across.y, across.x);
        for edge in bands.edges.windows(2) {
            let (from, to) = (edge[0], edge[1]);
            let vertices = within_band(sides, across, from, to);
            if vertices.len() < 3 {
                continue;
            }
            let middle = f32::midpoint(from, to);
            let (least, most) = vertices
                .iter()
                .map(|vertex| dot(vertex.point, along))
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), t| {
                    (low.min(t), high.max(t))
                });
            let at = |t: f32| {
                Point::new(
                    middle.mul_add(across.x, t * along.x),
                    middle.mul_add(across.y, t * along.y),
                )
            };
            let (start, end) = (at(least), at(most));
            let polygon = self.filled_in(sides, &vertices);
            if start == end {
                self.solid(&polygon, bands.gouraud.clamped(start))?;
            } else {
                self.band(
                    &polygon,
                    (start, bands.gouraud.clamped(start)),
                    (end, bands.gouraud.clamped(end)),
                )?;
            }
        }
        Ok(())
    }

    /// A convex polygon of the list's space filled by a two-stop brush from `start` to `end`, each
    /// a point of the list's space and its colour; section 18.3.2 step 8 measures the brush in the
    /// list's space, where `end - start` is perpendicular to its lines of one colour.
    fn band(
        &mut self,
        polygon: &[Point],
        (start, from): (Point, Color),
        (end, to): (Point, Color),
    ) -> Result<(), Construct> {
        self.spend(BAND_ELEMENTS)?;
        let (start, end) = (self.undo.apply(start), self.undo.apply(end));
        if start == end
            || ![start.x, start.y, end.x, end.y]
                .into_iter()
                .all(representable)
        {
            return Err(Construct::Shading);
        }
        let data = self.data(polygon)?;
        let _ = write!(
            self.out,
            "<Path Data=\"{data}\"><Path.Fill><LinearGradientBrush MappingMode=\"Absolute\" \
             StartPoint=\"{},{}\" EndPoint=\"{},{}\" SpreadMethod=\"Pad\" \
             ColorInterpolationMode=\"SRgbLinearInterpolation\"><LinearGradientBrush.GradientStops>",
            start.x, start.y, end.x, end.y
        );
        let stop = |offset: f32, colour: Color| Written {
            offset,
            colour,
            opaque: true,
        };
        gradient::write_stops(&mut self.out, &[stop(0.0, from), stop(1.0, to)]);
        self.out.push_str(
            "</LinearGradientBrush.GradientStops></LinearGradientBrush></Path.Fill></Path>",
        );
        Ok(())
    }

    /// A convex polygon of the list's space in one colour.
    fn solid(&mut self, list: &[Point], colour: Color) -> Result<(), Construct> {
        self.spend(SOLID_ELEMENTS)?;
        let data = self.data(list)?;
        // Opaque: the mesh's one alpha is the path's `Opacity`.
        let (fill, _) = markup::colour(Color { a: 1.0, ..colour });
        let _ = write!(self.out, "<Path Data=\"{data}\" Fill=\"{fill}\"/>");
        Ok(())
    }

    /// A triangle whose offsets at its corners are `values`, `area` twice its signed area in the
    /// list's space: the brush's line runs along the gradient of the affine function taking those
    /// values, measured in the list's space as section 18.3.2 step 8 measures it, from where the
    /// function is 0 to where it is 1.
    fn gradient(
        &mut self,
        (list, outline): ([Point; 3], &[Point]),
        values: [f32; 3],
        area: f32,
        stops: &[Written],
    ) -> Result<(), Construct> {
        self.spend(GRADIENT_ELEMENTS.saturating_add(stops.len()))?;
        let [a, b, c] = list;
        let [ta, tb, tc] = values;
        let (dt1, dt2) = (tb - ta, tc - ta);
        let along = Point::new(
            dt1.mul_add(c.y - a.y, -(dt2 * (b.y - a.y))) / area,
            dt2.mul_add(b.x - a.x, -(dt1 * (c.x - a.x))) / area,
        );
        let length = along.x.mul_add(along.x, along.y * along.y);
        if !(length.is_finite() && length > 0.0) {
            return Err(Construct::Shading);
        }
        // The step that raises the function by one: `along` over its squared length.
        let step = Point::new(along.x / length, along.y / length);
        let start = Point::new((-ta).mul_add(step.x, a.x), (-ta).mul_add(step.y, a.y));
        let end = Point::new(start.x + step.x, start.y + step.y);
        let (from, to) = (self.undo.apply(start), self.undo.apply(end));
        if from == to || ![from.x, from.y, to.x, to.y].into_iter().all(representable) {
            return Err(Construct::Shading);
        }
        let data = self.data(outline)?;
        let _ = write!(
            self.out,
            "<Path Data=\"{data}\"><Path.Fill><LinearGradientBrush MappingMode=\"Absolute\" \
             StartPoint=\"{},{}\" EndPoint=\"{},{}\" SpreadMethod=\"Pad\" \
             ColorInterpolationMode=\"SRgbLinearInterpolation\"><LinearGradientBrush.GradientStops>",
            from.x, from.y, to.x, to.y
        );
        gradient::write_stops(&mut self.out, stops);
        self.out.push_str(
            "</LinearGradientBrush.GradientStops></LinearGradientBrush></Path.Fill></Path>",
        );
        Ok(())
    }

    fn spend(&mut self, elements: usize) -> Result<(), Construct> {
        self.elements = self.elements.saturating_add(elements);
        if self.elements > MOST_MESH_ELEMENTS {
            return Err(Construct::Shading);
        }
        Ok(())
    }

    /// A convex polygon's geometry in the path's own space, its points added to the box. A
    /// polygon past section 18.2's Table 18–1 "Total number of points in a geometry" — a side
    /// shared with a neighbour cut into that many bands — makes the mesh its region.
    fn data(&mut self, list: &[Point]) -> Result<String, Construct> {
        if list.len() > markup::MOST_POINTS {
            return Err(Construct::Shading);
        }
        let mut data = String::new();
        for (index, point) in list.iter().enumerate() {
            let point = self.undo.apply(*point);
            if !(representable(point.x) && representable(point.y)) {
                return Err(Construct::Shading);
            }
            let [x0, y0, x1, y1] = self
                .bounds
                .get_or_insert([point.x, point.y, point.x, point.y]);
            *x0 = x0.min(point.x);
            *y0 = y0.min(point.y);
            *x1 = x1.max(point.x);
            *y1 = y1.max(point.y);
            let _ = write!(
                data,
                "{}{},{} ",
                if index == 0 { "M" } else { "L" },
                point.x,
                point.y
            );
        }
        data.push('Z');
        Ok(data)
    }
}

/// `elements` and `more` together, or the mesh's region where they pass [`MOST_MESH_ELEMENTS`].
fn count_elements(elements: usize, more: usize) -> Result<usize, Construct> {
    Some(elements.saturating_add(more))
        .filter(|elements| *elements <= MOST_MESH_ELEMENTS)
        .ok_or(Construct::Shading)
}

/// Whether a parametric triangle names one value at its three corners, and so is one colour.
fn one_value(values: [f32; 3]) -> bool {
    values
        .iter()
        .all(|value| value.to_bits() == values[0].to_bits())
}

/// §8.7.4.5.5's colour across one triangle: each channel an affine function of the list's space.
struct Gouraud {
    /// The first corner and its colour, where the functions are anchored.
    corner: Point,
    colour: [f32; 3],
    /// Each channel's gradient in the list's space.
    gradients: [Point; 3],
}

impl Gouraud {
    /// The functions taking `colours` at `list`'s corners, `area` twice the triangle's signed area.
    fn new(list: [Point; 3], colours: [Color; 3], area: f32) -> Option<Self> {
        let [a, b, c] = list;
        let channels = colours.map(|colour| [colour.r, colour.g, colour.b]);
        let gradients = std::array::from_fn(|k| {
            let (d1, d2) = (
                channels[1][k] - channels[0][k],
                channels[2][k] - channels[0][k],
            );
            Point::new(
                d1.mul_add(c.y - a.y, -(d2 * (b.y - a.y))) / area,
                d2.mul_add(b.x - a.x, -(d1 * (c.x - a.x))) / area,
            )
        });
        let finite = |point: &Point| point.x.is_finite() && point.y.is_finite();
        gradients.iter().all(finite).then_some(Self {
            corner: a,
            colour: channels[0],
            gradients,
        })
    }

    /// The colour at `point`, each channel held to `0.0..=1.0`: the clause's colour inside the
    /// triangle lies there already, so the hold moves a value toward it and never away.
    fn clamped(&self, point: Point) -> Color {
        let offset = Point::new(point.x - self.corner.x, point.y - self.corner.y);
        let [r, g, b] = std::array::from_fn(|k| {
            (self.colour[k] + dot(offset, self.gradients[k])).clamp(0.0, 1.0)
        });
        Color::rgb(r, g, b)
    }
}

fn dot(p: Point, q: Point) -> f32 {
    p.x.mul_add(q.x, p.y * q.y)
}

/// The unit direction across which the three channels vary least — the one minimising the
/// largest of `|g · u|` over the channels' gradients `g` — and that largest rate.
///
/// The largest of three such functions of the direction is least where one of them is zero or
/// where two are equal in size, so the candidates are the directions perpendicular to each
/// gradient and to each pair's sum and difference; the least of those is the least overall.
fn least_varying(gradients: &[Point; 3]) -> Option<(Point, f32)> {
    let mut normals = Vec::with_capacity(9);
    for (i, gi) in gradients.iter().enumerate() {
        normals.push(*gi);
        for gj in gradients.iter().skip(i.saturating_add(1)) {
            normals.push(Point::new(gi.x - gj.x, gi.y - gj.y));
            normals.push(Point::new(gi.x + gj.x, gi.y + gj.y));
        }
    }
    normals
        .into_iter()
        .filter_map(|normal| {
            let length = normal.x.hypot(normal.y);
            (length.is_finite() && length > 0.0)
                .then(|| Point::new(-normal.y / length, normal.x / length))
        })
        .map(|across| {
            let rate = gradients
                .iter()
                .map(|gradient| dot(*gradient, across).abs())
                .fold(0.0_f32, f32::max);
            (across, rate)
        })
        .min_by(|x, y| x.1.total_cmp(&y.1))
}

/// A colour triangle's bands: the direction its colour varies least in, the bands' edges along
/// it, and the clause's colour across it (ADR 4846).
struct Bands {
    gouraud: Gouraud,
    /// The unit direction the bands are cut across.
    across: Point,
    /// The bands' edges, as reaches along `across`: the first and last the triangle's own.
    edges: Vec<f32>,
}

impl Bands {
    /// The bands of the triangle `list`, whose corners are `colours` and twice whose signed area
    /// is `area`, each `STOP_TOLERANCE / rate` wide or less.
    fn across(list: [Point; 3], colours: [Color; 3], area: f32) -> Result<Self, Construct> {
        let gouraud = Gouraud::new(list, colours, area).ok_or(Construct::Shading)?;
        let (across, slope) = least_varying(&gouraud.gradients).ok_or(Construct::Shading)?;
        let (low, high) = list
            .iter()
            .map(|point| dot(*point, across))
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), s| {
                (low.min(s), high.max(s))
            });
        // Half the band's width times the slope across it is the most its middle differs from any
        // point of it, and the clamping of the ends at most as much again: so a width of
        // `STOP_TOLERANCE / slope` spends the tolerance exactly.
        let count = ((high - low) * slope / STOP_TOLERANCE).ceil().max(1.0);
        if !count.is_finite() {
            return Err(Construct::Shading);
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss,
            reason = "a positive whole number, held under the element bound before the cast"
        )]
        let count = count.min(MOST_MESH_ELEMENTS as f32) as usize;
        #[expect(
            clippy::cast_precision_loss,
            reason = "a count under the element bound"
        )]
        let width = (high - low) / count as f32;
        // The bands' edges, the last on the triangle's far reach exactly.
        #[expect(
            clippy::cast_precision_loss,
            reason = "an index under the element bound"
        )]
        let edges = (0..count)
            .map(|band| (band as f32).mul_add(width, low))
            .chain([high])
            .collect();
        Ok(Self {
            gouraud,
            across,
            edges,
        })
    }

    fn count(&self) -> usize {
        self.edges.len().saturating_sub(1)
    }
}

/// A side of a triangle in the list's space, by the corners it runs between in the triangle's
/// order, `start` to `end`, and by the same two in a fixed order, `low` to `high`, which is how
/// both triangles sharing the side name it and measure along it (ADR 4967).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Side {
    start: Point,
    end: Point,
    low: Point,
    high: Point,
}

/// A side by its two corners' bits in their fixed order.
type SideKey = [u32; 4];

impl Side {
    fn new(start: Point, end: Point) -> Self {
        let ordered = start
            .x
            .total_cmp(&end.x)
            .then(start.y.total_cmp(&end.y))
            .is_le();
        let (low, high) = if ordered { (start, end) } else { (end, start) };
        Self {
            start,
            end,
            low,
            high,
        }
    }

    /// The triangle's three sides, side `j` running from corner `j` to the next.
    fn of([a, b, c]: [Point; 3]) -> [Self; 3] {
        [Self::new(a, b), Self::new(b, c), Self::new(c, a)]
    }

    fn key(&self) -> SideKey {
        [
            self.low.x.to_bits(),
            self.low.y.to_bits(),
            self.high.x.to_bits(),
            self.high.y.to_bits(),
        ]
    }

    /// Where the side's reach along `across` is `edge`, as its fraction of the way from `low` to
    /// `high` and the point there, computed from the side's own corners in their fixed order: so
    /// every band and every neighbour that names the point has it to the bit.
    fn crossing(&self, across: Point, edge: f32) -> (f32, Point) {
        let (s0, s1) = (dot(self.low, across), dot(self.high, across));
        let fraction = (edge - s0) / (s1 - s0);
        let point = Point::new(
            fraction.mul_add(self.high.x - self.low.x, self.low.x),
            fraction.mul_add(self.high.y - self.low.y, self.low.y),
        );
        (fraction, point)
    }

    /// The fraction of the way from `low` to `high` at which `corner`, one of the two, lies.
    fn at_corner(&self, corner: Point) -> f32 {
        if same(corner, self.low) { 0.0 } else { 1.0 }
    }

    /// The fraction of the way from `low` to `high` of `point`'s foot on the side's line.
    fn fraction_of(&self, point: Point) -> f32 {
        let along = Point::new(self.high.x - self.low.x, self.high.y - self.low.y);
        let to = Point::new(point.x - self.low.x, point.y - self.low.y);
        dot(to, along) / dot(along, along)
    }

    /// ADR 5047: the fraction along the side at which `point` lies strictly between its ends, where
    /// it lies on the side: within [`ON_A_SIDE`] of the side's length of its line. The clause
    /// states no tolerance; this one is a choice, wide enough for the ulps two tessellations of
    /// one straight boundary place a point apart by, and far below a job pixel on any side a mesh
    /// is written with.
    fn through(&self, point: Point) -> Option<f32> {
        if same(point, self.low) || same(point, self.high) {
            return None;
        }
        let along = Point::new(self.high.x - self.low.x, self.high.y - self.low.y);
        let to = Point::new(point.x - self.low.x, point.y - self.low.y);
        let length = dot(along, along);
        let fraction = dot(to, along) / length;
        let off = along.x.mul_add(to.y, -(along.y * to.x)).abs() / length.sqrt();
        (fraction > 0.0 && fraction < 1.0 && off <= ON_A_SIDE * length.sqrt()).then_some(fraction)
    }
}

/// ADR 5047: how far from a side's line, as a share of its length, a corner of another triangle
/// may lie and be on it.
const ON_A_SIDE: f32 = 1.0e-4;

/// The far ends of the sides that leave each corner of a mesh, ordered so that those a line
/// through the corner may pass are found without trying the rest (ADR 10410).
///
/// A far end within a fixed distance of the line is at a small angle to it where it is far from the
/// corner and at any angle where it is near, so the ends are kept by the octave their distance lies
/// in and by angle within it: each octave then has one angle that no end on the line can pass.
/// Without the order a mesh of `n` triangles about one point — §8.7.4.5.5's edge flag 2 states such
/// a fan — tries `n` ends for each of its `n` sides.
struct Leaving(HashMap<[u32; 2], Vec<FarEnd>>);

/// A side's far end as seen from the corner it leaves.
struct FarEnd {
    /// The whole part of the base-2 logarithm of its distance.
    octave: i32,
    /// Its direction as a line's, in `0..π`: a direction and its opposite are one line.
    turn: f64,
    point: Point,
}

impl Leaving {
    /// The sides' two ends, each under the other.
    fn new(sides: &[Side]) -> Self {
        let mut ends: HashMap<[u32; 2], Vec<FarEnd>> = HashMap::new();
        for side in sides {
            for (corner, point) in [(side.low, side.high), (side.high, side.low)] {
                let (distance, turn) = seen_from(corner, point);
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "the logarithm of a distance between two `f32` points is within \
                              ±300, and of no distance is `i32::MIN` by the cast's saturation"
                )]
                let octave = distance.log2().floor() as i32;
                ends.entry(bits(corner)).or_default().push(FarEnd {
                    octave,
                    turn,
                    point,
                });
            }
        }
        for held in ends.values_mut() {
            held.sort_by(|x, y| x.octave.cmp(&y.octave).then(x.turn.total_cmp(&y.turn)));
        }
        Self(ends)
    }

    /// The far ends of the sides leaving `at` that may lie on `side`, where `at` is a corner on it:
    /// every one [`Side::through`] accepts, and few besides.
    fn along(&self, at: Point, side: &Side) -> Vec<Point> {
        let mut found = Vec::new();
        let (length, turn) = seen_from(side.low, side.high);
        // `at` and the far end may each lie `ON_A_SIDE` of the length off the line, on either side
        // of it; the tenth more is for `through`'s arithmetic, which is in single precision.
        let off = 2.2 * f64::from(ON_A_SIDE) * length;
        let mut rest = self.0.get(&bits(at)).map_or(&[][..], Vec::as_slice);
        while let Some(octave) = rest.first().map(|end| end.octave) {
            let (group, after) = rest.split_at(rest.partition_point(|end| end.octave <= octave));
            rest = after;
            let nearest = f64::from(octave).exp2();
            if nearest > 1.1 * length {
                break;
            }
            if off >= nearest {
                found.extend(group.iter().map(|end| end.point));
                continue;
            }
            let reach = (off / nearest).asin();
            // The turns either side of the side's own, where the half circle's two ends meet.
            for centre in [turn - PI, turn, turn + PI] {
                let first = group.partition_point(|end| end.turn < centre - reach);
                let last = group.partition_point(|end| end.turn <= centre + reach);
                found.extend(
                    group
                        .get(first..last)
                        .into_iter()
                        .flatten()
                        .map(|end| end.point),
                );
            }
        }
        found
    }
}

/// How far `point` is from `corner`, and the direction of the line through both in `0..π`.
fn seen_from(corner: Point, point: Point) -> (f64, f64) {
    let across = f64::from(point.x) - f64::from(corner.x);
    let up = f64::from(point.y) - f64::from(corner.y);
    (across.hypot(up), up.atan2(across).rem_euclid(PI))
}

/// A point's bits, which is how a side's ends are looked up.
fn bits(point: Point) -> [u32; 2] {
    [point.x.to_bits(), point.y.to_bits()]
}

/// A corner of a polygon cut from a triangle, with the sides of the triangle it lies on and its
/// fraction along each: a crossing lies on one, a corner of the triangle on two.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Vertex {
    point: Point,
    on: [Option<(usize, f32)>; 2],
}

impl Vertex {
    /// The triangle's own corners, corner `j` the start of side `j` and the end of the one before.
    fn corners(sides: &[Side; 3]) -> [Self; 3] {
        let [first, second, third] = *sides;
        let corner = |side: usize, of: Side, before: usize, of_before: Side| Self {
            point: of.start,
            on: [
                Some((side, of.at_corner(of.start))),
                Some((before, of_before.at_corner(of.start))),
            ],
        };
        [
            corner(0, first, 2, third),
            corner(1, second, 0, first),
            corner(2, third, 1, second),
        ]
    }

    /// The side `self` and `other` both lie on, and the fraction along it of each.
    fn side_shared_with(&self, other: &Self) -> Option<(usize, f32, f32)> {
        self.on.iter().flatten().find_map(|(side, from)| {
            other
                .on
                .iter()
                .flatten()
                .find(|(other_side, _)| other_side == side)
                .map(|(_, to)| (*side, *from, *to))
        })
    }
}

/// Two points that are the same to the bit.
fn same(p: Point, q: Point) -> bool {
    p.x.to_bits() == q.x.to_bits() && p.y.to_bits() == q.y.to_bits()
}

/// The part of the triangle whose sides are `sides` whose reach along the unit `across` lies
/// within `from..=to`, which is convex: each corner inside, and each crossing of an edge value in
/// the order the triangle's own side meets it, with the side each lies on.
///
/// Every crossing is computed on one of the triangle's own sides from that side's two corners in
/// their fixed order ([`Side::crossing`]), never on an edge an earlier clip made, so two bands that
/// share an edge value share each point on it to the bit, and so does the neighbour across the side
/// that inserts it (ADR 4967). Section 18.1.7 asks a consumer to draw abutting shapes "that share
/// the same device coordinates for the end-points" without gaps [S11.5], and on the aliased canvas
/// a pixel whose centre fell between two points a unit in the last place apart was no band's (ADR
/// 4878).
fn within_band(sides: &[Side; 3], across: Point, from: f32, to: f32) -> Vec<Vertex> {
    let mut out = Vec::with_capacity(6);
    let [first, second, third] = *sides;
    let [a, b, c] = Vertex::corners(sides);
    // From the side that ends at the first corner, so that the polygon starts where the triangle's
    // own list does.
    for (index, side, end) in [(2, third, a), (0, first, b), (1, second, c)] {
        let (s0, s1) = (dot(side.start, across), dot(side.end, across));
        let mut crossings = [from, to];
        if s1 < s0 {
            crossings.reverse();
        }
        for edge in crossings {
            if (s0 < edge && edge < s1) || (s1 < edge && edge < s0) {
                let (fraction, point) = side.crossing(across, edge);
                out.push(Vertex {
                    point,
                    on: [Some((index, fraction)), None],
                });
            }
        }
        if (from..=to).contains(&s1) {
            out.push(end);
        }
    }
    out
}

/// Where three corner colours lie, as far as a linear brush is concerned.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Line {
    /// All three within [`STOP_TOLERANCE`] of one colour.
    Point(Color),
    /// Each within [`STOP_TOLERANCE`] of the segment from `from` to `to`, at `at` along it.
    Between {
        from: Color,
        to: Color,
        at: [f32; 3],
    },
}

/// The line the corners' colours lie on, or `None` where none passes within [`STOP_TOLERANCE`]
/// of all three.
///
/// The segment's ends are the two corners farthest apart in their largest channel; the third is
/// placed at its nearest point of the segment and held to the tolerance in every channel. The
/// colour the brush paints is then within the tolerance of the clause's at each corner, and so,
/// both being affine across the triangle, everywhere in it.
fn on_a_line(colours: [Color; 3]) -> Option<Line> {
    let channels = |colour: Color| [colour.r, colour.g, colour.b];
    let apart = |i: usize, j: usize| {
        let (p, q) = (channels(colours[i]), channels(colours[j]));
        (0..3).map(|k| (p[k] - q[k]).abs()).fold(0.0_f32, f32::max)
    };
    let pairs = [(0, 1, 2), (0, 2, 1), (1, 2, 0)];
    let (from, to, other) = pairs
        .into_iter()
        .max_by(|x, y| apart(x.0, x.1).total_cmp(&apart(y.0, y.1)))?;
    if apart(from, to) <= STOP_TOLERANCE && apart(from, other) <= STOP_TOLERANCE {
        return Some(Line::Point(colours[from]));
    }
    let (p, q, r) = (
        channels(colours[from]),
        channels(colours[to]),
        channels(colours[other]),
    );
    let span: [f32; 3] = std::array::from_fn(|k| q[k] - p[k]);
    let length = span.iter().map(|d| d * d).sum::<f32>();
    if !(length.is_finite() && length > 0.0) {
        return None;
    }
    let at_other = ((0..3).map(|k| (r[k] - p[k]) * span[k]).sum::<f32>() / length).clamp(0.0, 1.0);
    let near = (0..3).all(|k| (at_other.mul_add(span[k], p[k]) - r[k]).abs() <= STOP_TOLERANCE);
    if !near {
        return None;
    }
    let mut at = [0.0_f32; 3];
    at[to] = 1.0;
    at[other] = at_other;
    Some(Line::Between {
        from: colours[from],
        to: colours[to],
        at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grey(value: f32) -> Color {
        Color::grey(value)
    }

    #[test]
    fn three_greys_lie_on_a_line_and_three_primaries_do_not() {
        let Some(Line::Between { at, .. }) = on_a_line([grey(0.0), grey(1.0), grey(0.25)]) else {
            panic!("three greys are on the grey axis");
        };
        assert_eq!(at, [0.0, 1.0, 0.25]);
        let primaries = [
            Color::rgba(1.0, 0.0, 0.0, 1.0),
            Color::rgba(0.0, 1.0, 0.0, 1.0),
            Color::rgba(0.0, 0.0, 1.0, 1.0),
        ];
        assert_eq!(on_a_line(primaries), None);
        assert_eq!(
            on_a_line([grey(0.5); 3]),
            Some(Line::Point(grey(0.5))),
            "one colour is a point"
        );
    }

    /// Red changing along x and green along y with blue still: the least change is along the
    /// diagonal where the two rates are equal and opposite, at their size over the square root of
    /// two, which no axis reaches.
    #[test]
    fn the_least_varying_direction_balances_two_channels() {
        let gradients = [
            Point::new(1.0, 0.0),
            Point::new(0.0, 1.0),
            Point::new(0.0, 0.0),
        ];
        let (across, rate) = least_varying(&gradients).expect("two gradients have a direction");
        assert!(
            (rate - std::f32::consts::FRAC_1_SQRT_2).abs() < 1.0e-6,
            "{rate}"
        );
        assert!(
            (across.x.abs() - across.y.abs()).abs() < 1.0e-6,
            "{across:?}"
        );
    }

    /// A band of a triangle is the part between two lines across it, convex.
    #[test]
    fn a_band_clips_a_triangle_between_its_two_lines() {
        let triangle = [
            Point::new(0.0, 0.0),
            Point::new(4.0, 0.0),
            Point::new(0.0, 4.0),
        ];
        let band = within_band(&Side::of(triangle), Point::new(0.0, 1.0), 1.0, 2.0);
        let points: Vec<Point> = band.iter().map(|vertex| vertex.point).collect();
        assert_eq!(
            points,
            [
                Point::new(0.0, 2.0),
                Point::new(0.0, 1.0),
                Point::new(3.0, 1.0),
                Point::new(2.0, 2.0),
            ]
        );
    }

    /// `count` triangles about the origin, one after another round the whole circle, as §8.7.4.5.5's
    /// edge flag 2 states them.
    fn fan(count: u16) -> Vec<Triangle> {
        let rim = |at: u16| {
            let turn = std::f32::consts::TAU * f32::from(at.checked_rem(count).unwrap_or(0))
                / f32::from(count);
            Point::new(100.0 * turn.cos(), 100.0 * turn.sin())
        };
        (0..count)
            .map(|at| Triangle {
                points: [Point::new(0.0, 0.0), rim(at), rim(at.saturating_add(1))],
                corners: Corners::Colours([grey(0.5); 3]),
            })
            .collect()
    }

    fn canvas() -> MeshCanvas<'static> {
        MeshCanvas::new(Transform::IDENTITY, Transform::IDENTITY)
    }

    /// Review 3174's H20: a fan's sides all leave one corner, and each is tried against the few in
    /// its own direction rather than against every other.
    #[test]
    fn a_fan_tries_a_few_corners_a_side() {
        let triangles = fan(2000);
        let mut canvas = canvas();
        canvas.plan(&triangles).expect("a fan is planned");
        assert!(
            canvas.cuts.values().all(Vec::is_empty),
            "no corner lies on a side"
        );
        // 4 000 sides, 2 000 of them from the centre: every pair of those is 4 000 000.
        assert!(canvas.tried <= 4 * 4000, "{} corners tried", canvas.tried);
    }

    /// The order loses no corner: against a mesh whose spokes hold corners at every distance, the
    /// ends found along each side are all of those [`Side::through`] accepts from that corner.
    #[test]
    fn the_ends_found_along_a_side_are_all_that_lie_on_it() {
        let mut sides = Vec::new();
        for spoke in 0..24_u8 {
            let turn = std::f32::consts::TAU * f32::from(spoke) / 24.0;
            for step in 0..20_i32 {
                let reach = 100.0 * 0.5_f32.powi(step);
                for lean in [0.0, 0.9e-2, -0.9e-2, 1.1e-2] {
                    let end = Point::new(
                        reach.mul_add(turn.cos(), -(lean * turn.sin())),
                        reach.mul_add(turn.sin(), lean * turn.cos()),
                    );
                    sides.push(Side::new(Point::new(0.0, 0.0), end));
                }
            }
        }
        let leaving = Leaving::new(&sides);
        let mut accepted = 0_usize;
        for side in &sides {
            for at in [side.low, side.high] {
                let found: HashSet<[u32; 2]> =
                    leaving.along(at, side).into_iter().map(bits).collect();
                for other in &sides {
                    let far = if same(other.low, at) {
                        other.high
                    } else if same(other.high, at) {
                        other.low
                    } else {
                        continue;
                    };
                    if side.through(far).is_some() {
                        accepted += 1;
                        assert!(
                            found.contains(&bits(far)),
                            "{far:?} from {at:?} on {side:?}"
                        );
                    }
                }
            }
        }
        assert!(accepted > 1000, "only {accepted} ends lie on a side");
    }

    /// Sides along each other by the thousand are given up at the bound rather than joined pair by
    /// pair: each triangle has a side on the x axis, from the origin to its own reach.
    #[test]
    fn sides_that_lie_along_each_other_are_the_region_at_the_bound() {
        let triangles: Vec<Triangle> = (1..=4000_u16)
            .map(|reach| Triangle {
                points: [
                    Point::new(0.0, 0.0),
                    Point::new(f32::from(reach), 0.0),
                    Point::new(1.0, f32::from(reach)),
                ],
                corners: Corners::Colours([grey(0.5); 3]),
            })
            .collect();
        let mut canvas = canvas();
        assert_eq!(canvas.plan(&triangles).err(), Some(Construct::Shading));
        assert!(
            canvas.tried <= 12_000 * MOST_TRIED_A_SIDE + 1,
            "{} corners tried",
            canvas.tried
        );
    }

    /// A parametric mesh past the page's elements is the region before any side is joined.
    #[test]
    fn a_parametric_mesh_past_the_elements_is_refused_before_its_sides_are_joined() {
        let ramp = Ramp {
            stops: [0.0, 1.0]
                .into_iter()
                .map(|at| pdf_render::Stop {
                    at,
                    colour: grey(at),
                })
                .collect(),
        };
        let stops: Vec<Written> = ramp
            .stops
            .iter()
            .map(|stop| Written {
                offset: stop.at,
                colour: stop.colour,
                opaque: true,
            })
            .collect();
        let triangle = Triangle {
            points: [
                Point::new(0.0, 0.0),
                Point::new(1.0, 0.0),
                Point::new(0.0, 1.0),
            ],
            corners: Corners::Parameters([0.0, 1.0, 0.5]),
        };
        let mut canvas = canvas();
        canvas.ramp = Some((&ramp, &stops));
        let most = MOST_MESH_ELEMENTS / (GRADIENT_ELEMENTS + 2);
        assert_eq!(
            canvas.plan(&vec![triangle; most + 1]).err(),
            Some(Construct::Shading)
        );
        assert_eq!(canvas.tried, 0);
    }
}
