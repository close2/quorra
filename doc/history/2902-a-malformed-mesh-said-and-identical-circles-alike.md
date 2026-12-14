# 2902 — A malformed mesh said out loud, and two identical circles drawn alike

Lane 6, in `pdf-viewer-lane6` (`main` at `79d2c115d`). An audit round: queue Q029's review 2333 K02 and K01. Both still
held on `main`, K01 more narrowly than filed.

**K02** (ADR 7421). `pdf_colour::mesh`'s three readers ended a malformed stream with a bare `break` and the page reported
itself complete. A reader now stops with one `Stop` — the end, a bound, or a `MeshFault` — and the fault travels beside
`truncated` as `Mesh::malformed`, `Shaded::malformed`. The interpreter raises `Unsupported::MalformedMesh` at both places
a mesh is built (`sh` and a shading pattern); the corpus gate classes it `TheFile`, and `viewer-core` says it. The faults:
Table 81's flag 3, a continuation with nothing to continue, a type 4 stream ending inside a triangle, a type 5 stream
ending inside a row, a type 6 or 7 stream ending inside a patch (fewer than eight bits at a patch's start are the last
byte's padding). A fault before the first whole triangle or patch refuses the shading by the fault's sentence. Tests in
`pdf-model`'s `mesh_stream_faults.rs` (seven, with a whole-stream control for each family); before the change the three
after a whole first triangle, row pair or patch reported nothing. K02 closed.

**K01** (ADR 7422). The derivation from §8.7.4.5.4's infinitely narrow strokes: two identical circles are one ring of no
area under any `/Extend`, so nothing is painted. The oracle's per-pixel lane already answered so for an opaque `sh`;
a ramp below full alpha and a stroke still went to `tiny-skia`'s degenerate branch, watched painting 1264 pixels under
`/ca 0.5` and `/Extend [true false]` where the device painted none. `pdf_render::Shading::paints_nothing` now answers
the case. `render-raster`'s `identical_radial_circles.rs` holds the processor and the device's GPU and compute lanes to
the one answer for three marks under four extensions, with controls one unit away; it failed before the change.
`pdf-render`'s unit test checks `paints_nothing` and `blend_parameter` together. K01 closed.

**Teaching.** Read whole and stamped, unchanged: the screen walk's Stage 3, the text walk's whole walk and Stages 1, 2
and 4 (each depends on `report.rs` or the content directory). **Ledger.** §8.7.4.5.4 to §8.7.4.5.8 stay `implemented`;
each gains its tests and a sentence. No owner audit file was edited.

**Gates.** `final.sh` over the five touched crates and all their reverse dependencies (43 packages), `pdf-model`'s three
`--profile gates` walks (the round rules: a `pdf-colour` change) and fuzz (a public type changed). A first run failed
rustdoc on two unescaped `[t]` and the repair census on a twelfth silent site in `mesh.rs`; both were fixed and the
script run again. That run, on the final source, with the same stamp at both ends: fmt 0, clippy 0, bins 0, windows 0,
nextest 0 (12208 of 12208), doc 0, conformance 100 (only this placeholder), model_corpus 0, raster_golden 0,
drawn_while_read 0, fuzz 0. Rerun on this record: conformance 0. `audit-diff`: failed 0, expected 0.

**Left, in order.** Q029: 2327-H06, 2335-J04, 2335-J07. Q026's 2320-L04 after lane 4's round 2897b. The converter's
photograph gate reads `MalformedMesh` as a page not drawn whole (its default); whether it is the stream's own fault there
is a question for the lane that owns `photographed.rs`.
