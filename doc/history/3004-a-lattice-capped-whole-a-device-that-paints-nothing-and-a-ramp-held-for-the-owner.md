# 3004 — A lattice capped whole, a device that paints nothing, and a ramp held for the owner

2026-12-17, `pdf-viewer-lane5`, branch `round-3004` on `main` `74ca11200`. ADRs 8237 to 8241 (8242 to 8244 unused); Q2505.
Lane 5, the second audit lane: the decision half of Q095 (2478-E04 to E08). Each was re-read on `main` and held.

- **2478-E04** (ADR 8237, proposed), held for the owner's **Q2505**: sharing a stitching function's samples by interval
  width, at the spacing an unbroken ramp has, brings a wide interval beside a hundred narrow ones from 12.9 levels off a
  quadratic to within 1/256 (§10.7.3), and moves ten `raster_golden` lines, each a page drawing a type 3 function with
  `/Bounds`. The patch, its test and the ten digests are inline in Q2505; the tree keeps `main`'s sampling and file.
- **2478-E05** (ADR 8238): `SurfacePatch::steps` rounds the budget's cap down to a multiple of a lattice's cells; a share
  under one step a cell is `PatchMesh::outgrows_its_share`, and `pdf-colour`'s reader marks the mesh `coarse`.
  `the_budgets_cap_keeps_a_whole_number_of_steps_per_lattice_cell`.
- **2478-E06** (ADR 8239): `render-gpu`'s `encode_fill` and `encode_stroke` ask `Shading::paints_nothing` before
  anything, a knockout included; Vello painted the whole shape for a coincident axis (64 800 channels).
  `a_shading_the_tables_say_paints_nothing_paints_nothing_on_the_device`, on the RX 580.
- **2478-E07** (ADR 8240), answered: decided to lower `MAX_EXTENT` to 2^23 rather than sample centres in `f64`, which
  would leave every other device coordinate at whole pixels past 2^23. Not built: the constant's "2^24" stands in some
  seventy comments in thirty-five files, `viewer-core` and `viewer-host` (other lanes' today) among them.
- **2478-E08** (ADR 8241): `Piece::read`'s band index holds at most four keys a command (`KEYS_PER_COMMAND`), past
  which the existing fallback reads every extent and sums the same costs bit for bit; the witness, at under 1.7 keys a
  command (ADR 1940), keeps its index. `an_index_past_four_keys_a_command_is_dropped_and_the_costs_hold`.
- **Teaching**: the glyph walk's Stage 5 rests on `render-gpu/src/scene.rs`; re-read whole, true as written (the guard
  is a shading's, never a glyph's solid paint), stamped.
- **Ledger**: no row moved. No owner audit file was edited.
- **Left of Q095**: E04 (Q2505), E07's code (ADR 8240), K07, K08, K09, K12.

**Gates.** `final.sh` (`-p` over the edited crates `pdf-render`, `pdf-colour` and `render-gpu` and all 42 of their reverse
dependencies), on the source with E04 in, its two stamps equal: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0
(12 533 of 12 533, 93 skipped; audit-diff failed 0, expected 0), rustdoc 0, fuzz 0, model corpus 0, drawn_while_read 0,
conformance 100 (this paragraph's placeholder), raster_golden 101 (Q2505's ten lines). With E04 taken out and `main`'s
`raster_golden.tsv` restored, rerun over what that moves (the same `-p`, one run, stamps equal): fmt 0, clippy 0, bins 0, nextest 0 (12 532 of
12 532, 93 skipped; audit-diff failed 0, expected 0), raster_golden 0 (974 held, 0 moved); conformance alone, rerun on
this record: 0.
