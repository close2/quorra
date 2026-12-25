# 10075 — `re`'s far corner is added in the file's numbers

Status: accepted. Session 3294. Builds point 4 of ADR 9877, which was proposed there, on the owner's
`doc/questions/A2757`. Code: `corners_from` in `crates/pdf-model/src/content/run/operands.rs`.

## Decision

ISO 32000-2 Table 58 draws `re` to `(x + width)`, `(y + height)`. The two sums are taken in the numbers
the file states and narrowed to `f32` once. A corner past what an `f32` holds is still no corner.

## What moved

67 lines of `raster_golden`, the 67 the question's run named and no other, each in the layer it moved
there. Five move pixels, by one level in 255: `160F-2019`, `bug1019475_1`, `issue840`, `issue12810` and
`standard_fonts`. The other 62 move the display list alone. The tree this landed on held all 974 lines
without the change, so none of them is another round's.
