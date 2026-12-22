# 9691 — Closing a path that is back at its start makes one join

Session 3207. Status: **proposed** — `doc/questions/Q2708` holds the patch, for `pdf-render::outline`. Follows ADR 9153, which did the same for a line of no
length; ADRs 0155 and 0165 are what the bound is for.
Clauses: ISO 32000-2 §8.5.2.1, §8.4.3.5.

`m l l l l h` is how many producers write a rectangle: the last line returns to the start and `h` closes a path that is
already there. The bound on a stroke's ink took `h` as a segment. It had no length, so no direction, and the joins at its
two ends were given the largest box the miter limit allows: five line widths past the rectangle on every side at the
default limit. A tiling cell stroking such a border inside its `/BBox` then kept a clip that cuts nothing, which is the
ink ADR 0165 gave back.

**Proposed**: such a close adds one join at the start, between the last segment that has a direction and the first, and no
segment. §8.4.3.4 joins segments, and one of no length has no outer edge to extend. The bound equals the one of the same rectangle without its last line.

**Why it waits.** Eight `raster_golden` lines move, in the display list's digest alone: the bound is smaller, so a
`/BBox` clip that cuts nothing is taken off the marks it enclosed. No pixel moves.

**A smaller bound is checked against what is drawn.** No stroker makes a mitre at the repeated point: the processor's,
raster's and Vello's draw the rectangle with its last side stated as they draw it without, to one level
(`render-raster/tests/mitre_limit.rs::every_backend_makes_one_join_where_a_path_closes_at_its_own_start`).

Test, in the patch: `pdf-render::outline::a_rectangle_that_returns_to_its_start_before_closing_is_no_larger`.
