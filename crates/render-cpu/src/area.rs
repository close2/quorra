//! A path's coverage measured as **area**, with nothing between the geometry and the level —
//! ISO 32000-2 §10.7.4.
//!
//! # What this is for
//!
//! `doc/todo/_scan-conversion.md`'s departure (1) is that both backends anti-alias, which
//! replaces the clause's "painting any pixel whose half-open square region intersects the shape"
//! with coverage proportional to area. The departure's own second half is *how finely* that area
//! is measured, and for everything that is not axis-aligned rectangles this backend measured it to
//! a sixteenth of a pixel: `tiny-skia`'s anti-aliased path converter supersamples four times per
//! pixel row and quantises a run along `x` to quarter-pixel steps, so the only coverages it can
//! state for a pixel one edge crosses are the sixteen multiples of a sixteenth. §10.7.4's first paragraph is what a lattice is on
//! the wrong side of:
//!
//! > Its coordinates are mapped into device space but not rounded to device pixel boundaries.
//!
//! and its third sentence is what a lattice *reached by rounding* breaks in the direction the
//! `shall` forbids:
//!
//! > The area covered by painted pixels shall always be at least as large as the area of the
//! > original shape.
//!
//! ADR 0476 gave an axis-aligned rectangle its own exact coverage, ADR 0583 a path stating
//! several, ADR 0226 a shape thinner than the quantum that measures it. This module is the
//! general case those three left: a glyph, a curve, a diagonal, a stroke's outline. ADR 1082.
//!
//! # The construction, derived from the clause's own definition of a pixel
//!
//! §10.7.4 identifies a pixel by flooring a point and gives it the region
//! `[i, i+1) × [j, j+1)`, and §8.5.3.3's two fill rules define insideness by a **winding
//! number**. So the coverage a path gives pixel `(i, j)` is the integral of its winding number
//! over that square, taken through whichever rule is in force. Written as an integral it needs
//! no sampling at all.
//!
//! Take one directed edge and one pixel row `[j, j+1)`. A point `(px, py)` is enclosed by that
//! edge exactly when the edge crosses the horizontal line `y = py` at some `x` below `px`, and
//! it contributes `+1` or `−1` there according to the edge's direction. So, with `X(y)` the
//! edge's `x` at height `y` and `w = ±1` its direction, the edge's share of the integral over
//! pixel `(i, j)` is
//!
//! ```text
//!   w · ∫ clamp(i + 1 − X(y), 0, 1) dy
//! ```
//!
//! over the part of the row the edge spans — the inner `clamp` being the width of the part of
//! the column that lies to the right of the edge at that height. Call that quantity `S(i)`.
//! `S` is zero for every column left of the edge and `w · dy` for every column right of it, so
//! the **differences** `S(i) − S(i−1)` are non-zero only on the columns the edge actually
//! touches: accumulate those differences for every edge, then run a prefix sum along the row and
//! the sum at column `i` is the whole path's winding integral there. That is the one
//! multiplication per touched column this module is made of, and it is exact rather than
//! sampled.
//!
//! The integral itself is elementary. Over one row the edge is a straight segment from `x₀` to
//! `x₁`, so substituting `w = u − x` turns it into the antiderivative of a clamped ramp,
//! [`ramp_integral`], evaluated twice — which is [`shadow`], and which is exact at every
//! placement including a vertical edge, where the two evaluations coincide and the clamp is the
//! answer on its own.
//!
//! # The fill rule is applied to the sum, which is where §8.5.3.3 enters
//!
//! The prefix sum is a *signed* winding integral, so the two rules of §8.5.3.3 are two ways of
//! reading it: the non-zero rule takes its magnitude, capped at the whole pixel, and the
//! even-odd rule folds it into `0..=1` with period two. Both are exact wherever the winding inside
//! a pixel takes two adjacent values only, which is every simple path. Where it takes more —
//! portions of the path overlapping, or wound against one another — the pixels are measured a
//! second way: cut at every height where two edges cross, the edges stand in one order in each
//! piece of the row, and only those where the rule's answer changes are deposited, at a unit
//! weight. The sum over that boundary is the area of the filled set itself (ADR 1341), taken one
//! cluster of a row at a time (ADR 1347).
//!
//! A mark stated as many portions that overlap one another almost everywhere — ADR 1348's pieces
//! of a stroke folding tighter than its half-width — would cost that second measurement a pair of
//! its pieces at every height, so [`fill_union`] finds the filled set's boundary for the whole
//! mark first, in [`union`], and accumulates that instead: the same closed form, over a boundary
//! that no longer overlaps itself, and no second measurement (ADR 2122).
//!
//! # What it declines, and why each
//!
//! - **An overlapping row past [`SET_WORK`].** The second measurement is quadratic in the edges
//!   one row holds where they all overlap in `x`, so a mark that would spend more is left to the
//!   library's converter, which applies the rule per sample. A cost guard and not a condition.
//! - **A row wider than [`CELL_BUDGET`].** The accumulator is one `f32` per pixel of the mark's
//!   own device extent, so a region past the budget is measured a run of its rows at a time
//!   ([`Region::runs`]), and only a single row past it is left to the library's converter. Both are
//!   cost guards and neither is a condition — and the runs are what keep it so: a decline decided
//!   by the region's *height* is decided by how many rows the surface holds, which is a strip's
//!   choice rather than the mark's, and a page cut into strips then drew the same mark through two
//!   converters on either side of a cut (ADR 1819).
//! - **A mark outside the raster, or a transform that states no bounds.** There is nothing to
//!   measure.
//! - **A mark drawn without anti-aliasing**, which its caller asked for. `scan`'s range is not a
//!   reason: it bounds the library's fixed-point converter, and every coordinate here is stated
//!   against the region's own corner, so a mark past `SUPERSAMPLED_LIMIT` is measured where it
//!   lies — up to `scan`'s `MEASURED_LIMIT`, past which an `f32` coordinate no longer carries the
//!   precision this integral is built on (ADR 2058).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use tiny_skia::{FillRule, Path, PathSegment, Point, Transform};

mod placed;
mod union;

pub use union::UnionCondition;

/// The largest accumulator this module will build, in cells.
///
/// Four million is a page of ISO 32000-2 at 150 dpi with room over, and sixteen megabytes of
/// `f32` — the buffer is kept for the length of a band and grows to the largest run of rows that
/// band holds, so the figure bounds the buffer rather than a per-mark allocation. A mark past it is
/// measured in runs of rows ([`Region::runs`]); only a row wider than it is drawn by `tiny-skia`'s
/// converter, which is what drew every mark before this module existed.
const CELL_BUDGET: usize = 1 << 22;

/// How far a flattened curve may lie from the curve it stands for, in device pixels.
///
/// The clause states no number — §10.7.4 says only that "curves have been flattened to sequences
/// of straight lines" by the time its rules apply, and §10.7.2's flatness tolerance is about a
/// *marking* device and is a permission this tree already declines to need. So the number is
/// chosen, and it is chosen against the raster's own depth rather than against a renderer: a
/// chord lying `d` pixels from its curve moves a boundary pixel's coverage by at most `d`, so a
/// sixteenth of the smallest level an eight-bit mask can hold is `1/256` of a pixel. Below the
/// level the raster can show, in other words, which is the point at which finer flattening stops
/// being visible arithmetic.
const FLATNESS: f32 = 1.0 / 256.0;

/// The most line segments one curve is flattened into.
///
/// A cost guard rather than a condition: [`steps_for`] reaches it only where a cubic's second
/// difference passes 87 381 device pixels or a quadratic's 262 144, which takes control points
/// tens of thousands of pixels apart, and such a curve is flattened more coarsely than
/// [`FLATNESS`] rather than refused.
const STEPS_PER_CURVE: u32 = 4096;

/// The device pixels a mark can reach, as the accumulator's own extent.
///
/// Counted on the grid the mark's matrix maps onto, which for a window or a strip is the page's
/// (ADR 2133): every crossing is evaluated at the magnitude the page drawn whole evaluates it at,
/// and only the write into the surface's mask moves by the surface's corner on that grid.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Region {
    /// The first column, and the `x` every device coordinate is stated against: the mark's own on
    /// the page, which may lie left of the surface ([`Region::hidden`]).
    left: u32,
    /// The first row, and the `y` every device coordinate is stated against.
    top: u32,
    /// Columns in the region.
    width: u32,
    /// Rows in the region.
    height: u32,
    /// Where the surface the coverage is written into begins on that grid: its first column and
    /// row, `(0, 0)` where the matrix maps onto the surface itself.
    corner: (u32, u32),
}

impl Region {
    /// The part of the region the surface holds, on the page's grid: its first column and row, its
    /// columns and its rows.
    fn on_the_page(self) -> [u32; 4] {
        let hidden = self.hidden();
        [
            self.left.saturating_add(hidden),
            self.top,
            self.width.saturating_sub(hidden),
            self.height,
        ]
    }

    /// The region's first column and row on the surface it is written into.
    fn on_surface(self) -> (usize, usize) {
        (
            self.left.saturating_sub(self.corner.0) as usize,
            self.top.saturating_sub(self.corner.1) as usize,
        )
    }

    /// The region's columns left of the surface: measured, so that every row's sum is begun at the
    /// mark's own first column, and never written ([`region`], ADR 5798).
    fn hidden(self) -> u32 {
        self.corner.0.saturating_sub(self.left)
    }

    /// Cells the accumulator needs: one per pixel, plus the column a clamped edge is folded on to.
    fn cells(self) -> Option<usize> {
        let columns = (self.width as usize).checked_add(1)?;
        columns.checked_mul(self.height as usize)
    }

    /// The region as runs of whole rows, in order, none of whose accumulators is past
    /// [`CELL_BUDGET`] — the whole region where it fits.
    ///
    /// **A run is exactly what a strip is**, and that is why measuring in runs changes no pixel a
    /// region measured whole would have: every row's crossings are evaluated from the edges'
    /// device coordinates and the region's own corner, and a run's first row is the region's row
    /// at the same device height, so [`Accumulator::accumulate`] computes the same two `x` for it
    /// either way. What a run does not see is the rows outside it, which is what a strip does not
    /// see either: [`Accumulator::measure_overlapping_rows`] suspects a run by its own rows, and
    /// [`SET_WORK`] is spent per run (ADR 1819).
    ///
    /// [`region`] has already refused a row wider than the budget, so a run holds at least one row.
    fn runs(self) -> impl Iterator<Item = Self> {
        let columns = (self.width as usize).saturating_add(1);
        let rows = u32::try_from(CELL_BUDGET.checked_div(columns).unwrap_or(0))
            .unwrap_or(u32::MAX)
            .max(1);
        (0..self.height)
            .step_by(rows as usize)
            .map(move |offset| Self {
                top: self.top.saturating_add(offset),
                height: rows.min(self.height.saturating_sub(offset)),
                ..self
            })
    }

    /// How many of the region's columns lie on the surface: the width of every row
    /// [`Region::surface_rows`] names.
    fn shown(self) -> usize {
        self.width.saturating_sub(self.hidden()) as usize
    }

    /// The part of each of the region's rows that lies on a surface `stride` pixels wide, top to
    /// bottom, as a range of the surface's pixels: what [`read_off`] writes a row into, and so
    /// what [`clear`] clears and [`Kept`] keeps. `None` for a row no index reaches.
    fn surface_rows(self, stride: u32) -> impl Iterator<Item = Option<std::ops::Range<usize>>> {
        let stride = stride as usize;
        let (left, top) = self.on_surface();
        let shown = self.shown();
        (0..self.height as usize).map(move |row| {
            let start = top
                .checked_add(row)
                .and_then(|line| line.checked_mul(stride))
                .and_then(|line| line.checked_add(left))?;
            Some(start..start.saturating_add(shown))
        })
    }

    /// The region as six numbers, every one [`read_off`] and the accumulator read it by.
    fn key(self) -> [u32; 6] {
        [
            self.left,
            self.top,
            self.width,
            self.height,
            self.corner.0,
            self.corner.1,
        ]
    }
}

/// The pixels `path` drawn under `at` can reach on a `width` by `height` surface whose first pixel
/// lies at `corner` on the grid `at` maps onto.
///
/// Rounded outwards by a whole pixel on every side, which is `scan::reached_pixels`' own margin
/// and for its reason: the extent comes from control points and the coverage from this converter,
/// and a mark must not lose ink to a rectangle. `None` where the transform states no rectangle,
/// where the mark falls outside the surface, or where one row's accumulator would be past
/// [`CELL_BUDGET`] — a taller region is measured in [`Region::runs`], so its height declines
/// nothing.
pub(crate) fn region(
    path: &Path,
    at: Transform,
    (width, height): (u32, u32),
    corner: (u32, u32),
) -> Option<Region> {
    let bounds = path.bounds().transform(at)?;
    // From the mark's own first column on the page, not the surface's: a row's coverage is a
    // running sum from the region's first column, and an `f32` sum begun at a surface's edge
    // rounds a level apart from the page's (ADR 5798).
    let right = clamped(bounds.right() + 1.0, (corner.0, width));
    let left = clamped(bounds.left() - 1.0, (0, right));
    let top = clamped(bounds.top() - 1.0, (corner.1, height));
    let bottom = clamped(bounds.bottom() + 1.0, (corner.1, height));
    if left >= right || right <= corner.0 || top >= bottom {
        return None;
    }
    let region = Region {
        left,
        top,
        width: right.saturating_sub(left),
        height: bottom.saturating_sub(top),
        corner,
    };
    Region {
        height: 1,
        ..region
    }
    .cells()
    .filter(|cells| *cells <= CELL_BUDGET)?;
    region.cells()?;
    Some(region)
}

/// A device coordinate as a pixel index, rounded outwards and held inside the `extent` pixels
/// from `first` on.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is clamped into first..=first + extent before the cast, and a surface's \
              far edge is bounded by `rasterize`'s MAX_EXTENT = 2^24, every integer below which is \
              exact in f32"
)]
fn clamped(value: f32, (first, extent): (u32, u32)) -> u32 {
    if value.is_nan() {
        return first;
    }
    value
        .max(f32_of(first))
        .min(f32_of(first.saturating_add(extent))) as u32
}

/// Writes `path`'s exact coverage into `target`, one byte per pixel of a `width` by `height`
/// mask — ISO 32000-2 §10.7.4.
///
/// `cells` is the accumulator, kept by the caller and grown to the largest mark it has been asked
/// for; it is cleared here, so nothing is carried between marks. `region` must be the one
/// [`region`] returned for the same path, transform and extent.
///
/// It takes the **larger** of what is there and what it writes, which is `scan::mask_rectangle`'s
/// contract and holds for the same reason: every caller in this crate fills a region that is
/// already clear, so the two are the same value there.
///
/// # Why the level is a plain rounding and carries no floor
///
/// `pdf_render::expressible_coverage` states a positive coverage under one level *at* one level,
/// and the rectangle constructions in `scan` apply it to a mark none of whose pixels reaches one
/// (ADR 1374). This one does not apply it at all, and the difference is what the coverage is made
/// of. That function exists for a mark whose area was
/// deliberately moved into the paint's alpha by a substitution (ADR 0419), where a coverage
/// rounding to nothing is the substitution losing the mark it was built to keep. Here the
/// coverage is the shape's own area, measured where it lies; a shape too small for the raster to
/// show is the business of `pdf_render::collapsed`, `sub_pixel_bands` and `point_mark`, each of
/// which runs *before* this converter is reached and each of which answers §10.7.4's "no shape
/// ever disappears" for the shapes it names. Rounding to nearest therefore keeps anything above
/// half a level, which is every shape this converter is the right instrument for — and it keeps
/// the accumulator's own residue, of the order of `2^-24` per cell summed along a row, an order
/// of magnitude below the first level rather than lifted on to it.
///
/// # A tall region is measured a run of rows at a time
///
/// [`Region::runs`] says why that is the same measurement. Where a later run spends [`SET_WORK`]
/// the rows the earlier ones wrote are cleared again before `false` is returned, so the caller's
/// fallback still finds the clear region this function's contract promises it.
pub(crate) fn fill(
    buffers: &mut Buffers,
    target: &mut [u8],
    (width, region): (u32, Region),
    (path, overlapping): (&Path, bool),
    fill_rule: FillRule,
    at: Transform,
) -> bool {
    let suspect = overlapping
        || wound_both_ways(path, at)
        || suspected_beyond(
            (
                &mut buffers.cells,
                &mut buffers.windows,
                &mut buffers.suspicions,
            ),
            path,
            at,
            region,
        );
    // A mark that will be walked, on a page whose other half walks the same mark, is measured once
    // and read back the second time (ADR 6421).
    if suspect && let Some(kept) = buffers.kept.clone() {
        let input = KeptInput {
            path,
            at,
            region,
            rule: fill_rule,
            outline: overlapping,
        };
        return kept.fill(&input, (target, width), |target| {
            fill_runs(
                buffers,
                target,
                (width, region),
                (path, suspect),
                fill_rule,
                at,
            )
        });
    }
    fill_runs(
        buffers,
        target,
        (width, region),
        (path, suspect),
        fill_rule,
        at,
    )
}

/// [`fill`]'s measurement of a mark whose suspicion is settled, a run of rows at a time.
fn fill_runs(
    buffers: &mut Buffers,
    target: &mut [u8],
    (width, region): (u32, Region),
    (path, suspect): (&Path, bool),
    fill_rule: FillRule,
    at: Transform,
) -> bool {
    for run in region.runs() {
        if !fill_run(
            buffers,
            target,
            (width, run),
            (path, suspect),
            fill_rule,
            at,
        ) {
            let written = Region {
                height: run.top.saturating_sub(region.top),
                ..region
            };
            clear(target, (width, written));
            return false;
        }
    }
    true
}

/// [`fill`], for a mark stated as portions that overlap one another almost everywhere — ADR
/// 1348's pieces — measured from the boundary of the set they fill under the non-zero rule, found
/// once for the whole mark by [`union`] (ADR 2122). Where [`union`] declines the mark, which mark
/// and why, before anything is written (ADR 2280).
///
/// The boundary winds once round every point of the set and round no other, so the integral the
/// accumulator takes of it is the set's area in every pixel, which is what §10.7.4 owes the pixel
/// and what [`fill`]'s second measurement would have reached a pair of pieces at a time. It is
/// found from the whole mark and not from the region, so a strip and the page find the same one.
pub(crate) fn fill_union(
    buffers: &mut Buffers,
    target: &mut [u8],
    (width, region): (u32, Region),
    path: &Path,
    at: Transform,
) -> Result<(), UnionDecline> {
    let Buffers {
        cells,
        windows,
        union,
        placed,
        ..
    } = buffers;
    union.start();
    trace(union, path, at);
    // A copy of a mark this band has already settled — §8.7.3.1's tiling copies — is given that
    // mark's boundary moved, to within the rounding its traced coordinates carry (ADR 7949).
    let settled = if placed.place(path, at, &mut union.boundary) {
        Ok(())
    } else {
        let settled = union.settle();
        if settled.is_ok() {
            placed.keep(path, at, &union.boundary);
        }
        settled
    };
    // A test plants a boundary with a stretch missing here, to hold the decline's route.
    if tests::an_open_row_is_planted() {
        union.boundary.pop();
    }
    let union = &*union;
    let declined = |condition| UnionDecline {
        condition,
        pieces: union.pieces(),
        pixels: region.on_the_page(),
    };
    settled.map_err(declined)?;
    // Every row is checked closed before any is written, so that a declined mark leaves the
    // target as it found it for the converter that draws it instead: in the one pass that writes
    // where the region is one run, which is nearly every mark, and in a pass of its own before it
    // where it is several. A boundary [`union`] returns closes by construction, so a row that does
    // not is a defect, and a build with debug assertions stops on it (ADR 2268).
    // `region` has stated its accumulator, and a run's is no larger, so a run that states none is
    // past the budget the region was checked against.
    let several = region.runs().nth(1).is_some();
    if several {
        for run in region.runs() {
            let accumulator = boundary_accumulated((cells, windows), &union.boundary, run)
                .ok_or(UnionCondition::PastTheBudget)
                .map_err(declined)?;
            closed(&accumulator).map_err(declined)?;
        }
    }
    for run in region.runs() {
        let accumulator = boundary_accumulated((cells, windows), &union.boundary, run)
            .ok_or(UnionCondition::PastTheBudget)
            .map_err(declined)?;
        if !several {
            closed(&accumulator).map_err(declined)?;
        }
        read_off(&accumulator, target, (width, run), FillRule::Winding);
    }
    Ok(())
}

