# 9877 — A number is rounded once, and nothing is decided by its rounding

Status: accepted, 2026-12-23; the built parts are `folding.rs` (`twice_area`), `geom.rs`
(`min_stretch`) and `backend.rs` (`pixel_extent`). Point 4 is proposed: Q2757 holds its patch.
Context: ADRs 2269, 2888; review 3198, findings R10 to R13.

## The question

Four places decide something by a number two roundings made. A folding stroke's outline picked its
winding by a shoelace sum taken about the page's origin in `f32`. The smaller stretch of a matrix was
the difference of two nearly equal roots. A page's pixels were the ceiling of a length times a scale,
each already rounded. And `re`'s far corner was two operands narrowed and then added. In each, the
rounding was large enough to change the answer: a hole in a stroke far from the origin, a rule 0.1
thick read as 0.177, a Letter page 817 pixels wide at 96 dpi, and a rectangle whose corner is not the
number its neighbour writes for the same place.

## Decision

1. **A sign is taken from a sum whose terms are exact**: the shoelace about the polygon's own first
   corner, in `f64`, for one polygon as for several.
2. **The smaller stretch is the determinant over the larger one**, since the two multiply to it. No
   difference of near-equal numbers is left in it.
3. **The rounding of a length and a scale is taken off before the ceiling**: one part in `2^23`, the
   two roundings together. Whether a page of a fractional number of pixels takes the last one is this
   project's choice, the standard stating no raster size, and that choice is unchanged: it does.
4. **`re`'s far corner is added in the file's numbers and narrowed once.** ISO 32000-2 Table 58 defines
   the corner as `(x + width)`, `(y + height)`, a number the file states.

## What was not chosen

A tolerance beside each comparison. It would hide the error where it is met and leave the number wrong
for the next reader of it.

## Consequences

A page rendered at 96, 110 or 192 dpi may be one pixel smaller each way than before. Under
point 4 the far edges of about one rectangle in six move by one unit in the last place of an `f32`,
which moves 67 lines of the raster golden and no pixel by more than one level: the owner's to allow.

The winding of a folding stroke is shown on the piece itself: a triangle a quarter of a unit wide,
ten thousand units from the origin, is wound one way whichever way it was traced. No drawn page
was found on which the old sum changed a pixel.
