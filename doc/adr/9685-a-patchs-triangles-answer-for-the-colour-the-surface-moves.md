# 9685 — A patch's triangles answer for the colour the surface moves

Session 3207. Status: **proposed** — `doc/questions/Q2708` holds the patch, for `crates/pdf-render/src/shading.rs`. It would supersede
section 2 of ADR 1217, whose other sections stand. Context: finding 3198-R01; ISO 32000-2 §8.7.4.5.7, §8.7.4.5.8 and §10.7.3.

ADR 1217 derived a patch's step counts from two bounds: the silhouette's second differences and the cross term of the
corner colours. A trapezoid with straight, evenly controlled sides has neither, so it was drawn as two triangles. Its
surface is still not affine: the clause colours a device point by the `(u, v)` mapped there, and inside a triangle that is
another point's colour. A gradient along the parallel sides was wrong by up to 0.38 of its range, on every backend alike.

**Proposed: three terms**, asked by `SurfacePatch::steps`:

1. **The silhouette**, as before: half a device pixel, from the net's rows and columns.
2. **The colour's own bend**, as before: a quarter of the corners' cross term over `n_u · n_v`.
3. **The colour the surface's bend moves**: the distance between the surface and its triangles, times the colour's slope
   across the device. The distance is an eighth of ∂²S/∂u² over `n_u²`, the same of ∂²S/∂v² over `n_v²`, and a quarter of
   ∂²S/∂u∂v over `n_u · n_v`; only its part along the colour's gradient counts.

Terms 2 and 3 are errors of one colour and are added against §10.7.3's tolerance. With `M` for the parts over `n_u · n_v`
and `A`, `B` for the other two, `n_u² ≥ (M + 2A)/t` and `n_v² ≥ (M + 2B)/t` hold the sum to `t`; the proof is beside
`colour_errors`.

- A parallelogram evenly controlled has no third term and takes two triangles, and so does a taper coloured along its
  height. Term 3 is a fraction of a colour range and does not fall with the size drawn, where the silhouette does.
- **The slope is sampled at twenty-five points, not bounded.** It is a quotient with the surface's area under it, so no
  bound over the control net exists where a side is short or the surface folds.
- **The slope is held to the patch's colour range in one device pixel.** This is a choice; the standard states none. Beside a
  collapsed side or a fold the slope has no limit, and one sample stands for a whole pixel.

**A side is divided as the side alone asks.** Counting colour gives neighbouring patches different finenesses, and two
patches that divide their shared curve differently leave slivers between their two broken lines: with the three terms
alone, `coons-allflags-withfunction` and `tensor-allflags-withfunction` had white pixels inside the mesh. So a side's
count is a function of its four control points and the colour along it, which both patches state alike; it is a power of
two; a patch's steps are a multiple of its sides' where its budget allows; and a grid point on a side stands on the
side's own broken line. A side's tolerance is an eighth of a pixel where the inside's is a half, a choice: a pixel on
the wrong side of an edge is wrong by the whole colour.

**Measured** at one device pixel a unit, over the pdf.js, `doc/corpora` and veraPDF documents
(`examples/mesh_triangle_census`): 29 patch meshes, 3 318 patches, drawn as 94 920 triangles today and 271 730 with the
patch. By page: `personwithdog` 7 504 and `178360.pdf` page 13 70 262 today are the two largest. Against the same pages drawn at
the finest grid their budget allows, pixels off by more than eight levels: `178360` 276 → 1, `personwithdog` 272 → 71,
`tensor-allflags-withfunction` 45 → 3, `issue13520` 14 → 7, `issue18816` 14 → 5, `coons-allflags-withfunction` 5 → 2,
`bug1703683_page2_reduced` 3 → 0. The three terms without the sides' rule are 299 732 triangles and worse on every one.

**Rejected**: a bound from the control net's mixed differences alone, which is infinite at any collapsed side and asks the
most of a fan whose colour runs from the tip out, where two triangles are exact. A finer fixed grid, for ADR 1217's reason.

Tests, in the patch, in `pdf-render::shading`: `a_tapered_patchs_colour_is_the_clauses_across_it`,
`an_affine_colour_takes_two_triangles`, `a_patchs_uneven_controls_are_counted_in_colour_at_every_size` and
`two_patches_that_share_a_side_leave_no_hole_along_it`.