/// `Ok` where every row of a boundary's accumulator sums to nothing, which every boundary
/// [`union`] returns does by construction: a row that does not is a defect, and a build with debug
/// assertions stops on it (ADR 2268).
fn closed(accumulator: &Accumulator<'_>) -> Result<(), UnionCondition> {
    let closes = accumulator.every_row_closes();
    debug_assert!(
        closes || tests::an_open_row_is_planted(),
        "a row of the union's boundary does not close (ADR 2268)"
    );
    if closes {
        Ok(())
    } else {
        Err(UnionCondition::RowDoesNotClose)
    }
}

/// A mark the union of its pieces declined to the library's converter: which condition, how many
/// pieces, and where — ADR 2280.
///
/// **Said rather than only drawn**, because the library's converter draws such a mark at its own
/// sixteenths and a page drawn that way looks finished: a decline nobody hears is the silent
/// fallback `CLAUDE.md`'s first principle forbids. `scan::mask_fill` keeps every one in the
/// `area::Buffers` it was handed, and the draw hands them to its caller
/// ([`crate::CpuRasterizer::declined`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UnionDecline {
    /// Why the union declined it.
    pub condition: UnionCondition,
    /// How many pieces — subpaths holding an edge — the mark states.
    pub pieces: usize,
    /// The device pixels it reaches on the surface it was drawn on, on the page's grid: its first
    /// column, its first row, and how many columns and rows.
    pub pixels: [u32; 4],
}

impl std::fmt::Display for UnionDecline {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [left, top, width, height] = self.pixels;
        write!(
            formatter,
            "the fine edges of one shape are drawn a little coarser than the others (ADR 2280: a mark \
             of {} pieces, {width}×{height} pixels from ({left}, {top}), at the library's sixteenths \
             rather than at its exact area, because {})",
            self.pieces, self.condition
        )
    }
}

/// `boundary` accumulated over `run`, in `cells`; `None` where the run states no accumulator.
fn boundary_accumulated<'a>(
    (cells, windows): (&'a mut Vec<f32>, &'a mut Vec<Window>),
    boundary: &[[Point; 2]],
    run: Region,
) -> Option<Accumulator<'a>> {
    let (Some(count), Some(columns)) = (run.cells(), (run.width as usize).checked_add(1)) else {
        return None;
    };
    let rows = run.height as usize;
    let (values, windows) = prepared(cells, windows, (count, rows));
    let mut accumulator = Accumulator {
        values,
        columns,
        rows,
        origin: (f32_of(run.left), f32_of(run.top)),
        limit: f32_of(run.width),
        windows,
    };
    for &[from, to] in boundary {
        accumulator.accumulate(from, to);
    }
    Some(accumulator)
}

/// How far a row of a closed boundary's accumulator may sum from zero: half a level of 255,
/// which no pixel of the row can show, and far above the `f32` residue of the deposits a row of
/// a mark takes.
const CLOSED: f32 = 1.0 / 510.0;

/// Whether the part of the mark **outside** `region` shows it overlapping itself — the suspicion
/// [`Accumulator::measure_overlapping_rows`] takes of a mark as a whole, asked of the rows and the
/// columns the surface clamped away.
///
/// A mark is suspect as a whole because an overlap confined to pixels its path only partly covers
/// shows in no sign of its own row, and the rows beside it are what give it away. So the suspicion
/// has to be the **mark's**, not the surface's: a strip holding only rows of a glyph that show no
/// overlap measured them as the winding integral where the page, seeing the overlap in another
/// row, measured them as the filled set, and the two parted by 36 levels on the row beside the cut
/// on `bug1820909.1.pdf`'s first page. Accumulating the rows the surface leaves out makes the
/// answer the same in every division and on the whole page, where the page's own edge clamps a
/// mark exactly as a strip's does (ADR 1837).
///
/// **The columns are asked about for the same reason** (ADR 9689). A crossing past the region's last
/// column folds on to it ([`Accumulator::crossing`]), and there an overlap's deposits cancel: a
/// surface that cuts off the overlapping part of a mark sees none. So the mark is accumulated from
/// its own first column to its own last, wherever the surface ends, and where the surface cuts
/// columns off, its own rows are asked about over all of them too.
///
/// Bounded by the cell budget like everything here: a mark whose whole span passes it is asked about
/// over the region's columns alone, and one whose rows pass it over those
/// ([`whole_span_fits`]) keeps the suspicion of its own runs, as ADR 1819 §5 leaves it, and
/// `render_cpu::drawn_row_by_row` keeps such a fill's rows forbidden for that reason. A mark the
/// surface does not clamp costs one comparison.
///
/// # A mark divided into many regions is accumulated once per column span
///
/// The rows outside a region are most of a tall mark, so asking this afresh for every region
/// costs the mark's whole area once per region — and a clip divided into thousands of regions is
/// what a tiling pattern hands the clip cache: each cell's chain is the painted path cut to the
/// cell's own few rows, and `poppler-94351-0.pdf` builds about 75 000 of them under one page-wide
/// path, which cost 24 ms a build here and did not finish in two minutes (ADR 6309). So the
/// mark's rows are accumulated once, over its whole span, and [`Suspicions`] keeps the first and
/// last row that overlaps, which is all the question needs: an overlapping row lies outside the
/// region exactly where the first is above it or the last below it.
///
/// **Exact, and not a saving with a departure in it.** [`Accumulator::accumulate`] evaluates each
/// row from the edge's device coordinates and the row's own device `y` (`first + row`), so a row's
/// deposits are the same bits whichever span of rows it is accumulated in, and the pieces above
/// and below a region are the whole span less the region's rows. The columns are not like that, so
/// the answer is kept per `(left, width)`, the two numbers the accumulator's columns are made of:
/// one pair for a mark within the budget, whatever its regions.
fn suspected_beyond(
    (cells, windows, suspicions): (&mut Vec<f32>, &mut Vec<Window>, &mut Suspicions),
    path: &Path,
    at: Transform,
    region: Region,
) -> bool {
    let Some(bounds) = path.bounds().transform(at) else {
        return false;
    };
    // `region`'s own margins and rounding, without the clamp to the surface.
    let (top, bottom) = (
        (bounds.top() - 1.0).floor(),
        (bounds.bottom() + 1.0).floor(),
    );
    let own = (
        f32_of(region.top),
        f32_of(region.top.saturating_add(region.height)),
    );
    // Where [`region`] ends a mark no surface cuts on its right.
    let right = (bounds.right() + 1.0).floor();
    let cut_across = right > f32_of(region.left.saturating_add(region.width));
    if !cut_across && top >= own.0 && bottom <= own.1 {
        return false;
    }
    if !(bottom - top).is_finite() {
        return false;
    }
    let whole = cut_across
        .then(|| floored(right - f32_of(region.left)))
        .and_then(|width| u32::try_from(width).ok())
        .filter(|&width| whole_span_fits(bottom - top, width))
        .map(|width| Region { width, ..region });
    if whole.is_none() && !whole_span_fits(bottom - top, region.width) {
        return false;
    }
    let asked = whole.unwrap_or(region);
    let overlapping = suspicions.rows(path, at, (asked.left, asked.width), || {
        overlapping_rows((cells, windows), path, at, (asked, top, bottom))
    });
    overlapping.is_some_and(|(first, last)| whole.is_some() || first < own.0 || last >= own.1)
}

/// Whether `path` holds subpaths wound both ways, each enclosing at least [`RESIDUE`] of a
/// device pixel under `at` — the suspicion no sign of the accumulator can raise.
///
/// Two portions wound against each other in one pixel deposit `+a` and `−b` there, and where no
/// pixel of their row is covered more by one than by the other the row's integrals are `a − b`
/// throughout: no cell past one winding, no running sum past one, no sign against another. Both
/// of §8.5.3.3's rules read `|a − b|` from that, where the set they declare inside is `a + b` —
/// two thin bands side by side, one wound each way, vanish at `a = b` (review 2373 P02). The
/// signed integral has lost the difference, so the sign is taken from the path instead: portions
/// wound against one another are subpaths of opposite orientation, and a mark holding both is
/// measured as the set (ADR 9096). Mixed orientation is ordinary — `re` with a negative height,
/// a CAD or GIS producer's polygon set, §9.3.6's accumulated text clip holding TrueType and CFF
/// glyphs, whose outer contours are wound opposite ways — and so is a glyph's counter wound
/// against its outline, which the walk settles cluster by cluster and leaves where it reads
/// exactly ([`Accumulator::measure_row`]).
///
/// Each subpath's orientation is the sign of its enclosed area, `½∮(x dy − y dx)`, in closed form
/// over the segments as stated — `p₀ × p₁` for a line, `(2 p₀×p₁ + 2 p₁×p₂ + p₀×p₂) / 3` for a
/// quadratic and `(6 p₀×p₁ + 3 p₀×p₂ + p₀×p₃ + 3 p₁×p₂ + 3 p₁×p₃ + 6 p₂×p₃) / 10` for a
/// cubic, each twice the area — so nothing is flattened. Taken about the subpath's first point,
/// the closing segment §8.5.3.3.1 implies adds nothing. An affine map scales every area by its
/// determinant, so the orientations are compared in the path's own space and only the threshold
/// is scaled into device pixels: a subpath enclosing less than [`RESIDUE`] can cancel no level.
///
/// The residue left: one subpath folding back across itself, whose two lobes are wound against
/// each other and share pixels away from the crossing where it folds. A single subpath's
/// orientation does not show that, and finding it is finding the subpath's self-intersections.
fn wound_both_ways(path: &Path, at: Transform) -> bool {
    let cross = |a: (f64, f64), b: (f64, f64)| a.0 * b.1 - a.1 * b.0;
    let scale = f64::from(at.sx * at.sy - at.kx * at.ky).abs();
    // Twice the device area a subpath must enclose to state an orientation.
    let least = 2.0 * f64::from(RESIDUE);
    let (mut positive, mut negative) = (false, false);
    let mut settle = |twice: &mut f64| {
        let device = *twice * scale;
        positive |= device >= least;
        negative |= device <= -least;
        *twice = 0.0;
        positive && negative
    };
    let mut start = Point::zero();
    let mut current = (0.0_f64, 0.0_f64);
    let mut twice = 0.0_f64;
    let about = |point: Point, start: Point| {
        (
            f64::from(point.x) - f64::from(start.x),
            f64::from(point.y) - f64::from(start.y),
        )
    };
    for segment in path.segments() {
        match segment {
            PathSegment::MoveTo(point) => {
                if settle(&mut twice) {
                    return true;
                }
                start = point;
                current = (0.0, 0.0);
            }
            PathSegment::LineTo(point) => {
                let to = about(point, start);
                twice += cross(current, to);
                current = to;
            }
            PathSegment::QuadTo(control, point) => {
                let (control, to) = (about(control, start), about(point, start));
                twice +=
                    (2.0 * cross(current, control) + 2.0 * cross(control, to) + cross(current, to))
                        / 3.0;
                current = to;
            }
            PathSegment::CubicTo(first, second, point) => {
                let (first, second, to) = (
                    about(first, start),
                    about(second, start),
                    about(point, start),
                );
                twice += (6.0 * cross(current, first)
                    + 3.0 * cross(current, second)
                    + cross(current, to)
                    + 3.0 * cross(first, second)
                    + 3.0 * cross(first, to)
                    + 6.0 * cross(second, to))
                    / 10.0;
                current = to;
            }
            PathSegment::Close => {
                if settle(&mut twice) {
                    return true;
                }
                current = (0.0, 0.0);
            }
        }
    }
    settle(&mut twice)
}

/// The device rows from `top` to `bottom` of `path` drawn under `at`, accumulated over `region`'s
/// columns: the first and the last whose cells show the mark overlapping itself, or `None`.
fn overlapping_rows(
    (cells, windows): (&mut Vec<f32>, &mut Vec<Window>),
    path: &Path,
    at: Transform,
    (region, top, bottom): (Region, f32, f32),
) -> Option<(f32, f32)> {
    let columns = (region.width as usize).saturating_add(1);
    let rows = floored(bottom - top);
    #[cfg(test)]
    tests::count_suspicion_cells(columns.saturating_mul(rows));
    let (values, windows) = prepared(cells, windows, (columns.saturating_mul(rows), rows));
    let mut accumulator = Accumulator {
        values,
        columns,
        rows,
        origin: (f32_of(region.left), top),
        limit: f32_of(region.width),
        windows,
    };
    trace(&mut accumulator, path, at);
    let overlaps_at = |row: &usize| accumulator.window_cells(*row).is_some_and(overlaps);
    let first = (0..rows).find(overlaps_at)?;
    let last = (0..rows).rev().find(overlaps_at).unwrap_or(first);
    Some((top + index_as_f32(first), top + index_as_f32(last)))
}

/// Cells [`overlapping_rows`] has accumulated on this thread, for a test that counts what a mark's
/// suspicion costs.
#[cfg(test)]
pub(crate) fn suspicion_cells() -> usize {
    tests::suspicion_cells()
}

/// What [`suspected_beyond`] found of the marks it was last asked about, kept for as long as their
/// regions keep coming (ADR 6309).
///
/// Bounded, because a page names as many marks and spans as it likes: at most [`MARKS_KEPT`]
/// marks, each at most [`SPANS_KEPT`] spans, the oldest mark dropped first and a mark's spans
/// dropped together when it passes its count. Dropping costs an accumulation and nothing else. A
/// mark is kept as a copy of its path and compared whole, so an entry answers only for the mark it
/// was found of; a transform with a `NaN` in it never equals itself, and is accumulated each time.
#[derive(Debug, Default)]
pub(crate) struct Suspicions {
    /// The marks, oldest first.
    marks: Vec<MarkSuspicions>,
}

/// One mark's spans in [`Suspicions`].
#[derive(Debug)]
struct MarkSuspicions {
    /// The mark's path.
    path: Path,
    /// The transform it was drawn under.
    at: Transform,
    /// By `(left, width)`, the first and last device row that overlaps, or `None`.
    spans: HashMap<(u32, u32), Option<(f32, f32)>>,
}

/// How many marks [`Suspicions`] keeps: a clip chain's steps are its marks, and the steps of a
/// chain deeper than this are accumulated each time, as every mark was before.
const MARKS_KEPT: usize = 8;

/// How many column spans [`Suspicions`] keeps of one mark, two numbers each. A tiling's cells
/// share one span per column of cells, and `poppler-94351-0.pdf`'s widest tiling has 281.
const SPANS_KEPT: usize = 4096;

impl Suspicions {
    /// What `accumulate` answers for `path` under `at` over the columns `span` names, asked of it
    /// once per mark and span.
    fn rows(
        &mut self,
        path: &Path,
        at: Transform,
        span: (u32, u32),
        accumulate: impl FnOnce() -> Option<(f32, f32)>,
    ) -> Option<(f32, f32)> {
        let known = self
            .marks
            .iter()
            .position(|mark| mark.at == at && mark.path == *path);
        let index = known.unwrap_or_else(|| {
            if self.marks.len() >= MARKS_KEPT {
                self.marks.remove(0);
            }
            self.marks.push(MarkSuspicions {
                path: path.clone(),
                at,
                spans: HashMap::new(),
            });
            self.marks.len().saturating_sub(1)
        });
        let Some(mark) = self.marks.get_mut(index) else {
            // Unreachable: `index` was found in, or pushed on to, the list just above; answering
            // without the memo is what this function did before there was one.
            return accumulate();
        };
        if let Some(found) = mark.spans.get(&span) {
            return *found;
        }
        if mark.spans.len() >= SPANS_KEPT {
            mark.spans.clear();
        }
        let found = accumulate();
        mark.spans.insert(span, found);
        found
    }
}

/// Whether a mark `rows` device rows tall, on a surface `width` pixels wide, is measured in one
/// accumulator however its surface is divided — so that its suspicion of overlap is its own and
/// the same in every division ([`suspected_beyond`], ADR 1837).
///
/// `width` is the surface's, the widest a region can be, so a caller that knows only the mark's
/// height and the page's width asks the question no less strictly than [`suspected_beyond`] does.
pub(crate) fn whole_span_fits(rows: f32, width: u32) -> bool {
    let columns = (width as usize).saturating_add(1);
    rows <= index_as_f32(CELL_BUDGET.checked_div(columns).unwrap_or(0))
}

/// Zeroes the pixels of `region` in `target`, a `width`-pixel-wide mask.
fn clear(target: &mut [u8], (width, region): (u32, Region)) {
    for range in region.surface_rows(width).flatten() {
        if let Some(scanline) = target.get_mut(range) {
            scanline.fill(0);
        }
    }
}

/// [`fill`] for one run of rows the budget admits whole.
fn fill_run(
    buffers: &mut Buffers,
    target: &mut [u8],
    (width, region): (u32, Region),
    (path, overlapping): (&Path, bool),
    fill_rule: FillRule,
    at: Transform,
) -> bool {
    let Some(count) = region.cells() else {
        return false;
    };
    let Buffers {
        cells,
        windows,
        set,
        ..
    } = buffers;
    let Some(columns) = (region.width as usize).checked_add(1) else {
        return false;
    };
    let rows = region.height as usize;
    let (values, windows) = prepared(cells, windows, (count, rows));
    let mut accumulator = Accumulator {
        values,
        columns,
        rows,
        origin: (f32_of(region.left), f32_of(region.top)),
        limit: f32_of(region.width),
        windows,
    };
    trace(&mut accumulator, path, at);
    if !accumulator.measure_overlapping_rows((path, overlapping), at, fill_rule, set) {
        // Nothing has been written yet, so there is nothing to put back: the accumulator is this
        // module's own buffer and the target is still the clear region the caller established.
        return false;
    }
    read_off(&accumulator, target, (width, region), fill_rule);
    true
}

