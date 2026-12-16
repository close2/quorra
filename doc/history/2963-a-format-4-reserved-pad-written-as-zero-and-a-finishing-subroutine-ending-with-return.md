# 2963 — A format 4 `reservedPad` written as zero, and a finishing subroutine ending with `return`

2026-12-16, `pdf-viewer-lane4`, `round-2963` (`main` at b6cc7608a), a normal round (lane 4). ADRs 7909, 7910.

- **The sfnt row, re-derived** (`archive_corpus` on `main`, sorted; causes from `quorra-transform archive`).
  Four `doc/corpora` files at every sweep, five where `435321` is reached: `F001u_3_7j` (a (3, 1) format 4
  `reservedPad` not zero), `UMURF-Issue04_2007` (a (0, 0) `idRangeOffset` reaching outside its subtable),
  `499039` (glyph 0 past its `loca` range), `498264` (a directory cut at byte 126), `435321` (`DSIG` past the
  program's end).
- **ADR 7909.** Both `cmap` pages give `reservedPad` zero and no reader takes a segment from it: written as
  zero (`sfnt_followed::pads_cleared`), every other byte of `cmap` proved the source's and a simple font's
  codes asked again. The other four state no glyph range, no subtable entry or no table to restate from:
  refused by name, unchanged.
- **The Type 1 row, by cause** (23 files): `BlueScale` × the tallest zone ≥ 1, section 5.6 — 7 (a point size
  of the producer's, ADR 7325's refusal); a subroutine not ending with `return`, chapter 8 — 4; `OtherSubrs`
  called, none defined — 2; ten causes of one file each (ADR 7910's table).
- **ADR 7910, the group taken.** In all four a `Subrs` entry ends `… endchar return`, and every caller (2, 2,
  2, 22 glyphs) calls it last by a literal index. The entry is written ending with `return` where its
  `endchar` stood and each caller gains the `endchar` after its call (`type1_hints_restated::returned`,
  `HintsRestated::returning`; `Blob` now carries its `Subrs` index). The program is judged again and every
  glyph drawn from both through `pdf_font::type1::Program`, at the program's own points (ADR 7837).
  `issue11150_reduced` and `12884_2006_Article_120` convert; `issue3207r` stops next on Flex's joining point
  (8.3), `bug1157493` on a `seac` sidebearing (6.4). veraPDF passes all six outputs written (three files, both
  parts); page 1 of the two Type 1 files renders pixel-identical to the source.
- **Corpus** (against `main`'s run, sorted). `doc/corpora`: the sfnt row lists 3 where 4 (4 where 5, with
  `435321`), the Type 1 row 8 where 9; converted `as-if-printed` 451→453 (2b), 461→463 (4), `as-shown`
  414→416, 423→425, `no-data-loss` 353→355, 350→352, `state-every-loss` 415→417, 422→424; either-part lines
  by 2. pdf.js: the Type 1 row 13 where 14; every profile and part +1. The veraPDF corpus's sweeps: no change.
- Tests: `a_format_4_reserved_pad_other_than_zero_is_written_as_zero`, `a_subroutine_that_finishes_the_glyph_is_written_ending_with_return`, `a_finishing_subroutine_called_before_other_commands_is_refused_by_name`. Converter sentences
  (`type1_format.rs`, `sfnt_format.rs`, `rewrite.rs`) name both. Ledger: §9.9 note and tests, status
  implemented → implemented. Teaching: `how-a-document-becomes-pdfa.md` Stage 3 and The whole walk
  (`rewrite.rs`) re-read whole, nothing to correct, stamped. Owner audit files: none.
- Left: the `BlueScale` group (a hint value, refused); `OtherSubrs` without an array (2); the singletons.

**Gates.** `final.sh` (both stamps 9860827f98815f84), `-p` set `pdf-font` and its 32 reverse dependencies: fmt 0,
clippy 0, bins 0, windows 0, nextest 0 (9 977 of 9 977, 85 skipped), audit-diff 0 (failed 0, expected 0), doc 0,
fuzz 0, gates bins 0, `pdf-model`'s corpus 0, raster_golden 0, drawn_while_read 0, the validator's corpus 0 and
unchanged, the converter's corpus 0 with the lines above changed. Conformance 100, failing only this paragraph's
placeholder; rerun alone after it was written: 100, the record one line past its budget; cut and rerun: 0 (551 of 551).
