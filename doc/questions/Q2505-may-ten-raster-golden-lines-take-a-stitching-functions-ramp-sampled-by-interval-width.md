# Q2505 — May ten `raster_golden` lines take a stitching function's ramp sampled by interval width?

Source: round 3004; ADR 8237; finding 2478-E04.
Status: **open** — answered when `A2505-may-ten-raster-golden-lines-take-a-stitching-functions-ramp-sampled-by-interval-width.md` exists beside this file.

## What the round found

`Ramp::sample_across_at` (`crates/pdf-render/src/shading.rs`) gives every interval that a type 3 function's `/Bounds`
make (§7.10.4) the same number of samples, `resolution / intervals`, three at least, whatever the interval's width. A
hundred bounds a thousandth apart before one interval of nine tenths leave that interval three samples, and a quadratic
across it is drawn 12.9 eight-bit levels off. §10.7.3 sets the measure — "the allowable colour error between a shading
approximated by piecewise linear interpolation and the true value of a (possibly nonlinear) shading function" — and the
ramp's resolution stands for 1/256 of it everywhere else. The patch below samples each interval at the spacing an
unbroken ramp has, `ceil(span · (resolution − 1)) + 1` samples, three at least: a ramp with no `/Bounds` is sampled
exactly as before, and the whole ramp stays within `resolution + 3 · intervals` stops. Its test fails before (12.9
levels) and passes after (within 1/256).

Ten `raster_golden` lines move with it. Each is a page whose shadings draw a type 3 function with `/Bounds`, counted from
the files' decompressed streams, which is the only input the patch changes; none moves otherwise. Eight move in raster
and list, two (issue14297, issue17069) in the list only.

## The ask

**Take** — apply the patch, take the ten digests below, and ADR 8237 becomes accepted — or **hold**, and say why.

## The ten lines (old → new digests)

```diff
-bug1703683_page2_reduced.pdf p1	drawn	612x792	fc8d6c1c930f47ab	be01ccdabedb30ca	4f53cda18c2baa0c
+bug1703683_page2_reduced.pdf p1	drawn	612x792	c01c501809fcdeb0	28c7f88a454893d1	4f53cda18c2baa0c
-issue13325_reduced.pdf p1	drawn	596x842	6efbe261c5d3993f	1054609490edf222	4f53cda18c2baa0c
+issue13325_reduced.pdf p1	drawn	596x842	8210dcfa10152d15	41e181ffd8eb0c9b	4f53cda18c2baa0c
-issue13520.pdf p1	drawn	209x90	348868e68d761e9e	1554f29bcc3389d9	4f53cda18c2baa0c
+issue13520.pdf p1	drawn	209x90	0c028a384b4df9fb	67e8a7dce8d7c3af	4f53cda18c2baa0c
-issue14297.pdf p1	drawn	1191x842	caa70bf5214a6568	f91fb34b1bca6f06	4f53cda18c2baa0c
+issue14297.pdf p1	drawn	1191x842	caa70bf5214a6568	88dddbde55182d4b	4f53cda18c2baa0c
-issue17065.pdf p1	drawn	200x200	a78966faec2b7922	6f2df6cb03ead4ef	4f53cda18c2baa0c
-issue17069.pdf p1	drawn	612x792	7089ca7e78a51617	d7365f1213b5dde6	4f53cda18c2baa0c
+issue17065.pdf p1	drawn	200x200	ced0c4692a4b2645	ff9aaa497e8f3d8a	4f53cda18c2baa0c
+issue17069.pdf p1	drawn	612x792	7089ca7e78a51617	b948ae9865a2485c	4f53cda18c2baa0c
-issue19360.pdf p1	drawn	567x766	bf5316b7f9558336	c335b1730fcd1221	4f53cda18c2baa0c
+issue19360.pdf p1	drawn	567x766	fdf18ffa46e38cca	81e7b495cf498b5c	4f53cda18c2baa0c
-issue20513.pdf p1	drawn	1534x1152	0af269175359f174	299d89581c3b58ff	4f53cda18c2baa0c
+issue20513.pdf p1	drawn	1534x1152	60f42325493ded4d	6b882299b64d58a1	4f53cda18c2baa0c
-issue6961.pdf p1	drawn	596x842	4c91ce0a2fea5c04	8f999416c5275a10	4f53cda18c2baa0c
+issue6961.pdf p1	drawn	596x842	fd65a99cadd296fb	d330360c53ee3a93	4f53cda18c2baa0c
-transparency_group.pdf p1	drawn	800x600	9e9656a5f1df0c8d	f2cd9bbfd18f4c22	4f53cda18c2baa0c
+transparency_group.pdf p1	drawn	800x600	6f02b8fccd7fe8fa	bb904dbf874f3bc1	4f53cda18c2baa0c
```

## The patch (against `main` `74ca11200` and against round 3004's tree)