/// What [`fill`] measures in, kept by its caller for the length of a band and cleared per mark,
/// never allocated per mark: the accumulator, and what [`Accumulator::measure_overlapping_rows`]
/// walks a suspect mark with.
#[derive(Debug, Default)]
pub(crate) struct Buffers {
    /// The accumulator's cells, every one zero between marks ([`Window`]).
    cells: Vec<f32>,
    /// The accumulator's [`Window`]s, one per row.
    windows: Vec<Window>,
    /// The second measurement's buffers.
    set: SetBuffers,
    /// What [`fill_union`] finds a mark's boundary with.
    union: union::Union,
    /// The boundaries [`fill_union`] has found in this band, placed again for a copy of the same
    /// mark (ADR 7949).
    placed: placed::Placed,
    /// The marks declined to the library's converter since these buffers were last asked.
    declined: Vec<UnionDecline>,
    /// What [`suspected_beyond`] found of the marks it was last asked about (ADR 6309).
    suspicions: Suspicions,
    /// The walked marks of a four-component page, kept by one half for the other (ADR 6421);
    /// `None` on every other page.
    kept: Option<Arc<Kept>>,
}

impl Buffers {
    /// Buffers that start from what an earlier set found of the marks they are about to be asked
    /// about again: a clip cache's chains are measured in buffers of their own, one set a chain,
    /// and its marks repeat from chain to chain (ADR 6309).
    pub(crate) fn with_suspicions(suspicions: Suspicions) -> Self {
        Self {
            suspicions,
            ..Self::default()
        }
    }

    /// What these buffers found of the marks they were asked about, for the next set.
    pub(crate) fn take_suspicions(&mut self) -> Suspicions {
        std::mem::take(&mut self.suspicions)
    }

    /// Keeps a decline for the draw's caller.
    pub(crate) fn keep(&mut self, declined: UnionDecline) {
        self.declined.push(declined);
    }

    /// The declines kept since the last time this was asked.
    pub(crate) fn take_declined(&mut self) -> Vec<UnionDecline> {
        std::mem::take(&mut self.declined)
    }

    /// Measures the marks it walks into `kept`, and reads back what `kept` holds, from now on.
    pub(crate) fn keeping(&mut self, kept: Option<Arc<Kept>>) {
        self.kept = kept;
    }
}

/// What one half of a four-component page measured of the marks it walked, kept for the other
/// half, which asks for the same marks again (ADR 6421).
///
/// ISO 32000-2 §11.4.7 composites such a page in the four components of its blending space and a
/// raster holds three, so the page is drawn twice: its chromatic list, and then
/// [`pdf_render::DisplayList::black`], which `DisplayList::set_blending` states is the same page
/// with identical geometry. Every mark is measured twice, and a mark this module walks
/// ([`Accumulator::measure_overlapping_rows`]) — a stroke's outline above all — pays for the walk
/// twice: on `GHOSTSCRIPT-692627-0.pdf` 46 413 of the page's 89 618 walks repeated one made
/// before, and walking was 12.1 s of a 30 s draw.
///
/// # Exact, and not a saving with a departure in it
///
/// A measurement is found by its whole input — the path, the transform, the region, the rule and
/// whether the caller stated an outline, compared bit for bit — and [`fill`] is a function of that
/// input alone: the accumulator is cleared per mark, the walk's buffers per row, and
/// [`Suspicions`] answers exactly (ADR 6309). So the levels an entry holds are the levels
/// measuring the mark again would write, and they are written as [`read_off`] writes them, by
/// `max` with what the surface holds.
///
/// # Why only that page
///
/// A page drawn once asks for a mark once, and keeping its walked marks would copy each one for a
/// read that never comes (trap 73). The second half of a four-component page is the one draw
/// known before it starts to ask again for every mark, so the rasteriser hands this to the two
/// halves of such a page and to nothing else.
///
/// Bounded by [`KEPT_BUDGET`]: past it a mark is measured as before, which costs time and nothing
/// else.
#[derive(Debug, Default)]
pub(crate) struct Kept {
    /// The measurements, by a digest of their input.
    marks: Mutex<KeptMarks>,
    /// How many measurements were read back rather than made, for a test that one half read what
    /// the other kept.
    #[cfg(test)]
    reads: std::sync::atomic::AtomicUsize,
}

/// [`Kept`]'s measurements, and the bytes they hold.
#[derive(Debug, Default)]
struct KeptMarks {
    /// By the digest of their input; a digest narrows the search and [`KeptMark::is`] decides it.
    by_digest: HashMap<u64, Vec<Arc<KeptMark>>>,
    /// What they hold, as [`KeptMark::held`] counts it.
    bytes: usize,
}

/// The most [`Kept`] holds, in bytes. A bound on memory and not a condition: a mark past it is
/// measured by both halves, as every mark was before. Most of what a walked mark holds is its
/// path, since a walked mark is mostly a long outline over a small region.
const KEPT_BUDGET: usize = 64 << 20;

/// What [`Kept`] finds a measurement by: everything [`fill`] reads besides the buffers it clears
/// per mark.
struct KeptInput<'a> {
    /// The mark's path.
    path: &'a Path,
    /// The transform it is drawn under.
    at: Transform,
    /// Its region.
    region: Region,
    /// The rule it is filled under.
    rule: FillRule,
    /// Whether its caller stated it as an outline, which is suspect whatever its rows show.
    outline: bool,
}

impl KeptInput<'_> {
    /// A digest of the input's bits: the same bits give the same digest.
    fn digest(&self) -> u64 {
        use std::hash::{Hash as _, Hasher as _};
        let mut digest = std::hash::DefaultHasher::new();
        for point in self.path.points() {
            point.x.to_bits().hash(&mut digest);
            point.y.to_bits().hash(&mut digest);
        }
        transform_bits(self.at).hash(&mut digest);
        self.region.key().hash(&mut digest);
        (self.rule == FillRule::Winding, self.outline).hash(&mut digest);
        digest.finish()
    }
}

/// A transform's six numbers, as bits.
fn transform_bits(at: Transform) -> [u32; 6] {
    [at.sx, at.kx, at.ky, at.sy, at.tx, at.ty].map(f32::to_bits)
}

/// One measurement [`Kept`] holds: its whole input, and the levels it wrote.
#[derive(Debug)]
struct KeptMark {
    /// The mark's path.
    path: Path,
    /// The transform's bits.
    at: [u32; 6],
    /// The region's numbers.
    region: [u32; 6],
    /// The rule.
    rule: FillRule,
    /// Whether it was stated as an outline.
    outline: bool,
    /// What the measurement wrote over the region, row by row, each row [`Region::shown`] wide;
    /// zero where it wrote nothing.
    levels: Vec<u8>,
}

impl KeptMark {
    /// Whether this is the measurement of `input`: the same bits in every number of it.
    fn is(&self, input: &KeptInput<'_>) -> bool {
        self.region == input.region.key()
            && self.rule == input.rule
            && self.outline == input.outline
            && self.at == transform_bits(input.at)
            && self.path.verbs() == input.path.verbs()
            && self.path.points().len() == input.path.points().len()
            && self
                .path
                .points()
                .iter()
                .zip(input.path.points())
                .all(|(kept, asked)| {
                    kept.x.to_bits() == asked.x.to_bits() && kept.y.to_bits() == asked.y.to_bits()
                })
    }

    /// The bytes an entry for `path` with `levels` levels holds.
    fn held(path: &Path, levels: usize) -> usize {
        size_of::<Self>()
            .saturating_add(path.points().len().saturating_mul(size_of::<Point>()))
            .saturating_add(path.verbs().len())
            .saturating_add(levels)
    }
}

impl Kept {
    /// [`fill`] of `input` by `measure`: read back where this page measured the same input before,
    /// and otherwise measured, and kept where [`KEPT_BUDGET`] admits it.
    fn fill(
        &self,
        input: &KeptInput<'_>,
        (target, stride): (&mut [u8], u32),
        measure: impl FnOnce(&mut [u8]) -> bool,
    ) -> bool {
        let digest = input.digest();
        let width = input.region.shown().max(1);
        if let Some(kept) = self.found(input, digest) {
            for (range, levels) in input
                .region
                .surface_rows(stride)
                .zip(kept.levels.chunks(width))
            {
                if let Some(row) = range.and_then(|range| target.get_mut(range)) {
                    for (byte, &level) in row.iter_mut().zip(levels) {
                        *byte = (*byte).max(level);
                    }
                }
            }
            #[cfg(test)]
            self.reads
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            return true;
        }
        let rows = input.region.height as usize;
        let held = KeptMark::held(input.path, width.saturating_mul(rows));
        if !self.admits(held) {
            return measure(target);
        }
        // The region as the caller left it, and then cleared, so that what the measurement writes
        // there is its levels alone.
        let mut before = Vec::with_capacity(width.saturating_mul(rows));
        for range in input.region.surface_rows(stride) {
            match range.and_then(|range| target.get_mut(range)) {
                Some(row) => {
                    before.extend_from_slice(row);
                    row.fill(0);
                }
                None => before.resize(before.len().saturating_add(width), 0),
            }
        }
        let measured = measure(target);
        // And what it held put back under the levels by `max`, which is how [`read_off`] writes
        // them: a measurement that declined leaves the region clear, so the region is then what
        // it was.
        let mut levels = Vec::with_capacity(before.len());
        for (range, before) in input.region.surface_rows(stride).zip(before.chunks(width)) {
            match range.and_then(|range| target.get_mut(range)) {
                Some(row) => {
                    levels.extend_from_slice(row);
                    for (byte, &was) in row.iter_mut().zip(before) {
                        *byte = (*byte).max(was);
                    }
                }
                None => levels.resize(levels.len().saturating_add(width), 0),
            }
        }
        if measured {
            self.keep(
                digest,
                held,
                KeptMark {
                    path: input.path.clone(),
                    at: transform_bits(input.at),
                    region: input.region.key(),
                    rule: input.rule,
                    outline: input.outline,
                    levels,
                },
            );
        }
        measured
    }

    /// The measurement of `input`, where one is kept. A lock that a panic left poisoned keeps
    /// nothing, and every mark is then measured.
    fn found(&self, input: &KeptInput<'_>, digest: u64) -> Option<Arc<KeptMark>> {
        let marks = self.marks.lock().ok()?;
        marks
            .by_digest
            .get(&digest)?
            .iter()
            .find(|kept| kept.is(input))
            .map(Arc::clone)
    }

    /// Whether `held` more bytes stay inside the budget.
    fn admits(&self, held: usize) -> bool {
        self.marks
            .lock()
            .is_ok_and(|marks| marks.bytes.saturating_add(held) <= KEPT_BUDGET)
    }

    /// Keeps `mark`, found by `digest`, where the budget still admits its `held` bytes: another
    /// strip may have spent it since [`Kept::admits`] was asked.
    fn keep(&self, digest: u64, held: usize, mark: KeptMark) {
        let Ok(mut marks) = self.marks.lock() else {
            return;
        };
        let Some(bytes) = marks
            .bytes
            .checked_add(held)
            .filter(|bytes| *bytes <= KEPT_BUDGET)
        else {
            return;
        };
        marks.bytes = bytes;
        marks
            .by_digest
            .entry(digest)
            .or_default()
            .push(Arc::new(mark));
    }

    /// How many measurements were read back rather than made.
    #[cfg(test)]
    pub(crate) fn reads(&self) -> usize {
        self.reads.load(std::sync::atomic::Ordering::Relaxed)
    }
}

/// The buffers the second measurement is made in; see [`Buffers`].
#[derive(Debug, Default)]
struct SetBuffers {
    /// The mark's edges as the walk hands them over.
    lines: Vec<[Point; 2]>,
    /// The same, taken downwards and in order of the row each begins in — [`Edge::by_row`].
    edges: Vec<Edge>,
    /// The same before [`Edge::by_row`] orders them.
    unsorted: Vec<Edge>,
    /// [`Edge::by_row`]'s count of edges per row.
    counts: Vec<usize>,
    /// [`Edge::by_row`]'s row for each edge before it is placed.
    placed_rows: Vec<usize>,
    /// The horizontal ones, which enclose nothing and bound what the others enclose.
    flats: Vec<Flat>,
    /// One row's working state.
    rows: RowScratch,
}

/// A pixel index as the coordinate of its own lower corner, which is what §10.7.4's `i` and `j`
/// are. Exact for every raster this backend can allocate.
#[expect(
    clippy::cast_precision_loss,
    reason = "a raster's own pixel index, bounded by `rasterize`'s MAX_EXTENT = 2^24 and far \
              inside f32's exactly-represented integers"
)]
fn f32_of(index: u32) -> f32 {
    index as f32
}

/// The same, for an index already held inside a region's own extent.
#[expect(
    clippy::cast_precision_loss,
    reason = "see `f32_of`: the value is a pixel index inside a region bounded by MAX_EXTENT"
)]
fn index_as_f32(index: usize) -> f32 {
    index as f32
}

/// A coverage in `0.0..=1.0` as the level an eight-bit mask holds, rounded to nearest.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is a coverage clamped to 0..=1 multiplied by 255, so the cast is in range \
              by construction"
)]
fn level_of(coverage: f32) -> u8 {
    (coverage.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// What a path's device-space edges are handed to: the accumulator, or the list
/// [`Accumulator::measure_overlapping_rows`] measures a row's filled set from.
///
/// One walk and one flattening for both, so that the two constructions are made of the same
/// straight lines to the bit.
trait Edges {
    /// One straight edge, directed from `from` to `to`, in device space.
    fn line(&mut self, from: Point, to: Point);

    /// The edges after this belong to another subpath, which only [`union`] needs to know.
    fn subpath(&mut self) {}
}

impl Edges for Vec<[Point; 2]> {
    fn line(&mut self, from: Point, to: Point) {
        self.push([from, to]);
    }
}

impl Edges for Accumulator<'_> {
    fn line(&mut self, from: Point, to: Point) {
        self.accumulate(from, to);
    }
}

/// Walks `path` under `at`, handing every edge of every subpath to `into`.
///
/// A fill closes each subpath — §8.5.3.3.1 says "\[a]ny subpaths that are open shall be implicitly
/// closed before being filled" — so the segment back to the subpath's first point is emitted
/// whether or not `h` was written.
fn trace(into: &mut impl Edges, path: &Path, at: Transform) {
    let mut start = Point::zero();
    let mut current = Point::zero();
    let mut open = false;
    for segment in path.segments() {
        match segment {
            PathSegment::MoveTo(point) => {
                if open {
                    into.line(current, start);
                }
                into.subpath();
                let point = mapped(point, at);
                start = point;
                current = point;
                open = true;
            }
            PathSegment::LineTo(point) => {
                let point = mapped(point, at);
                into.line(current, point);
                current = point;
            }
            PathSegment::QuadTo(control, point) => {
                let (control, point) = (mapped(control, at), mapped(point, at));
                quadratic(into, current, control, point);
                current = point;
            }
            PathSegment::CubicTo(first, second, point) => {
                let (first, second, point) =
                    (mapped(first, at), mapped(second, at), mapped(point, at));
                cubic(into, current, first, second, point);
                current = point;
            }
            PathSegment::Close => {
                into.line(current, start);
                into.subpath();
                current = start;
                open = false;
            }
        }
    }
    if open {
        into.line(current, start);
    }
}

/// `point` in device space.
fn mapped(point: Point, at: Transform) -> Point {
    let mut point = point;
    at.map_point(&mut point);
    point
}

/// How many chords a curve needs for its polyline to lie within [`FLATNESS`] of it.
///
/// The uniform polyline through `n + 1` points of a Bézier lies within `max|B″| / (8n²)` of the
/// curve, so `n` is the square root of `max|B″| / (8 · FLATNESS)`; the caller supplies that
/// numerator, because the second derivative's bound is a different multiple of the control
/// polygon's second difference for a quadratic than for a cubic.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is a square root clamped to 1.0..=STEPS_PER_CURVE before the cast"
)]
fn steps_for(numerator: f32) -> u32 {
    if !numerator.is_finite() || numerator <= 0.0 {
        return 1;
    }
    let steps = (numerator / FLATNESS).sqrt().ceil();
    if !steps.is_finite() {
        return STEPS_PER_CURVE;
    }
    steps.clamp(1.0, f32::from(u16::MAX)) as u32
}

/// Step `step` of `steps` as a parameter in `0.0..=1.0`, exactly 1.0 at the last so that a
/// flattened curve ends where the curve does.
fn fraction(step: u32, steps: u32) -> f32 {
    if step >= steps {
        return 1.0;
    }
    f32_of(step) / f32_of(steps)
}

/// Flattens one quadratic and hands its chords to the accumulator.
///
/// `B″` is the constant `2(p₀ − 2p₁ + p₂)`, so the numerator [`steps_for`] wants is that second
/// difference divided by four.
fn quadratic(into: &mut impl Edges, from: Point, control: Point, to: Point) {
    let deviation = (from.x - 2.0 * control.x + to.x).hypot(from.y - 2.0 * control.y + to.y);
    let steps = steps_for(deviation * 0.25).min(STEPS_PER_CURVE);
    let mut previous = from;
    for step in 1..=steps {
        let t = fraction(step, steps);
        let u = 1.0 - t;
        let point = Point::from_xy(
            u * u * from.x + 2.0 * u * t * control.x + t * t * to.x,
            u * u * from.y + 2.0 * u * t * control.y + t * t * to.y,
        );
        into.line(previous, point);
        previous = point;
    }
}

/// Flattens one cubic and hands its chords to the accumulator.
///
/// `B″(t) = 6[(1 − t)(p₀ − 2p₁ + p₂) + t(p₁ − 2p₂ + p₃)]`, whose magnitude is bounded by six
/// times the larger of the two second differences, so the numerator [`steps_for`] wants is three
/// quarters of that larger difference.
fn cubic(into: &mut impl Edges, from: Point, first: Point, second: Point, to: Point) {
    let one = (from.x - 2.0 * first.x + second.x).hypot(from.y - 2.0 * first.y + second.y);
    let two = (first.x - 2.0 * second.x + to.x).hypot(first.y - 2.0 * second.y + to.y);
    let steps = steps_for(one.max(two) * 0.75).min(STEPS_PER_CURVE);
    let mut previous = from;
    for step in 1..=steps {
        let t = fraction(step, steps);
        let u = 1.0 - t;
        let weights = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
        let point = Point::from_xy(
            weights.0 * from.x + weights.1 * first.x + weights.2 * second.x + weights.3 * to.x,
            weights.0 * from.y + weights.1 * first.y + weights.2 * second.y + weights.3 * to.y,
        );
        into.line(previous, point);
        previous = point;
    }
}

/// The differences of §10.7.4's winding integral, one cell per pixel of the mark's own extent.
///
/// See the module comment for what a cell holds and why a prefix sum along a row reads the
/// coverage off it.
struct Accumulator<'a> {
    /// `columns` values per row, `rows` rows.
    values: &'a mut [f32],
    /// The region's width plus the column a clamped edge is folded on to.
    columns: usize,
    /// The region's height.
    rows: usize,
    /// The region's own corner, subtracted from every device coordinate.
    origin: (f32, f32),
    /// The region's width, which is the last `x` a deposit may land on.
    limit: f32,
    /// The columns each row's deposits landed on, which is every cell of it that is not zero.
    windows: &'a mut [Window],
}

