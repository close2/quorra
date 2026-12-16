# 2951 — A Type 1 matrix is read once in the tree, its translation kept

2026-12-15, `pdf-viewer-lane5`, `round-2951` (`main` at 320257c88), a code round. ADR 7813.

- **Where `read-fonts` truncates.** `read_font_matrix` (0.44.0, `src/ps/type1.rs` 1050–1053)
  divides the matrix by its fourth element, then shifts the fifth and sixth right sixteen bits: a
  translation is kept in whole units, rounded toward negative infinity, so
  `[0.001 0 0 0.001 0.0505 -0.0203]` moved glyphs (50, −21) units, not (50.5, −20.3), and a 0.4-unit
  shift read as the identity. Its sink also keeps a point carried through any non-identity matrix
  only in whole units. Three consumers took that matrix: `Program::draw` (every Type 1 outline),
  `horizontal_scale` (its first element was right) and `has_default_matrix`, so the CFF writer
  wrote a 0.4-unit shift under the default matrix.
- **The fix (ADR 7813)**, ADR 7662's route generalised: `type1_matrix::recompose` reads all six
  elements first; only a plain `[s 0 0 s 0 0]` reaches the dependency as written, and any other
  invertible matrix is restated at that scale with each point carried through the stated matrix
  over `s`. The ADR argues our reading over a patch. Six tests in `type1_matrix.rs`: the
  dependency's whole-unit translation on its own reader; the fractional shift at 1000 and 2000
  units per em; the same glyph through `LoadedFont`'s outline; 0.4 units refused by the CFF writer;
  a translation that leaves a width alone. Left to the dependency, four fail (the width one cannot).
- **Patches.** `doc/patches/read-fonts-type1-matrix-translation.md`: issue text, reproducer and a
  suggested change for the owner to file or not; no `.patch`, since the tree depends on none.
- **The mutation run.** `tools/fuzz.sh assembly -- -max_total_time=5400` over a copy of round 2945's
  minimised corpus, `-s none` under `tools/bounded.sh --lock --long`: 28 837 inputs in 5 401 s,
  exit 0, no crash, timeout or OOM, so no regression test owed; corpus 5 945 → 8 096 files,
  37 536 → 39 204 edges, 146 820 → 157 075 features. Three slow units (over 10 s, under the 60 s
  timeout) are kept in the round's scratch.
- Ledger: §9.6.2 gains `type1_matrix.rs`, two tests and a sentence (implemented before and after).
  Teaching: "how a glyph reaches the screen" Stage 2 (the matrix bullet, ADR 7813 named) and The
  whole walk (unchanged) re-read and stamped. Owner audit files: none. No question.
- Left: the dependency rounds every charstring point down to a whole unit before any matrix
  (shared with the CFF path, left as found); the owner's call on filing the `doc/patches/` record.

**Gates.** `final.sh` (stamps 90d8a12d542c0aef at start and end, equal), `-p` set `pdf-font` and
its 32 reverse dependencies, nextest under `xvfb-run -noreset`: fmt 0, clippy 0, bins 0, windows 0,
nextest 0 (9 973 passed, 85 skipped), audit-diff 0 (failed 0, expected 0; manifest unchanged),
doc 0, conformance 100 (only this record's Gates paragraph, then a placeholder), pdf-archive
corpus 0, archive_corpus 0, pdf-model corpus 0, raster_golden 101 (the twenty pages ADR 7813
names; regenerated, then 0), drawn_while_read 101 (`bug1771477.pdf` read in pieces, the load
flake of rounds 2795, 2913 and 2919; rerun alone 0). Conformance rerun on this record: 0.
