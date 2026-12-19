# 8237 — A stitching function's samples are shared by interval width

Session 3004. Status: **accepted** and built, by the owner's answer `doc/questions/A2505` ("agreed": **Take**), with the ten `raster_golden` lines `doc/questions/Q2505-…` lists. Finding 2478-E04. Context: ISO 32000-2 §7.10.4 (type 3 functions), §10.7.3
(smoothness tolerance), ADR 1217, `crates/pdf-render/src/shading.rs` (`Ramp::sample_across_at`, `samples_across`).

## What was wrong

`Ramp::sample_across_at` gave every interval a type 3 function's `/Bounds` make the same number of samples,
`resolution / intervals`, three at least, whatever its width. A hundred bounds a thousandth apart before one interval of
nine tenths gave that interval three samples, and a quadratic across it was drawn 12.9 eight-bit levels off, against the
1/256 that §10.7.3's "allowable colour error between a shading approximated by piecewise linear interpolation and the
true value of a (possibly nonlinear) shading function" stands for at the device's own resolution.

## Decision

Each interval is sampled at the spacing an unbroken ramp has, `1 / (resolution - 1)`: `ceil(span · (resolution - 1)) + 1`
samples, three at least. A ramp of one interval is sampled exactly as before (its count is `resolution`), so no ramp
without bounds changes. The whole ramp stays within `resolution + 3 · intervals` stops, which keeps the reason the
equal split existed — the stops are what a rasteriser walks per pixel batch — and `simplify` still drops every stop on
the line its neighbours draw, so a linear subfunction costs two stops whatever its width.

## Tests

In Q2505's patch: `shading::tests::a_wide_interval_among_narrow_ones_is_sampled_by_its_width`: the wide interval within 1/256 (12.9 levels
before), the stop count within its bound.