/// The columns of one accumulator row that hold a deposit, first and last inclusive — the only
/// cells of the row that are not zero.
///
/// # Why a mark costs its touched cells and not its bounding box
///
/// The accumulator is laid out over the mark's bounding box, and every row's prefix sum is zero
/// before its first deposit and the row's own total after its last. Reading, checking and
/// clearing a whole row therefore did work in proportion to the box, and a thin diagonal — a
/// stroked line from one corner of a page to the other — has a box that grows as the square of
/// its length while its touched cells grow as the length. `GHOSTSCRIPT-695040-0.zip-99`'s 25 610
/// page-crossing lines cost more than fifteen minutes at 1:1 that way. Every reader here takes
/// the window and states the columns past it from the row's total, which is the value the
/// columns past it held, so no level changes (ADR 5229).
#[derive(Clone, Copy, Debug)]
struct Window {
    /// The first column holding a deposit, or `usize::MAX` for a row with none.
    first: usize,
    /// The last column holding a deposit.
    last: usize,
}

impl Window {
    /// A row no deposit has reached.
    const EMPTY: Self = Self {
        first: usize::MAX,
        last: 0,
    };

    /// Takes in `first..=last`.
    fn widen(&mut self, first: usize, last: usize) {
        self.first = self.first.min(first);
        self.last = self.last.max(last);
    }

    /// The window as a range of a row's columns, `None` for a row with no deposit.
    fn columns(self) -> Option<std::ops::RangeInclusive<usize>> {
        (self.first <= self.last).then_some(self.first..=self.last)
    }
}

/// Returns every cell a deposit reached to zero, which is the state [`Buffers`] keeps its cells in
/// between marks: the next mark then needs no clearing of a box it may not touch (ADR 5229).
impl Drop for Accumulator<'_> {
    fn drop(&mut self) {
        for (row, window) in self.windows.iter().enumerate() {
            let Some(columns) = window.columns() else {
                continue;
            };
            let Some(start) = row.checked_mul(self.columns) else {
                continue;
            };
            let (first, last) = (
                start.saturating_add(*columns.start()),
                start.saturating_add(*columns.end()),
            );
            if let Some(cells) = self.values.get_mut(first..=last) {
                cells.fill(0.0);
            }
        }
    }
}

/// `count` cells of the kept accumulator, every one zero, and `rows` empty windows.
///
/// The cells are zero because every [`Accumulator`] puts back what it deposited when it is
/// dropped, and growing the buffer adds zeros; so only the growth is written here, never the box.
fn prepared<'a>(
    cells: &'a mut Vec<f32>,
    windows: &'a mut Vec<Window>,
    (count, rows): (usize, usize),
) -> (&'a mut [f32], &'a mut [Window]) {
    if cells.len() < count {
        cells.resize(count, 0.0);
    }
    windows.clear();
    windows.resize(rows, Window::EMPTY);
    (
        cells.get_mut(..count).unwrap_or_default(),
        windows.as_mut_slice(),
    )
}

impl Accumulator<'_> {
    /// Whether every row sums to nothing, as every row of a closed boundary does: a horizontal line
    /// crosses a closed boundary as often upwards as downwards, so the winding a row's deposits
    /// carry past its last column is zero. A row that does not is a boundary with a stretch
    /// missing, whose winding would run on to the region's edge as a streak; [`fill_union`] asks
    /// it before anything is written (ADRs 2252, 2268).
    fn every_row_closes(&self) -> bool {
        (0..self.rows).all(|row| {
            self.window_cells(row)
                .is_none_or(|cells| cells.iter().sum::<f32>().abs() <= CLOSED)
        })
    }

    /// Accumulates one device-space edge, row by row.
    ///
    /// The edge is taken in increasing `y` with its direction carried in the weight, because the
    /// winding integral's sign is the edge's direction and everything below is then about a
    /// positive height.
    fn accumulate(&mut self, from: Point, to: Point) {
        if !(from.x.is_finite() && from.y.is_finite() && to.x.is_finite() && to.y.is_finite()) {
            return;
        }
        let (weight, upper, lower) = if from.y < to.y {
            (1.0_f32, from, to)
        } else {
            (-1.0_f32, to, from)
        };
        let rise = lower.y - upper.y;
        if rise <= 0.0 {
            // A horizontal edge encloses no point at any height: its integral is zero.
            return;
        }
        let (first, height) = (self.origin.1, index_as_f32(self.rows));
        let (enters, leaves) = (upper.y.max(first), lower.y.min(first + height));
        if enters >= leaves {
            return;
        }
        let slope = (lower.x - upper.x) / rise;
        let mut row = floored(enters - first);
        while row < self.rows {
            // Each row's two `x` are evaluated from the edge's **device** coordinates rather than
            // carried forward from the row above, and that is what makes a strip's answer the
            // whole page's: `first + row` is the device row whichever region the surface was cut
            // into, so the same two expressions are evaluated either way and give the same bits.
            // Accumulating `x` row by row instead put a strip's first row a rounding step off, and
            // `pdf-model/tests/strip_parallelism.rs` is what caught it.
            let top = first + index_as_f32(row);
            let (above, below) = (top.max(enters), (top + 1.0).min(leaves));
            let rows_height = below - above;
            if rows_height > 0.0 {
                let left = upper.x + (above - upper.y) * slope - self.origin.0;
                let right = upper.x + (below - upper.y) * slope - self.origin.0;
                self.crossing(row, weight * rows_height, left, right);
            }
            if below >= leaves {
                break;
            }
            row = row.saturating_add(1);
        }
    }

    /// One row's crossing, with whatever left the region's columns folded on to the side it left
    /// through.
    ///
    /// Folding is exact for every column the region holds: a portion of the edge left of column
    /// zero encloses those columns whatever its `x` is, and a portion right of the last encloses
    /// none of them. The split on the left is by the share of the row's height each portion spans,
    /// which is the parameter at which the straight crossing meets the boundary.
    ///
    /// **The right-hand side is not split**: a crossing that runs past the last column is spread
    /// by its own two ends, and [`Accumulator::span`] puts what the columns past it would have
    /// held on the fold column. A surface's right edge is a cut the page drawn whole does not
    /// make, and splitting there spread the crossing's share inside the surface by other
    /// arithmetic, a level apart from the page's on a window of `evince-1013-0.pdf` (ADR 5798).
    /// The region's left edge is never a surface's ([`region`]), so the left split is the page's
    /// own.
    fn crossing(&mut self, row: usize, weight: f32, a: f32, b: f32) {
        let (low, high) = (a.min(b), a.max(b));
        if high <= 0.0 {
            self.span(row, weight, 0.0, 0.0);
            return;
        }
        if low >= self.limit {
            self.span(row, weight, self.limit, self.limit);
            return;
        }
        if low >= 0.0 {
            self.span(row, weight, low, high);
            return;
        }
        let before = ((0.0 - low) / (high - low)).clamp(0.0, 1.0);
        if before > 0.0 {
            self.span(row, weight * before, 0.0, 0.0);
        }
        if before < 1.0 {
            self.span(row, weight * (1.0 - before), 0.0, high);
        }
    }

    /// Deposits the differences of `S` for a crossing that runs from `low` to `high`, starting
    /// inside the region's columns — the module comment's closed form, one subtraction per touched
    /// column. A crossing that ends past the last column leaves its remainder on the fold column.
    fn span(&mut self, row: usize, weight: f32, low: f32, high: f32) {
        if weight == 0.0 {
            return;
        }
        let first = floored(low);
        // `S` is `weight` for every column at or past `ceil(high)`, so that column is the last
        // whose difference can be non-zero.
        let last = ceiled(high).min(self.columns.saturating_sub(1));
        let mut previous = 0.0_f32;
        let mut column = first;
        while column <= last {
            let next = if column == last {
                1.0
            } else {
                shadow(index_as_f32(column) + 1.0, low, high)
            };
            self.add(row, column, weight * (next - previous));
            previous = next;
            column = column.saturating_add(1);
        }
    }

    /// Adds `value` to one cell, ignoring a cell the region does not hold.
    fn add(&mut self, row: usize, column: usize, value: f32) {
        if column >= self.columns {
            return;
        }
        if let Some(cell) = row
            .checked_mul(self.columns)
            .and_then(|start| start.checked_add(column))
            .and_then(|index| self.values.get_mut(index))
            && let Some(window) = self.windows.get_mut(row)
        {
            *cell += value;
            window.widen(column, column);
        }
    }

    /// One row's cells inside its [`Window`] — every cell of the row that is not zero — or
    /// `None` for a row no deposit reached.
    fn window_cells(&self, row: usize) -> Option<&[f32]> {
        let columns = self.windows.get(row)?.columns()?;
        let start = row.checked_mul(self.columns)?;
        self.values
            .get(start.checked_add(*columns.start())?..=start.checked_add(*columns.end())?)
    }

    /// One row's cells, as the slice [`read_off`] and [`overlaps`] read.
    fn row_cells(&mut self, row: usize) -> Option<&mut [f32]> {
        let from = row.checked_mul(self.columns)?;
        let until = from.checked_add(self.columns)?;
        self.values.get_mut(from..until)
    }

    /// Re-measures, as the area of the filled **set**, every pixel whose winding integral cannot
    /// be read as that area — ISO 32000-2 §10.7.4, §8.5.3.3, §11.6.2.
    ///
    /// Two steps, because the question is cheap to suspect and dear to settle. [`overlaps`] reads
    /// each row's own sums for a sign that the winding left `0..=1` or `-1..=0` somewhere, and a
    /// mark with no such row is left exactly as it was accumulated. A mark with one is **suspect as
    /// a whole** — an overlap confined to pixels its path only partly covers shows no sign in its
    /// own row, and the rows beside it are what give it away — so every row of it is settled by
    /// [`Accumulator::measure_row`], which rewrites only the pixels whose winding did leave those
    /// ranges. Every other pixel keeps the accumulator's bits.
    ///
    /// `false` only where [`SET_WORK`] was spent first, in which case nothing has been written to
    /// the caller's target and the library's converter draws the mark.
    ///
    /// # What it costs, and what it buys
    ///
    /// What it buys is the page's own ink: `render-raster/examples/ink_ladder` reads
    /// `issue20232.pdf` at 17 932 at 1× against its own 17 866 at 8×, where the supersampled
    /// converter read 19 324 and the integral alone 23 722, and every page it moved lands on its
    /// own 2× figure (ADR 1341). What it costs is ADR 1359's table: `callgrind_rasterise`,
    /// `RAYON_NUM_THREADS=1`, five rasterisations, against the tree that left every such mark to
    /// `tiny-skia`'s supersampled converter, `issue19802.pdf` and `issue20232.pdf` +14.5% each, of
    /// which the walk is all — the same pages with it switched off draw 19% and 24% *cheaper* than
    /// that tree — and on the second 99.4% of the clusters walked do part from the set. That is the
    /// floor ADR 1359 states for this construction. ADR 1373 takes it apart a step at a time: on
    /// `issue19802.pdf`, glyphs that overlap themselves, re-tracing, ordering, gathering and
    /// clustering the rows are 244 M of five draws and the walk 128 M, and a chain number per cell
    /// that would let a row skip its clustering costs page 101 7.2% before it saves anything.
    ///
    /// # Why not every mark
    ///
    /// Settling every row of every mark this way would close the one residue left — an overlap
    /// confined to pixels a path that is not an outline only partly covers, with no whole winding
    /// of two and no sign against another in its row, where the error is bounded by the overlap's
    /// own area inside the pixel under the non-zero rule and by twice it under even-odd — and it
    /// was measured: ISO 32000-2's page 101 +114%, and `issue14415.pdf` seventeen times over for
    /// one page-wide fill. ADR 1347.
    // Out of line: a suspect mark is the rare one, and inlined into [`fill`] this walk's code
    // costs every mark's call (ADR 1347).
    #[inline(never)]
    fn measure_overlapping_rows(
        &mut self,
        (path, overlapping): (&Path, bool),
        at: Transform,
        rule: FillRule,
        set: &mut SetBuffers,
    ) -> bool {
        let suspect =
            overlapping || (0..self.rows).any(|row| self.window_cells(row).is_some_and(overlaps));
        if !suspect {
            return true;
        }
        let SetBuffers {
            lines,
            edges,
            unsorted,
            counts,
            placed_rows,
            flats,
            rows,
        } = set;
        lines.clear();
        trace(lines, path, at);
        Edge::sort_into(lines, (edges, unsorted, counts), flats);
        Edge::by_row(
            (edges, unsorted, counts, placed_rows),
            (self.origin.1, self.rows),
        );
        rows.start();
        for row in 0..self.rows {
            if !self.measure_row(row, (edges, flats), rule, rows) {
                return false;
            }
        }
        true
    }

    /// Settles one row of a suspect mark: finds the pixels where its winding integral may part
    /// from the filled set's area, walks the set's boundary there, and writes those pixels from
    /// the boundary instead of from the path's edges. `false` where [`SET_WORK`] is spent.
    ///
    /// §10.7.4 applies its rules to a shape whose inside is already decided:
    ///
    /// > At this level, curves have been flattened to sequences of straight lines, and all
    /// > "insideness" computations have been performed.
    ///
    /// So the quantity a pixel is covered by is the area of the set §8.5.3.3's rule declares
    /// inside — not the integral of the winding number that set was decided from. The two part
    /// only where the winding inside one pixel leaves a pair of adjacent values, which is portions
    /// of one path overlapping or wound against one another.
    ///
    /// # Clusters, and why a row is settled one cluster at a time
    ///
    /// [`RowScratch::cluster`] groups the row's pieces by the pixel columns they reach: two pieces
    /// reaching one column, or joined by a horizontal edge strictly inside the row, are one
    /// cluster. The winding just left of a cluster is then the same at every height of the row —
    /// a piece that begins or ends inside the row meets the next edge of its path at that point,
    /// which lies in a column the first reaches, so both are in one cluster and whatever one adds
    /// to the columns right of them the other takes away. So each cluster is a closed question
    /// with a known starting winding, and a cluster is walked, and its pixels rewritten, without
    /// the rest of the row.
    ///
    /// A cluster of one piece is never walked: inside its pixels the winding takes the starting
    /// value and that value plus the piece's direction, which the accumulator reads exactly. Nor
    /// is a cluster of two that are one polyline continuing through a vertex, or the two sides of
    /// a thin shape over the same heights without crossing, for the same reason. Everything else
    /// is walked, and a walk that finds the winding stayed in `0..=1` or `-1..=0` leaves the
    /// cluster's bits alone.
    ///
    /// # The walk
    ///
    /// The cluster's part of the row is cut into horizontal sub-strips at every height where one
    /// of its pieces begins, ends or crosses another. Inside one sub-strip no two cross, so they
    /// stand in one left-to-right order, and walking that order with the running winding number
    /// finds exactly where the rule's answer changes. Each such piece is deposited with a **unit**
    /// weight — `+1` where the set is entered, `−1` where it is left — and every other piece not
    /// at all. The prefix sum [`read_off`] runs over those pixels is then the integral of the
    /// set's own indicator, which is its area, exactly: the same closed form the whole module is
    /// made of, over a boundary that no longer overlaps itself.
    fn measure_row(
        &mut self,
        row: usize,
        (edges, flats): (&[Edge], &[Flat]),
        rule: FillRule,
        scratch: &mut RowScratch,
    ) -> bool {
        let top = self.origin.1 + index_as_f32(row);
        scratch.gather((edges, flats), (top, top + 1.0));
        // A row of fewer than two pieces, or of two the accumulator reads exactly as they stand,
        // needs no clusters: whether or not the two are one, no cluster of this row is walked.
        match scratch.pieces.as_slice() {
            [] | [_] => return true,
            [a, b] if a_pair_reads_exactly(a, b) && !tests::walk_every_row() => return true,
            _ => {}
        }
        scratch.cluster();
        if tests::walk_every_row() {
            scratch.merge_clusters();
        }
        // Any height strictly inside the row reads the same winding left of a cluster; the middle
        // is the one no piece ends at unless a vertex lies exactly there, and a vertex is a piece
        // ending and another beginning, of which this counts the second.
        let middle = top + 0.5;
        let mut base = 0_i32;
        let mut rewritten = Rewritten::default();
        for index in 0..scratch.clusters.len() {
            let Some(&cluster) = scratch.clusters.get(index) else {
                continue;
            };
            if scratch.needs_walk(cluster) {
                match scratch.walk(cluster, base, rule) {
                    None => return false,
                    Some(true) => self.rewrite(row, cluster, (base, rule), scratch, &mut rewritten),
                    Some(false) => {}
                }
            }
            base = base.saturating_add(scratch.net(cluster, middle));
        }
        true
    }

    /// Writes one walked cluster's pixels from the set boundary [`RowScratch::walk`] left in
    /// `scratch.boundary`, keeping every pixel right of it at the value it had.
    ///
    /// Written as prefix values rather than as deposits added to what is there, because the
    /// cells a cluster's pixels hold are the differences of the row's running sum and the cluster
    /// is replacing that sum over its own columns: the pixel before the cluster keeps what it
    /// reads, the cluster's pixels read the set's area, and the pixel after it reads what it read
    /// before, so nothing right of the cluster moves.
    fn rewrite(
        &mut self,
        row: usize,
        cluster: Cluster,
        (base, rule): (i32, FillRule),
        scratch: &RowScratch,
        rewritten: &mut Rewritten,
    ) {
        let Some(columns) = self.row_cells(row).map(|cells| cells.len()) else {
            return;
        };
        let Some(last_pixel) = columns.checked_sub(2) else {
            return;
        };
        // The cluster's pixels in the region's own columns; a cluster wholly outside the region
        // changes only the winding the region's pixels start from, which the cells already hold.
        let origin = floored_signed(self.origin.0);
        let (Ok(first), Ok(last)) = (
            usize::try_from(cluster.first.saturating_sub(origin).max(0)),
            usize::try_from(cluster.last.saturating_sub(origin)),
        ) else {
            return;
        };
        if first > last_pixel {
            return;
        }
        let last = last.min(last_pixel);
        let Some(cells) = self.row_cells(row) else {
            return;
        };
        // What the running sum reads just before the cluster: the clusters are taken left to
        // right, so the sum is carried from the last one rather than taken again from the row's
        // start, and every cell it passes holds what it held before this row was settled or what
        // keeps that running sum where it was.
        for cell in cells.get(rewritten.through..first).unwrap_or_default() {
            rewritten.sum += *cell;
        }
        let before = rewritten.sum;
        let after = before
            + cells
                .get(first..=last.saturating_add(1))
                .unwrap_or_default()
                .iter()
                .sum::<f32>();
        if let Some(span) = cells.get_mut(first..=last.saturating_add(1)) {
            span.fill(0.0);
        }
        // The cells written below without a deposit are the window's too: [`Window`]'s readers
        // and the scrub on drop both stop at its last column.
        if let Some(window) = self.windows.get_mut(row) {
            window.widen(first, last.saturating_add(1));
        }
        let origin_x = self.origin.0;
        for &(height, a, b) in &scratch.boundary {
            self.crossing(row, height, a - origin_x, b - origin_x);
        }
        let inside = match rule {
            FillRule::Winding => base != 0,
            FillRule::EvenOdd => base & 1 == 1,
        };
        let Some(cells) = self.row_cells(row) else {
            return;
        };
        let mut running = if inside { 1.0_f32 } else { 0.0 };
        let mut running_before_last = before;
        if let Some(span) = cells.get_mut(first..=last) {
            for cell in span {
                running += *cell;
                *cell = running - running_before_last;
                running_before_last = running;
            }
        }
        if let Some(cell) = cells.get_mut(last.saturating_add(1)) {
            *cell = after - running_before_last;
        }
        rewritten.through = last.saturating_add(1);
        rewritten.sum = running_before_last;
    }
}

