# Q2708 — May six `raster_golden` lines take a tapered patch's gradient, and eight a smaller bound on a closed stroke?

Source: round 3207; ADRs 9685 and 9691 (proposed); findings 3198-R01 and 3198-R08.
Status: **open** — answered when a file `A2708-…` exists beside this one.

Two changes, two answers. Each turns `raster_golden` red, so each is held out of the tree with its patch below.

## 1. A tapered patch keeps its gradient (3198-R01, high)

**What is wrong today.** ISO 32000-2 §8.7.4.5.7 colours a Coons patch by `(u, v)`, bilinearly, and §8.7.4.5.8 a tensor
patch the same way. A patch with straight, evenly controlled sides that is not a parallelogram is drawn as two flat
triangles, and inside a triangle the colour is another point's. In a trapezoid from (0, 0), (100, 0) to (60, 60),
(40, 60) shaded along its rows, the clause gives 0.833 at (70, 30) and every backend shows 0.5. §10.7.3 bounds that
error by the smoothness, about 1/256.

**The patch** counts the colour the surface's own bend moves, and divides each side as the side alone asks, so that two
patches of different fineness leave no hole between them (ADR 9685).

**The pages.** The six first pages of the pdf.js corpus that draw type 6 or 7 shadings; no display list moves. What the clause says of them is the
surface itself, so each was compared with the same page drawn at the finest grid its triangle budget allows. Pixels off by
more than eight levels, today and with the patch, at one pixel a unit:

| page | today | with the patch |
|---|---|---|
| `personwithdog` | 272 | 71 |
| `tensor-allflags-withfunction` | 45 | 3 |
| `issue13520` | 14 | 7 |
| `issue18816` | 14 | 5 |
| `coons-allflags-withfunction` | 5 | 2 |
| `bug1703683_page2_reduced` | 3 | 0 |
| `178360.pdf` page 13 (not in the golden) | 276 | 1 |

**The cost** is triangles: 94 920 to 271 730 over every patch mesh of the pdf.js, `doc/corpora` and veraPDF documents.
Opened, interpreted and drawn at one pixel a unit by the processor, in instructions: `personwithdog` 419 to 606 million,
`178360.pdf` page 13 912 to 1 129 million. `turn_path` has a row for `personwithdog`; its counts were not taken with the
patch, and a band that has to move is part of this question.

```diff
-bug1703683_page2_reduced.pdf p1	drawn	612x792	c01c501809fcdeb0	28c7f88a454893d1	4f53cda18c2baa0c
+bug1703683_page2_reduced.pdf p1	drawn	612x792	312a01d9a4181c06	28c7f88a454893d1	4f53cda18c2baa0c
-coons-allflags-withfunction.pdf p1	drawn	612x792	3ad384175e4ebc51	828983df303a7d57	4f53cda18c2baa0c
+coons-allflags-withfunction.pdf p1	drawn	612x792	b6f9c07d5bc6be92	828983df303a7d57	4f53cda18c2baa0c
-issue13520.pdf p1	drawn	209x90	0c028a384b4df9fb	67e8a7dce8d7c3af	4f53cda18c2baa0c
+issue13520.pdf p1	drawn	209x90	519b3e3f6a565f27	67e8a7dce8d7c3af	4f53cda18c2baa0c
-issue18816.pdf p1	drawn	612x792	f6df8bc5269e7698	b4986de06f824983	4f53cda18c2baa0c
+issue18816.pdf p1	drawn	612x792	d8cd78dc1b81405d	b4986de06f824983	4f53cda18c2baa0c
-personwithdog.pdf p1	drawn	612x792	66799113f4dd235b	de2a2e3647dc14ef	4f53cda18c2baa0c
+personwithdog.pdf p1	drawn	612x792	d69fbb353909b707	de2a2e3647dc14ef	4f53cda18c2baa0c
-tensor-allflags-withfunction.pdf p1	drawn	612x792	8331e7b067455fd4	ca08bc2466cbde05	4f53cda18c2baa0c
+tensor-allflags-withfunction.pdf p1	drawn	612x792	729ba5409ced286e	ca08bc2466cbde05	4f53cda18c2baa0c
```

*Recommendation: take.* The oracle over the six pages is not run here; it is the taking round's.

## 2. Closing a path that is back at its start makes one join (3198-R08, medium)

**What is wrong today.** `m l l l l h` returns to its start before `h`, which §8.5.2.1 then closes with a segment of no
length. The bound on the stroke's ink gives that segment two joins at the miter limit, five line widths past the
rectangle at the default limit, so a `/BBox` clip that cuts nothing is kept over it.

**The pages.** Eight, in the display list's digest alone: a clip that removes no ink is no longer stated. No pixel of any
moves. That the smaller bound holds the ink is shown on all three backends by
`every_backend_makes_one_join_where_a_path_closes_at_its_own_start`, which is in the tree.

```diff
-annotation-polyline-polygon.pdf p1	drawn	596x842	88082420da662f07	6fb14462187d2a70	4f53cda18c2baa0c
+annotation-polyline-polygon.pdf p1	drawn	596x842	88082420da662f07	6f82b3a094636a79	4f53cda18c2baa0c
-annotation-square-circle-without-appearance.pdf p1	drawn	612x792	e8705be1552401d3	b809ab9a828501f3	4f53cda18c2baa0c
+annotation-square-circle-without-appearance.pdf p1	drawn	612x792	e8705be1552401d3	a97f319470093f8d	4f53cda18c2baa0c
-bug1669099.pdf p1	drawn	596x842	683c85b431efe1a3	f2f8382a9daa14be	4f53cda18c2baa0c
+bug1669099.pdf p1	drawn	596x842	683c85b431efe1a3	d2f4fb31fcb067cc	4f53cda18c2baa0c
-issue13447.pdf p1	drawn	612x792	dcf0db12449b1404	e268a2420d4c6bae	4f53cda18c2baa0c
+issue13447.pdf p1	drawn	612x792	dcf0db12449b1404	250c060db34d60a7	4f53cda18c2baa0c
-issue14438.pdf p1	drawn	612x792	64d2c6deb626f865	b55fb4bf93207953	4f53cda18c2baa0c
+issue14438.pdf p1	drawn	612x792	64d2c6deb626f865	878a7db1a20e7cee	4f53cda18c2baa0c
-issue15262.pdf p1	drawn	595x842	7c44bdfa5b4380d5	dc7dd1c416d21df6	4f53cda18c2baa0c
+issue15262.pdf p1	drawn	595x842	7c44bdfa5b4380d5	e89de3dd856f90b6	4f53cda18c2baa0c
-issue17492.pdf p1	drawn	595x842	5360e6a0c2d114fc	8d5884e8065ba3e1	4f53cda18c2baa0c
+issue17492.pdf p1	drawn	595x842	5360e6a0c2d114fc	feb8a96496b27732	4f53cda18c2baa0c
-pr7352.pdf p1	drawn	450x250	3816b7cef278ef43	856c171f179e6c5a	4f53cda18c2baa0c
+pr7352.pdf p1	drawn	450x250	3816b7cef278ef43	dc22f735c9e76547	4f53cda18c2baa0c
```

*Recommendation: take.*

## The ask

For each: **take** — apply its patch, take its lines above, set its ADR to `accepted` — or **hold**, and say why.

## Patch 1 (against round 3207's tree)

