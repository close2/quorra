# 7893 — A zero-length dash is placed at the device's resolution

Session 2961. Status: **accepted and built** (`render_cpu`'s `zero_length_dashes`; the test
`all::zero_dash_along_a_curve::a_zero_length_dash_along_a_magnified_curve_is_placed_by_its_arc_length`).
Answers `doc/reviews/2373-cpu-rasteriser-audit` finding P01.

## The question

ISO 32000-2 §8.4.3.6 measures a dash pattern along the path, and §8.5.3.2 paints the caps of a
zero-length dash, so `[0 1] 0 d` under a round cap is a dot at every unit of arc length. The CPU
backend dashes a pattern holding a zero-length dash itself, to keep a square cap's direction (the
comment on `zero_length_dashes`), and it handed `tiny-skia`'s dasher a resolution scale of one.
The dasher measures a cubic by chords until each control point lies within `0.5 / scale` of its
chord, and the path it was handed is in the path's own space, not the device's. Under a matrix
that magnifies, that measure is coarse: a circle of radius 2 units drawn at 50 pixels a unit is
measured 2.6% short, and its thirteenth dot was drawn 16.07 pixels from arc length 12. The same
dots under `[0.001 0.999]`, which have no zero-length dash, go through `draw_stroked_outline`,
which dashes at `PathStroker::compute_resolution_scale` of the device matrix, and were 0.27 pixels
from it. The comment said the path was "already in device-sized units"; it is not.

## The construction

`draw_stroke` computes the scale once from the device matrix `at` and passes it to
`zero_length_dashes` beside the width and the substitute, which dashes at it. Both routes now
measure at one resolution, and the test holds the thirteenth dot within a pixel of the closed
form and of the `[0.001 0.999]` dot. Every dot of the probe on the way to it (arc lengths 1, 3, 6,
9) was within 0.25 pixels after the change and 1.9 to 11.4 pixels before.

## What it does not change

The pattern is still dispensed by `tiny-skia` in `f32` (P03, filed separately), and the device
backends still dash with `kurbo`; this makes the oracle's measure as fine as the device's, not
the same code. A stroke with no zero-length dash, and one whose cap shows none, is untouched.