```diff
diff --git a/crates/pdf-render/src/shading.rs b/crates/pdf-render/src/shading.rs
index 20845b8f0..e5b91d951 100644
--- a/crates/pdf-render/src/shading.rs
+++ b/crates/pdf-render/src/shading.rs
@@ -891,6 +891,25 @@ pub struct Ramp {
 /// which is why it is stated as a fraction of a level and not as a tolerance.
 const COLLINEAR: f32 = 1.0 / 512.0;
 
+/// How many samples [`Ramp::sample_across_at`] takes across an interval `span` of the unit
+/// domain wide, at a ramp's `resolution`.
+///
+/// As many as keep the interval's spacing at or under the `1 / (resolution - 1)` an unbroken ramp
+/// has, so a ramp of one interval is sampled exactly as before and an interval twice as wide as
+/// another gets twice its samples. Three at least: the interval's two ends and its middle.
+#[expect(
+    clippy::cast_precision_loss,
+    clippy::cast_possible_truncation,
+    clippy::cast_sign_loss,
+    reason = "a resolution bounded by Ramp::MAX_RESOLUTION, exact in an f32, and a span in the \
+              unit interval, so the product is a non-negative number no larger than it"
+)]
+fn samples_across(span: f32, resolution: usize) -> usize {
+    let gaps = resolution.saturating_sub(1).max(1);
+    let wanted = (span.clamp(0.0, 1.0) * gaps as f32).ceil() as usize;
+    wanted.min(gaps).saturating_add(1).max(3)
+}
+
 /// Drops the stops a rasteriser would have computed anyway.
 ///
 /// [`Ramp::sample_across`] samples a colour function at [`Ramp::RESOLUTION`] positions because
@@ -1090,8 +1109,10 @@ impl Ramp {
     /// step; the samples between two breaks are spread evenly over the interval, so a ramp
     /// with no breaks is exactly what [`Self::sample`] used to build.
     ///
-    /// The total number of stops stays near [`Self::RESOLUTION`]: a function with many bounds
-    /// gets fewer samples inside each interval rather than more stops overall, because the
+    /// Each interval is sampled as finely as a ramp with no breaks is, its samples in proportion
+    /// to its width, so that §10.7.3's tolerance is met in a wide interval beside narrow ones as
+    /// it is in a ramp of one interval. The total stays near [`Self::RESOLUTION`], with at most
+    /// three more for each interval — the floor of its two ends and its middle — because the
     /// stops are what a rasteriser walks per pixel batch.
     #[must_use]
     pub fn sample_across(breaks: &[f32], colour_at: impl FnMut(f32) -> Color) -> Self {
@@ -1122,16 +1143,14 @@ impl Ramp {
         edges.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
         edges.dedup();
 
-        // Samples per interval, so that the whole ramp is about RESOLUTION stops however many
-        // intervals there are. Three is the floor: the ends of the interval and its middle.
         let intervals = edges.len().saturating_add(1);
-        let per_interval = resolution.checked_div(intervals).unwrap_or(3).max(3);
-
-        let mut stops: Vec<Stop> = Vec::with_capacity(resolution.saturating_add(8));
+        let mut stops: Vec<Stop> =
+            Vec::with_capacity(resolution.saturating_add(intervals.saturating_mul(3)));
         let mut low = 0.0f32;
         for index in 0..intervals {
             let high = edges.get(index).copied().unwrap_or(1.0);
             let span = high - low;
+            let per_interval = samples_across(span, resolution);
             for step in 0..per_interval {
                 #[expect(
                     clippy::cast_precision_loss,
@@ -3143,6 +3162,42 @@ mod tests {
         }
     }
 
+    /// A wide interval of a stitching function among many narrow ones is sampled as finely as a
+    /// ramp of one interval, and so meets §10.7.3's tolerance — "the allowable colour error
+    /// between a shading approximated by piecewise linear interpolation and the true value of a
+    /// (possibly nonlinear) shading function" — at the 1/256 [`Ramp::RESOLUTION`] stands for.
+    ///
+    /// A hundred bounds a thousandth apart, then one interval of nine tenths. Shared equally,
+    /// that interval had three samples, and a quadratic across it is some thirteen levels off.
+    #[test]
+    fn a_wide_interval_among_narrow_ones_is_sampled_by_its_width() {
+        #[expect(
+            clippy::cast_precision_loss,
+            reason = "an index below a thousand, which f32 holds exactly"
+        )]
+        let breaks: Vec<f32> = (1..=100).map(|index| index as f32 / 1_000.0).collect();
+        let curve = |t: f32| Color::rgb(t * t, 0.0, 0.0);
+        let ramp = Ramp::sample_across(&breaks, curve);
+        #[expect(
+            clippy::cast_precision_loss,
+            reason = "an index below a thousand, which f32 holds exactly"
+        )]
+        let worst = (0..=900)
+            .map(|index| 0.1 + index as f32 / 1_000.0)
+            .map(|t| (ramp.colour_at(t).r - curve(t).r).abs())
+            .fold(0.0_f32, f32::max);
+        assert!(
+            worst <= 1.0 / 256.0,
+            "the wide interval is {} levels off",
+            worst * 255.0
+        );
+        assert!(
+            ramp.stops.len() <= Ramp::RESOLUTION + 3 * 101,
+            "and the ramp stays near its resolution: {} stops",
+            ramp.stops.len()
+        );
+    }
+
     /// A break makes a step, and a ramp without one averages across it.
     ///
     /// The function here is green below 0.5 and blue above it, which is what a type 3
```
