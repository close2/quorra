# 9730 — A `sh` with no bounds of its own is painted on its cell's box

Status: accepted. Session 3220. Review 3211 finding I03. Finishes what ADR 0451 wrote down as left. Clauses: ISO 32000-2
§8.7.4.2, §8.7.3.1 and Table 74's `/BBox`.

## Context

`sh` has no path, so a rectangle stands in for it. ADR 0451 took it from the shading's own geometry where the shading has
bounds, which are the meshes, and left the page's rectangle for the rest. A tiling's sites are the first cell's commands
displaced, so inside a cell that rectangle leaves with the first step: an axial, a radial or a function-based shading
showed on one tile at most. The first site usually lies left of and below the page, and then on none. Nothing was
reported, and the ledger's row stated the gap under `implemented`.

## Decision

**Inside a cell the rectangle is Table 74's box, placed by the cell's transform**, and grown by the sixteenth a mesh's is,
since the box is the cell's clip as well and a shared edge is counted twice. Everything a cell paints is clipped to that
box, so nothing smaller is true of an unbounded shading and nothing larger is seen; and it moves with the copy. A nested
cell has its own box, and a form, a glyph or a mask's group run inside a cell is inside the same one.

A pattern with no usable `/BBox`, which Table 74 requires, keeps the page's rectangle: its cell has no extent to be
painted on.

Tests: `pdf-model`'s `tiling`: `a_shading_without_bounds_painted_by_sh_inside_a_cell_marks_every_site`.
