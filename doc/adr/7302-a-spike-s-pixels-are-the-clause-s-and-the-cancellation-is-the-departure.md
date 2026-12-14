# 7302 — A spike's pixels are §10.7.4's answer, and cancelling a retraced edge is the departure: a plan

Session 2887, a clause round; built in session 2891. Status: **accepted and built** (`render_cpu::scan::aliased::runs`;
`crates/render-cpu/tests/all/scan_conversion_aliased.rs`). Row: §10.7.4 (`departed`). Context:
ADR 7270, which named "opposite edges that only partly coincide still paint along a zero-width spike"
as a defect left in `render_cpu::scan::aliased`; ADR 2330 §4, the retraced-subpath departure.

## The reading

§10.7.4's NOTE 1 says how its "intersects" is read: "for purposes of scan conversion, a filling
region is considered to intersect every pixel through which its boundary passes, even if the interior
of the filling region is empty". The EXAMPLE gives "A zero-width or zero-height rectangle paints a
line 1 pixel wide". A spike is boundary with no interior beside it. **The clause's answer is that the
spike's pixels are painted**, and the whole-pixel converter already paints them. So ADR 7270's "left"
item is not a defect.

The divergence runs the other way. `aliased::cancelled` drops edges stated twice in opposite
directions, so a subpath that retraces itself marks nothing. That is ADR 2330 §4's departure. Its
reason is cost: "[r]ecognising it exactly is a cancellation of directed edges over the whole subpath
… asked of every subpath that is not on a line". The reason holds for the coverage lanes, where the
winding integral gives such a subpath nothing and painting it would need it recognised. It does not
reach the whole-pixel converter. There, painting every square an edge crosses is the converter's own
rule, and recognising the retrace is the extra work. ADR 7270 extended the departure to a lane its
reason does not cover.

## What was tried, and why it was taken back

Summing the edges of each line along it, with exact determinant signs (Shewchuk's expansions behind a
rounded fast path), cancels a spike that returns by other vertices on its line. It cost +0.4% of
instructions per aliased draw: callgrind, `RAYON_NUM_THREADS=1`, 4 000 small oblique triangles at
1275 × 1650 without anti-aliasing, 262.4 M → 263.5 M a draw, with identical pixels. NOTE 1 shows it
would move the converter further from the clause, so it was not kept.

## The plan

1. In `aliased::runs`, sort the edges by `Edge::geometry` instead of calling `cancelled`, so every
   square any stated edge crosses is painted, a retraced subpath's included. The work is one sort fewer.
2. Turn `scan_conversion_aliased.rs`'s `a_subpath_that_retraces_itself_marks_nothing` into a test of
   the pixels its two segments cross, derived by hand from NOTE 1. Add a spike test whose expected
   pixels are the square's plus the ten its line `y = 4 + (x − 6)/2` crosses from x = 6 to 16.
3. In §10.7.4's note, confine the retraced-subpath departure to the coverage lanes, and name a residue:
   an edge lying exactly on a pixel row inside a shape with area paints no row. That row is the one
   the EXAMPLE gives a zero-height rectangle.
4. Run `aliased_past_the_range`, `raster_golden` and `drawn_while_read` first: they are what would
   show a document that relies on the cancellation.

## Built (session 2891)

1. `aliased::runs` sorts the edges by `Edge::geometry`; `cancelled` is gone. Every stated edge
   counts toward the squares it crosses, and the centre test is unchanged, because the winding sum
   at a centre is the same with a retraced pair counted twice as with it taken out.
2. `a_subpath_that_retraces_itself_paints_the_pixels_its_boundary_passes_through` holds the
   retraced subpath to the pixels whose open squares its two segments pass through, computed by a
   Liang–Barsky clip with open bounds; `a_spike_paints_the_pixels_its_line_passes_through` holds the
   square's 16 pixels and the spike's 10, counted by hand and checked against the same clip. Both
   fail on the converter that cancelled.
3. Cost: the probe page above, callgrind, `RAYON_NUM_THREADS=1`, four draws less one, divided by
   three: 262.4 M → 259.8 M instructions a draw (−1.0%), the pixel sums identical. The merge of
   equal geometries and the pass that dropped zero sums were the saving.
4. §10.7.4's note confines the retraced-subpath departure to the coverage lanes. The residue of
   plan item 3 stands: an edge lying exactly on a pixel row inside a shape with area paints no row.
5. ADR 7270 and ADR 2330 each carry an amendment line naming this ADR.