/// How far [`Accumulator::rewrite`] has read one row.
#[derive(Clone, Copy, Debug, Default)]
struct Rewritten {
    /// The first cell not yet summed.
    through: usize,
    /// The sum of every cell before it, which is the running sum the pixel before it reads.
    sum: f32,
}

/// Whether a row's winding integral may not be read as the area of the filled set, which is where
/// [`Accumulator::measure_row`] measures the set itself.
///
/// Three signs, each the arithmetic's own. A **cell** past one whole winding is two edges of one
/// direction crossing one pixel, since one edge changes the integral by at most one. A **pixel**
/// whose integral is past one has a winding of two somewhere in it. And a row holding both a
/// positive and a negative integral has portions wound against one another, which can cancel in a
/// pixel they share. None of the three is met by a path whose winding stays inside `0..=1` or
/// `-1..=0`, so nothing that reads exactly is re-measured.
fn overlaps(cells: &[f32]) -> bool {
    let mut running = 0.0_f32;
    let (mut positive, mut negative) = (false, false);
    for &cell in cells {
        running += cell;
        if cell.abs() > OVERLAPPED || running.abs() > OVERLAPPED {
            return true;
        }
        positive |= running > RESIDUE;
        negative |= running < -RESIDUE;
    }
    positive && negative
}

/// One straight edge of a suspect mark, taken downwards with its direction carried beside it.
#[derive(Clone, Copy, Debug)]
struct Edge {
    /// The upper end, in device space.
    upper: Point,
    /// The lower end, in device space.
    lower: Point,
    /// The change in `x` per unit of `y`.
    slope: f32,
    /// `+1` for an edge running down the device, `−1` for one running up: §8.5.3.3.2's count.
    direction: i32,
    /// Which chain it belongs to: edges that follow one another along the path through a shared
    /// vertex, in one direction, share one — see [`RowScratch::walk`].
    chain: u32,
}

impl Edge {
    /// The edges that enclose anything — every one with a height and finite ends — each with its
    /// chain, for [`Edge::by_row`] to order; and the horizontal ones in order of their height,
    /// which join the pieces at their ends into one cluster.
    fn sort_into(
        lines: &[[Point; 2]],
        (edges, _, _): (&mut Vec<Self>, &mut Vec<Self>, &mut Vec<usize>),
        flats: &mut Vec<Flat>,
    ) {
        let finite = |[from, to]: &&[Point; 2]| from.is_finite() && to.is_finite();
        flats.clear();
        flats.extend(
            lines
                .iter()
                .filter(finite)
                .filter(|[from, to]| {
                    from.y.to_bits() == to.y.to_bits() && from.x.to_bits() != to.x.to_bits()
                })
                .map(|&[from, to]| Flat {
                    y: from.y,
                    left: from.x.min(to.x),
                    right: from.x.max(to.x),
                }),
        );
        flats.sort_unstable_by(|a, b| a.y.total_cmp(&b.y));
        edges.clear();
        let mut chain = 0_u32;
        // The last edge taken, as where it ended and which way it ran.
        let mut previous: Option<(Point, i32)> = None;
        edges.extend(lines.iter().filter_map(|&[from, to]| {
            let (direction, upper, lower) = if from.y < to.y {
                (1_i32, from, to)
            } else {
                (-1_i32, to, from)
            };
            let rise = lower.y - upper.y;
            let taken = from.is_finite() && to.is_finite() && rise > 0.0;
            let continues = previous.is_some_and(|(end, way)| {
                way == direction
                    && end.x.to_bits() == from.x.to_bits()
                    && end.y.to_bits() == from.y.to_bits()
            });
            if !(taken && continues) {
                chain = chain.wrapping_add(1);
            }
            previous = taken.then_some((to, direction));
            taken.then(|| Self {
                upper,
                lower,
                slope: (lower.x - upper.x) / rise,
                direction,
                chain,
            })
        }));
    }

    /// Puts the edges in order of the row of the region each begins in, which is the order
    /// [`RowScratch::gather`] meets them in: one that begins above the region counts as beginning
    /// in its first row, one that begins below it in none.
    ///
    /// A counting sort over the region's rows rather than a comparison sort over heights, because
    /// the walk asks for nothing finer than the row and a suspect mark is sorted once per band it
    /// reaches: on the two pages ADR 1341 measured dense with joins, the comparison sort was a
    /// tenth of the walk (ADR 1347).
    fn by_row(
        (edges, unsorted, counts, placed_rows): (
            &mut Vec<Self>,
            &mut Vec<Self>,
            &mut Vec<usize>,
            &mut Vec<usize>,
        ),
        (first, rows): (f32, usize),
    ) {
        // The row gather puts an edge in: the first whose bottom lies below its upper end, with
        // the bottom computed exactly as gather computes it, so that the two agree to the bit.
        let bottom = |row: usize| first + index_as_f32(row) + 1.0;
        let row_of = |edge: &Self| {
            let mut row = floored(edge.upper.y - first).min(rows);
            while row > 0 && edge.upper.y < bottom(row.saturating_sub(1)) {
                row = row.saturating_sub(1);
            }
            while row < rows && edge.upper.y >= bottom(row) {
                row = row.saturating_add(1);
            }
            row
        };
        std::mem::swap(edges, unsorted);
        counts.clear();
        counts.resize(rows.saturating_add(2), 0);
        // Each edge's row is found once and read twice, by the count and by the placing.
        placed_rows.clear();
        placed_rows.extend(unsorted.iter().map(row_of));
        for &row in placed_rows.iter() {
            if let Some(count) = counts.get_mut(row.saturating_add(1)) {
                *count = count.saturating_add(1);
            }
        }
        for row in 1..counts.len() {
            let before = counts.get(row.saturating_sub(1)).copied().unwrap_or(0);
            if let Some(count) = counts.get_mut(row) {
                *count = count.saturating_add(before);
            }
        }
        edges.clear();
        edges.resize(
            unsorted.len(),
            Self {
                upper: Point::zero(),
                lower: Point::zero(),
                slope: 0.0,
                direction: 0,
                chain: 0,
            },
        );
        for (edge, &row) in unsorted.iter().zip(placed_rows.iter()) {
            let Some(slot) = counts.get_mut(row) else {
                continue;
            };
            if let Some(place) = edges.get_mut(*slot) {
                *place = *edge;
            }
            *slot = slot.saturating_add(1);
        }
    }
}

/// A piece's stretch of the filled set's boundary inside one row: the heights over which it has
/// been where the rule's answer changes, on one side, since it last was not.
#[derive(Clone, Copy, Debug, Default)]
struct Run {
    /// Where the stretch began.
    from: f32,
    /// Where it has reached.
    to: f32,
    /// `+1` where the set is entered across the piece, `−1` where it is left, `0` for no stretch.
    side: i8,
}

impl Run {
    /// Takes the sub-strip `[above, below)` into the stretch, where `side` is what the piece is
    /// there, closing the stretch into `boundary` where the piece stopped being that.
    fn extend(
        &mut self,
        piece: &Piece,
        (above, below): (f32, f32),
        side: i8,
        boundary: &mut Vec<(f32, f32, f32)>,
    ) {
        if side != self.side || self.to.to_bits() != above.to_bits() {
            self.close(piece, boundary);
            *self = Self {
                from: above,
                to: below,
                side,
            };
        } else {
            self.to = below;
        }
    }

    /// The stretch as one deposit: the signed height, and the piece's `x` at either end.
    fn close(self, piece: &Piece, boundary: &mut Vec<(f32, f32, f32)>) {
        if self.side != 0 {
            boundary.push((
                f32::from(self.side) * (self.to - self.from),
                piece.x_at(self.from),
                piece.x_at(self.to),
            ));
        }
    }
}

/// One horizontal edge of a suspect mark: it encloses no point, and the winding below it differs
/// from the winding above it over its own length.
#[derive(Clone, Copy, Debug)]
struct Flat {
    /// Its height, in device space.
    y: f32,
    /// Its smaller `x`.
    left: f32,
    /// Its larger `x`.
    right: f32,
}

/// Pieces of one row that share pixel columns, directly or through one another — see
/// [`Accumulator::measure_row`].
#[derive(Clone, Copy, Debug)]
struct Cluster {
    /// The first pixel column any of them reaches, in device space.
    first: i64,
    /// The last.
    last: i64,
    /// Where its pieces' indices begin in `RowScratch::members`.
    start: usize,
    /// Where they end.
    end: usize,
}

/// One edge's part of one pixel row, for [`Accumulator::measure_row`].
#[derive(Clone, Copy, Debug)]
struct Piece {
    /// The edge's upper end, in device space.
    upper: Point,
    /// Its change in `x` per unit of `y`.
    slope: f32,
    /// `+1` for an edge running down the device, `−1` for one running up: §8.5.3.3.2's count.
    direction: i32,
    /// The height at which it enters the row.
    from: f32,
    /// The height at which it leaves the row.
    to: f32,
    /// The smaller of its two `x` inside the row.
    left: f32,
    /// The larger.
    right: f32,
    /// The edge's chain.
    chain: u32,
}

impl Piece {
    /// The edge's `x` at height `y`, from its device coordinates — the expression
    /// [`Accumulator::accumulate`] evaluates, so a strip's answer is the whole page's.
    fn x_at(&self, y: f32) -> f32 {
        self.upper.x + (y - self.upper.y) * self.slope
    }

    /// One edge's part of the row `[enters, leaves)`.
    ///
    /// Its reach in `x` is taken from the edge's own end points where it ends inside the row, so
    /// that two edges meeting at a vertex reach that vertex's column to the bit and fall in one
    /// [`Cluster`] — which the winding left of a cluster being the same at every height rests on.
    fn of(edge: &Edge, (enters, leaves): (f32, f32)) -> Self {
        let mut piece = Self {
            upper: edge.upper,
            slope: edge.slope,
            direction: edge.direction,
            from: enters,
            to: leaves,
            left: 0.0,
            right: 0.0,
            chain: edge.chain,
        };
        let a = if enters.to_bits() == edge.upper.y.to_bits() {
            edge.upper.x
        } else {
            piece.x_at(enters)
        };
        let b = if leaves.to_bits() == edge.lower.y.to_bits() {
            edge.lower.x
        } else {
            piece.x_at(leaves)
        };
        (piece.left, piece.right) = (a.min(b), a.max(b));
        piece
    }
}

/// Whether the winding two pieces make in the pixels they share takes two adjacent values only —
/// one polyline continuing through a vertex, whose two pieces never stand at one height, or the
/// two sides of a thin shape over the same heights without crossing. See
/// [`Accumulator::measure_row`].
fn a_pair_reads_exactly(a: &Piece, b: &Piece) -> bool {
    if a.direction == b.direction {
        a.to <= b.from || b.to <= a.from
    } else {
        a.from.to_bits() == b.from.to_bits()
            && a.to.to_bits() == b.to.to_bits()
            && crossing_height(a, b).is_none()
    }
}

/// The height strictly inside both pieces' common span at which they cross, if they do.
fn crossing_height(a: &Piece, b: &Piece) -> Option<f32> {
    let (from, to) = (a.from.max(b.from), a.to.min(b.to));
    if to <= from {
        return None;
    }
    let (first, last) = (a.x_at(from) - b.x_at(from), a.x_at(to) - b.x_at(to));
    if (first < 0.0 && last > 0.0) || (first > 0.0 && last < 0.0) {
        let height = from + (to - from) * (first / (first - last));
        (height > from && height < to).then_some(height)
    } else {
        None
    }
}

/// [`Accumulator::measure_row`]'s buffers, kept for the length of a band and started afresh per
/// mark.
#[derive(Debug, Default)]
struct RowScratch {
    /// The edges' parts inside the row.
    pieces: Vec<Piece>,
    /// The horizontal edges strictly inside the row, as the pixel columns they reach.
    flats: Vec<(i64, i64)>,
    /// The row's clusters, in order of the columns they reach.
    clusters: Vec<Cluster>,
    /// Every cluster's pieces, as indices, each cluster's together.
    members: Vec<usize>,
    /// The row's pieces and horizontal edges by the first column they reach, as `(first, last,
    /// piece)` with `usize::MAX` for a horizontal edge.
    reach: Vec<(i64, i64, usize)>,
    /// The cluster being walked, as its own pieces, strand by strand.
    walked: Vec<Piece>,
    /// The cluster's strands, in order of where they enter the row.
    strands: Vec<Strand>,
    /// Every height the cluster is cut at, sorted.
    heights: Vec<f32>,
    /// One sub-strip's strands, by `x` at its middle, carried from one sub-strip to the next.
    order: Vec<(f32, usize)>,
    /// The filled set's boundary in the cluster: each piece where the rule's answer changes, as
    /// the signed height of its stretch and its `x` at the stretch's top and bottom.
    boundary: Vec<(f32, f32, f32)>,
    /// Per piece, the stretch of heights over which it has bounded the set so far.
    runs: Vec<Run>,
    /// What the mark has spent so far, in pair tests and pieces placed; see [`SET_WORK`].
    work: usize,
    /// The edges the current row may meet, as indices into [`Edge::by_row`]'s order.
    active: Vec<usize>,
    /// The first edge in that order no row has met yet.
    next: usize,
    /// The first horizontal edge no row has passed yet.
    next_flat: usize,
}

impl RowScratch {
    /// Forgets the last mark: no work spent, no edge met.
    fn start(&mut self) {
        self.work = 0;
        self.active.clear();
        self.next = 0;
        self.next_flat = 0;
    }

    /// Collects every edge's part of the device row `[top, bottom)`, and the horizontal edges
    /// strictly inside it.
    ///
    /// Rows are asked in increasing order, so the edges a row meets are kept as a window over
    /// [`Edge::by_row`]'s order: one that begins above the row's bottom joins it, and one that
    /// ends at or above the row's top leaves it. Each edge is looked at in the rows it spans and
    /// not in the others. A horizontal edge on the row's own top changes the winding of no point
    /// inside the row, since the row is `[top, bottom)`.
    fn gather(&mut self, (edges, flats): (&[Edge], &[Flat]), (top, bottom): (f32, f32)) {
        self.pieces.clear();
        self.flats.clear();
        while flats.get(self.next_flat).is_some_and(|flat| flat.y <= top) {
            self.next_flat = self.next_flat.saturating_add(1);
        }
        self.flats.extend(
            flats
                .get(self.next_flat..)
                .unwrap_or_default()
                .iter()
                .take_while(|flat| flat.y < bottom)
                .map(|flat| (floored_signed(flat.left), floored_signed(flat.right))),
        );
        while let Some(edge) = edges.get(self.next) {
            if edge.upper.y >= bottom {
                break;
            }
            self.active.push(self.next);
            self.next = self.next.saturating_add(1);
        }
        self.active
            .retain(|&index| edges.get(index).is_some_and(|edge| edge.lower.y > top));
        for &index in &self.active {
            let Some(edge) = edges.get(index) else {
                continue;
            };
            let (enters, leaves) = (edge.upper.y.max(top), edge.lower.y.min(bottom));
            if enters >= leaves {
                continue;
            }
            self.pieces.push(Piece::of(edge, (enters, leaves)));
        }
    }

    /// Groups the row's pieces into [`Cluster`]s: a sweep over everything that changes the
    /// winding, in order of the first pixel column it reaches, opening a cluster wherever that
    /// column lies past every column reached so far.
    fn cluster(&mut self) {
        let Self {
            pieces,
            flats,
            clusters,
            members,
            reach,
            ..
        } = self;
        reach.clear();
        reach.extend(pieces.iter().enumerate().map(|(index, piece)| {
            (
                floored_signed(piece.left),
                floored_signed(piece.right),
                index,
            )
        }));
        reach.extend(flats.iter().map(|&(first, last)| (first, last, usize::MAX)));
        reach.sort_unstable_by_key(|&(first, _, _)| first);
        clusters.clear();
        members.clear();
        for &(first, last, index) in reach.iter() {
            let open = clusters.last_mut().filter(|cluster| first <= cluster.last);
            let cluster = if let Some(cluster) = open {
                cluster
            } else {
                clusters.push(Cluster {
                    first,
                    last,
                    start: members.len(),
                    end: members.len(),
                });
                let Some(cluster) = clusters.last_mut() else {
                    continue;
                };
                cluster
            };
            cluster.last = cluster.last.max(last);
            // A horizontal edge joins what it reaches into one cluster and is no member of it: it
            // changes the winding of no point, only which pieces' ends the winding is read between.
            if index != usize::MAX {
                members.push(index);
                cluster.end = members.len();
            }
        }
    }

    /// Makes the row one cluster, which is the whole-row walk the clusters are held to in this
    /// module's tests.
    #[cfg(test)]
    fn merge_clusters(&mut self) {
        let (Some(first), Some(last)) = (self.clusters.first(), self.clusters.last()) else {
            return;
        };
        let merged = Cluster {
            first: first.first,
            last: last.last,
            start: 0,
            end: self.pieces.len(),
        };
        self.members.clear();
        self.members.extend(0..self.pieces.len());
        self.clusters.clear();
        self.clusters.push(merged);
    }

