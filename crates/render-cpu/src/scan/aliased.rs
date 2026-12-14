//! A mark drawn aliased past the library's range is scan-converted on the page's grid — ISO 32000-2
//! §10.7.4, ADR 5767.
//!
//! A mark neither the library's anti-aliased converter nor [`crate::area`] reaches is drawn without
//! anti-aliasing (the module comment of [`super`]), and on a page wider or taller than
//! [`super::MEASURED_LIMIT`] that is every mark on its far side. §10.7.4 fixes the pixel a strip or a
//! window shows as the half-open square `[i, i+1) × [j, j+1)` of the page's own grid, so a strip owes
//! each of its pixels what the page drawn whole has there. `tiny-skia`'s aliased converter does not
//! keep that: its edge clipper chops an edge that crosses a surface's first row at that row, and its
//! fixed-point walk then steps from the chop rather than from the edge's own top, so an edge's
//! crossing of a row depends on where the surface began — 7 203 pixels of `evince-1013-0.pdf`, 136 005
//! pixels wide, moved by one between the page drawn whole and the same page in three strips.
//!
//! So such a mark is converted here instead, and **each row's pixels are a function of the page's
//! vertices and the row's number alone**: the path is mapped by the page's matrix and flattened there,
//! in `f64`, and the pixels painted are the ones §10.7.4 names for a device that paints a pixel whole
//! or not at all:
//!
//! > A shape shall be scan-converted by painting any pixel whose half-open square region intersects
//! > the shape, no matter how small the intersection is.
//!
//! A pixel the shape's interior meets is one whose centre `(i + ½, j + ½)` lies inside under the
//! mark's fill rule, or one an edge of the flattened shape passes through the open square of: an edge
//! has the inside on at least one side, so the square holds interior points beside it. Shapes are
//! half-open as pixels are — "boundaries along their 'floor' sides, but not along their 'ceiling'
//! sides" — so an edge lying along a square's side meets the square only where the shape lies on the
//! square's side of it, which the centre has already answered; that is why an edge counts only for a
//! square whose interior it crosses. Edges stated exactly twice in opposite directions are taken out
//! first, since they change no winding anywhere and a subpath that retraces itself encloses nothing
//! (ADR 2330); two such edges that only partly coincide are counted as edges, which can paint a
//! pixel along a zero-width spike of a path that has area elsewhere. A shape with no area at all is
//! ADR 2330's and is drawn as `pdf_render::collapsed` decides. This is the clause's rule where the
//! anti-aliased branches depart from it by painting a crossed pixel at its area (ADR 1560): a render
//! asked for without anti-aliasing, and a mark past the range, paint whole pixels, and the reason
//! for that departure does not reach them (ADR 7270). Only the surface's corner, a whole number of
//! pixels, is taken off at the end.
//!
//! A curve is flattened into a number of chords fixed by its control polygon on the page, so its
//! chords are the same on every surface; the number is held to [`MOST_CHORDS`], which a curve whose
//! control points are a damaged stream's 10^25 reaches without its chords costing more than that.
//!
//! # A path's edges are bounded as one curve's chords are
//!
//! [`MOST_CHORDS`] bounds one curve, and nothing bounded their sum over a path: a stroke whose width
//! on the page is millions of pixels states its outline's joins and caps as curves of that size,
//! each flattened into the most chords a curve may take, and the edges of one such outline on the
//! first page of `PDFBOX-4778-0.pdf` grew past 3.2 GB before the allocation failed. So a path's
//! edges are counted from its segments before one is built — one for each straight segment and
//! each subpath's closing segment, [`chords`] for each curve — and a path stating more than
//! [`MOST_EDGES`] is refused by name (`CpuRasterError::PathEdges`) rather than drawn without it: a
//! page missing the mark would be a plausible wrong image. ADR 6285.

use crate::CpuRasterError;

/// The flattening tolerance, in device pixels: a chord leaves its curve by at most about this much,
/// so a pixel the curve meets by less than this may be met by no chord, and one no chord should
/// meet may be. §10.7.4's own premise is the flattened shape: "curves have been flattened to
/// sequences of straight lines".
const TOLERANCE: f64 = 0.125;

