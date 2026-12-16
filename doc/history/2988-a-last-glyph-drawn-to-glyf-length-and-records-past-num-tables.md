# 2988 — A last glyph drawn to `glyf`'s length, and records past `numTables`' true count

2026-12-16, `pdf-viewer-lane4`, `round-2988` (`main` at 273ea421c), a normal round (lane 4). ADRs 8109, 8110,
8111; Q2489.

- **ADR 8109, proposed, held for Q2489.** OpenType's `loca` ends the last glyph at the extra entry; its font
  file chapter records a table's length "not the padded length". In `issue4398` and `issue1249` they disagree
  by `glyf`'s two zero pad bytes, so `skrifa` draws no last glyph. Reading it is a repair
  (`font/sfnt-loca-past-glyf`); with it `issue4398` page 1 draws its "8", as poppler does, and
  `raster_golden` moves on that line alone. The round lands without it: the change and the line are the
  patch inside Q2489.
- **ADR 8110, a table past the end.** `issue8480`'s `OTTO` program states 8 tables over 7: the eighth
  "record" is the `CFF ` table's first sixteen bytes (tag 0x01 0x00 0x04 0x02, range past the program).
  OpenType's directory holds "one for each top-level table", each tag byte in 0x20 to 0x7E: such a tail is
  left out, every glyph drawn alike (`records_held`, `NotFollowed::RecordsDraw`). `435321`'s program is a
  Flate stream decoding 3 373 of 10 276 bytes, every table past the cut: refused, as it was.
- **ADR 8111.** `issue8480`'s second program then stopped on its last format 4 `length` (74) short of its
  own arrays (80, the table's end): written as the table's end, ADR 7886's other direction, every code asked
  again. `issue8480` converts at both parts of `as-if-printed` (page 1 photographed for the CFF face, as
  before the sfnt row); veraPDF passes its two outputs and `issue4398`'s and `issue1249`'s four.
- **Singletons, not taken**, by their stop: `issue19182` a simple glyph's reserved flag bit 7;
  `issue3025` and `issue7544` a format 4 subtable each; `recursiveCompositGlyf` `maxp` version 0.5 over
  `glyf`; `498264` a directory ending inside itself.
- **Corpus** (against round 2984's final run; no baseline run on a shared machine): pdf.js `as-if-printed`
  916→917 (2b) and 929→930 (4), `state-every-loss` 865→866 and 890→891, `issue8480` leaving the sfnt row;
  nothing else moves, `pdf-model`'s corpus included.
- Tests: two in `sfnt_followed_tests.rs`. Ledger §9.9: tests and note, implemented → implemented.
  Teaching: no stamped stage rests on the files changed. Audit files: none. Left: the singletons; `rewrite.rs`'s sfnt sentence (ADRs 7677, 8078, 8110, 8111).

**Gates.** `final.sh` ran on the source with ADR 8109 in (stamp 79b9ad1a6dd3e012): every stage 0 but doc, raster_golden
and conformance, each answered since. After the split, `split.sh` over `pdf-font`, `pdf-archive` and
`pdf-archive-convert`: fmt 0, clippy 0, bins 0, nextest 0, audit-diff 0 (failed 0, expected 0), doc 0,
conformance 100 (558 of 559: the patch's own file in `doc/questions/`, moved into Q2489, conformance rerun alone:
0, 559 of 559), gates bins 0, raster_golden 0, `pdf-model`'s corpus 0, the converter's corpus 0.