```diff
diff --git a/crates/pdf-render/src/shading.rs b/crates/pdf-render/src/shading.rs
--- a/crates/pdf-render/src/shading.rs
+++ b/crates/pdf-render/src/shading.rs
@@ -2593,6 +2593,23 @@
         largest
     }
 
+    /// The lattice cell holding `(u, v)`, with what its corners carry.
+    fn cell_at(&self, u: f32, v: f32) -> ColourCell {
+        let (row, along_u) = Self::locate(self.cells.0, u);
+        let (column, along_v) = Self::locate(self.cells.1, v);
+        let (next_row, next_column) = (row.saturating_add(1), column.saturating_add(1));
+        ColourCell {
+            corners: [
+                self.at(row, column),
+                self.at(row, next_column),
+                self.at(next_row, next_column),
+                self.at(next_row, column),
+            ]
+            .map(channels),
+            within: (along_u, along_v),
+        }
+    }
+
     /// This lattice with `map` applied to every colour.
     fn map(&self, map: &impl Fn(&Color) -> Color) -> Self {
         Self {
@@ -2623,6 +2640,238 @@
         .max(cross(c1.a, c2.a, c3.a, c4.a))
 }
 
+/// A colour as the four numbers a rasteriser interpolates.
+const fn channels(colour: Color) -> [f32; 4] {
+    [colour.r, colour.g, colour.b, colour.a]
+}
+
+/// How far apart the largest and the smallest of `values` are, channel by channel.
+fn ranges(values: impl Iterator<Item = [f32; 4]>) -> [f32; 4] {
+    let (low, high) = values.fold(
+        ([f32::INFINITY; 4], [f32::NEG_INFINITY; 4]),
+        |(low, high), value| {
+            (
+                std::array::from_fn(|channel| low[channel].min(value[channel])),
+                std::array::from_fn(|channel| high[channel].max(value[channel])),
+            )
+        },
+    );
+    std::array::from_fn(|channel| (high[channel] - low[channel]).max(0.0))
+}
+
+/// The cell of a patch's colours that holds one point of the unit square: the whole square where
+/// the patch states four corners, and one cell of its lattice where it carries a [`PatchGrid`].
+struct ColourCell {
+    /// What the cell's corners carry, in [`SurfacePatch::corners`]' order; a parameter is the
+    /// first of the four numbers and the others are zero.
+    corners: [[f32; 4]; 4],
+    /// Where in the cell the point falls, along `u` and along `v`.
+    within: (f32, f32),
+}
+
+/// How one channel of a [`ColourCell`] changes at its point, over the whole cell's extent.
+struct ColourSlope {
+    /// The change along `u`.
+    along_u: f32,
+    /// The change along `v`.
+    along_v: f32,
+    /// The bilinear cross term, which is the mixed derivative of a bilinear mix everywhere.
+    cross: f32,
+}
+
+impl ColourCell {
+    /// The derivatives of §8.7.4.5.7's bilinear mix at the cell's point, channel by channel.
+    fn slopes(&self) -> [ColourSlope; 4] {
+        let [c1, c2, c3, c4] = self.corners;
+        let (u, v) = self.within;
+        std::array::from_fn(|channel| {
+            let cross = c1[channel] - c2[channel] + c3[channel] - c4[channel];
+            ColourSlope {
+                along_u: c4[channel] - c1[channel] + v * cross,
+                along_v: c2[channel] - c1[channel] + u * cross,
+                cross,
+            }
+        })
+    }
+}
+
+impl PatchCorners {
+    /// How many cells of its own the unit square's colours are stated in, along `u` and `v`.
+    const fn cells(&self) -> (u32, u32) {
+        match self {
+            Self::Colours(_) | Self::Parameters(_) => (1, 1),
+            Self::Grid(grid) => grid.cells(),
+        }
+    }
+
+    /// The cell holding `(u, v)`.
+    fn cell_at(&self, u: f32, v: f32) -> ColourCell {
+        match self {
+            Self::Colours(corners) => ColourCell {
+                corners: corners.map(channels),
+                within: (u, v),
+            },
+            Self::Parameters(corners) => ColourCell {
+                corners: corners.map(|parameter| [parameter, 0.0, 0.0, 0.0]),
+                within: (u, v),
+            },
+            Self::Grid(grid) => grid.cell_at(u, v),
+        }
+    }
+
+    /// The largest bilinear cross term of a cell, over the channels: §10.7.3's "maximum
+    /// independent error".
+    fn largest_cross_term(&self) -> f32 {
+        match self {
+            Self::Colours(corners) => cross_term(*corners),
+            Self::Parameters([t1, t2, t3, t4]) => (t1 - t2 + t3 - t4).abs(),
+            Self::Grid(grid) => grid.largest_cross_term(),
+        }
+    }
+
+    /// How much of each channel's range the whole patch spans.
+    fn ranges(&self) -> [f32; 4] {
+        match self {
+            Self::Colours(corners) => ranges(corners.iter().copied().map(channels)),
+            Self::Parameters(corners) => {
+                ranges(corners.iter().map(|parameter| [*parameter, 0.0, 0.0, 0.0]))
+            }
+            Self::Grid(grid) => ranges(grid.colours().iter().copied().map(channels)),
+        }
+    }
+}
+
+/// A patch's surface at one point of the unit square, as its derivatives in device pixels.
+struct SurfaceSlope {
+    /// ∂S/∂u and ∂S/∂v.
+    first: (Point, Point),
+    /// ∂²S/∂u² and ∂²S/∂v².
+    second: (Point, Point),
+    /// ∂²S/∂u∂v: nought everywhere for a parallelogram evenly controlled, and the only one of the
+    /// three second derivatives a trapezoid evenly controlled has.
+    mixed: Point,
+}
+
+impl SurfaceSlope {
+    /// The derivatives of the bicubic surface over the device net `net` at `(u, v)`.
+    fn at(net: &[[Point; 4]; 4], u: f32, v: f32) -> Self {
+        // Every sum below is of weights that add up to nought, so the net is taken from its own
+        // first point and a patch far from the grid's origin loses nothing to that distance.
+        let origin = net[0][0];
+        let blend = |across: [f32; 4], down: [f32; 4]| {
+            let mut sum = Point::new(0.0, 0.0);
+            for (row, weight_u) in net.iter().zip(across) {
+                for (control, weight_v) in row.iter().zip(down) {
+                    sum.x += (control.x - origin.x) * weight_u * weight_v;
+                    sum.y += (control.y - origin.y) * weight_u * weight_v;
+                }
+            }
+            sum
+        };
+        let (value_u, value_v) = (bernstein(u), bernstein(v));
+        let (slope_u, slope_v) = (bernstein_slope(u), bernstein_slope(v));
+        Self {
+            first: (blend(slope_u, value_v), blend(value_u, slope_v)),
+            second: (
+                blend(bernstein_bend(u), value_v),
+                blend(value_u, bernstein_bend(v)),
+            ),
+            mixed: blend(slope_u, slope_v),
+        }
+    }
+
+    /// The device-space gradient of a quantity whose derivatives along `u` and `v` are given, or
+    /// `None` where the surface has no area at the point and so shows no colour there.
+    fn gradient(&self, along_u: f32, along_v: f32) -> Option<Point> {
+        let (across, down) = self.first;
+        let area = across.x * down.y - across.y * down.x;
+        let gradient = Point::new(
+            (along_u * down.y - along_v * across.y) / area,
+            (along_v * across.x - along_u * down.x) / area,
+        );
+        (area != 0.0 && gradient.x.is_finite() && gradient.y.is_finite()).then_some(gradient)
+    }
+}
+
+/// How finely one patch is drawn: the steps of its grid, and of each of its sides.
+#[derive(Clone, Copy, Debug, PartialEq, Eq)]
+pub struct PatchSteps {
+    /// Steps of the grid along `u`.
+    pub across: u32,
+    /// Steps of the grid along `v`.
+    pub down: u32,
+    /// Straight pieces of each side: the two along `u`, at `v` of nought and one, then the two
+    /// along `v`, at `u` of nought and one.
+    pub sides: ([u32; 2], [u32; 2]),
+}
+
+impl PatchSteps {
+    /// A grid of `across` by `down` steps whose sides have a piece for each.
+    #[must_use]
+    pub const fn even(across: u32, down: u32) -> Self {
+        Self {
+            across,
+            down,
+            sides: ([across; 2], [down; 2]),
+        }
+    }
+}
+
+/// How far the third and the first of four control points, and the fourth and the second, stand
+/// from continuing one another: the larger of a cubic's two second differences.
+fn bend_of(points: &[Point; 4]) -> f32 {
+    let second =
+        |a: Point, b: Point, c: Point| (a.x - 2.0 * b.x + c.x).hypot(a.y - 2.0 * b.y + c.y);
+    let [p0, p1, p2, p3] = *points;
+    second(p0, p1, p2).max(second(p1, p2, p3))
+}
+
+/// The first and the second derivative of the cubic over `points` at `t`.
+fn curve_slopes(points: &[Point; 4], t: f32) -> (Point, Point) {
+    let blend = |weights: [f32; 4]| {
+        points
+            .iter()
+            .zip(weights)
+            .fold(Point::new(0.0, 0.0), |sum, (point, weight)| {
+                Point::new(
+                    (point.x - points[0].x).mul_add(weight, sum.x),
+                    (point.y - points[0].y).mul_add(weight, sum.y),
+                )
+            })
+    };
+    (blend(bernstein_slope(t)), blend(bernstein_bend(t)))
+}
+
+/// The steps `n`, at most [`MAX_PATCH_STEPS`], for which an `error` that falls as `1/n²` is within
+/// `tolerance`.
+#[expect(
+    clippy::cast_possible_truncation,
+    clippy::cast_sign_loss,
+    reason = "the ceiling of a finite non-negative f32, clamped to MAX_PATCH_STEPS at once"
+)]
+fn steps_for(error: f32, tolerance: f32) -> u32 {
+    if error <= 0.0 && tolerance > 0.0 {
+        return 1;
+    }
+    let steps = (error / tolerance).sqrt().ceil();
+    if tolerance > 0.0 && steps.is_finite() {
+        (steps as u32).clamp(1, MAX_PATCH_STEPS)
+    } else {
+        MAX_PATCH_STEPS
+    }
+}
+
+/// Where along each axis of the unit square [`SurfacePatch::colour_errors`] asks how fast the
+/// colour moves across the device.
+///
+/// The slope is a quotient with the surface's area under it, so no bound over the control net
+/// holds it where a side is short or the surface folds; it is asked at the places a patch is
+/// steepest and between them. The outer two are the middles of the first and the last cell of the
+/// finest grid a patch is drawn in, 1/(2 · [`MAX_PATCH_STEPS`]) from the edge: two triangles stand
+/// furthest from the surface in the middle of a cell and nowhere on its corners, and on an edge
+/// that has collapsed to a point the slope is infinite and there is nothing to draw.
+const SLOPE_SAMPLES: [f32; 5] = [1.0 / 128.0, 0.25, 0.5, 0.75, 127.0 / 128.0];
+
 /// How far a patch's flattened boundary may sit from the surface §8.7.4.5.7 defines, in device
 /// pixels.
 ///
@@ -2639,6 +2888,15 @@
 /// for the same reason. ADR 1217.
 const SILHOUETTE: f32 = 0.5;
 
+/// How far the straight pieces of a patch's side may stand from the side, in device pixels.
+///
+/// A quarter of [`SILHOUETTE`], and a choice. The tolerance of an isoparametric curve inside a
+/// patch moves a colour by what the slope allows, which is counted apart; a side is where the
+/// shading's paint ends, and a pixel whose centre is on the wrong side of a piece is wrong by the
+/// whole colour. Half a pixel left some three hundred such pixels on a page of small patches and
+/// an eighth leaves about seventy (ADR 9685).
+const SIDE: f32 = 0.125;
+
 /// Most steps one patch's surface is evaluated in along either axis.
 ///
 /// 64 is 8192 triangles for one patch, which is [`MAX_PATCH_TRIANGLES`]'s whole budget shared
@@ -2681,8 +2939,9 @@
     /// How finely this patch has to be evaluated along `u` and along `v` to be drawn on the
     /// device `to_device` maps it onto.
     ///
-    /// Two requirements, each derived from the clause that states it, and the answer is the
-    /// larger:
+    /// Three terms, each derived from the clause that states it. The silhouette asks for a
+    /// fineness of its own, the other two are errors of one colour and are added, and the answer
+    /// is the larger of the two finenesses:
     ///
     /// - **The silhouette.** A cubic Bézier's distance from its own chord is at most three
     ///   quarters of the larger of its two second differences, and subdividing it into `n`
@@ -2690,7 +2949,7 @@
     ///   `SILHOUETTE`. An isoparametric curve of the surface is the Bernstein blend of the
     ///   net's rows (or columns), and Bernstein weights are non-negative and sum to one, so the
     ///   largest second difference over the four of them bounds every curve in that direction.
-    /// - **The colour.** §8.7.4.5.7 fills a patch's interior by bilinear interpolation, and a
+    /// - **The colour's own bend.** §8.7.4.5.7 fills a patch's interior by bilinear interpolation, and a
     ///   rasteriser draws each cell as two triangles, each *linear*. Over a cell of `1/n_u` by
     ///   `1/n_v` the two differ by at most a quarter of the bilinear cross term — the corners
     ///   alternately added and subtracted — divided by `n_u · n_v`, which is §10.7.3's
@@ -2702,62 +2961,36 @@
     ///   parameter it is the parameter that is interpolated (ADR 0292), and the tolerance is the
     ///   same number: the ramp is sampled from the same `/SM`, so a parameter resolved finer
     ///   than that buys no colour.
+    /// - **The colour the surface's bend moves.** The clause colours a device point by the
+    ///   `(u, v)` the surface maps there, and a triangle is affine, so wherever the surface is not
+    ///   the triangle shows the colour of a point some distance away: the distance times the
+    ///   colour's slope across the device is the error, and it is §10.7.3's too. The distance is
+    ///   an eighth of the surface's second derivative along each axis over `n_u²` and `n_v²`, and
+    ///   a quarter of its mixed one over `n_u · n_v` — which a trapezoid has and its rows and
+    ///   columns do not show. A parallelogram evenly controlled has none of the three and is drawn
+    ///   as two triangles. ADR 9685.
     ///
     /// `budget` is how many triangles this patch may spend, which caps both. For a
     /// [`PatchCorners::Grid`] patch the cap is rounded down to a whole number of steps in each
     /// lattice cell; a budget under two triangles for each lattice cell squared has no such
     /// number, and gives an axis of fewer steps than the lattice has cells, which
     /// [`PatchMesh::outgrows_its_share`] answers for the whole mesh.
+    ///
+    /// **A side is divided as the side alone asks** ([`Self::side_steps`]), so that two patches
+    /// sharing one draw the same broken line for it whatever their insides need, and the steps
+    /// along each axis are a multiple of its two sides' own.
     #[must_use]
-    #[expect(
-        clippy::cast_possible_truncation,
-        clippy::cast_sign_loss,
-        reason = "each cast narrows a step count, the ceiling of a finite non-negative f32, and is \
-                  clamped to MAX_PATCH_STEPS at once"
-    )]
-    pub fn steps(&self, to_device: Transform, smoothness: f32, budget: usize) -> (u32, u32) {
+    pub fn steps(&self, to_device: Transform, smoothness: f32, budget: usize) -> PatchSteps {
         let net = self.net.map(|row| row.map(|point| to_device.apply(point)));
         // A row of `net` is a curve in `v` and a row of its transpose one in `u`, so one
         // measurement serves both directions.
         let columns: [[Point; 4]; 4] = std::array::from_fn(|v| std::array::from_fn(|u| net[u][v]));
-        let curve = |points: &[Point; 4]| {
-            let second =
-                |a: Point, b: Point, c: Point| (a.x - 2.0 * b.x + c.x).hypot(a.y - 2.0 * b.y + c.y);
-            let [p0, p1, p2, p3] = *points;
-            second(p0, p1, p2).max(second(p1, p2, p3))
-        };
-        let along_u = columns.iter().map(curve).fold(0.0_f32, f32::max);
-        let along_v = net.iter().map(curve).fold(0.0_f32, f32::max);
-        let flatten = |bound: f32| {
-            if !bound.is_finite() || bound <= 0.0 {
-                return 1u32;
-            }
-            let steps = (0.75 * bound / SILHOUETTE).sqrt().ceil();
-            if steps.is_finite() {
-                (steps as u32).clamp(1, MAX_PATCH_STEPS)
-            } else {
-                MAX_PATCH_STEPS
-            }
-        };
-
-        // The bilinear cross term, per channel, and the largest of them: §10.7.3's "maximum
-        // independent error" — over the four corners, or over each cell of a lattice, whose
-        // steps are then counted per cell.
-        let (span, lattice) = match &self.corners {
-            PatchCorners::Colours(corners) => (cross_term(*corners), (1, 1)),
-            PatchCorners::Parameters([t1, t2, t3, t4]) => ((t1 - t2 + t3 - t4).abs(), (1, 1)),
-            PatchCorners::Grid(grid) => (grid.largest_cross_term(), grid.cells()),
-        };
-        let smooth = if smoothness > 0.0 && span.is_finite() {
-            let steps = (span / (4.0 * smoothness)).sqrt().ceil();
-            if steps.is_finite() {
-                (steps as u32).clamp(1, MAX_PATCH_STEPS)
-            } else {
-                MAX_PATCH_STEPS
-            }
-        } else {
-            MAX_PATCH_STEPS
-        };
+        let along_u = columns.iter().map(bend_of).fold(0.0_f32, f32::max);
+        let along_v = net.iter().map(bend_of).fold(0.0_f32, f32::max);
+        // Steps in each cell the colours are stated in: one cell for four corners, and each cell
+        // of a lattice otherwise.
+        let lattice = self.corners.cells();
+        let (error_u, error_v) = self.colour_errors(&net);
 
         let cap = steps_within(budget);
         // A whole number of steps in each lattice cell, so that every cell drawn lies inside
@@ -2766,24 +2999,163 @@
         // cap is rounded down to a multiple of the cells too, and only a share under one step a
         // lattice cell — [`PatchMesh::outgrows_its_share`], which the mesh's reader reports — is
         // drawn at the cap itself, in cells that cross lattice cells.
-        let axis = |silhouette: u32, cells: u32| {
+        // It is a multiple of the sides' own steps as well where the cap leaves room for one, and
+        // the sides', being powers of two, both divide the larger.
+        let sides = self.side_steps(&net, smoothness, cap);
+        let axis = |silhouette: u32, smooth: u32, cells: u32, side: u32| {
             let cells = cells.max(1);
-            let wanted = silhouette.max(smooth.saturating_mul(cells)).max(cells);
-            let whole = |steps: u32| steps.checked_div(cells).unwrap_or(0).saturating_mul(cells);
-            let most = whole(MAX_PATCH_STEPS).max(cells);
-            let rounded = wanted.div_ceil(cells).saturating_mul(cells).min(most);
-            if cap >= cells {
-                rounded.min(whole(cap))
-            } else {
-                cap
+            let wanted = silhouette.max(smooth.saturating_mul(cells)).max(side);
+            let within = |unit: u32| {
+                let whole = |steps: u32| steps.checked_div(unit).unwrap_or(0).saturating_mul(unit);
+                let most = whole(MAX_PATCH_STEPS).min(whole(cap));
+                (most > 0).then(|| wanted.div_ceil(unit).max(1).saturating_mul(unit).min(most))
+            };
+            // Each doubling of the cells reaches the next power of two its count lacks.
+            let mut both = cells;
+            while !both.is_multiple_of(side) && both <= MAX_PATCH_STEPS {
+                both = both.saturating_mul(2);
             }
+            within(both).or_else(|| within(cells)).unwrap_or(cap)
         };
+        let ([left, right], [near, far]) = sides;
+        PatchSteps {
+            across: axis(
+                steps_for(0.75 * along_u, SILHOUETTE),
+                steps_for(error_u, smoothness),
+                lattice.0,
+                left.max(right),
+            ),
+            down: axis(
+                steps_for(0.75 * along_v, SILHOUETTE),
+                steps_for(error_v, smoothness),
+                lattice.1,
+                near.max(far),
+            ),
+            sides,
+        }
+    }
+
+    /// How many straight pieces each side of the patch is drawn in: the two along `u`, at `v` of
+    /// nought and one, then the two along `v`, at `u` of nought and one.
+    ///
+    /// > each patch has an edge flag that indicates which edge, if any, it shares with the previous
+    /// > patch
+    ///
+    /// ISO 32000-2 §8.7.4.5.7. Two patches that share a side and divide it differently leave slivers between their two
+    /// broken lines, and a pixel whose centre falls in one is a hole in the mesh. So a side's
+    /// count is a function of what both patches state of it — its four control points and the
+    /// colour along it — and of no other part of either: the silhouette's tolerance, and
+    /// §10.7.3's for how far along the side the pieces move its colour. A power of two, so that
+    /// the grid of either patch can hold every one of the side's points whatever else it needs.
+    ///
+    /// The colour *across* a side is not asked: a piece stands within [`SIDE`] of its side, and
+    /// what that moves there is the silhouette's error and not the interior's.
+    fn side_steps(&self, net: &[[Point; 4]; 4], smoothness: f32, cap: u32) -> ([u32; 2], [u32; 2]) {
+        let ranges = self.corners.ranges();
+        #[expect(
+            clippy::cast_precision_loss,
+            reason = "cell counts no larger than MAX_PATCH_GRID_CELLS"
+        )]
+        let cells = {
+            let (across, down) = self.corners.cells();
+            (across.max(1) as f32, down.max(1) as f32)
+        };
+        let count = |side: [Point; 4], along_u: bool, fixed: f32| {
+            let mut slide = 0.0_f32;
+            for t in SLOPE_SAMPLES {
+                let (first, second) = curve_slopes(&side, t);
+                let speed = first.x.hypot(first.y);
+                let along = (first.x * second.x + first.y * second.y) / speed;
+                let (u, v) = if along_u { (t, fixed) } else { (fixed, t) };
+                for (slope, range) in self.corners.cell_at(u, v).slopes().iter().zip(ranges) {
+                    let change = if along_u {
+                        slope.along_u * cells.0
+                    } else {
+                        slope.along_v * cells.1
+                    };
+                    // Held to the range in one pixel, as `colour_errors` holds it.
+                    let moved = (change / speed).abs().min(range) * along.abs() / 8.0;
+                    if moved.is_finite() {
+                        slide = slide.max(moved);
+                    }
+                }
+            }
+            let wanted = steps_for(0.75 * bend_of(&side), SIDE).max(steps_for(slide, smoothness));
+            let most = cap.max(1).checked_ilog2().unwrap_or(0);
+            wanted
+                .next_power_of_two()
+                .min(1_u32.checked_shl(most).unwrap_or(1))
+        };
+        let column = |v: usize| [net[0][v], net[1][v], net[2][v], net[3][v]];
         (
-            axis(flatten(along_u), lattice.0),
-            axis(flatten(along_v), lattice.1),
+            [count(column(0), true, 0.0), count(column(3), true, 1.0)],
+            [count(net[0], false, 0.0), count(net[3], false, 1.0)],
         )
     }
 
+    /// How far off two triangles a cell of the colours are, as the number the square of the steps
+    /// along `u`, and of those along `v`, has to divide down to §10.7.3's tolerance.
+    ///
+    /// `net` is the control net in device pixels. Over a cell drawn in `p` by `q` steps the error
+    /// at a point is at most `M/(p·q) + A/p² + B/q²`: `M` is a quarter of the colour's cross term
+    /// and of the colour the surface's mixed second derivative moves, `A` and `B` an eighth of
+    /// what the other two move. The two answers are `M + 2A` and `M + 2B`, which is enough: with
+    /// `p²` and `q²` at least those over the tolerance `t`, and `a = A/(M + 2A)`,
+    /// `b = B/(M + 2B)`, the sum is at most `t · (a + b + √((1 − 2a)(1 − 2b)))`, and a geometric
+    /// mean is no more than the arithmetic one, so that is at most `t`.
+    ///
+    /// **The slope is held to the patch's own range of colour in one device pixel.** Beside a side
+    /// collapsed to a point, and beside a fold, a colour changes without limit over no distance;
+    /// one sample stands for a whole pixel, so what a pixel's width cannot show is not an error
+    /// more triangles would mend. A choice: the clause's tolerance is of a colour, and says
+    /// nothing of where it is looked at.
+    fn colour_errors(&self, net: &[[Point; 4]; 4]) -> (f32, f32) {
+        let bend = 0.25 * self.corners.largest_cross_term();
+        let mut most = (bend, bend);
+        let ranges = self.corners.ranges();
+        if ranges.iter().all(|range| *range <= 0.0) {
+            return most;
+        }
+        #[expect(
+            clippy::cast_precision_loss,
+            reason = "cell counts no larger than MAX_PATCH_GRID_CELLS"
+        )]
+        let cells = {
+            let (across, down) = self.corners.cells();
+            (across.max(1) as f32, down.max(1) as f32)
+        };
+        for u in SLOPE_SAMPLES {
+            for v in SLOPE_SAMPLES {
+                let surface = SurfaceSlope::at(net, u, v);
+                let slopes = self.corners.cell_at(u, v).slopes();
+                for (slope, range) in slopes.into_iter().zip(ranges) {
+                    let Some(gradient) =
+                        surface.gradient(slope.along_u * cells.0, slope.along_v * cells.1)
+                    else {
+                        continue;
+                    };
+                    let steepness = gradient.x.hypot(gradient.y);
+                    let held = if steepness > range {
+                        range / steepness
+                    } else {
+                        1.0
+                    };
+                    // The colour a displacement moves, in device pixels along the gradient.
+                    let moved = |by: Point| held * (gradient.x * by.x + gradient.y * by.y).abs();
+                    let mixed = slope.cross.abs() + moved(surface.mixed) / (cells.0 * cells.1);
+                    let (twice_u, twice_v) = surface.second;
+                    most.0 = most
+                        .0
+                        .max(0.25 * (mixed + moved(twice_u) / (cells.0 * cells.0)));
+                    most.1 = most
+                        .1
+                        .max(0.25 * (mixed + moved(twice_v) / (cells.1 * cells.1)));
+                }
+            }
+        }
+        most
+    }
+
     /// Appends the triangles this patch is drawn as at `steps` divisions along each axis.
     ///
     /// # The order the triangles come out in is the clause's, not the loop's
@@ -2802,7 +3174,7 @@
     /// cell written over any point is the one with the largest `v`, and among equal `v` the
     /// largest `u`. Nesting them the other way round answers with the largest `u` instead,
     /// which is the clause's *tie-breaker* promoted over its rule (ADR 0778).
-    pub fn tessellate(&self, steps: (u32, u32), out: &mut Vec<Triangle>) {
+    pub fn tessellate(&self, steps: PatchSteps, out: &mut Vec<Triangle>) {
         match &self.corners {
             PatchCorners::Colours(corners) => self.grid(
                 steps,
@@ -2829,12 +3201,13 @@
     )]
     fn grid<T: Copy>(
         &self,
-        steps: (u32, u32),
+        steps: PatchSteps,
         out: &mut Vec<Triangle>,
         value_at: impl Fn(f32, f32) -> T,
         wrap: impl Fn([T; 3]) -> Corners,
     ) {
-        let (across, down) = (steps.0.max(1), steps.1.max(1));
+        let (across, down) = (steps.across.max(1), steps.down.max(1));
+        let ([left, right], [near, far]) = steps.sides;
         let stride = (down as usize).saturating_add(1);
         let cells = (across as usize).saturating_mul(down as usize);
         let mut points = Vec::with_capacity(stride.saturating_mul(stride));
@@ -2842,7 +3215,19 @@
         for u_step in 0..=across {
             for v_step in 0..=down {
                 let (u, v) = (u_step as f32 / across as f32, v_step as f32 / down as f32);
-                points.push(self.point_at(u, v));
+                // A point on a side stands on the side's own broken line, which the patch beside
+                // this one draws too; a corner is on two and on the curve itself.
+                points.push(if v_step == 0 {
+                    piecewise(u_step, (across, left), |t| self.point_at(t, 0.0))
+                } else if v_step == down {
+                    piecewise(u_step, (across, right), |t| self.point_at(t, 1.0))
+                } else if u_step == 0 {
+                    piecewise(v_step, (down, near), |t| self.point_at(0.0, t))
+                } else if u_step == across {
+                    piecewise(v_step, (down, far), |t| self.point_at(1.0, t))
+                } else {
+                    self.point_at(u, v)
+                });
                 values.push(value_at(u, v));
             }
         }
@@ -2879,12 +3264,52 @@
     mix(top, bottom, u)
 }
 
+/// The point `step` steps of `steps` along the broken line that takes a curve in `pieces` straight
+/// pieces, `at` giving the curve's own.
+#[expect(
+    clippy::cast_precision_loss,
+    reason = "step counts, bounded by MAX_PATCH_STEPS"
+)]
+fn piecewise(step: u32, (steps, pieces): (u32, u32), at: impl Fn(f32) -> Point) -> Point {
+    let (steps, pieces) = (steps.max(1), pieces.max(1));
+    let along = step.saturating_mul(pieces);
+    let piece = along.checked_div(steps).unwrap_or(0);
+    let within = along.checked_rem(steps).unwrap_or(0);
+    let from = at(piece as f32 / pieces as f32);
+    if within == 0 {
+        return from;
+    }
+    let to = at(piece.saturating_add(1) as f32 / pieces as f32);
+    let share = within as f32 / steps as f32;
+    Point::new(
+        (to.x - from.x).mul_add(share, from.x),
+        (to.y - from.y).mul_add(share, from.y),
+    )
+}
+
 /// The four cubic Bernstein basis values at `t`.
 fn bernstein(t: f32) -> [f32; 4] {
     let s = 1.0 - t;
     [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t]
 }
 
+/// The derivatives of the four cubic Bernstein basis values at `t`.
+fn bernstein_slope(t: f32) -> [f32; 4] {
+    let s = 1.0 - t;
+    [
+        -3.0 * s * s,
+        3.0 * s * s - 6.0 * s * t,
+        6.0 * s * t - 3.0 * t * t,
+        3.0 * t * t,
+    ]
+}
+
+/// The second derivatives of the four cubic Bernstein basis values at `t`.
+fn bernstein_bend(t: f32) -> [f32; 4] {
+    let s = 1.0 - t;
+    [6.0 * s, 6.0 * t - 12.0 * s, 6.0 * s - 12.0 * t, 6.0 * t]
+}
+
 /// Most steps along either axis a patch whose share of [`MAX_PATCH_TRIANGLES`] is `budget`
 /// triangles is drawn in.
 ///
@@ -3155,7 +3580,7 @@
 
     use super::{
         Corners, MAX_PATCH_GRID_CELLS, MAX_PATCH_STEPS, MESH_PARALLEL_FLOOR, MeshRaster,
-        PatchCorners, PatchGrid, PatchMesh, Placed, Ramp, Stop, SurfacePatch, Triangle,
+        PatchCorners, PatchGrid, PatchMesh, PatchSteps, Placed, Ramp, Stop, SurfacePatch, Triangle,
         blend_parameter, on_the_line, rasterise, simplify,
     };
     use crate::{Color, Point, Transform};
@@ -3947,9 +4372,12 @@
     #[test]
     fn a_flat_patch_of_one_colour_is_two_triangles() {
         let patch = flat_patch();
-        assert_eq!(patch.steps(Transform::IDENTITY, 1.0 / 256.0, 4096), (1, 1));
+        assert_eq!(
+            patch.steps(Transform::IDENTITY, 1.0 / 256.0, 4096),
+            PatchSteps::even(1, 1)
+        );
         let mut out = Vec::new();
-        patch.tessellate((1, 1), &mut out);
+        patch.tessellate(PatchSteps::even(1, 1), &mut out);
         assert_eq!(out.len(), 2);
     }
 
@@ -3970,7 +4398,7 @@
                     1.0 / 256.0,
                     1 << 16,
                 )
-                .0
+                .across
         };
         let (one, four) = (at(1.0), at(4.0));
         assert!(one > 1, "a curved patch needs more than one step: {one}");
@@ -3999,7 +4427,7 @@
                 Color::WHITE,
             ]),
         };
-        let at = |smoothness: f32| patch.steps(Transform::IDENTITY, smoothness, 1 << 16).0;
+        let at = |smoothness: f32| patch.steps(Transform::IDENTITY, smoothness, 1 << 16).across;
         let (coarse, fine) = (at(0.1), at(1.0 / 4096.0));
         assert!(
             fine > coarse,
@@ -4007,6 +4435,196 @@
         );
     }
 
+    /// A four-sided patch with straight sides, evenly controlled: the bilinear surface over its
+    /// corners at `(u, v)` of (0,0), (0,1), (1,1) and (1,0).
+    fn straight_patch(corners: [Point; 4], carried: PatchCorners) -> SurfacePatch {
+        let [p1, p2, p3, p4] = corners;
+        let mix = |a: Point, b: Point, t: f32| {
+            Point::new((b.x - a.x).mul_add(t, a.x), (b.y - a.y).mul_add(t, a.y))
+        };
+        let third = [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0];
+        SurfacePatch {
+            net: third.map(|u| third.map(|v| mix(mix(p1, p2, v), mix(p4, p3, v), u))),
+            corners: carried,
+        }
+    }
+
+    /// The red the last of `triangles` to hold `at` shows there, which is what every rasteriser
+    /// here paints.
+    fn red_at(triangles: &[Triangle], at: Point) -> Option<f32> {
+        triangles.iter().rev().find_map(|triangle| {
+            let [p1, p2, p3] = triangle.points;
+            let Corners::Colours([c1, c2, c3]) = triangle.corners else {
+                return None;
+            };
+            let side =
+                |a: Point, b: Point| (a.x - at.x) * (b.y - at.y) - (b.x - at.x) * (a.y - at.y);
+            let (w1, w2, w3) = (side(p2, p3), side(p3, p1), side(p1, p2));
+            let area = w1 + w2 + w3;
+            let share = [w1, w2, w3].map(|weight| weight / area);
+            (area != 0.0 && share.iter().all(|weight| *weight >= -1e-5))
+                .then(|| share[0] * c1.r + share[1] * c2.r + share[2] * c3.r)
+        })
+    }
+
+    /// A tapered patch's colour is the clause's across it, to §10.7.3's tolerance.
+    ///
+    /// ISO 32000-2 §8.7.4.5.7 maps the unit square on to the patch and colours it by bilinear
+    /// interpolation in `(u, v)`. This trapezoid's sides are straight and evenly controlled, so
+    /// a point at height `60v` lies on a row running from `40v` to `100 - 40v`; the colour is
+    /// `u`, so at `(70, 30)`, where `v` is a half and the row runs from 20 to 80, it is
+    /// 50/60 = 0.8333. Two triangles split along the diagonal give 0.5 there.
+    #[test]
+    fn a_tapered_patchs_colour_is_the_clauses_across_it() {
+        let taper = straight_patch(
+            [
+                Point::new(0.0, 0.0),
+                Point::new(40.0, 60.0),
+                Point::new(60.0, 60.0),
+                Point::new(100.0, 0.0),
+            ],
+            PatchCorners::Colours([Color::BLACK, Color::BLACK, Color::WHITE, Color::WHITE]),
+        );
+        let tolerance = 1.0 / 256.0;
+        for scale in [1.0_f32, 0.1, 5.0] {
+            let to_device = Transform::scale(scale, scale);
+            let mut triangles = Vec::new();
+            taper.tessellate(taper.steps(to_device, tolerance, 1 << 16), &mut triangles);
+            for (u, v) in [
+                (5.0 / 6.0, 0.5),
+                (0.5, 0.5),
+                (0.3, 0.9),
+                (0.52, 0.97),
+                (0.9, 0.1),
+                (0.03, 0.35),
+            ] {
+                let at = taper.point_at(u, v);
+                let red = red_at(&triangles, at).expect("a point of the patch is covered");
+                assert!(
+                    (red - u).abs() <= tolerance,
+                    "at {scale}x, (u, v) = ({u}, {v}) is at {at:?} and shows {red}"
+                );
+            }
+        }
+    }
+
+    /// A patch is given no triangle its surface and its colours do not need.
+    ///
+    /// A parallelogram evenly controlled is an affine image of the unit square, so a colour with
+    /// no cross term is affine on it and two triangles draw it exactly. So is the trapezoid
+    /// coloured along its height: the taper moves a point along the row, and the colour is the
+    /// same all along the row.
+    #[test]
+    fn an_affine_colour_takes_two_triangles() {
+        let along_u =
+            || PatchCorners::Colours([Color::BLACK, Color::BLACK, Color::WHITE, Color::WHITE]);
+        let along_v =
+            || PatchCorners::Colours([Color::BLACK, Color::WHITE, Color::WHITE, Color::BLACK]);
+        let leaning = [
+            Point::new(0.0, 0.0),
+            Point::new(20.0, 60.0),
+            Point::new(120.0, 60.0),
+            Point::new(100.0, 0.0),
+        ];
+        let taper = [
+            Point::new(0.0, 0.0),
+            Point::new(40.0, 60.0),
+            Point::new(60.0, 60.0),
+            Point::new(100.0, 0.0),
+        ];
+        for (corners, carried) in [
+            (leaning, along_u()),
+            (leaning, along_v()),
+            (taper, along_v()),
+        ] {
+            let patch = straight_patch(corners, carried);
+            assert_eq!(
+                patch.steps(Transform::IDENTITY, 1.0 / 256.0, 1 << 16),
+                PatchSteps::even(1, 1),
+                "{patch:?}"
+            );
+        }
+    }
+
+    /// Unevenly spaced control points move the colour along a straight side too, and however
+    /// small the patch is drawn: at a tenth of the scale the silhouette is within its half pixel
+    /// in fewer steps and the colour, a fraction of its range, is not.
+    #[test]
+    fn a_patchs_uneven_controls_are_counted_in_colour_at_every_size() {
+        let mut patch = straight_patch(
+            [
+                Point::new(0.0, 0.0),
+                Point::new(0.0, 60.0),
+                Point::new(100.0, 60.0),
+                Point::new(100.0, 0.0),
+            ],
+            PatchCorners::Colours([Color::BLACK, Color::BLACK, Color::WHITE, Color::WHITE]),
+        );
+        for (row, x) in patch.net.iter_mut().zip([0.0, 10.0, 20.0, 100.0]) {
+            for point in row {
+                point.x = x;
+            }
+        }
+        let tolerance = 1.0 / 256.0;
+        let to_device = Transform::scale(0.1, 0.1);
+        let steps = patch.steps(to_device, tolerance, 1 << 16);
+        assert_eq!(steps.down, 1, "nothing bends along v");
+        let mut triangles = Vec::new();
+        patch.tessellate(steps, &mut triangles);
+        for u in [0.13_f32, 0.37, 0.5, 0.71, 0.96] {
+            let red = red_at(&triangles, patch.point_at(u, 0.4)).expect("covered");
+            assert!((red - u).abs() <= tolerance, "u = {u} shows {red}");
+        }
+    }
+
+    /// Two patches that share a side leave no hole along it, however different the finenesses
+    /// their insides ask for.
+    ///
+    /// Both hold ISO 32000-2 §8.7.4.5.7's one Bézier curve as a side, so between them every point
+    /// about it is covered. The first is coloured from the side to a corner far off, and the second
+    /// is one colour; the pixels are points a twentieth apart, across the band the two broken
+    /// lines a patch might draw the side as can lie in.
+    #[test]
+    fn two_patches_that_share_a_side_leave_no_hole_along_it() {
+        let side = [(50.0, 0.0), (43.0, 20.0), (43.0, 40.0), (50.0, 60.0)];
+        let net = |outer: f32| {
+            [0.0_f32, 1.0, 2.0, 3.0].map(|row| {
+                side.map(|(x, y): (f32, f32)| {
+                    let share = row / 3.0;
+                    Point::new((outer - x).mul_add(share, x), y)
+                })
+            })
+        };
+        let left = SurfacePatch {
+            net: net(0.0),
+            corners: PatchCorners::Colours([
+                Color::BLACK,
+                Color::WHITE,
+                Color::BLACK,
+                Color::WHITE,
+            ]),
+        };
+        let right = SurfacePatch {
+            net: net(100.0),
+            corners: PatchCorners::Colours([Color::BLACK; 4]),
+        };
+        let fineness =
+            |patch: &SurfacePatch| patch.steps(Transform::IDENTITY, 1.0 / 256.0, 1 << 16);
+        assert_ne!(fineness(&left).down, fineness(&right).down, "the case");
+        let mut triangles = Vec::new();
+        left.tessellate(fineness(&left), &mut triangles);
+        right.tessellate(fineness(&right), &mut triangles);
+        for row in 1..1200_u16 {
+            for column in 0..160_u16 {
+                let at = Point::new(
+                    f32::from(column).mul_add(0.05, 43.013),
+                    f32::from(row).mul_add(0.05, 0.007),
+                );
+                assert!(red_at(&triangles, at).is_some(), "a hole at {at:?}");
+            }
+        }
+    }
+
     /// A budget of two triangles leaves one cell, whatever either derivation asked for.
     ///
     /// §10.7.3 permits it — "[e]ach output device may have internal limits on the maximum and
@@ -4015,7 +4633,10 @@
     #[test]
     fn a_patch_out_of_budget_is_still_drawn() {
         let patch = curved_patch();
-        assert_eq!(patch.steps(Transform::IDENTITY, 1.0 / 4096.0, 2), (1, 1));
+        assert_eq!(
+            patch.steps(Transform::IDENTITY, 1.0 / 4096.0, 2),
+            PatchSteps::even(1, 1)
+        );
     }
 
     /// A lattice whose counts and colours disagree, or whose counts pass the bound, is not one:
@@ -4074,7 +4695,7 @@
             corners: PatchCorners::Grid(lattice),
         };
         let mut out = Vec::new();
-        patch.tessellate((2, 1), &mut out);
+        patch.tessellate(PatchSteps::even(2, 1), &mut out);
         let white = out
             .iter()
             .filter(|triangle| match triangle.corners {
@@ -4093,9 +4714,13 @@
         let lattice = PatchGrid::new((4, 2), Arc::from(vec![Color::BLACK; 15]))
             .expect("five by three points");
         let mut patch = curved_patch();
-        let corners = patch.steps(Transform::scale(4.0, 4.0), 1.0 / 256.0, 1 << 16);
+        let steps = |patch: &SurfacePatch| {
+            let steps = patch.steps(Transform::scale(4.0, 4.0), 1.0 / 256.0, 1 << 16);
+            (steps.across, steps.down)
+        };
+        let corners = steps(&patch);
         patch.corners = PatchCorners::Grid(lattice);
-        let (across, down) = patch.steps(Transform::scale(4.0, 4.0), 1.0 / 256.0, 1 << 16);
+        let (across, down) = steps(&patch);
         assert_eq!(across % 4, 0, "{across} steps along u over four cells");
         assert_eq!(down % 2, 0, "{down} steps along v over two cells");
         assert!(
@@ -4130,13 +4755,17 @@
             net: flat_patch().net,
             corners: PatchCorners::Grid(lattice),
         };
+        let steps = |budget: usize| {
+            let steps = patch.steps(Transform::IDENTITY, 1.0 / 256.0, budget);
+            (steps.across, steps.down)
+        };
         assert_eq!(
-            patch.steps(Transform::IDENTITY, 1.0 / 256.0, 1 << 16),
+            steps(1 << 16),
             (MAX_PATCH_STEPS, MAX_PATCH_STEPS),
             "the checkerboard asks for the device's most"
         );
         assert_eq!(
-            patch.steps(Transform::IDENTITY, 1.0 / 256.0, 3_200),
+            steps(3_200),
             (cells, cells),
             "a cap of 40 steps is drawn at the 32 the lattice divides"
         );
@@ -4169,7 +4798,7 @@
     fn a_patchs_cells_are_emitted_in_v_then_u_order() {
         let patch = flat_patch();
         let mut out = Vec::new();
-        patch.tessellate((2, 2), &mut out);
+        patch.tessellate(PatchSteps::even(2, 2), &mut out);
         assert_eq!(out.len(), 8, "two by two cells, two triangles each");
         // The first corner of each cell's first triangle is its (u, v) grid point. The net's
         // control points are evenly spaced from 0 to 90 along both axes, so the surface is the
diff --git a/doc/adr/1217-a-patchs-fineness-is-a-question-in-device-pixels-so-the-patch-travels.md b/doc/adr/1217-a-patchs-fineness-is-a-question-in-device-pixels-so-the-patch-travels.md
index 6f8abb894..ba46fb4b6 100644
--- a/doc/adr/1217-a-patchs-fineness-is-a-question-in-device-pixels-so-the-patch-travels.md
+++ b/doc/adr/1217-a-patchs-fineness-is-a-question-in-device-pixels-so-the-patch-travels.md
@@ -2,6 +2,8 @@
 
 ## Status
 
+> **Superseded in part by ADR 9685**: decision 2's two answers are three, the third being the colour the surface's own bend moves.
+
 Accepted. Supersedes the residue ADR 0919 recorded for §8.7.4.5.7 and §8.7.4.5.8 — "a
 tessellation derived from §10.7.3" — and amends ADR 1058, whose colour half stands unchanged.
 
diff --git a/doc/conformance/ledger.toml b/doc/conformance/ledger.toml
--- a/doc/conformance/ledger.toml
+++ b/doc/conformance/ledger.toml
@@ -1879,2 +1879,2 @@
-test = ["crates/pdf-model/tests/shadings.rs::a_folded_patchs_overlap_is_resolved_by_the_larger_parameter_v", "crates/pdf-model/tests/shadings.rs::a_mesh_the_patch_bound_cuts_short_is_reported", "crates/pdf-model/tests/shadings.rs::a_coons_patch_reaches_the_display_list_as_a_patch", "crates/pdf-model/tests/shadings.rs::a_patch_whose_conversion_bends_travels_with_a_lattice", "crates/pdf-model/tests/shadings.rs::a_lattice_patchs_silhouette_follows_the_device", "crates/pdf-model/tests/shadings.rs::a_mesh_whose_lattices_cannot_converge_is_bounded_and_reported", "crates/pdf-render/src/shading.rs::a_lattice_patch_takes_each_cells_own_corners", "crates/pdf-render/src/shading.rs::a_lattice_patch_is_drawn_a_whole_number_of_steps_per_cell", "crates/pdf-render/src/shading.rs::a_patch_drawn_larger_is_subdivided_finer", "crates/pdf-render/src/shading.rs::a_tighter_smoothness_subdivides_a_patchs_colour_further", "crates/pdf-render/src/shading.rs::a_patchs_cells_are_emitted_in_v_then_u_order", "crates/render-gpu/tests/headless_gpu.rs::cpu_and_gpu_agree_on_a_patch_mesh", "crates/render-raster/tests/headless_quorra.rs::cpu_and_quorra_agree_on_a_patch_mesh", "crates/pdf-model/tests/mesh_stream_faults.rs::a_patch_mesh_ending_inside_a_patch_draws_its_whole_patches_and_says_so", "crates/pdf-model/tests/mesh_stream_faults.rs::a_patch_continuation_with_no_previous_patch_draws_nothing_and_says_so"]
-note = "**Every patch's fineness is derived in the backend** (ADRs 1217, 2546). A patch whose colours §8.7.4.4 requires be interpolated in a space no backend holds, and whose conversion is not linear across it to §10.7.3's tolerance, is converted in `pdf-colour` at a lattice of its unit square — refined by doubling along each axis that still bends until every cell's four edge midpoints and centre are within the tolerance of the conversion of the interpolated components, under `pdf_render::MAX_PATCH_GRID_CELLS` and `mesh::LATTICE_CONVERSIONS`, charged before the work, a mesh either bound stops reported as `max_mesh_refinement` — and travels as `pdf_render::PatchCorners::Grid`, so the device derives its silhouette as it derives every other patch's and colours each of its cells from the lattice cell that holds it. ADR 1058's nine-point question is the lattice's first level, so a patch whose conversion is linear across it travels as four colours. `examples/mesh_triangle_census` counts the pages that take the lattice branch, and ADR 2546 has what it found and what the branch costs. The fixtures in `crates/pdf-model/tests/shadings.rs` take the branch, and `test_scenes::patch_mesh` carries one to every backend. Table 83's twelve control points and four corner colours per patch, with the four edge flags that let a patch share an edge and two colours with its predecessor. The surface is evaluated and triangulated by `pdf_render::SurfacePatch::tessellate`, and a patch's interior carries whichever quantity its corners do — components, or §8.7.4.5.5's parametric value, which ADR 0292 made the thing that is interpolated. **The clause states two overlap rules**: \"[i]f more than one point ( u, v ) in parameter space is mapped to the same point in device space, the point selected shall be the one with the largest value of v . If multiple points have the same v , the one with the largest value of u shall be selected\", and \"[i]f one patch overlaps another, the patch that appears later in the data stream shall paint over the earlier one\". Every rasteriser here paints a mesh's triangles in the order `SurfacePatch::tessellate` returns them, each overwriting what is under it, so the emission order *is* the precedence: it nests `v` outside `u`, so the largest `v` wins and `u` breaks its ties. The fold that tells the two nestings apart is a patch whose control points satisfy `p(i,j) = p(j,i)`, so `S(u,v) = S(v,u)` and every point off the diagonal is covered by `(u,v)` and `(v,u)` at once. ADR 0778. **One reading in this clause is a *choice***: a patch's data is not padded to a byte boundary here, because §8.7.4.5.5's \"[e]ach set of vertex data shall occupy a whole number of bytes\" is about a vertex and this clause states that a patch is laid out differently for that very reason — \"[a]ll of a patch's control points shall be given first, followed by the colour values for its corners. This differs from a triangle mesh (shading types 4 and 5), in which the coordinates and colour of each vertex are given together\" — so the sentence the cross-reference reaches has no referent in a patch, and the clause says nothing else about alignment. Under `/BitsPerFlag 8` over whole-byte coordinate and component widths every patch is a whole number of bytes under either reading, so the two readings part only below that. A file with `/BitsPerFlag 2` is the witness that would decide it. **How the fineness is derived** (ADR 1217): the clause defines the patch's interior by a bilinear surface between its Bézier boundaries, and a triangulation approximates it with two errors. The first is the silhouette: a patch is painted as a polygon rather than as the four cubic Béziers this clause defines, which is curve flattening, and §10.7.2 states the tolerance for it — \"the maximum permitted distance in device pixels between the mathematically correct path and an approximation constructed from straight line segments\", Table 52's initial value 1.0. That permission to ignore \"any flatness tolerance specified within a PDF file\" is the file's override and not the standard's own default, and `render_cpu::area`'s `FLATNESS` flattens a fill's curves at a 256th of a device pixel, a folding stroke's pieces taking chords at a twentieth (`FOLD_FLATNESS`, ADR 2252) — both finer than Table 52's 1.0, and neither reaching a patch. The second is a colour error, and §10.7.3's tolerance measures it — \"the allowable colour error between a shading approximated by piecewise linear interpolation and the true value of a (possibly nonlinear) shading function\"; every cell of a patch's grid is measured against it and refined where it fails (ADR 1058). The silhouette's tolerance is stated in device pixels and the side that reads the shading has none — `pdf_colour::shading::Cache::build` is handed the transform into the *display list's* space and the raster's scale is chosen afterwards by `TargetSpec::for_page` — which is ADR 1217's reason the derivation lives in the backend. A patch's control net, its four corner values and §10.7.3's tolerance travel to the backend as `pdf_render::SurfacePatch`, and `MeshRaster::build` derives the fineness where the device transform is known: the silhouette from the largest second difference of the net's rows and columns against half a device pixel — §10.7.2's own unit — and the colour from the bilinear cross term of the four corners against §10.7.3's tolerance. §10.7.3's NOTE 2 is the clause that tells the two apart: \"that flatness is measured in device-dependent units of pixel width, whereas smoothness is measured as a fraction of colour component range\". `coons-allflags-withfunction.pdf` and `personwithdog.pdf` are corpus witnesses. **The patch budget is a number of its own**: `mesh::MAX_PATCHES`, and a mesh it stops is reported as `max_mesh_patches`. **Table 52's flatness is met for every patch** — the `shall` ADR 2170 reads, \"[t]he precision with which curves shall be rendered on the output device\": no patch is drawn at a fixed fineness, the silhouette of each derived against half a device pixel under the device transform, which is the lifting ADR 2331 named, a colour grid carried beside the control net through `pdf_render::SurfacePatch` to every backend (ADR 2546). What remains are §10.7.3's own \"internal limits on the maximum and minimum tolerances attainable\": the device budget `MAX_PATCH_TRIANGLES`, shared equally between a mesh's patches, and the lattice's two bounds. **A stream that is not whole patches is said out loud**: a continuation flag with no previous patch, or data that stops before the values Table 84 names for its flag, ends the reading with every whole patch before it drawn and `MeshFault` reported, as §8.7.4.5.5's row states for triangles; fewer than eight bits left at a patch's start are the last byte's padding, since a patch is not padded to a byte."
+test = ["crates/pdf-render/src/shading.rs::a_tapered_patchs_colour_is_the_clauses_across_it", "crates/pdf-render/src/shading.rs::two_patches_that_share_a_side_leave_no_hole_along_it", "crates/pdf-render/src/shading.rs::an_affine_colour_takes_two_triangles", "crates/pdf-render/src/shading.rs::a_patchs_uneven_controls_are_counted_in_colour_at_every_size", "crates/pdf-model/tests/shadings.rs::a_folded_patchs_overlap_is_resolved_by_the_larger_parameter_v", "crates/pdf-model/tests/shadings.rs::a_mesh_the_patch_bound_cuts_short_is_reported", "crates/pdf-model/tests/shadings.rs::a_coons_patch_reaches_the_display_list_as_a_patch", "crates/pdf-model/tests/shadings.rs::a_patch_whose_conversion_bends_travels_with_a_lattice", "crates/pdf-model/tests/shadings.rs::a_lattice_patchs_silhouette_follows_the_device", "crates/pdf-model/tests/shadings.rs::a_mesh_whose_lattices_cannot_converge_is_bounded_and_reported", "crates/pdf-render/src/shading.rs::a_lattice_patch_takes_each_cells_own_corners", "crates/pdf-render/src/shading.rs::a_lattice_patch_is_drawn_a_whole_number_of_steps_per_cell", "crates/pdf-render/src/shading.rs::a_patch_drawn_larger_is_subdivided_finer", "crates/pdf-render/src/shading.rs::a_tighter_smoothness_subdivides_a_patchs_colour_further", "crates/pdf-render/src/shading.rs::a_patchs_cells_are_emitted_in_v_then_u_order", "crates/render-gpu/tests/headless_gpu.rs::cpu_and_gpu_agree_on_a_patch_mesh", "crates/render-raster/tests/headless_quorra.rs::cpu_and_quorra_agree_on_a_patch_mesh", "crates/pdf-model/tests/mesh_stream_faults.rs::a_patch_mesh_ending_inside_a_patch_draws_its_whole_patches_and_says_so", "crates/pdf-model/tests/mesh_stream_faults.rs::a_patch_continuation_with_no_previous_patch_draws_nothing_and_says_so"]
+note = "**Every patch's fineness is derived in the backend** (ADRs 1217, 2546). A patch whose colours §8.7.4.4 requires be interpolated in a space no backend holds, and whose conversion is not linear across it to §10.7.3's tolerance, is converted in `pdf-colour` at a lattice of its unit square — refined by doubling along each axis that still bends until every cell's four edge midpoints and centre are within the tolerance of the conversion of the interpolated components, under `pdf_render::MAX_PATCH_GRID_CELLS` and `mesh::LATTICE_CONVERSIONS`, charged before the work, a mesh either bound stops reported as `max_mesh_refinement` — and travels as `pdf_render::PatchCorners::Grid`, so the device derives its silhouette as it derives every other patch's and colours each of its cells from the lattice cell that holds it. ADR 1058's nine-point question is the lattice's first level, so a patch whose conversion is linear across it travels as four colours. `examples/mesh_triangle_census` counts the pages that take the lattice branch, and ADR 2546 has what it found and what the branch costs. The fixtures in `crates/pdf-model/tests/shadings.rs` take the branch, and `test_scenes::patch_mesh` carries one to every backend. Table 83's twelve control points and four corner colours per patch, with the four edge flags that let a patch share an edge and two colours with its predecessor. The surface is evaluated and triangulated by `pdf_render::SurfacePatch::tessellate`, and a patch's interior carries whichever quantity its corners do — components, or §8.7.4.5.5's parametric value, which ADR 0292 made the thing that is interpolated. **The clause states two overlap rules**: \"[i]f more than one point ( u, v ) in parameter space is mapped to the same point in device space, the point selected shall be the one with the largest value of v . If multiple points have the same v , the one with the largest value of u shall be selected\", and \"[i]f one patch overlaps another, the patch that appears later in the data stream shall paint over the earlier one\". Every rasteriser here paints a mesh's triangles in the order `SurfacePatch::tessellate` returns them, each overwriting what is under it, so the emission order *is* the precedence: it nests `v` outside `u`, so the largest `v` wins and `u` breaks its ties. The fold that tells the two nestings apart is a patch whose control points satisfy `p(i,j) = p(j,i)`, so `S(u,v) = S(v,u)` and every point off the diagonal is covered by `(u,v)` and `(v,u)` at once. ADR 0778. **One reading in this clause is a *choice***: a patch's data is not padded to a byte boundary here, because §8.7.4.5.5's \"[e]ach set of vertex data shall occupy a whole number of bytes\" is about a vertex and this clause states that a patch is laid out differently for that very reason — \"[a]ll of a patch's control points shall be given first, followed by the colour values for its corners. This differs from a triangle mesh (shading types 4 and 5), in which the coordinates and colour of each vertex are given together\" — so the sentence the cross-reference reaches has no referent in a patch, and the clause says nothing else about alignment. Under `/BitsPerFlag 8` over whole-byte coordinate and component widths every patch is a whole number of bytes under either reading, so the two readings part only below that. A file with `/BitsPerFlag 2` is the witness that would decide it. **How the fineness is derived** (ADRs 1217, 9685): the clause defines the patch's interior by a bilinear surface between its Bézier boundaries, and a triangulation approximates it with two kinds of error. The first is the silhouette: a patch is painted as a polygon rather than as the four cubic Béziers this clause defines, which is curve flattening, and §10.7.2 states the tolerance for it — \"the maximum permitted distance in device pixels between the mathematically correct path and an approximation constructed from straight line segments\", Table 52's initial value 1.0. That permission to ignore \"any flatness tolerance specified within a PDF file\" is the file's override and not the standard's own default, and `render_cpu::area`'s `FLATNESS` flattens a fill's curves at a 256th of a device pixel, a folding stroke's pieces taking chords at a twentieth (`FOLD_FLATNESS`, ADR 2252) — both finer than Table 52's 1.0, and neither reaching a patch. The second is a colour error, and §10.7.3's tolerance measures it — \"the allowable colour error between a shading approximated by piecewise linear interpolation and the true value of a (possibly nonlinear) shading function\"; every cell of a patch's grid is measured against it and refined where it fails (ADR 1058). The silhouette's tolerance is stated in device pixels and the side that reads the shading has none — `pdf_colour::shading::Cache::build` is handed the transform into the *display list's* space and the raster's scale is chosen afterwards by `TargetSpec::for_page` — which is ADR 1217's reason the derivation lives in the backend. A patch's control net, its four corner values and §10.7.3's tolerance travel to the backend as `pdf_render::SurfacePatch`, and `MeshRaster::build` derives the fineness where the device transform is known: the silhouette from the largest second difference of the net's rows and columns against half a device pixel — §10.7.2's own unit — and the colour from the bilinear cross term of the four corners against §10.7.3's tolerance together with the colour the surface's own second derivatives move, their distance from the triangles times the colour's slope across the device (ADR 9685): a trapezoid evenly controlled has only the mixed one, and a parallelogram none. §10.7.3's NOTE 2 is the clause that tells the two apart: \"that flatness is measured in device-dependent units of pixel width, whereas smoothness is measured as a fraction of colour component range\". `coons-allflags-withfunction.pdf` and `personwithdog.pdf` are corpus witnesses. **The patch budget is a number of its own**: `mesh::MAX_PATCHES`, and a mesh it stops is reported as `max_mesh_patches`. **Table 52's flatness is met for every patch** — the `shall` ADR 2170 reads, \"[t]he precision with which curves shall be rendered on the output device\": no patch is drawn at a fixed fineness, the silhouette of each derived against half a device pixel under the device transform, which is the lifting ADR 2331 named, a colour grid carried beside the control net through `pdf_render::SurfacePatch` to every backend (ADR 2546). What remains are §10.7.3's own \"internal limits on the maximum and minimum tolerances attainable\": the device budget `MAX_PATCH_TRIANGLES`, shared equally between a mesh's patches, and the lattice's two bounds. **A stream that is not whole patches is said out loud**: a continuation flag with no previous patch, or data that stops before the values Table 84 names for its flag, ends the reading with every whole patch before it drawn and `MeshFault` reported, as §8.7.4.5.5's row states for triangles; fewer than eight bits left at a patch's start are the last byte's padding, since a patch is not padded to a byte."
diff --git a/doc/state-of-play.md b/doc/state-of-play.md
--- a/doc/state-of-play.md
+++ b/doc/state-of-play.md
@@ -796,7 +796,7 @@
 fineness a patch needs is a number of device pixels and `pdf-model` has no device: `pdf_render::
 SurfacePatch` carries §8.7.4.5's control net, its corner values and a tolerance, and the backend
 derives the subdivision from the net's second differences against half a device pixel and
-§10.7.3's colour tolerance (ADR 1217). **And a stencil keeps its shape apart from its mask's opacity**: an image that is
+§10.7.3's colour tolerance, the colour the surface's own bend moves included (ADRs 1217, 9685). **And a stencil keeps its shape apart from its mask's opacity**: an image that is
 §8.9.6.2's stencil *and* carries §11.6.5.2's soft mask reaches the display list as a `Command::Shaped`, never as one raster holding their
 product, whose two halves are §11.6.4.2's
 shape and §11.6.4.3's opacity (ADR 1218) — including where the mask is behind an image codec,
```

