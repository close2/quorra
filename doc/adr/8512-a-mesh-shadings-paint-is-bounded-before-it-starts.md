# 8512 — A mesh shading's paint is bounded before it starts

> **Amended by ADR 8735**: the owed census at 1:1 is done: 33 906 meshes in 548 documents, the largest 1.94 × 10^-3 of the bound, none within 1/16 of it, so 2^32 stands.

Session 3038. Status: **accepted**, built in `crates/pdf-render/src/shading.rs` (`MAX_MESH_POINT_TESTS`, `mesh_demand`,
`MeshRaster::build_within`, `ShadingRaster::build`), `backend.rs` (`BackendError::MeshTooCostly`) and the three
backends' callers (`render-cpu` `shading.rs`/`stroke.rs`, `render-gpu` `shading.rs`/`scene.rs`, `render-raster`
`scene/shadings.rs`). Answers review 2478's E02. Test: `pdf-render`
`shading::tests::a_mesh_whose_boxes_pass_the_budget_is_refused_before_it_is_painted`.

## Context

`Triangle::paint` tests every pixel centre of its triangle's box clamped to the raster, so a mesh costs the sum of
its boxes. `pdf_colour::mesh::MAX_TRIANGLES` and `MAX_PATCH_TRIANGLES` (2^18) bound the count and nothing bounded the
product. 2^18 copies of one triangle spanning a 1000 × 1000 target ask for 2.6 × 10^11 tests from a stream of a few
kilobytes. An `Interrupt` is read between commands, so it cannot stop one, and `backend.rs`'s claim that one
command's scan conversion is O(target area) did not hold for a mesh. The `/AntiAlias` route multiplies the figure
by 16.

## Decision

Bound it as `group_cost` bounds group blits: a demand read before anything is painted, and a typed refusal every
backend reports by name and number.

- **The demand.** `mesh_demand` sums, over the device triangles, the box `Triangle::paint` loops over. It uses the
  same `rows` and the new `columns`, which `paint` now calls too, so what is counted is what is painted. It adds one
  visit of each triangle for each band that visits it: one for `MeshRaster`, and the filtered route's
  `FILTER_ROWS`-row bands on the 16× lattice.
- **The refusal.** Past `MAX_MESH_POINT_TESTS` = 2^32, `MeshRaster::build[_within]` and `ShadingRaster::build`
  answer `Err(BackendError::MeshTooCostly { demanded, limit })`. The backends carry that as their `Target` error,
  and the GPU scene closes its layer first.
- **Why 2^32.** ISO 32000-2 §C.1: past a processor's own limit "an error occurs", and the standard states no number,
  so it is a choice. It is a time. A thousand copies of that triangle over that target is 10^9 tests, and it drew
  in under 4 s in a release build on this machine's 32 threads. 2^32 is therefore about 15 s for one command:
  4 096 repaints of a megapixel target, where a mesh tessellated to the pixel costs 2 to 4. `group_cost`'s 2^35 was
  sized by a corpus census. This one is not; it rests on that ratio.

A drawn mesh's bytes are unchanged: the paint loop is the same loop.

## Consequences

- `MeshRaster::build`, `build_within` and `ShadingRaster::build` return `Result<Option<Self>, BackendError>`; the
  three backends are their only callers.
- A page refused here is not drawn, as for `GroupsTooCostly`. A coarser draw would be a second picture of the
  same mesh, and it is not built.
- Owed: a census of mesh demand over the corpus at 1:1, which would size the bound as `group_cost`'s was.
