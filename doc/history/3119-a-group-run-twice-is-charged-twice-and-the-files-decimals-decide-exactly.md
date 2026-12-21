# 3119 — A group run twice is charged twice, and the file's decimals decide "exactly"

2026-12-21, `pdf-viewer-lane6`, `round-3119` on `main` (6d0ed4587), an audit-queue round (lane 6). ADRs 9150 to 9154.
Review 2476's C01 and C03 and review 2477's D01, D02 and D03, each confirmed by a test that fails on `main`.

- **C01 (ADR 9150).** For §11.4.4's result step under a blend mode of its own, `render_cpu` runs a non-isolated group's
  elements a second time, nested groups included, so a chain doubles at every level. `group_cost::walk` now charges the
  elements once a run, plus the result step's band. A 4-deep `/Multiply` chain demanded 4 bands and now demands 30
  (`2 × (2^n − 1)`); the 16-deep chain on 1000 × 1000 demands 131 G and is refused before it is drawn.
  The census was not rerun, for ADR 9024's reason.
- **C03 (ADR 9151).** `render-cpu`'s `live_surfaces.rs` has one ledger a draw's strips and masks share. It holds the
  finished buffer of each group, what a construction keeps beside it, a computed mode's layer and a soft mask's halves.
  Past `LIVE_SURFACE_BYTES` (2^32) the draw fails with `CpuRasterError::LiveSurfaces`. The bound is argued, not censused:
  16 levels × 7 surfaces at 3840 × 2160 is 3.72 GB, so no screen-sized draw is refused.
- **D01 (ADR 9153).** `mitre.rs` and `outline.rs` skip a segment that never leaves its start (`passes_through`), so the
  join at a repeated point is taken between its neighbours, and §8.4.3.5's admitted mitre (ratio ≈ 200) stays.
- **D02 (ADR 9152).** `zero_dash_length` is the smaller of `ZERO_DASH` and a quarter of the pattern's shortest positive
  entry. `split_dash_marks` takes the document's array, and its three callers and `dash_end`'s step use the one length.
  `[0 0.004 0.0015 0.004]` keeps its 0.0015 dash.
- **D03 (ADR 9154).** `pdf-render`'s `decimal.rs` reads each `f32` back as its shortest decimal (§7.3.3) and decides
  `closing.rs`'s and `dash_end.rs`'s coincidences in exact `i128` arithmetic. A diagonal is an exact root or provably
  irrational. `[0 1.2]` on 3.6 and a 0.9 square under `[0.3 0.3]` are found.
- **raster_golden** held 974, moved 0, before the gate run: nothing held out, no Q.
- Ledger: §8.4.3.4 and §8.4.3.6 stay `implemented`, and their notes, code and tests gain the constructions. §8.4.3.6's
  sentence on measuring without `hypot` is replaced by the decimal decision. Queue: Q060 C01, C03, D01, D02, D03 FIXED r3119.
- Teaching: I re-read five stages whole and stamped them. The page walk's Stage 6 gained the ledger. The glyph walk's Stage 5
  gained the decimal decision and the pattern's length. The page walk's Stage 5 and both whole walks stand as written.

**Gates.** `final.sh` ran once on the final source, and its start and end stamps match (`6d0ed458728e` + `7cfe779f9216`):
fmt 0; clippy `-D warnings --all-targets` over the 42 crates 0; worker bins 0; Windows lint 0; nextest
`--lib --bins --tests` 0 (12927 run, 12927 passed, 93 skipped); rustdoc `-D warnings --document-private-items` 0;
conformance without `records` 0; `fuzz` `cargo check --bins` 0; pdf-model `corpus` 0; `raster_golden` 0 (held 974,
moved 0, no regeneration); `drawn_while_read` 0; `audit-diff` 0 (failed 0, expected 0, so
`expected-failures-current.json` is unchanged). After this paragraph was written, the `records` test ran alone: 0.