    /// See the test module's own; nothing outside it merges.
    #[cfg(not(test))]
    #[expect(
        clippy::unused_self,
        reason = "the test build's twin reads the row; this one exists so that the call site is \
                  the same in both builds"
    )]
    const fn merge_clusters(&self) {}

    /// The pieces of `cluster`.
    fn members(&self, cluster: Cluster) -> impl Iterator<Item = &Piece> {
        self.members
            .get(cluster.start..cluster.end)
            .unwrap_or_default()
            .iter()
            .filter_map(|&index| self.pieces.get(index))
    }

    /// The winding `cluster` adds to every column right of it, read at `height`.
    fn net(&self, cluster: Cluster, height: f32) -> i32 {
        self.members(cluster)
            .filter(|piece| piece.from <= height && height < piece.to)
            .map(|piece| piece.direction)
            .sum()
    }

    /// Whether the winding inside `cluster`'s pixels may take more than two adjacent values —
    /// see [`Accumulator::measure_row`] for the three arrangements it answers `false` for.
    fn needs_walk(&self, cluster: Cluster) -> bool {
        let mut pieces = self.members(cluster);
        match (pieces.next(), pieces.next(), pieces.next()) {
            (Some(a), Some(b), None) => !a_pair_reads_exactly(a, b),
            // Pieces of one chain are one strand — a polyline monotone in `y` meets a row in one
            // stretch — and one strand takes two adjacent windings, which the walk would find only
            // after sorting and cutting it (ADR 1359). The whole-row reference walks it.
            (Some(a), Some(_), Some(_)) => {
                tests::walk_every_row() || self.members(cluster).any(|piece| piece.chain != a.chain)
            }
            _ => false,
        }
    }

    /// Walks `cluster` from the winding `base` its pixels start at, leaving the filled set's
    /// boundary across it in `boundary`: `Some(true)` where the winding left `0..=1` or `-1..=0`
    /// inside it, `Some(false)` where it did not, `None` where [`SET_WORK`] is spent.
    ///
    /// # Strands, and why the walk is cut at crossings and not at vertices
    ///
    /// A flattened curve is a run of edges each continuing the last through a shared vertex in one
    /// direction — [`Edge::sort_into`]'s chain — and inside a row such a run is one **strand**: a
    /// polyline monotone in `y`. Two strands keep their left-to-right order between the heights
    /// where one begins, ends or crosses the other, whatever vertices either passes through, so
    /// those are the only cuts, and within a sub-strip each strand is where the rule's answer
    /// changes or it is not. A stroke's outline is flattened at 1/256 of a pixel, so a row of it
    /// holds several vertices per strand; cutting at each of them is what
    /// made the walk cost what ADR 1347 measured, and not cutting there changes no answer.
    ///
    /// The sub-strips are taken downwards, so the strands spanning one are a window over the
    /// strands in order of where they enter the row. A piece that bounds the set over several
    /// sub-strips in a row, on the same side, is deposited once over their union: it is one
    /// straight line, so the closed form over the union is the sum of the closed forms over the
    /// parts.
    fn walk(&mut self, cluster: Cluster, base: i32, rule: FillRule) -> Option<bool> {
        if let Some(answer) = self.walk_a_pair(cluster, base, rule) {
            return Some(answer);
        }
        self.strands(cluster);
        if !self.cut() {
            return None;
        }
        // One strand, or two of opposite directions over the same heights that the cut found
        // meeting nowhere but where they begin and end: the arrangements `needs_walk` answers for
        // two pieces, met by two polylines, and read exactly for the same reason.
        match self.strands.as_slice() {
            [_] => return Some(false),
            [a, b]
                if a.direction != b.direction
                    && a.from.to_bits() == b.from.to_bits()
                    && a.to.to_bits() == b.to.to_bits()
                    && self.heights.len() <= 2 =>
            {
                return Some(false);
            }
            _ => {}
        }
        let Self {
            walked: pieces,
            strands,
            heights,
            order,
            boundary,
            work,
            runs,
            ..
        } = self;
        boundary.clear();
        order.clear();
        runs.clear();
        runs.resize(pieces.len(), Run::default());
        let reads = |winding: i32| match rule {
            FillRule::Winding => winding != 0,
            FillRule::EvenOdd => winding & 1 == 1,
        };
        // The one sign a winding may take in this cluster and still be read exactly, once met —
        // the starting winding included, since the cluster's pixels begin at it.
        let mut sign = base;
        let mut leaves_the_range = base.abs() > 1;
        let mut entered = 0_usize;
        for pair in heights.windows(2) {
            let &[above, below] = pair else {
                continue;
            };
            if below <= above {
                continue;
            }
            let middle = f32::midpoint(above, below);
            // The order is carried from the sub-strip above rather than rebuilt: strands keep their
            // places except where two cross, which is at a cut, so the sort below meets an order
            // that is already nearly right and an insertion sort is linear on it.
            order.retain(|&(_, index)| strands.get(index).is_some_and(|strand| strand.to > above));
            while let Some(strand) = strands.get(entered) {
                if strand.from > above {
                    break;
                }
                order.push((0.0, entered));
                entered = entered.saturating_add(1);
            }
            for (x, index) in order.iter_mut() {
                *x = strands
                    .get_mut(*index)
                    .map_or(f32::INFINITY, |strand| strand.x_at(pieces, middle));
            }
            *work = work.saturating_add(order.len());
            if *work > SET_WORK {
                return None;
            }
            order.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
            let mut winding = base;
            let mut inside = reads(base);
            for &(_, index) in order.iter() {
                let Some(strand) = strands.get_mut(index) else {
                    continue;
                };
                winding = winding.saturating_add(strand.direction);
                if winding != 0 {
                    if winding.abs() > 1 || (sign != 0 && winding != sign) {
                        leaves_the_range = true;
                    }
                    sign = winding;
                }
                let now = reads(winding);
                let side = match (now == inside, now) {
                    (true, _) => 0,
                    (false, true) => 1,
                    (false, false) => -1,
                };
                inside = now;
                strand.bound(pieces, (runs, boundary), (above, below), side);
            }
        }
        for (run, piece) in runs.iter().zip(pieces.iter()) {
            run.close(piece, boundary);
        }
        Some(leaves_the_range)
    }

    /// [`RowScratch::walk`] for the cluster most often walked: two pieces over the same heights
    /// that do not cross — two edges of one direction side by side, which is a path stated twice
    /// or a stroke's outline doubling back at a join. There is one sub-strip and one order, so the
    /// boundary is read off directly: the same deposits the walk would leave, without building
    /// what the walk needs for the general case (ADR 1347). `None` for any other cluster.
    fn walk_a_pair(&mut self, cluster: Cluster, base: i32, rule: FillRule) -> Option<bool> {
        let members = self.members.get(cluster.start..cluster.end)?;
        let &[first, second] = members else {
            return None;
        };
        let (a, b) = (*self.pieces.get(first)?, *self.pieces.get(second)?);
        if a.from.to_bits() != b.from.to_bits()
            || a.to.to_bits() != b.to.to_bits()
            || crossing_height(&a, &b).is_some()
        {
            return None;
        }
        let middle = f32::midpoint(a.from, a.to);
        let (left, right) = if a.x_at(middle) <= b.x_at(middle) {
            (a, b)
        } else {
            (b, a)
        };
        let reads = |winding: i32| match rule {
            FillRule::Winding => winding != 0,
            FillRule::EvenOdd => winding & 1 == 1,
        };
        let windings = [
            base,
            base.saturating_add(left.direction),
            base.saturating_add(left.direction)
                .saturating_add(right.direction),
        ];
        // The walk's own test: past one whole winding, or a second sign once one was met.
        let mut sign = 0_i32;
        let mut leaves_the_range = false;
        for winding in windings {
            if winding != 0 {
                leaves_the_range |= winding.abs() > 1 || (sign != 0 && winding != sign);
                sign = winding;
            }
        }
        self.boundary.clear();
        for (piece, [was, is]) in [
            (left, [windings[0], windings[1]]),
            (right, [windings[1], windings[2]]),
        ] {
            if reads(was) != reads(is) {
                let side = if reads(is) { 1.0 } else { -1.0 };
                self.boundary.push((
                    side * (piece.to - piece.from),
                    piece.x_at(piece.from),
                    piece.x_at(piece.to),
                ));
            }
        }
        Some(leaves_the_range)
    }

    /// Takes `cluster`'s pieces into `walked`, ordered strand by strand and each strand downwards,
    /// and its strands into `strands` in order of where they enter the row.
    fn strands(&mut self, cluster: Cluster) {
        let Self {
            pieces,
            members,
            walked,
            strands,
            ..
        } = self;
        walked.clear();
        walked.extend(
            members
                .get(cluster.start..cluster.end)
                .unwrap_or_default()
                .iter()
                .filter_map(|&index| pieces.get(index)),
        );
        walked.sort_unstable_by(|a, b| a.chain.cmp(&b.chain).then(a.from.total_cmp(&b.from)));
        strands.clear();
        for (index, piece) in walked.iter().enumerate() {
            // The reference this module's tests hold the strands to is every piece its own.
            let continues = strands.last_mut().filter(|strand| {
                !tests::walk_every_row()
                    && walked.get(strand.last).is_some_and(|last| {
                        last.chain == piece.chain && last.to.to_bits() == piece.from.to_bits()
                    })
            });
            if let Some(strand) = continues {
                strand.last = index;
                strand.to = piece.to;
            } else {
                strands.push(Strand {
                    first: index,
                    last: index,
                    cursor: index,
                    from: piece.from,
                    to: piece.to,
                    direction: piece.direction,
                    left: piece.left,
                    right: piece.right,
                });
            }
        }
        strands.sort_unstable_by(|a, b| a.from.total_cmp(&b.from));
    }

    /// Cuts the walked cluster at every height where one of its strands begins, ends or crosses
    /// another, sorted — `false` where the mark's [`SET_WORK`] is spent.
    ///
    /// Two strands are compared only where their reaches in `x` overlap, and then piece against
    /// piece down both at once: each is monotone in `y`, so a piece of one meets only the pieces of
    /// the other beside it in height, and the comparison is linear in the two strands' pieces
    /// rather than in their product. Two pieces of one strand meet only at the vertex between them,
    /// which is not a crossing.
    fn cut(&mut self) -> bool {
        let Self {
            walked: pieces,
            strands,
            heights,
            work,
            ..
        } = self;
        heights.clear();
        for strand in strands.iter_mut() {
            heights.push(strand.from);
            heights.push(strand.to);
            let reach = pieces
                .get(strand.first..=strand.last)
                .unwrap_or_default()
                .iter()
                .fold(
                    (f32::INFINITY, f32::NEG_INFINITY),
                    |(left, right), piece| (left.min(piece.left), right.max(piece.right)),
                );
            (strand.left, strand.right) = reach;
        }
        for (rank, one) in strands.iter().enumerate() {
            for other in strands.get(rank.saturating_add(1)..).unwrap_or_default() {
                if other.left > one.right
                    || one.left > other.right
                    || other.from >= one.to
                    || one.from >= other.to
                {
                    continue;
                }
                let (mut a, mut b) = (one.first, other.first);
                while let (true, true, Some(p), Some(q)) =
                    (a <= one.last, b <= other.last, pieces.get(a), pieces.get(b))
                {
                    *work = work.saturating_add(1);
                    if *work > SET_WORK {
                        return false;
                    }
                    if p.left <= q.right
                        && q.left <= p.right
                        && let Some(height) = meeting_height(p, q)
                    {
                        heights.push(height);
                    }
                    if p.to <= q.to {
                        a = a.saturating_add(1);
                    } else {
                        b = b.saturating_add(1);
                    }
                }
            }
        }
        heights.sort_unstable_by(f32::total_cmp);
        heights.dedup();
        true
    }
}

/// The height inside both pieces' common span at which they cross **or meet**, if they do.
///
/// [`crossing_height`] asks for a crossing strictly inside the span, which is all a cut needs when
/// every vertex is a cut already. A strand is not cut at its vertices, so a strand that crosses
/// another exactly at one of its own vertices — the piece above it ending on the other strand and
/// the piece below it leaving from there — has to be cut where the two meet, and a meeting at an
/// end of the span is that.
fn meeting_height(a: &Piece, b: &Piece) -> Option<f32> {
    let (from, to) = (a.from.max(b.from), a.to.min(b.to));
    if to < from {
        return None;
    }
    let (first, last) = (a.x_at(from) - b.x_at(from), a.x_at(to) - b.x_at(to));
    if (first < 0.0 && last > 0.0) || (first > 0.0 && last < 0.0) {
        Some((from + (to - from) * (first / (first - last))).clamp(from, to))
    } else if first == 0.0 {
        Some(from)
    } else if last == 0.0 {
        Some(to)
    } else {
        None
    }
}

/// One chain's part of one pixel row: pieces that each continue the last through a vertex, in
/// one direction — see [`RowScratch::walk`].
#[derive(Clone, Copy, Debug)]
struct Strand {
    /// Its first piece, as an index into `RowScratch::walked`.
    first: usize,
    /// Its last.
    last: usize,
    /// The first of its pieces the walk has not yet passed.
    cursor: usize,
    /// The height at which it enters the row.
    from: f32,
    /// The height at which it leaves.
    to: f32,
    /// `+1` for a strand running down the device, `−1` for one running up.
    direction: i32,
    /// The smallest `x` it reaches inside the row.
    left: f32,
    /// The largest.
    right: f32,
}

impl Strand {
    /// The strand's `x` at `height`, which the walk asks at heights that only increase.
    fn x_at(&mut self, pieces: &[Piece], height: f32) -> f32 {
        while self.cursor < self.last
            && pieces
                .get(self.cursor)
                .is_some_and(|piece| piece.to <= height)
        {
            self.cursor = self.cursor.saturating_add(1);
        }
        pieces
            .get(self.cursor)
            .map_or(f32::INFINITY, |piece| piece.x_at(height))
    }

    /// Records that the strand is `side` of the filled set over `[above, below)`, piece by piece.
    fn bound(
        &self,
        pieces: &[Piece],
        (runs, boundary): (&mut [Run], &mut Vec<(f32, f32, f32)>),
        (above, below): (f32, f32),
        side: i8,
    ) {
        // The strand's pieces inside the sub-strip begin at or just before the one holding its
        // middle, which is where the cursor stands.
        let mut index = self.cursor;
        while index > self.first
            && pieces
                .get(index.saturating_sub(1))
                .is_some_and(|piece| piece.to > above)
        {
            index = index.saturating_sub(1);
        }
        while index <= self.last {
            let (Some(piece), Some(run)) = (pieces.get(index), runs.get_mut(index)) else {
                break;
            };
            if piece.from >= below {
                break;
            }
            run.extend(
                piece,
                (piece.from.max(above), piece.to.min(below)),
                side,
                boundary,
            );
            index = index.saturating_add(1);
        }
    }
}

/// The most work [`Accumulator::measure_row`] spends on one mark, in pair tests and pieces placed.
///
/// A cost guard rather than a condition: the construction is quadratic in the edges one row holds
/// where they all overlap in `x`, and a mark past this is drawn by the library's supersampled
/// converter, which applies the fill rule per sample and so has the right set at a coarser
/// measure. Sixteen million is of the order of a tenth of a second of this loop.
const SET_WORK: usize = 1 << 24;

/// A running integral this close to zero is the arithmetic's own residue rather than a winding —
/// see [`OVERLAPPED`], whose thousandth it is.
const RESIDUE: f32 = 0.001;

/// A non-negative coordinate as the index of the pixel holding it — §10.7.4's `floor`.
///
/// The cast truncates towards zero, which *is* the floor for a value at or above it, so this is
/// the clause's arithmetic and not an approximation of it. It is written as a cast rather than as
/// `f32::floor` because that method is a call into the platform's maths library on any target
/// without SSE 4.1, and this converter asks for it three times per edge per row: on
/// `issue840.pdf` page 1 the two rounding calls between them were **3.4%** of the whole
/// rasterisation, measured under callgrind.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "every caller passes a value already held at or above zero and below a region \
              extent, which `rasterize`'s MAX_EXTENT bounds at 2^24"
)]
fn floored(value: f32) -> usize {
    // Ordered this way round rather than negated, so that a NaN takes the same branch as a
    // negative one: there is no pixel at a coordinate that is not a number.
    if value > 0.0 { value as usize } else { 0 }
}

/// The pixel column holding a device coordinate that may lie left of the raster — §10.7.4's
/// `floor`, for [`RowScratch::cluster`], which compares two of them and asks nothing else.
///
/// A cast and one comparison rather than `f32::floor`, for [`floored`]'s reason.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "the cast truncates a finite value toward zero and saturates past i64, where an f32 \
              is already whole; every f32 of 2^24 or more is whole, so the value cast back is \
              exact wherever a fraction could be lost; a NaN casts to zero"
)]
fn floored_signed(value: f32) -> i64 {
    let whole = value as i64;
    if (whole as f32) > value {
        whole.saturating_sub(1)
    } else {
        whole
    }
}

/// The smallest pixel index at or above a non-negative coordinate — `ceil`, by [`floored`]'s
/// route and for its reason.
fn ceiled(value: f32) -> usize {
    let whole = floored(value);
    if value > index_as_f32(whole) {
        whole.saturating_add(1)
    } else {
        whole
    }
}

/// `∫₀ᵛ clamp(w, 0, 1) dw` — the antiderivative [`shadow`] is written from.
fn ramp_integral(v: f32) -> f32 {
    if v <= 0.0 {
        0.0
    } else if v < 1.0 {
        0.5 * v * v
    } else {
        v - 0.5
    }
}

/// `S(u)` for one row's crossing, per unit of the row's height: the mean over the crossing of the
/// width of `[u − 1, u)` lying to the right of it.
///
/// With the crossing's `x` linear from `low` to `high`, substituting `w = u − x` turns the mean
/// into a difference of [`ramp_integral`]s; where the crossing is vertical the two coincide and
/// the clamped ramp is the answer directly.
fn shadow(u: f32, low: f32, high: f32) -> f32 {
    let span = high - low;
    if span <= 0.0 {
        return (u - low).clamp(0.0, 1.0);
    }
    ((ramp_integral(u - low) - ramp_integral(u - high)) / span).clamp(0.0, 1.0)
}

/// Runs the prefix sum along every row and writes the level each pixel's coverage takes.
///
/// §8.5.3.3's two rules are two readings of the same signed integral — see the module comment.
///
/// # A row whose portions overlap has been re-measured before this runs, and §11.6.2 is why
///
/// The sum is the integral of the **winding number**, which is the filled set's own indicator only
/// while that number stays inside `0..=1` or `-1..=0`. Where two portions of one path wound the
/// same way cover one region, the number there is two, and a pixel on the *boundary* of that region
/// would read twice the area it covers; where two wound against one another share a pixel, their
/// integrals cancel there. The first is portions of an object composited with one another, and
/// §11.6.2 forbids exactly that:
///
/// > Portions of an object shall not be composited with one another, even if they are described in
/// > a way that would seem to cause overlaps (such as a self-intersecting path, combined fill and
/// > stroke of a path, or a shading pattern containing an overlap or fold-over).
///
/// So [`overlaps`] names every mark whose reading may part from the set, and
/// [`Accumulator::measure_row`] has already rewritten the pixels of each of its clusters that did
/// from the set's own boundary: by the time this runs, every sum it reads is an area. **The
/// condition is the arithmetic's own**: a pixel whose winding takes two adjacent values never
/// meets it, so nothing that reads exactly is re-measured. What it does not see is an overlap
/// confined to pixels a path that is not an outline only partly covers, in a mark with no whole
/// winding of two and no sign against another in any row. A pixel holding `a` of winding one and
/// `b` of winding two there reads `a + 2b` under either rule, where the non-zero rule declares
/// `a + b` inside and even-odd `a`: the error is the overlap's own area under the one and twice it
/// under the other, always towards ink. ADR 1341, ADR 1347.
///
/// `pdf-model/tests/glyph_clip_direction.rs` is §9.3.6's scene for it — text rendering mode 7
/// accumulates a glyph's outline into the clipping path, so a word set twice in one place is one
/// path stating every outline twice — and `render-cpu/tests/all/overlapping_portions.rs` states the
/// closed form: two squares overlapping at a corner, under both rules.
fn read_off(
    accumulator: &Accumulator<'_>,
    target: &mut [u8],
    (stride, region): (u32, Region),
    fill_rule: FillRule,
) {
    let stride = stride as usize;
    let width = region.width as usize;
    let hidden = region.hidden() as usize;
    let (left, top) = region.on_surface();
    for row in 0..accumulator.rows {
        // Before the window every running sum is zero and nothing is written; past it the sum is
        // the row's total, which a closed boundary brings back to zero (ADR 5229).
        let Some(columns) = accumulator
            .windows
            .get(row)
            .and_then(|window| window.columns())
        else {
            continue;
        };
        let first = *columns.start();
        if first >= width {
            continue;
        }
        let last = (*columns.end()).min(width.saturating_sub(1));
        let Some(cells) = row
            .checked_mul(accumulator.columns)
            .and_then(|from| Some((from.checked_add(first)?, from.checked_add(last)?)))
            .and_then(|(from, until)| accumulator.values.get(from..=until))
        else {
            continue;
        };
        let Some(start) = top
            .checked_add(row)
            .and_then(|line| line.checked_mul(stride))
            .and_then(|line| line.checked_add(left))
        else {
            continue;
        };
        let Some(scanline) =
            target.get_mut(start..start.saturating_add(width.saturating_sub(hidden)))
        else {
            continue;
        };
        let (inside, past) = scanline.split_at_mut(
            last.saturating_add(1)
                .saturating_sub(hidden)
                .min(scanline.len()),
        );
        // The columns left of the surface are summed and not written, in the order the page
        // drawn whole sums them (ADR 5798).
        let (before, cells) = cells.split_at(hidden.saturating_sub(first).min(cells.len()));
        let mut running = before.iter().fold(0.0_f32, |running, cell| running + *cell);
        for (cell, byte) in cells
            .iter()
            .zip(inside.iter_mut().skip(first.saturating_sub(hidden)))
        {
            running += *cell;
            let covered = coverage_of(running, fill_rule);
            if covered > 0.0 {
                *byte = (*byte).max(level_of(covered));
            }
        }
        let covered = coverage_of(running, fill_rule);
        if covered > 0.0 {
            let level = level_of(covered);
            for byte in past {
                *byte = (*byte).max(level);
            }
        }
    }
}