/// The most chords one curve is flattened into.
const MOST_CHORDS: u32 = 4096;

/// The most edges one path is flattened into: [`pdf_render::MOST_PATH_EDGES`], the number raster's
/// processor lane reads as well, which is 160 MiB of [`Edge`]s here. The bound is principle 3's, as
/// `crate::composited`'s is, and each strip and window of a page converts a path again (ADR 6285).
pub(crate) const MOST_EDGES: u64 = pdf_render::MOST_PATH_EDGES;

/// A rectangle of a surface, in whole pixels, as `[left, right) × [top, bottom)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Run {
    pub(super) left: u32,
    pub(super) top: u32,
    pub(super) right: u32,
    pub(super) bottom: u32,
}

/// One edge of the flattened shape on the page, stated top to bottom, or left to right where it is
/// horizontal.
#[derive(Clone, Copy)]
struct Edge {
    top: (f64, f64),
    bottom: (f64, f64),
    /// `+1` for an edge stated downward, `-1` for one stated upward: §8.5.3.3.2's direction. A
    /// horizontal edge crosses no row's centre line and so changes no winding [`runs`] counts; its
    /// sign says only whether it was stated rightward, so that its retracing cancels it. After
    /// [`cancelled`], the sum of the directions of the edges stated with this geometry.
    winding: i32,
}

impl Edge {
    fn between(from: (f64, f64), to: (f64, f64)) -> Option<Self> {
        // An edge of no length meets no square's interior and crosses no centre line.
        if from == to {
            return None;
        }
        #[expect(
            clippy::float_cmp,
            reason = "exactly horizontal is the one case with no row to cross; a hair off it is an \
                      edge like any other"
        )]
        let horizontal = from.1 == to.1;
        if horizontal {
            return Some(if from.0 < to.0 {
                Self {
                    top: from,
                    bottom: to,
                    winding: 1,
                }
            } else {
                Self {
                    top: to,
                    bottom: from,
                    winding: -1,
                }
            });
        }
        Some(if from.1 < to.1 {
            Self {
                top: from,
                bottom: to,
                winding: 1,
            }
        } else {
            Self {
                top: to,
                bottom: from,
                winding: -1,
            }
        })
    }

    /// Where the edge crosses the horizontal line at `y`, from its two stated ends alone.
    fn crossing(&self, y: f64) -> f64 {
        let (x0, y0) = self.top;
        let (x1, y1) = self.bottom;
        x0 + (y - y0) * (x1 - x0) / (y1 - y0)
    }

    /// The columns `[first, past)` of row `row` whose open squares `(i, i+1) × (row, row+1)` this
    /// edge passes through, held to `[low, high]`; `None` where it passes through none.
    ///
    /// The part of the edge inside the row's open band is an open segment whose `x` runs over the
    /// open interval between its two ends there (a horizontal edge, inside the band, over the
    /// closed one), and the open square `(i, i+1)` meets either exactly where `i < right` and
    /// `i + 1 > left`: the columns `floor(left)` up to `ceil(right)`. A vertical edge on a whole
    /// column meets no square's interior, and that formula gives it none.
    fn columns_through(&self, row: f64, low: i64, high: i64) -> Option<(i64, i64)> {
        let (from, to) = (row, row + 1.0);
        #[expect(
            clippy::float_cmp,
            reason = "exactly horizontal, as `Edge::between` decided it"
        )]
        let horizontal = self.top.1 == self.bottom.1;
        let (start, end) = if horizontal {
            if !(from < self.top.1 && self.top.1 < to) {
                return None;
            }
            (self.top.0, self.bottom.0)
        } else {
            if !(self.top.1 < to && self.bottom.1 > from) {
                return None;
            }
            let upper = if self.top.1 >= from {
                self.top.0
            } else {
                self.crossing(from)
            };
            let lower = if self.bottom.1 <= to {
                self.bottom.0
            } else {
                self.crossing(to)
            };
            (upper, lower)
        };
        let (left, right) = (start.min(end), start.max(end));
        let first = clamped(left.floor(), low, high);
        let past = clamped(right.ceil(), low, high);
        (first < past).then_some((first, past))
    }

    /// The order [`cancelled`] groups edges in: by top, then by bottom.
    fn geometry(&self, other: &Self) -> std::cmp::Ordering {
        self.top
            .1
            .total_cmp(&other.top.1)
            .then(self.top.0.total_cmp(&other.top.0))
            .then(self.bottom.1.total_cmp(&other.bottom.1))
            .then(self.bottom.0.total_cmp(&other.bottom.0))
    }
}

