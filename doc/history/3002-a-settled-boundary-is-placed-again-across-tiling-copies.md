# 3002 — A settled boundary is placed again across tiling copies

2026-12-17, `pdf-viewer-lane3`, branch `round-3002` on `main` `2da4df9f3`. ADR 8221 (8222 to 8228
unused); no question. Lane 3: the owner's A2469, the yes to Q2469.

- **The patch** (ADR 8221): round 2968's `placed-built.patch` applied for its `render-cpu` half alone
  (`area.rs`, the new `area/placed.rs`), cleanly on `main`; its records' half (ADR 7949, the history,
  the ADR 7917 status) was written afresh as amendment lines, since 7949 already lands the numbers.
  One comment corrected: the key's cost was measured on `issue14415.pdf`, not `inks.pdf`.
- **The exactness test**, `a_placed_boundary_measures_what_a_found_one_does`, now states ADR 1758's
  bound for one coverage and asserts the placed and found boundaries differ in bits, so it cannot pass
  having measured nothing. Calibrated: a placement displaced 0.05 pixel fails at 8 levels.
- **raster_golden**: regenerated with the change: held 973, moved 1, the Type 3 page alone,
  `fce8eaa4040088fe` → `0e7c2e77d283915a`. Instructions on that page (`open_one`, scale 1, one thread,
  `perf stat -e instructions:u`, alternated): 31.27 G → 2.96 G, −90.5 %. One pixel of 504 000 moves
  one level in two channels.
- **Stage 5** of `how-a-page-lands-on-the-screen.md` re-read whole: "the strips are the page drawn in
  one piece, byte for byte" was already wrong by ADR 1758's level and is now said as that bound; the
  placed boundary is described; `placed.rs`, ADRs 7949, 8221 and 1758 join its maintenance note.
  Re-stamped.
- **Ledger**: §10.7.4 stays `departed`; the exactness test joins its evidence.
- **Left**: nothing of A2469's.

**Gates.** `final.sh` on the final source (`render-cpu` and its 35 reverse dependencies, stamps equal):
fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (9901 passed, 85 skipped), rustdoc 0, audit-diff 0
(0 failed, 0 expected), raster_golden 0 (974 held, 0 moved), fuzz 0; conformance 100 on this record's
placeholder Gates paragraph alone (558 passed), then rerun alone on this record: 0.