/// The coverage a running winding integral states under `fill_rule` — §8.5.3.3.1's non-zero
/// winding number rule as its magnitude, held to one, and §8.5.3.3.2's even-odd rule as its
/// distance from the nearest even number.
fn coverage_of(running: f32, fill_rule: FillRule) -> f32 {
    match fill_rule {
        FillRule::Winding => running.abs().min(1.0),
        FillRule::EvenOdd => {
            let folded = running.rem_euclid(2.0);
            if folded > 1.0 { 2.0 - folded } else { folded }
        }
    }
}

/// The largest change one edge can make to a pixel's winding integral.
///
/// One whole winding, plus a thousandth for the arithmetic's own residue — of the order of
/// `2^-24` per deposit, which a thousandth clears by three orders of magnitude while staying far
/// below the second whole winding a crossing adds. See [`overlaps`].
const OVERLAPPED: f32 = 1.001;

/// The row filter is always consulted outside this module's own tests, and an open row is planted
/// only where a drive asks for one.
#[cfg(not(test))]
mod tests {
    /// See the test module's own.
    pub(super) const fn walk_every_row() -> bool {
        false
    }

    /// Whether a drive has planted the test module's open row in this process:
    /// `PDFVIEWER_PLANT_OPEN_ROW` in the environment it was started with, read once (ADR 2290).
    ///
    /// **An instrument, not a setting**: the route from a decline to a window's title runs through
    /// four hosts and a pipe, and a fault no input can produce is driven through them only by
    /// planting it where it acts (trap 13). Unset, which is every run but the drive's, it costs a
    /// load of a cell already written.
    pub(super) fn an_open_row_is_planted() -> bool {
        static PLANTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *PLANTED.get_or_init(|| std::env::var_os("PDFVIEWER_PLANT_OPEN_ROW").is_some())
    }
}

