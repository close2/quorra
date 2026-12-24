# Q2757 — May 67 `raster_golden` lines take `re`'s far corner from the file's own numbers?

Source: round 3256, building round 3249; finding 3198-R13; ADR 9877.
Status: **open** — answered when a file `A2757-…` exists beside this one.

## What is wrong today

ISO 32000-2 Table 58 draws `x y width height re` as a rectangle whose far corner is `(x + width)`, `(y + height)`, sums
of numbers the file states. This program narrows the four operands to `f32` first and adds them after. For about one
corner in six the result is the `f32` beside the right one, so a rectangle's edge is not the number its neighbour gets
where it writes the same edge as its own `x`: `22.3 0.1 4.4 0.2 re` ends at another corner than
`22.3 0.1 m 26.7 0.1 l 26.7 0.3 l 22.3 0.3 l h`.

## What the patch does, and why it is held out

It adds the file's numbers and narrows once. No page looks different, but `raster_golden` hashes the display list, and
67 of its lines move. With the patch out of the tree, and everything else of rounds 3249 and 3250 in it, none moves.

- 62 lines: the list only, no pixel.
- 5 lines: pixels too, each by **one level in 255**, at 72 dpi:

| first page of | pixels that move |
|---|---|
| `160F-2019` | 378 |
| `bug1019475_1` | 78 |
| `issue840` | 34 |
| `issue12810` | 7 |
| `standard_fonts` | 1 |

The pictures are in `~/scratch/agent/r3256/q2757/`, one a page: today, with the patch, and at the right the pixels that
move, in black. The first two panels cannot be told apart by eye.

## The ask

May the patch land and the 67 lines be regenerated with it? **Recommended: yes.** The number is the clause's, the
visible cost is nil, and two shapes that share an edge then share it exactly. The cost is one regeneration of 67
hashes, and it hides nothing else, since the same run without the patch is green.

## The patch

```diff
diff --git a/crates/pdf-model/src/content/run/graphics.rs b/crates/pdf-model/src/content/run/graphics.rs
index 9e20aa8fd..08d86db49 100644
--- a/crates/pdf-model/src/content/run/graphics.rs
+++ b/crates/pdf-model/src/content/run/graphics.rs
@@ -1,7 +1,9 @@
 //! Table 50's graphics-state, path-construction, path-painting and colour operators.
 
 use super::machine::{Machine, Saved};
-use super::operands::{integer_at, matrix_from, name_at, number_at, numbers_from, points_from};
+use super::operands::{
+    corners_from, integer_at, matrix_from, name_at, number_at, numbers_from, points_from,
+};
 
 use pdf_render::{FillRule, PathCommand, Point};
 use pdf_syntax::{Dictionary, Object};
@@ -222,23 +224,17 @@ impl Interpreter<'_> {
                 *current = *start;
             }
             Operator::Rectangle => {
-                if let Some(values) = numbers_from::<4>(operands) {
-                    let (x, y, w, h) = (values[0], values[1], values[2], values[3]);
-                    // Two numbers an `f32` holds may add to one it does not, which is no more a
-                    // corner than an operand past the range is (`number_at`).
-                    if !(x + w).is_finite() || !(y + h).is_finite() {
-                        return;
-                    }
+                if let Some((near, far)) = corners_from(operands) {
                     // Table 58 states `re` as `x y m` and three `l`s and an `h`, so the
                     // `m` it begins with overrides a preceding one exactly as a written
                     // `m` would: 60 paths on `issue12810.pdf`'s first page pair the two.
-                    begin_subpath(path, Point::new(x, y));
-                    path.push(PathCommand::LineTo(Point::new(x + w, y)));
-                    path.push(PathCommand::LineTo(Point::new(x + w, y + h)));
-                    path.push(PathCommand::LineTo(Point::new(x, y + h)));
+                    begin_subpath(path, near);
+                    path.push(PathCommand::LineTo(Point::new(far.x, near.y)));
+                    path.push(PathCommand::LineTo(far));
+                    path.push(PathCommand::LineTo(Point::new(near.x, far.y)));
                     path.push(PathCommand::Close);
-                    *start = Point::new(x, y);
-                    *current = *start;
+                    *start = near;
+                    *current = near;
                 }
             }
             // Only this family's operators are sent here, by `run_operator`.
diff --git a/crates/pdf-model/src/content/run/operands.rs b/crates/pdf-model/src/content/run/operands.rs
index 81507b6bf..983034e94 100644
--- a/crates/pdf-model/src/content/run/operands.rs
+++ b/crates/pdf-model/src/content/run/operands.rs
@@ -259,6 +259,25 @@ pub(super) fn numbers_from<const N: usize>(operands: &[Object]) -> Option<[f32;
     Some(values)
 }
 
+/// Reads `re`'s operands `x y w h` as the two opposite corners Table 58 (ISO 32000-2 §8.5.2.1)
+/// draws the rectangle between, requiring all four.
+///
+/// The far corner is added in the file's own numbers and narrowed once, so it is the `f32` the
+/// same corner would be had the file written it. Two operands narrowed first and then added are
+/// another number for about one corner in six, which parts a rectangle from the neighbour that
+/// states the shared edge as its own `x`, and hides from [`pdf_render`]'s closing rules that a
+/// dash ends at the corner (ADR 9877).
+///
+/// Two numbers an `f32` holds may add to one it does not, which is no more a corner than an
+/// operand past the range is ([`number_at`]).
+pub(super) fn corners_from(operands: &[Object]) -> Option<(Point, Point)> {
+    let [x, y, ..] = numbers_from::<4>(operands)?;
+    let sum = |at: usize, length: usize| {
+        finite(operands.get(at)?.as_number()? + operands.get(length)?.as_number()?)
+    };
+    Some((Point::new(x, y), Point::new(sum(0, 2)?, sum(1, 3)?)))
+}
+
 /// Reads `N` coordinate pairs, requiring all of them.
 pub(super) fn points_from<const N: usize>(operands: &[Object]) -> Option<[Point; N]> {
     let mut points = [Point::new(0.0, 0.0); N];
diff --git a/crates/pdf-model/tests/path_construction.rs b/crates/pdf-model/tests/path_construction.rs
index d49264d81..b578e5d7d 100644
--- a/crates/pdf-model/tests/path_construction.rs
+++ b/crates/pdf-model/tests/path_construction.rs
@@ -569,3 +569,15 @@ fn the_starred_operators_are_the_even_odd_ones() {
         assert_eq!(rule_of(operator), FillRule::EvenOdd, "{operator}");
     }
 }
+
+/// `re`'s far corner is the point the file's own numbers add to (Table 58: `(x + width)` and
+/// `(y + height)`), so it is the number the same corner is where the file writes it out (ADR 9877).
+/// Each sum here parts from the written corner by one unit in the last place where the two operands
+/// are rounded before they are added.
+#[test]
+fn a_rectangle_s_far_corner_is_the_one_the_file_s_numbers_add_to() {
+    assert_eq!(
+        one_path("22.3 0.1 4.4 0.2 re f"),
+        one_path("22.3 0.1 m 26.7 0.1 l 26.7 0.3 l 22.3 0.3 l h f"),
+    );
+}
```