/// `edges` with each set stated at one geometry made one edge of their summed direction, and the
/// sets whose directions cancel taken out, sorted by top.
///
/// Edges stated at the same two ends in opposite directions change no winding anywhere, so the
/// centre test is the same without them; and §10.7.4 paints a pixel an edge crosses because the
/// inside lies on one side of it, which a retraced edge does not have. A subpath that retraces
/// itself encloses no area and marks nothing (ADR 2330), and this is that, edge by edge.
fn cancelled(mut edges: Vec<Edge>) -> Vec<Edge> {
    edges.sort_unstable_by(Edge::geometry);
    let mut kept: Vec<Edge> = Vec::with_capacity(edges.len());
    for edge in edges {
        match kept.last_mut() {
            Some(last) if last.geometry(&edge).is_eq() => {
                last.winding = last.winding.saturating_add(edge.winding);
            }
            _ => kept.push(edge),
        }
    }
    kept.retain(|edge| edge.winding != 0);
    kept
}

/// `value`, a whole number or not a number, held to `[low, high]`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "`low` and `high` bound a surface on the page's grid, within ±2^33 and exact in f64, \
              and the cast is of a whole number strictly between them"
)]
fn clamped(value: f64, low: i64, high: i64) -> i64 {
    if value.is_nan() || value <= low as f64 {
        low
    } else if value >= high as f64 {
        high
    } else {
        value as i64
    }
}

/// The page's matrix applied in `f64`.
fn mapped(grid: tiny_skia::Transform, point: tiny_skia::Point) -> (f64, f64) {
    let (x, y) = (f64::from(point.x), f64::from(point.y));
    (
        f64::from(grid.sx) * x + f64::from(grid.kx) * y + f64::from(grid.tx),
        f64::from(grid.ky) * x + f64::from(grid.sy) * y + f64::from(grid.ty),
    )
}

/// The number of chords a curve with these control points on the page is flattened into: the
/// largest second difference of the control polygon bounds a uniform subdivision's distance from
/// the curve by `difference / (8 n²)` for a quadratic and three quarters of that per difference for
/// a cubic.
fn chords(points: &[(f64, f64)]) -> u32 {
    let largest = points
        .windows(3)
        .map(|w| {
            let x = w[0].0 - 2.0 * w[1].0 + w[2].0;
            let y = w[0].1 - 2.0 * w[1].1 + w[2].1;
            x.hypot(y)
        })
        .fold(0.0_f64, f64::max);
    let wanted = (largest / (8.0 * TOLERANCE)).sqrt().ceil();
    if wanted.is_nan() || wanted >= f64::from(MOST_CHORDS) {
        MOST_CHORDS
    } else {
        // `wanted` is a whole number in `[0, MOST_CHORDS)`, checked just above.
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a whole number in [0, MOST_CHORDS), checked on the line above"
        )]
        let whole = wanted as u32;
        whole.max(1)
    }
}

/// The point at `t` of the Bézier curve on `points`, by de Casteljau's construction.
fn on_curve(points: &[(f64, f64)], t: f64) -> (f64, f64) {
    let mut level: Vec<(f64, f64)> = points.to_vec();
    while level.len() > 1 {
        level = level
            .windows(2)
            .map(|pair| {
                (
                    pair[0].0 + (pair[1].0 - pair[0].0) * t,
                    pair[0].1 + (pair[1].1 - pair[0].1) * t,
                )
            })
            .collect();
    }
    level.first().copied().unwrap_or_default()
}