#[cfg(test)]
mod tests {
    #![expect(
        clippy::arithmetic_side_effects,
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss,
        clippy::indexing_slicing,
        reason = "a test module: every expected value below is arithmetic on constants written in \
                  the test itself, and an index that is out of range is the test failing"
    )]

    use super::{
        Accumulator, Region, Suspicions, boundary_accumulated, f32_of, fill, floored, overlaps,
        prepared, region, suspected_beyond, trace,
    };

    thread_local! {
        /// Whether [`super::Accumulator::measure_row`] walks every row of a suspect mark, which is
        /// the reference [`super::RowScratch::cluster`]'s rows are held to.
        static WALK_EVERY_ROW: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    /// See [`WALK_EVERY_ROW`].
    pub(super) fn walk_every_row() -> bool {
        WALK_EVERY_ROW.with(std::cell::Cell::get)
    }

    thread_local! {
        /// Whether [`super::fill_union`] takes a stretch off every boundary the union returns on
        /// this thread: the fault a defect of the walk would leave, planted where it acts.
        static OPEN_ROW: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    /// See [`OPEN_ROW`].
    pub(super) fn an_open_row_is_planted() -> bool {
        OPEN_ROW.with(std::cell::Cell::get)
    }

    thread_local! {
        /// Cells [`super::overlapping_rows`] accumulated on this thread: what a mark's suspicion
        /// cost, which a test reads to see that a mark is accumulated once per span.
        static SUSPICION_CELLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    /// Adds to [`SUSPICION_CELLS`].
    pub(super) fn count_suspicion_cells(cells: usize) {
        SUSPICION_CELLS.with(|counted| counted.set(counted.get().saturating_add(cells)));
    }

    /// [`SUSPICION_CELLS`] so far, on this thread.
    pub(crate) fn suspicion_cells() -> usize {
        SUSPICION_CELLS.with(std::cell::Cell::get)
    }

    /// [`super::suspected_beyond`] without [`Suspicions`]: the rows above the region and the rows
    /// below it, each accumulated in a piece of its own over every column the mark has, and the
    /// region's own rows as a third piece where the region cuts columns off — the reference the
    /// memo is held to.
    fn suspected_in_two_pieces(
        path: &tiny_skia::Path,
        at: tiny_skia::Transform,
        region: Region,
    ) -> bool {
        let Some(bounds) = path.bounds().transform(at) else {
            return false;
        };
        let (top, bottom) = (
            (bounds.top() - 1.0).floor(),
            (bounds.bottom() + 1.0).floor(),
        );
        let own = (f32_of(region.top), f32_of(region.top + region.height));
        let right = ((bounds.right() + 1.0).floor() as u32).max(region.left + region.width);
        let width = right - region.left;
        let own_rows = if width > region.width {
            own
        } else {
            (own.0, own.0)
        };
        let columns = width as usize + 1;
        let (mut cells, mut windows) = (Vec::new(), Vec::new());
        [(top, own.0), (own.1, bottom), own_rows]
            .into_iter()
            .filter(|(from, until)| until > from)
            .any(|(from, until)| {
                let rows = floored(until - from);
                let (values, windows) = prepared(&mut cells, &mut windows, (columns * rows, rows));
                let mut accumulator = Accumulator {
                    values,
                    columns,
                    rows,
                    origin: (f32_of(region.left), from),
                    limit: f32_of(width),
                    windows,
                };
                trace(&mut accumulator, path, at);
                (0..rows).any(|row| accumulator.window_cells(row).is_some_and(overlaps))
            })
    }

    /// The suspicion a mark's rows outside a region carry is the same answer whether the rows are
    /// accumulated in the two pieces around each region or once over the mark's whole span and
    /// kept: every band of a star whose middle winds twice, wherever its right side is cut off,
    /// reads the reference's answer, and the memo is asked many times while it accumulates once
    /// (ADRs 6309, 9689).
    #[test]
    fn a_marks_suspicion_kept_across_regions_is_the_suspicion_found_afresh() {
        let mut star = tiny_skia::PathBuilder::new();
        let point = |k: f32| {
            let angle = std::f32::consts::FRAC_PI_2 + k * std::f32::consts::TAU * 2.0 / 5.0;
            (100.3 + 80.0 * angle.cos(), 100.7 - 80.0 * angle.sin())
        };
        let (x, y) = point(0.0);
        star.move_to(x, y);
        for k in 1..5 {
            let (x, y) = point(k as f32);
            star.line_to(x, y);
        }
        star.close();
        let star = star.finish().expect("a closed star");
        let at = tiny_skia::Transform::from_row(1.0, 0.0, 0.0, 1.0, 0.25, 0.5);
        let mut suspicions = Suspicions::default();
        let (mut cells, mut windows) = (Vec::new(), Vec::new());
        let (mut asked, mut suspect) = (0, 0);
        let before = suspicion_cells();
        for right in [60_u32, 101, 140, 205] {
            for top in (0..200_u32).step_by(7) {
                // Two bands with an overlap outside them, and one that reaches the last row, which
                // holds the whole overlap where it starts high enough and nothing is cut across.
                for height in [3_u32, 11, 200] {
                    let Some(region) = region(&star, at, (right, height), (0, top)) else {
                        continue;
                    };
                    let kept = suspected_beyond(
                        (&mut cells, &mut windows, &mut suspicions),
                        &star,
                        at,
                        region,
                    );
                    assert_eq!(
                        kept,
                        suspected_in_two_pieces(&star, at, region),
                        "rows {top}..{} under columns ..{right}",
                        top + height
                    );
                    asked += 1;
                    suspect += usize::from(kept);
                }
            }
        }
        assert!(
            asked > 100 && suspect > 0 && suspect < asked,
            "{suspect} of {asked} suspect"
        );
        // The star's 163 rows and at most 206 columns, once: the cuts share the mark's own span.
        assert!(
            suspicion_cells() - before <= 164 * 206,
            "{} cells accumulated for {asked} regions under four cuts",
            suspicion_cells() - before
        );
    }

    /// A circle of radius 1 stroked at `8 w` with round joins, which bends more tightly than its
    /// half-width and so is stroked as ADR 1348's pieces and measured from their union.
    fn a_folding_stroke() -> pdf_render::DisplayList {
        use pdf_render::{Path, PathCommand, Point};
        let (cx, cy, r) = (20.0_f32, 20.0_f32, 1.0_f32);
        let k = 0.5523 * r;
        let mut path = Path::new();
        path.push(PathCommand::MoveTo(Point::new(cx + r, cy)));
        path.push(PathCommand::CurveTo(
            Point::new(cx + r, cy + k),
            Point::new(cx + k, cy + r),
            Point::new(cx, cy + r),
        ));
        path.push(PathCommand::CurveTo(
            Point::new(cx - k, cy + r),
            Point::new(cx - r, cy + k),
            Point::new(cx - r, cy),
        ));
        path.push(PathCommand::CurveTo(
            Point::new(cx - r, cy - k),
            Point::new(cx - k, cy - r),
            Point::new(cx, cy - r),
        ));
        path.push(PathCommand::CurveTo(
            Point::new(cx + k, cy - r),
            Point::new(cx + r, cy - k),
            Point::new(cx + r, cy),
        ));
        path.push(PathCommand::Close);
        let mut list = pdf_render::DisplayList::new(pdf_render::Size::new(40.0, 40.0));
        list.push(pdf_render::Command::Stroke {
            path: std::sync::Arc::new(path),
            transform: pdf_render::Transform::IDENTITY,
            stroke: pdf_render::Stroke {
                width: 8.0,
                cap: pdf_render::LineCap::Butt,
                join: pdf_render::LineJoin::Round,
                miter_limit: 4.0,
                dash_array: Vec::new(),
                dash_phase: 0.0,
                adjust: false,
            },
            paint: pdf_render::Paint::Solid(pdf_render::Color::BLACK),
            clip: None,
            mask: None,
            blend: pdf_render::BlendMode::Normal,
        });
        list
    }

    /// A mark the union declines is said by the draw and still drawn (ADR 2280): a row that does
    /// not close, planted where `fill_union` checks it, reaches [`crate::CpuRasterizer::declined`]
    /// as [`super::UnionCondition::RowDoesNotClose`] with the mark's pieces and pixels, and the
    /// library's converter draws the mark; the same draw unplanted declines nothing. The stroke's
    /// set is §8.4.3.2's disk of radius 5 about `(20, 20)`, so its centre pixel is black either
    /// way.
    #[test]
    fn a_planted_open_row_is_said_by_the_draw_and_the_mark_is_drawn() {
        let list = a_folding_stroke();
        let target = pdf_render::TargetSpec {
            width: 40,
            height: 40,
            transform: pdf_render::Transform::IDENTITY,
        };
        let draw = |rasterizer: &mut crate::CpuRasterizer| {
            pdf_render::Rasterizer::rasterize(rasterizer, &list, target).expect("drawn")
        };
        let mut rasterizer = crate::CpuRasterizer::new().with_strips(1);
        let measured = draw(&mut rasterizer);
        assert_eq!(rasterizer.declined(), &[]);
        OPEN_ROW.with(|planted| planted.set(true));
        let declined = draw(&mut rasterizer);
        OPEN_ROW.with(|planted| planted.set(false));
        let [said] = rasterizer.declined() else {
            panic!("one decline, not {:?}", rasterizer.declined());
        };
        assert_eq!(said.condition, super::UnionCondition::RowDoesNotClose);
        assert!(said.condition.is_defect());
        assert!(said.pieces > 1, "{said:?}");
        let [left, top, width, height] = said.pixels;
        assert!(left <= 15 && top <= 15 && left + width >= 25 && top + height >= 25);
        assert!(said.to_string().contains("did not close"), "{said}");
        for raster in [&measured, &declined] {
            let centre = ((20 * 40 + 20) * 4) as usize;
            assert_eq!(&raster.data[centre..centre + 3], &[0, 0, 0]);
        }
        // And the next draw says only what it declined itself.
        draw(&mut rasterizer);
        assert_eq!(rasterizer.declined(), &[]);
    }

    /// The coverage of a `width` by `height` mask, as levels.
    fn levels(
        path: &tiny_skia::Path,
        fill_rule: tiny_skia::FillRule,
        extent: (u32, u32),
    ) -> Vec<u8> {
        levels_of(path, fill_rule, extent, false)
    }

    /// [`levels`], saying whether the path is known to overlap itself.
    fn levels_of(
        path: &tiny_skia::Path,
        fill_rule: tiny_skia::FillRule,
        (width, height): (u32, u32),
        overlapping: bool,
    ) -> Vec<u8> {
        let mut target = vec![0_u8; (width as usize) * (height as usize)];
        let mut cells = super::Buffers::default();
        let region: Region = region(
            path,
            tiny_skia::Transform::identity(),
            (width, height),
            (0, 0),
        )
        .expect("the path reaches the surface");
        assert!(fill(
            &mut cells,
            &mut target,
            (width, region),
            (path, overlapping),
            fill_rule,
            tiny_skia::Transform::identity(),
        ));
        target
    }

    fn rectangle(ltrb: (f32, f32, f32, f32)) -> tiny_skia::Path {
        let mut builder = tiny_skia::PathBuilder::new();
        builder.move_to(ltrb.0, ltrb.1);
        builder.line_to(ltrb.2, ltrb.1);
        builder.line_to(ltrb.2, ltrb.3);
        builder.line_to(ltrb.0, ltrb.3);
        builder.close();
        builder.finish().expect("a rectangle")
    }

    /// A walked mark one half of a four-component page kept is read back by the other half as
    /// exactly what measuring it writes — by `max` with what the surface held, and with the walk
    /// not made again (ADR 6421).
    #[test]
    fn a_kept_walk_reads_back_what_measuring_the_mark_writes() {
        // Two squares wound the same way and overlapping, stated as an outline: every row is
        // walked, and the overlap is where the walk and the winding integral part.
        let mut builder = tiny_skia::PathBuilder::new();
        for (left, top, right, bottom) in [(1.25, 1.5, 6.75, 7.25), (3.5, 2.75, 9.25, 8.5)] {
            builder.move_to(left, top);
            builder.line_to(right, top);
            builder.line_to(right, bottom);
            builder.line_to(left, bottom);
            builder.close();
        }
        let path = builder.finish().expect("two squares");
        let at = tiny_skia::Transform::identity();
        let (width, height) = (12_u32, 11_u32);
        let place = region(&path, at, (width, height), (0, 0)).expect("on the surface");
        // A level in every pixel before the mark, so that the write by `max` is what is held.
        let before: Vec<u8> = (0..width * height)
            .map(|index| u8::try_from(index * 37 % 101).expect("below 101"))
            .collect();
        let measured = |buffers: &mut super::Buffers| {
            let mut target = before.clone();
            assert!(fill(
                buffers,
                &mut target,
                (width, place),
                (&path, true),
                tiny_skia::FillRule::Winding,
                at,
            ));
            target
        };
        let alone = measured(&mut super::Buffers::default());
        assert_ne!(alone, before, "the mark is drawn");
        let kept = std::sync::Arc::new(super::Kept::default());
        let (mut first, mut second) = (super::Buffers::default(), super::Buffers::default());
        first.keeping(Some(std::sync::Arc::clone(&kept)));
        second.keeping(Some(std::sync::Arc::clone(&kept)));
        assert_eq!(measured(&mut first), alone, "the half that keeps the walk");
        assert_eq!(kept.reads(), 0);
        assert_eq!(measured(&mut second), alone, "the half that reads it back");
        assert_eq!(
            kept.reads(),
            1,
            "the second half read the first half's walk"
        );
        // A mark the same but for one bit of its transform is another mark, and is measured.
        let nudged = tiny_skia::Transform::from_translate(f32::from_bits(1), 0.0);
        let mut target = before.clone();
        assert!(fill(
            &mut second,
            &mut target,
            (width, place),
            (&path, true),
            tiny_skia::FillRule::Winding,
            nudged,
        ));
        assert_eq!(
            kept.reads(),
            1,
            "a transform one bit apart is not the kept mark"
        );
    }

    /// §10.7.4's closed form for an axis-aligned rectangle is the product of two overlaps, and
    /// this converter has to reproduce it exactly — the one shape whose answer is known
    /// independently (ADR 0476).
    #[test]
    fn a_rectangles_edge_is_the_product_of_its_two_overlaps() {
        for step in 0_u8..=16 {
            let edge = 1.0 + f32::from(step) / 16.0;
            let path = rectangle((1.0, 1.0, edge, 3.0));
            let levels = levels(&path, tiny_skia::FillRule::Winding, (5, 5));
            let expected = (255.0 * (edge - 1.0).min(1.0)).round() as u8;
            assert_eq!(
                levels[5 + 1],
                expected,
                "a rectangle from x = 1 to x = {edge} covers pixel (1, 1) by its own overlap"
            );
        }
    }

    /// The quantum this module replaces: a coverage between two sixteenths is a coverage
    /// `tiny-skia`'s supersampled converter cannot state, and this one has to.
    #[test]
    fn a_coverage_between_two_sixteenths_is_stated() {
        let path = rectangle((1.03, 1.0, 4.0, 3.0));
        let levels = levels(&path, tiny_skia::FillRule::Winding, (5, 5));
        assert_eq!(levels[5 + 1], (255.0_f32 * 0.97).round() as u8);
    }

    /// A square inside a square, wound the *other* way: winding one in the ring and zero in the
    /// hole, which both of §8.5.3.3's rules read the same way.
    #[test]
    fn a_ring_is_a_hole_under_either_rule() {
        let mut builder = tiny_skia::PathBuilder::new();
        builder.move_to(0.0, 0.0);
        builder.line_to(6.0, 0.0);
        builder.line_to(6.0, 6.0);
        builder.line_to(0.0, 6.0);
        builder.close();
        builder.move_to(2.0, 2.0);
        builder.line_to(2.0, 4.0);
        builder.line_to(4.0, 4.0);
        builder.line_to(4.0, 2.0);
        builder.close();
        let path = builder.finish().expect("a ring");
        for rule in [tiny_skia::FillRule::Winding, tiny_skia::FillRule::EvenOdd] {
            let levels = levels(&path, rule, (6, 6));
            assert_eq!(levels[3 * 6 + 3], 0, "{rule:?}: the hole is a hole");
            assert_eq!(levels[0], 255, "{rule:?}: the ring is solid");
        }
    }

    /// Two portions of one path wound the **same** way over one region: the non-zero rule's set is
    /// the one square, and §11.6.2 forbids compositing the two portions with one another — so a
    /// boundary pixel is covered by the square's own area, not twice it.
    #[test]
    fn two_same_wound_portions_are_measured_as_the_one_region_they_fill() {
        let mut builder = tiny_skia::PathBuilder::new();
        for _ in 0..2 {
            builder.move_to(1.0, 1.0);
            builder.line_to(4.5, 1.0);
            builder.line_to(4.5, 4.5);
            builder.line_to(1.0, 4.5);
            builder.close();
        }
        let path = builder.finish().expect("one square stated twice");
        let levels = levels(&path, tiny_skia::FillRule::Winding, (6, 6));
        assert_eq!(levels[6 + 4], 128, "half of pixel (4, 1), not all of it");
        assert_eq!(levels[4 * 6 + 4], 64, "a quarter of pixel (4, 4)");
        assert_eq!(levels[2 * 6 + 2], 255, "the interior is covered once");
    }

    /// Two squares overlapping at a corner, both wound the same way, measured at pixel `(3, 2)`,
    /// where the first reaches `a` of the pixel's width and the second `1 − b` of its height.
    ///
    /// §8.5.3.3.2's set is their union and §8.5.3.3.3's is the union less the overlap, so the
    /// clause's areas are `a + (1 − b) − a(1 − b)` and `a + (1 − b) − 2a(1 − b)`. The winding
    /// integral reads `a + (1 − b)` under both, which is what this separates.
    #[test]
    fn a_corner_overlap_is_the_union_under_one_rule_and_the_difference_under_the_other() {
        for (a, b) in [(0.5_f32, 0.5_f32), (0.3, 0.6), (0.7, 0.15)] {
            let mut builder = tiny_skia::PathBuilder::new();
            for (left, top, right, bottom) in
                [(1.0, 1.0, 3.0 + a, 3.0 + a), (2.0 + b, 2.0 + b, 5.0, 5.0)]
            {
                builder.move_to(left, top);
                builder.line_to(right, top);
                builder.line_to(right, bottom);
                builder.line_to(left, bottom);
                builder.close();
            }
            let path = builder.finish().expect("two squares");
            let overlap = a * (1.0 - b);
            let union = a + (1.0 - b) - overlap;
            for (rule, area) in [
                (tiny_skia::FillRule::Winding, union),
                (tiny_skia::FillRule::EvenOdd, union - overlap),
            ] {
                let levels = levels(&path, rule, (6, 6));
                assert_eq!(
                    levels[2 * 6 + 3],
                    (255.0 * area).round() as u8,
                    "{rule:?} at a = {a}, b = {b}: pixel (3, 2) is the set's own area"
                );
                // Pixel (2, 2) lies wholly inside the first square and the second reaches
                // (1 − b)² of it: the union covers it all and the difference leaves the rest.
                let inner = (1.0 - b) * (1.0 - b);
                let expected = match rule {
                    tiny_skia::FillRule::Winding => 1.0,
                    tiny_skia::FillRule::EvenOdd => 1.0 - inner,
                };
                assert_eq!(
                    levels[2 * 6 + 2],
                    (255.0 * expected).round() as u8,
                    "{rule:?} at a = {a}, b = {b}: pixel (2, 2)"
                );
            }
        }
    }

    /// Two portions wound against one another that share a pixel and nothing else: their winding
    /// integrals cancel there, and the non-zero rule's set covers both.
    #[test]
    fn opposed_portions_sharing_a_pixel_do_not_cancel() {
        let mut builder = tiny_skia::PathBuilder::new();
        // Clockwise on the device, from x = 1 to 2.4.
        builder.move_to(1.0, 1.0);
        builder.line_to(2.4, 1.0);
        builder.line_to(2.4, 3.0);
        builder.line_to(1.0, 3.0);
        builder.close();
        // Anticlockwise, from x = 2.6 to 4.
        builder.move_to(2.6, 1.0);
        builder.line_to(2.6, 3.0);
        builder.line_to(4.0, 3.0);
        builder.line_to(4.0, 1.0);
        builder.close();
        let path = builder.finish().expect("two opposed rectangles");
        for rule in [tiny_skia::FillRule::Winding, tiny_skia::FillRule::EvenOdd] {
            let levels = levels(&path, rule, (5, 5));
            assert_eq!(
                levels[5 + 2],
                (255.0_f32 * 0.8).round() as u8,
                "{rule:?}: 0.4 of pixel (2, 1) from each, not 0.4 − 0.4"
            );
        }
    }

    /// Two slivers wound the same way that overlap inside one pixel and nowhere else: no row shows
    /// a sign, because no pixel's integral reaches one, so only a mark known to overlap itself —
    /// a stroker's outline — is measured as the set. The union covers 0.6 of the pixel and the
    /// integral 0.8; the second reading is the residue a mark not known to overlap keeps, and it is
    /// bounded by the overlap's own area under this rule.
    #[test]
    fn an_overlap_inside_one_pixel_is_the_set_where_the_mark_is_known_to_overlap() {
        let mut builder = tiny_skia::PathBuilder::new();
        for (left, right) in [(1.1_f32, 1.5_f32), (1.3, 1.7)] {
            builder.move_to(left, 1.0);
            builder.line_to(right, 1.0);
            builder.line_to(right, 2.0);
            builder.line_to(left, 2.0);
            builder.close();
        }
        let path = builder.finish().expect("two slivers");
        let known = levels_of(&path, tiny_skia::FillRule::Winding, (3, 3), true);
        assert_eq!(known[3 + 1], (255.0_f32 * 0.6).round() as u8, "the union");
        let unknown = levels_of(&path, tiny_skia::FillRule::Winding, (3, 3), false);
        assert_eq!(
            unknown[3 + 1],
            (255.0_f32 * 0.8).round() as u8,
            "the integral, which is the residue"
        );
    }

    /// A row settled one [`super::Cluster`] at a time reads what the whole row walked at once
    /// reads, on every pixel of every mark —
    /// held here over polygons drawn from a fixed sequence, several subpaths each, overlapping and
    /// self-crossing, with vertices on and off the pixel grid, under both rules.
    #[test]
    fn a_row_the_filter_leaves_unwalked_reads_what_the_walk_reads() {
        // A linear congruential sequence: deterministic, and nothing to import.
        let mut state = 0x2545_f491_u64;
        let mut next = move || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            ((state >> 33) as u32 as f32) / (u32::MAX >> 1) as f32
        };
        let mut compared = 0_usize;
        for mark in 0..3000 {
            let mut builder = tiny_skia::PathBuilder::new();
            let subpaths = 1 + (next() * 3.0) as usize;
            for _ in 0..subpaths {
                // Every other mark is a many-sided loop around a centre — a flattened curve, whose
                // edges run on in one direction through vertex after vertex inside one row, and
                // whose two sides come within a pixel of each other where the loop is thin.
                if mark % 2 == 1 {
                    let centre = (2.0 + next() * 6.0, 2.0 + next() * 6.0);
                    let (across, down) = (0.3 + next() * 4.0, 0.3 + next() * 4.0);
                    let sides = 12 + (next() * 40.0) as usize;
                    let turn = if next() < 0.5 { 1.0 } else { -1.0 };
                    for side in 0..sides {
                        let angle = turn * std::f32::consts::TAU * side as f32 / sides as f32;
                        let wobble = 1.0 + 0.15 * (next() - 0.5);
                        let point = (
                            centre.0 + across * wobble * angle.cos(),
                            centre.1 + down * wobble * angle.sin(),
                        );
                        if side == 0 {
                            builder.move_to(point.0, point.1);
                        } else {
                            builder.line_to(point.0, point.1);
                        }
                    }
                    builder.close();
                    continue;
                }
                let corners = 3 + (next() * 5.0) as usize;
                for corner in 0..corners {
                    // Every third mark snaps to quarter pixels, so that vertices, horizontal edges
                    // and coincident edges land on row and column boundaries.
                    let mut point = (1.0 + next() * 8.0, 1.0 + next() * 8.0);
                    if mark % 3 == 0 {
                        point = ((point.0 * 4.0).round() / 4.0, (point.1 * 4.0).round() / 4.0);
                    }
                    if corner == 0 {
                        builder.move_to(point.0, point.1);
                    } else {
                        builder.line_to(point.0, point.1);
                    }
                }
                builder.close();
            }
            let Some(path) = builder.finish() else {
                continue;
            };
            for rule in [tiny_skia::FillRule::Winding, tiny_skia::FillRule::EvenOdd] {
                let filtered = levels_of(&path, rule, (11, 11), true);
                WALK_EVERY_ROW.with(|walk| walk.set(true));
                let walked = levels_of(&path, rule, (11, 11), true);
                WALK_EVERY_ROW.with(|walk| walk.set(false));
                for (index, (a, b)) in filtered.iter().zip(&walked).enumerate() {
                    assert!(
                        a.abs_diff(*b) <= 1,
                        "mark {mark} {rule:?}: pixel ({}, {}) reads {a} filtered and {b} walked",
                        index % 11,
                        index / 11
                    );
                    compared += 1;
                }
            }
        }
        assert!(compared > 0);
    }

    /// A shape whose whole extent is a fraction of one pixel is painted at that fraction, where
    /// the supersampled converter states nothing at all below an eighth.
    #[test]
    fn a_sliver_of_a_pixel_keeps_its_own_area() {
        let path = rectangle((1.0, 1.0, 1.2, 1.5));
        let levels = levels(&path, tiny_skia::FillRule::Winding, (4, 4));
        assert_eq!(levels[4 + 1], (255.0_f32 * 0.2 * 0.5).round() as u8);
    }

    /// A mark reaching past the raster keeps the ink that falls on it: the part outside is folded
    /// on to the boundary it left through, which changes no column the region holds.
    #[test]
    fn a_mark_running_off_the_raster_keeps_what_falls_on_it() {
        let path = rectangle((-10.0, -10.0, 2.5, 2.0));
        let levels = levels(&path, tiny_skia::FillRule::Winding, (4, 4));
        assert_eq!(levels[0], 255);
        assert_eq!(levels[2], (255.0_f32 * 0.5).round() as u8);
        assert_eq!(levels[2 * 4 + 2], 0);
    }

    /// A triangle's diagonal: the coverage of the pixel its hypotenuse cuts in half is a half,
    /// which is a value halfway between two of the lattice's steps.
    #[test]
    fn a_diagonal_cuts_a_pixel_by_its_own_area() {
        let mut builder = tiny_skia::PathBuilder::new();
        builder.move_to(1.0, 1.0);
        builder.line_to(2.0, 1.0);
        builder.line_to(2.0, 2.0);
        builder.close();
        let path = builder.finish().expect("a triangle");
        let levels = levels(&path, tiny_skia::FillRule::Winding, (4, 4));
        assert_eq!(
            levels[4 + 1],
            128,
            "half of one pixel, to the nearest level"
        );
    }

    /// A line one and a half pixels wide from one corner of a 1000-pixel square to the other: its
    /// box is a million cells and the cells it touches are a few per row, and the measurement
    /// costs the second (ADR 5229). The windows are what every reader of the accumulator walks,
    /// so their total is the work; the bound is eight cells a row, against the box's thousand.
    /// The cells are all zero again afterwards, which is what lets the next mark skip clearing.
    #[test]
    fn a_thin_diagonal_costs_its_touched_cells_and_not_its_box() {
        let mut builder = tiny_skia::PathBuilder::new();
        builder.move_to(1.0, 1.0);
        builder.line_to(2.5, 1.0);
        builder.line_to(999.0, 997.5);
        builder.line_to(999.0, 999.0);
        builder.line_to(997.5, 999.0);
        builder.line_to(1.0, 2.5);
        builder.close();
        let path = builder.finish().expect("a thin diagonal");
        let (width, height) = (1000_u32, 1000_u32);
        let mut target = vec![0_u8; (width * height) as usize];
        let mut buffers = super::Buffers::default();
        let at = tiny_skia::Transform::identity();
        let region = region(&path, at, (width, height), (0, 0)).expect("on the surface");
        assert!(fill(
            &mut buffers,
            &mut target,
            (width, region),
            (&path, false),
            tiny_skia::FillRule::Winding,
            at,
        ));
        let touched: usize = buffers
            .windows
            .iter()
            .filter_map(|window| window.columns())
            .map(Iterator::count)
            .sum();
        assert!(
            touched <= 8 * region.height as usize,
            "{touched} cells for {} rows",
            region.height
        );
        assert!(buffers.cells.iter().all(|&cell| cell == 0.0));
        // The middle of the line is covered and a pixel far from it is not.
        assert_eq!(target[500 * width as usize + 500], 255);
        assert_eq!(target[100 * width as usize + 900], 0);
    }

    /// A mark measured after another reads none of the first's deposits, although the buffer is
    /// no longer cleared over the second's box (ADR 5229): its levels are the ones a fresh buffer
    /// states.
    #[test]
    fn a_mark_after_another_reads_none_of_its_deposits() {
        let first = rectangle((3.25, 2.5, 30.75, 28.5));
        let mut builder = tiny_skia::PathBuilder::new();
        builder.move_to(2.0, 30.0);
        builder.line_to(30.0, 2.0);
        builder.line_to(31.5, 3.5);
        builder.line_to(3.5, 31.5);
        builder.close();
        let second = builder.finish().expect("a diagonal");
        let extent = (32_u32, 32_u32);
        let at = tiny_skia::Transform::identity();
        let mut buffers = super::Buffers::default();
        for path in [&first, &second] {
            let mut target = vec![0_u8; 32 * 32];
            let region = region(path, at, extent, (0, 0)).expect("on the surface");
            assert!(fill(
                &mut buffers,
                &mut target,
                (extent.0, region),
                (path, false),
                tiny_skia::FillRule::EvenOdd,
                at,
            ));
            assert_eq!(
                target,
                levels_of(path, tiny_skia::FillRule::EvenOdd, extent, false)
            );
        }
    }

    /// The smallest mark that dropped a stretch of its boundary (ADR 2268): three of the pieces of
    /// a folding stroke on `pr12564.pdf`'s first page at 1x, their device coordinates taken from
    /// the drawing as bits, every vertex the walk could do without taken out. The second and third
    /// meet at one point, `(342.13284, 46.43763)`, and on the predicates' grid the second's edge
    /// leaving it lies along the third's edge arriving at it; the first's edge crosses both at one
    /// point. Each such crossing's place along the first edge was read from a negative determinant
    /// rounded by up to `2^10`, so the two read `2.3e-9` apart, one of them was taken as a
    /// starting point, and the third piece was walked one winding off: none of its edges bounded
    /// anything, and the rows it spans did not close. Its boundary now closes at every point, and
    /// so does every row.
    #[test]
    fn three_pieces_meeting_at_one_point_leave_a_closed_boundary() {
        const PIECES: [[(u32, u32); 3]; 3] = [
            [
                (0x43ab_05d7, 0x423a_fc6d),
                (0x43ab_10fa, 0x4239_bcf1),
                (0x43aa_d26b, 0x4239_da61),
            ],
            [
                (0x43ab_11b6, 0x423a_2084),
                (0x43ab_1101, 0x4239_c022),
                (0x43aa_d271, 0x4239_dd93),
            ],
            [
                (0x43aa_93e1, 0x4239_fb04),
                (0x43ab_1101, 0x4239_c022),
                (0x43aa_7ac9, 0x420d_ddd1),
            ],
        ];
        let mut builder = tiny_skia::PathBuilder::new();
        for piece in PIECES {
            let [first, rest @ ..] = piece.map(|(x, y)| (f32::from_bits(x), f32::from_bits(y)));
            builder.move_to(first.0, first.1);
            for (x, y) in rest {
                builder.line_to(x, y);
            }
            builder.close();
        }
        let path = builder.finish().expect("three triangles");
        let mut union = super::union::Union::default();
        union.start();
        trace(&mut union, &path, tiny_skia::Transform::identity());
        assert_eq!(union.settle(), Ok(()), "the mark is not declined");
        // Every point the boundary passes through is left as often as it is reached.
        let mut balance = std::collections::BTreeMap::<(u32, u32), i32>::new();
        for [from, to] in &union.boundary {
            *balance
                .entry((from.x.to_bits(), from.y.to_bits()))
                .or_default() += 1;
            *balance.entry((to.x.to_bits(), to.y.to_bits())).or_default() -= 1;
        }
        balance.retain(|_, count| *count != 0);
        assert!(balance.is_empty(), "the boundary is open at {balance:?}");
        let around = Region {
            left: 340,
            top: 35,
            width: 4,
            height: 13,
            corner: (0, 0),
        };
        let (mut cells, mut windows) = (Vec::new(), Vec::new());
        assert!(
            boundary_accumulated((&mut cells, &mut windows), &union.boundary, around)
                .expect("an accumulator")
                .every_row_closes()
        );
        // And drawn: a build with debug assertions stops inside `fill_union` on a row that does
        // not close, and one without declines the mark, so either way this is the guard's test.
        let (width, height) = (400_u32, 60_u32);
        let at = tiny_skia::Transform::identity();
        let drawn = region(&path, at, (width, height), (0, 0)).expect("a region");
        let mut target = vec![0_u8; (width * height) as usize];
        assert_eq!(
            super::fill_union(
                &mut super::Buffers::default(),
                &mut target,
                (width, drawn),
                &path,
                at,
            ),
            Ok(())
        );
    }

    /// The guard `fill_union` declines a mark by, where it acts (ADR 2252): every row of a closed
    /// boundary sums to nothing, here a square with fractional sides, and a boundary with one of
    /// its stretches missing — the streak a mis-walked union draws to the region's edge — does
    /// not.
    #[test]
    fn a_boundary_with_a_stretch_missing_does_not_close() {
        let corners = [(1.25, 1.5), (5.5, 1.5), (5.5, 4.75), (1.25, 4.75)];
        let edges: Vec<[tiny_skia::Point; 2]> = (0..4)
            .map(|at| {
                let (from, to) = (corners[at], corners[(at + 1) % 4]);
                [
                    tiny_skia::Point::from_xy(from.0, from.1),
                    tiny_skia::Point::from_xy(to.0, to.1),
                ]
            })
            .collect();
        let whole = Region {
            left: 0,
            top: 0,
            width: 8,
            height: 8,
            corner: (0, 0),
        };
        let (mut cells, mut windows) = (Vec::new(), Vec::new());
        assert!(
            boundary_accumulated((&mut cells, &mut windows), &edges, whole)
                .expect("an accumulator")
                .every_row_closes()
        );
        assert!(
            !boundary_accumulated((&mut cells, &mut windows), &edges[..3], whole)
                .expect("an accumulator")
                .every_row_closes()
        );
    }
}
