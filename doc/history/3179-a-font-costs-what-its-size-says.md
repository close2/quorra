# 3179 — A font costs what its size says

2026-12-22, `pdf-viewer-lane6`, branch `round-3179` on land-O `0db84cc4a`. ADRs 9559 to 9563 (9564 to 9566 unused);
no question. Review 3167's groups G1, G2 and G3, all in `pdf-font`. Every hostile font is built by a test in
`hostile_cost_tests.rs` that failed on the old code first, and by a fuzz seed; a cost is a count (`cost.rs`).

- **F01, fixed** (ADR 9559): a restated `cmap` subtable is proved in one walk, where one of 7 001 segments cost
  458 824 537 reads. One program's subtables share 2^21 steps; past them nothing is restated, the loader records the
  cut `font/cmap-array-steps`, and the archive's restatement refuses by name.
- **F04 and F15, fixed** (ADR 9560): a directory that claims its program more than four times over is laid out by no
  writer; one of 1 000 records wrote 49 524 000 bytes. Overlap is asked of sorted ranges, not of every record
  (2 147 385 345 and 4 294 836 225 comparisons). A program past the judge's budget was restated as if judged
  whole; it is now refused as unjudged.
- **F02, F08 and F09, fixed** (ADR 9561): nested arrays are read without recursion (the old code overflowed the
  stack); brackets are matched as the tokens are read (399 980 000 tokens searched before); the hint, width and
  charstring readers take one walk each.
- **F03, fixed** (ADR 9562): an INDEX that many Font or Top DICTs share is read once, and the layout judge has the
  budget its neighbours have. Past it the validator names what it did not judge. Private DICTs and Local Subr
  INDEXes that overlap past the program's size are refused by every writer.
- **F11 and F17, fixed** (ADR 9563): a proof opens its two programs once each, not once a glyph; the embedder reads
  the charset once.
- **Siblings searched**: `digitless_reals`, `Parts::read`, the unselected Font DICT loop, `FDSelect` format 3,
  `evaluated_widths`, the proofs of `compact_reals` and `type1_to_cff`. Those not bounded already now are.
- **Edited outside `pdf-font`**: `pdf-archive`'s `repairs.rs` (one row) and `table/fonts.rs`,
  `pdf-archive-convert`'s `compact_reals.rs`, and `reservation_census` lost an entry whose site is gone.
- **Left**: `pdf-archive-convert`'s `fonts/pack.rs` and `fonts/rekeyed.rs` still call `cff::draw` per glyph (another
  lane's files; `cff::Drawer` is there for them). Drawing a page still opens the program per glyph.
- Ledger: no status moved. Teaching: the glyph walk's text was searched for what changed and holds; its stages are not
  restamped here.

**Gates.** Exit 0: fmt, clippy, bins, windows, nextest (10784 passed), audit (no difference), fuzz check, model corpus,
raster golden, drawn while read. Doc exited 101 on one link to a private item; that comment alone changed, and fmt, doc,
clippy and tests of `pdf-font` then exit 0. Conformance exits 100 in both runs, on the teaching stamps alone: each
stage it names also names files of the base's trains. `launch_path` exits 101 on four counted rows, and the same four
fail on the base built beside it: no read count moved and no instruction count by more than 0.06 %. Eight fuzz targets
ran a minute each from the new seeds with no finding. `records` ran alone after this paragraph.
