# 9096 — A mark holding subpaths wound both ways is measured as the set

Session 3112. Status: **accepted, built** (A2612: the owner took Q2612's option 1, "Take it as it is";
`render-cpu`'s `area::wound_both_ways`, consulted by `area::fill`). Context: review 2373 finding P02;
ADRs 1082, 1341, 1347; ISO 32000-2 §8.5.3.3, §10.7.4.

## The question

`area` reads a pixel's coverage from the signed integral of the winding number and re-measures a
row as the filled set (ADR 1341) only where `overlaps` sees a cell or a running sum past one
winding, or both signs in the row. Two portions wound against each other in pixels they share,
with no pixel of the row covered more by one than by the other, deposit `+a` and `−b` and show
none of the three: both rules then read `|a − b|` where the set they declare inside is `a + b`.
Two thin bands side by side, one wound each way, vanished at `a = b`. This is not the overlap
ADR 1347's residue bounds by the overlap's own area: the error is `2 min(a, b)`, downwards, and
§10.7.4's "at least as large as the area of the original shape" is the sentence it breaks.

## The decision

- **The signed integral has lost the difference, so the sign comes from the path.** A mark whose
  subpaths have both orientations is suspect, and `fill` measures it as the set the way a stroke's
  outline already is (and keeps it for the other half of the page, ADR 6421).
- **Orientation is exact and costs no flattening**: the sign of `½∮(x dy − y dx)` over each
  subpath in closed form per segment, about its first point so the implied closing segment adds
  nothing. An affine map scales every area by one determinant, so orientations are compared in
  path space; a subpath under `RESIDUE` of a device pixel states none, since it can cancel no level.
- **A glyph's counter is wound against its outline**, so glyphs with counters are now walked. The
  walk's cluster rules leave a counter that reads exactly as it was (ADR 1347). Glyphs whose
  contours also overlap one another, same way round, are then settled too: ADR 1347's residue,
  which had read them from the integral where a winding of two stayed inside partly covered pixels.

## What it moved and what it costs

`raster_golden` moved nine first pages, 193 pixels in all, every one but one lighter. At each, the
held arm (the line taken out) and this one were read against the same page drawn at eight pixels
per unit and box-averaged: 164 of 165 pixels on the four pages read are closer to this arm, within
half a level, where the integral was up to 57 levels dark (`bug911034.pdf` (78, 148): 2 against
59, the eightfold mean 59.2). Callgrind, `callgrind_rasterise` in the `gates` profile: ISO
32000-2's page 101, twenty draws, 6 887 591 425 to 9 135 127 550 instructions (+32.6%);
`bug1820909.1.pdf`, five draws, 298 312 671 to 355 937 260 (+19.3%). The walk of glyphs with
counters is the difference (`measure_overlapping_rows` 18.5% of the second arm).

## Left

One subpath folding back across itself has lobes wound against each other that can share pixels
away from the crossing. Its orientation does not show that, and finding it is finding the
subpath's self-intersections. It stays the named residue beside ADR 1347's.