/// Hands `each` the pieces of `path` mapped by `grid`, every subpath closed as a fill closes it: a
/// straight segment as its two ends, a curve as its control points from its start. `None` where a
/// vertex maps to no finite point, which the library would draw nothing for either.
fn walk(
    path: &tiny_skia::Path,
    grid: tiny_skia::Transform,
    mut each: impl FnMut(&[(f64, f64)]),
) -> Option<()> {
    let mut start: Option<(f64, f64)> = None;
    let mut at = (0.0, 0.0);
    for segment in path.segments() {
        match segment {
            tiny_skia::PathSegment::MoveTo(point) => {
                if let Some(first) = start {
                    each(&[at, first]);
                }
                at = mapped(grid, point);
                start = Some(at);
            }
            tiny_skia::PathSegment::LineTo(point) => {
                let to = mapped(grid, point);
                each(&[at, to]);
                at = to;
            }
            tiny_skia::PathSegment::QuadTo(control, point) => {
                let end = mapped(grid, point);
                each(&[at, mapped(grid, control), end]);
                at = end;
            }
            tiny_skia::PathSegment::CubicTo(first, second, point) => {
                let end = mapped(grid, point);
                each(&[at, mapped(grid, first), mapped(grid, second), end]);
                at = end;
            }
            tiny_skia::PathSegment::Close => {
                if let Some(first) = start {
                    each(&[at, first]);
                    at = first;
                }
            }
        }
        if !(at.0.is_finite() && at.1.is_finite()) {
            return None;
        }
    }
    if let Some(first) = start {
        each(&[at, first]);
    }
    Some(())
}

/// The edges [`edges`] states for `path` under `grid`, a horizontal one included: one for each
/// straight segment and each closing segment, and [`chords`] for each curve. Counted without
/// building one, so that a path past [`MOST_EDGES`] costs nothing to refuse.
fn stated_edges(path: &tiny_skia::Path, grid: tiny_skia::Transform) -> Option<u64> {
    let mut count: u64 = 0;
    walk(path, grid, |piece| {
        let stated = match piece {
            [_, _] => 1,
            curve => u64::from(chords(curve)),
        };
        count = count.saturating_add(stated);
    })?;
    Some(count)
}

/// The edges of `path` mapped by `grid`, of which [`stated_edges`] counted `stated`; `None` where a
/// vertex maps to no finite point.
fn edges(path: &tiny_skia::Path, grid: tiny_skia::Transform, stated: usize) -> Option<Vec<Edge>> {
    let mut edges = Vec::with_capacity(stated);
    walk(path, grid, |piece| match *piece {
        [from, to] => edges.extend(Edge::between(from, to)),
        _ => flatten(&mut edges, piece),
    })?;
    Some(edges)
}

/// The edges of `path` mapped by `grid`, counted by [`stated_edges`] before one is built; `None`
/// where a vertex maps to no finite point.
///
/// # Errors
///
/// [`CpuRasterError::PathEdges`] where the path states more than [`MOST_EDGES`].
fn bounded_edges(
    path: &tiny_skia::Path,
    grid: tiny_skia::Transform,
) -> Result<Option<Vec<Edge>>, CpuRasterError> {
    let Some(stated) = stated_edges(path, grid) else {
        return Ok(None);
    };
    if stated > MOST_EDGES {
        return Err(CpuRasterError::PathEdges {
            edges: stated,
            limit: MOST_EDGES,
        });
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "at most MOST_EDGES, 2^22, checked just above"
    )]
    let stated = stated as usize;
    Ok(edges(path, grid, stated))
}

/// Appends the chords of the curve on `points` to `edges`.
fn flatten(edges: &mut Vec<Edge>, points: &[(f64, f64)]) {
    let count = chords(points);
    let mut from = points[0];
    for k in 1..=count {
        let to = if k == count {
            points.last().copied().unwrap_or(from)
        } else {
            on_curve(points, f64::from(k) / f64::from(count))
        };
        edges.extend(Edge::between(from, to));
        from = to;
    }
}

/// The first whole number `i` whose centre `i + ½` is at or past `x`, held to `[low, high]`.
fn first_centre_at_or_past(x: f64, low: i64, high: i64) -> i64 {
    clamped((x - 0.5).ceil(), low, high)
}

