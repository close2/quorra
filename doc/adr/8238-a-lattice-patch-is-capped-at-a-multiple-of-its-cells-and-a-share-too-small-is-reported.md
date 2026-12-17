# 8238 — A lattice patch is capped at a multiple of its cells, and a share too small is reported

Session 3004. Status: **accepted**. Finding 2478-E05. Context: ADR 2546 (`PatchCorners::Grid`), ADR 1217,
`crates/pdf-render/src/shading.rs` (`SurfacePatch::steps`, `PatchMesh::outgrows_its_share`), `crates/pdf-colour/src/mesh.rs`.

## What was wrong

`SurfacePatch::steps` rounds a lattice patch's steps up to a whole number per lattice cell, so that every drawn cell lies
inside one cell of the lattice and is mixed from that cell's converted corners alone (§8.7.4.4). The triangle budget's
cap was applied after that rounding and was not itself a multiple: a cap of 40 over 32 cells drew 40 steps, cells that
cross lattice boundaries, and nothing said so.

## Decision

The cap is rounded down to a multiple of the cells. Where the share is under one step a cell — under `2 · cells²`
triangles, which a mesh of more than 128 patches of the largest lattice shares out — no multiple fits; the patch is
drawn at the cap, as before, under §10.7.3's "[e]ach output device may have internal limits on the maximum and minimum
tolerances attainable", and `PatchMesh::outgrows_its_share` answers it. That answer depends on the number of patches and
the lattices only, never on the device, so `pdf-colour`'s mesh reader asks it once and marks the mesh `coarse`, the
report it already makes when §8.7.4.4's refinement stops short of the tolerance. Exceeding the budget instead was
rejected: the budget is what bounds a mesh of `MAX_PATCHES` patches.

## Tests

`shading::tests::the_budgets_cap_keeps_a_whole_number_of_steps_per_lattice_cell`: a cap of 40 over 32 cells draws 32
(40 before); 128 patches fit and 129 outgrow; four-corner patches never do.
