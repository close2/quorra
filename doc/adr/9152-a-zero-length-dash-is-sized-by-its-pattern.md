# 9152 — A zero-length dash is dispensed at a length its own pattern sizes

Status: accepted. Session 3119. Answers review 2477's D02. Amends the construction of ADR 2570 and
`pdf_render::degenerate`'s `ZERO_DASH`. Clauses: ISO 32000-2 §8.4.3.6, §8.5.3.2.

## Context

A zero-length dash is dispensed at a small length so that its cap's direction survives dashing,
and `split_dash_marks` takes any dashed subpath no longer than twice that length for a dash of no
length. The length was a fixed thousandth of a unit in the path's own space, argued from a user
unit of 1/72 inch. §8.4.3.6 states the pattern in the path's space, and a form's `/Matrix` or a
`cm` can magnify it: under `[1000 0 0 1000 0 0]`, `[0 0.004 0.0015 0.004] 0 d` has a dash 1.5 units
long on the page, and every lane drew it as a disc.

## Decision

1. `zero_dash_length(dash_array)` is the smaller of `ZERO_DASH` and a quarter of the pattern's
   shortest positive entry. Every positive dash and every gap is then at least four times the
   dispensed length, and the boundary at twice it leaves a factor of two either side for each
   dasher's arc-length inversion.
2. `dashes_showing_direction`, `split_dash_marks` (which now takes the document's array) and
   `dash_end`'s extension all use it, so the three callers in `render-cpu`, `render-raster` and
   `render-gpu` decide one length from one pattern.
3. A pattern whose entries are all at least 0.004 units is unchanged to the bit, which is every
   pattern a page states in user space at ordinary sizes.

## Consequences and what is left

Where a pattern's entries are smaller than the `f32` spacing of its path's coordinates, the dasher
itself cannot place them, and the dispensed dash may collapse to a point; its mark then takes
§8.4.3.4's "implementation-dependent" round shape, as a dash on a zero-length segment does.