/// The runs of pixels of a `width` × `height` surface whose first column and row on the page's grid
/// are `corner` that `path` mapped by `grid` meets under `fill_rule`, as the module comment states
/// §10.7.4's rule; `None` where a vertex maps to no finite point. Vertically adjacent rows with the
/// same pixels are one run.
///
/// # Errors
///
/// [`CpuRasterError::PathEdges`] where `path` states more edges than [`MOST_EDGES`] (see
/// [`bounded_edges`]).
pub(super) fn runs(
    path: &tiny_skia::Path,
    fill_rule: tiny_skia::FillRule,
    grid: tiny_skia::Transform,
    corner: (u32, u32),
    (width, height): (u32, u32),
) -> Result<Option<Vec<Run>>, CpuRasterError> {
    let Some(edges) = bounded_edges(path, grid)? else {
        return Ok(None);
    };
    let edges = cancelled(edges);
    let (left, top) = (i64::from(corner.0), i64::from(corner.1));
    let (right, bottom) = (
        left.saturating_add(i64::from(width)),
        top.saturating_add(i64::from(height)),
    );
    let highest = edges
        .iter()
        .map(|edge| edge.top.1)
        .fold(f64::INFINITY, f64::min);
    let lowest = edges
        .iter()
        .map(|edge| edge.bottom.1)
        .fold(f64::NEG_INFINITY, f64::max);
    // Rows whose open band `(j, j+1)` meets `[highest, lowest]`, on the surface: every row an edge
    // passes through, and so every row whose centre line lies in `[highest, lowest)`.
    let first_row = clamped(highest.floor(), top, bottom);
    let past_row = clamped(lowest.ceil(), top, bottom);

    let mut runs: Vec<Run> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    let mut previous: Vec<(u32, u32)> = Vec::new();
    let mut spans: Vec<(u32, u32)> = Vec::new();
    let mut crossings: Vec<(f64, i32)> = Vec::new();
    let mut active: Vec<Edge> = Vec::new();
    let mut next = 0;
    // The edges whose rows reach this row's band: everything whose top is above its floor and
    // whose bottom is below its ceiling, which `Edge::columns_through` asks exactly.
    let mut through: Vec<Edge> = Vec::new();
    let mut next_through = 0;
    for row in first_row..past_row {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a row of a surface, within ±2^33 and exact in f64"
        )]
        let floor = row as f64;
        let centre = floor + 0.5;
        while let Some(edge) = edges.get(next_through)
            && edge.top.1 < floor + 1.0
        {
            through.push(*edge);
            next_through = next_through.saturating_add(1);
        }
        through.retain(|edge| edge.bottom.1 > floor);
        while next < edges.len() && edges[next].top.1 <= centre {
            active.push(edges[next]);
            next = next.saturating_add(1);
        }
        active.retain(|edge| edge.bottom.1 > centre);
        crossings.clear();
        crossings.extend(
            active
                .iter()
                .filter(|edge| edge.top.1 <= centre)
                .map(|edge| (edge.crossing(centre), edge.winding)),
        );
        crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
        spans.clear();
        centre_spans(&crossings, fill_rule, (left, right), &mut spans);
        for edge in &through {
            if let Some((from, to)) = edge.columns_through(floor, left, right) {
                spans.push((
                    column(from.saturating_sub(left)),
                    column(to.saturating_sub(left)),
                ));
            }
        }
        merge(&mut spans);
        let on_surface = column(row.saturating_sub(top));
        if spans == previous {
            for &index in &open {
                runs[index].bottom = on_surface.saturating_add(1);
            }
        } else {
            open.clear();
            for &(from, to) in &spans {
                open.push(runs.len());
                runs.push(Run {
                    left: from,
                    top: on_surface,
                    right: to,
                    bottom: on_surface.saturating_add(1),
                });
            }
            std::mem::swap(&mut previous, &mut spans);
        }
    }
    Ok(Some(runs))
}