## Patch 2 (against round 3207's tree)

```diff
diff --git a/crates/pdf-render/src/outline.rs b/crates/pdf-render/src/outline.rs
--- a/crates/pdf-render/src/outline.rs
+++ b/crates/pdf-render/src/outline.rs
@@ -294,19 +294,22 @@
             PathCommand::Close => {
                 if let (Some(from), Some(to)) = (cursor, start) {
                     add(segment(from, to, half), &mut hull);
+                    // Where the path is back at its start already the closing segment has no
+                    // length and no direction, so the ends meet in one join, between the last
+                    // segment that has a direction and the first, as `crate::mitre` draws it
+                    // (ADR 9691).
+                    let incoming = if from == to { joins_from } else { Some(from) };
                     // Closing makes both ends joins rather than caps. The join *at* the start
                     // point has the closing segment coming in and the subpath's first segment
                     // going out, which is what `leaves_start` was kept for.
-                    add(join_box(Some(from), to, leaves_start), &mut hull);
-                    if let Some(vertex) = joins_at {
+                    add(join_box(incoming, to, leaves_start), &mut hull);
+                    if let Some(vertex) = joins_at.filter(|_| from != to) {
                         add(join_box(joins_from, vertex, Some(to)), &mut hull);
                     }
                     cursor = Some(to);
                 }
-                joins_at = None;
-                joins_from = None;
-                leaves_start = None;
-                start = None;
+                (joins_at, joins_from) = (None, None);
+                (leaves_start, start) = (None, None);
             }
         }
     }
@@ -377,6 +380,34 @@
         assert_eq!(bounds.max, Point::new(90.0, 52.0));
     }
 
+    /// ISO 32000-2 §8.5.2.1 has `h` "[c]lose the current subpath by appending a straight line
+    /// segment from the current point to the starting point": where the path has returned there
+    /// already that segment has no length, so the corner is the join of the two sides that meet in
+    /// it, half a width out along each axis, whether or not the last side was stated.
+    #[test]
+    fn a_rectangle_that_returns_to_its_start_before_closing_is_no_larger() {
+        let corners = [(0.0, 0.0), (100.0, 0.0), (100.0, 50.0), (0.0, 50.0)];
+        let mut commands: Vec<PathCommand> = corners
+            .iter()
+            .map(|&(x, y)| PathCommand::LineTo(Point::new(x, y)))
+            .collect();
+        commands[0] = PathCommand::MoveTo(Point::new(0.0, 0.0));
+        let mut returned = commands.clone();
+        returned.push(PathCommand::LineTo(Point::new(0.0, 0.0)));
+        let stroke = Stroke {
+            width: 2.0,
+            miter_limit: 10.0,
+            ..Stroke::default()
+        };
+        for mut stated in [commands, returned] {
+            stated.push(PathCommand::Close);
+            let bounds =
+                stroked_bounds(&path(&stated), &stroke, Transform::IDENTITY).expect("bounded");
+            assert_eq!(bounds.min, Point::new(-1.0, -1.0), "{stated:?}");
+            assert_eq!(bounds.max, Point::new(101.0, 51.0), "{stated:?}");
+        }
+    }
+
     /// A projecting square cap reaches `√2` half-widths, because its far corners do when the
     /// segment runs diagonally — and this bound is stated once for every direction.
     #[test]
diff --git a/doc/conformance/ledger.toml b/doc/conformance/ledger.toml
--- a/doc/conformance/ledger.toml
+++ b/doc/conformance/ledger.toml
@@ -1367 +1367 @@
-test = ["crates/pdf-model/tests/line_parameters.rs::a_miter_limit_below_one_is_clipped_into_range", "crates/pdf-render/src/mitre.rs::the_tip_sits_where_the_ratio_puts_it", "crates/pdf-render/src/mitre.rs::a_ratio_over_the_limit_is_left_to_the_bevel", "crates/render-raster/tests/mitre_limit.rs::every_backend_draws_the_mitre_the_limit_admits", "crates/render-raster/tests/mitre_limit.rs::every_backend_bevels_a_ratio_over_the_limit", "crates/render-raster/tests/mitre_limit.rs::every_backend_draws_the_mitre_inside_a_dash", "crates/render-raster/tests/mitre_limit.rs::no_backend_draws_a_mitre_where_a_gap_removes_the_join", "crates/print-job/tests/stated_constructions.rs::a_kept_mitre_inside_a_dash_is_drawn_past_the_stroker_s_own_ratio", "crates/render-cpu/tests/all/stroke_parameters_spec_audit.rs::a_zero_width_line_has_no_mitre_spec_audit", "crates/render-raster/tests/thinnest_line_on_every_backend.rs::a_zero_width_line_has_no_mitre", "crates/pdf-render/src/paint.rs::the_thinnest_line_has_no_mitre", "crates/render-raster/tests/mitre_limit.rs::every_backend_draws_the_mitre_of_a_stroke_under_one_device_pixel"]
+test = ["crates/pdf-model/tests/line_parameters.rs::a_miter_limit_below_one_is_clipped_into_range", "crates/pdf-render/src/mitre.rs::the_tip_sits_where_the_ratio_puts_it", "crates/pdf-render/src/mitre.rs::a_ratio_over_the_limit_is_left_to_the_bevel", "crates/render-raster/tests/mitre_limit.rs::every_backend_draws_the_mitre_the_limit_admits", "crates/render-raster/tests/mitre_limit.rs::every_backend_bevels_a_ratio_over_the_limit", "crates/render-raster/tests/mitre_limit.rs::every_backend_draws_the_mitre_inside_a_dash", "crates/render-raster/tests/mitre_limit.rs::no_backend_draws_a_mitre_where_a_gap_removes_the_join", "crates/print-job/tests/stated_constructions.rs::a_kept_mitre_inside_a_dash_is_drawn_past_the_stroker_s_own_ratio", "crates/render-cpu/tests/all/stroke_parameters_spec_audit.rs::a_zero_width_line_has_no_mitre_spec_audit", "crates/render-raster/tests/thinnest_line_on_every_backend.rs::a_zero_width_line_has_no_mitre", "crates/pdf-render/src/paint.rs::the_thinnest_line_has_no_mitre", "crates/render-raster/tests/mitre_limit.rs::every_backend_draws_the_mitre_of_a_stroke_under_one_device_pixel", "crates/pdf-render/src/outline.rs::a_rectangle_that_returns_to_its_start_before_closing_is_no_larger"]
```