/// Appends to `spans` the columns of `[left, right)`, less `left`, whose centres lie inside under
/// `fill_rule` on a row whose centre line the edges cross at `crossings`, sorted by `x`.
fn centre_spans(
    crossings: &[(f64, i32)],
    fill_rule: tiny_skia::FillRule,
    (left, right): (i64, i64),
    spans: &mut Vec<(u32, u32)>,
) {
    let mut winding = 0_i32;
    let mut entered = 0.0;
    for &(x, direction) in crossings {
        let was_inside = inside(fill_rule, winding);
        winding = winding.wrapping_add(direction);
        let is_inside = inside(fill_rule, winding);
        if !was_inside && is_inside {
            entered = x;
        } else if was_inside && !is_inside {
            let from = first_centre_at_or_past(entered, left, right);
            let to = first_centre_at_or_past(x, left, right);
            if from < to {
                // Both lie in `[left, right]` on the page, so less `left` they are columns of
                // the surface, within its width.
                spans.push((
                    column(from.saturating_sub(left)),
                    column(to.saturating_sub(left)),
                ));
            }
        }
    }
}

/// `spans` sorted and joined where they meet or overlap, so that one row's pixels are stated once.
fn merge(spans: &mut Vec<(u32, u32)>) {
    spans.sort_unstable();
    spans.dedup_by(|later, kept| {
        let meets = kept.1 >= later.0;
        if meets {
            kept.1 = kept.1.max(later.1);
        }
        meets
    });
}

/// Whether a winding number is inside under `fill_rule` — §8.5.3.3.2 and §8.5.3.3.3.
fn inside(fill_rule: tiny_skia::FillRule, winding: i32) -> bool {
    match fill_rule {
        tiny_skia::FillRule::Winding => winding != 0,
        tiny_skia::FillRule::EvenOdd => winding % 2 != 0,
    }
}

/// A column or row of a surface, which [`runs`] has held to `[0, extent]` with the extent a `u32`.
fn column(value: i64) -> u32 {
    u32::try_from(value.max(0)).unwrap_or(u32::MAX)
}

/// The runs drawn in `paint` onto `pixmap` through `mask`, as one aliased fill of whole-pixel
/// rectangles under no matrix: every edge lies on the grid, so any converter states them alike.
pub(super) fn paint(
    pixmap: &mut tiny_skia::PixmapMut<'_>,
    runs: &[Run],
    paint: &tiny_skia::Paint<'_>,
    positioned_by: tiny_skia::Transform,
    mask: Option<&tiny_skia::Mask>,
) {
    let Some(rectangles) = rectangles(runs) else {
        return;
    };
    let mut paint = paint.clone();
    paint.anti_alias = false;
    // The step `fill_path` takes with a matrix before it draws under none (trap 2).
    paint.shader.transform(positioned_by);
    pixmap.fill_path(
        &rectangles,
        &paint,
        tiny_skia::FillRule::Winding,
        tiny_skia::Transform::identity(),
        mask,
    );
}

/// The runs written into `mask` at full coverage.
pub(super) fn cover(mask: &mut tiny_skia::Mask, runs: &[Run]) {
    let width = mask.width() as usize;
    let data = mask.data_mut();
    for run in runs {
        for row in run.top..run.bottom {
            let start = (row as usize).saturating_mul(width);
            let cells =
                start.saturating_add(run.left as usize)..start.saturating_add(run.right as usize);
            if let Some(cells) = data.get_mut(cells) {
                cells.fill(u8::MAX);
            }
        }
    }
}

/// The runs as one path of disjoint rectangles; `None` for no runs.
fn rectangles(runs: &[Run]) -> Option<tiny_skia::Path> {
    // A rectangle is five verbs and four points (`PathBuilder::push_rect`).
    let mut builder = tiny_skia::PathBuilder::with_capacity(
        runs.len().saturating_mul(5),
        runs.len().saturating_mul(4),
    );
    for run in runs {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a surface's own columns and rows, which `rasterize` bounds by 2^24, exact in \
                      f32"
        )]
        let rect = tiny_skia::Rect::from_ltrb(
            run.left as f32,
            run.top as f32,
            run.right as f32,
            run.bottom as f32,
        );
        if let Some(rect) = rect {
            builder.push_rect(rect);
        }
    }
    builder.finish()
}
