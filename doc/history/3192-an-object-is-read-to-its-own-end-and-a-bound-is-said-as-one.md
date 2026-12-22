# 3192 — An object is read to its own end, and a bound is said as one

2026-12-22, `pdf-viewer-lane5`, `round-3192` off land-O (e3fe449b3, which main does not hold). ADRs 9629 to 9632.

- **Review 3172, F1** (V01 to V11), all fixed. An object's syntax is lexed to its `endobj` or `stream`, whatever its
  length, and each trailer is read (9629: V01 to V06). The UTF-8, CID, page tree and root rows, and the converter's
  hexadecimal walk, read every place their subject stands (9631: V07 to V11).
- **F4** (V25, V26) and V24's comments, fixed. Five "past a bound" repair classes become seventeen bounds, each a cut
  the report prints and no row fails for (9630); a type one name contradicts is no longer dropped (9632).
- **Reproduced**: `file_structure_rows` as first written fails 14 of 14 on the base's own source. V25's example was
  wrong: an operator's array is read whole, and the bound is for one inside a property list or inline dictionary.
- **Found by the corpora and fixed here**: a damaged section that places an object inside a stream's data had that
  data read as strings; a cross-reference stream no section names lost its `endobj` judgement; and a file whose only
  fault is a trailer's number past a limit would have been refused, where the rewrite writes its own trailer.
- **The validator over 4 385 files at 2a and 4.** No verdict moves. Rows no longer failed: 6.1.6/6.1.5 and 5.1's
  digits, `A Defence of the New Tenseless Theory of Time.pdf`, `issue9418.pdf`; digits alone, `bug854315.pdf`,
  `issue17069.pdf`; `/ID` by reference (6.1.3, 5.1), `ET paper.pdf`, `Lewis and Theriot_LIP final report.pdf`. Rows
  newly failed: `endobj` (6.1.9, 6.1.8), `12884_2006_Article_120.pdf`; 6.1.13, `issue5599.pdf`'s trailer; and at part 4
  alone 5.1's sixteen bytes, 33 files, all with a short `/ID`: `MICOM MI Lighthouse Poster.pdf`,
  `mipeng_poster_w24.pdf`, `issue18894.pdf` and thirty of veraPDF's own. No file reaches a new bound.
- **The corpora.** The validator's gate prints what round 3182's did. The converter's has no line of this round's: each
  difference from 3182's log is in 3191's, which stands on the converter's later base, or the reverse. The base itself
  was not run.
- **Left**: `redact/graphics_state.rs`'s `xobject_private` reads a page's own `/Resources` only (lane 4's file); the
  structure tree's `truncated` walk is said by no cut (V20's); a stream past `max_stream_len` outside content is said
  by none; a hybrid file's `/XRefStm` dictionary is not read; the validator's page tree depth is 64, the reader's 1 024.
- Code: `pdf-syntax`'s `repair.rs`, `document/`; `pdf-font`'s `repair.rs`, `cmap.rs`, `tounicode.rs`, `loading.rs`,
  `composite.rs`; `pdf-model`'s `repair.rs`, `page.rs`, `inline_image.rs`, `content/`; `pdf-archive`'s `repairs.rs`,
  `examination.rs`, `editions.rs`, `version_survey.rs`, `withdrawal.rs`, `table/file_structure.rs`;
  `pdf-archive-convert`'s `decision.rs`, `hexadecimal.rs`. Ledger: §7.3.4.3, §7.3.10, §7.5.5, §7.7.3.2, §14.7.4 notes
  extended, `implemented`. Audit files: none. Teaching: the page walk's whole walk and Stages 1 to 3 re-read, Stage 3
  corrected on what a page says of a `/ToUnicode` bound; stamped.

**Gates.** `final.sh` over 37 crates on stamp `cce6b6d7e9ebfec4`: fmt, clippy, bins, windows 0; nextest 0 (12 526 of
12 526, 102 skipped); audit-diff 0 (failed 0, expected 0); doc 0; conformance 100, on the teaching stamps alone (571 of
572), naming stages the base left stale and none this round stamped; fuzz, gates bins 0; `pdf-model`'s corpus,
raster_golden and drawn_while_read 0; the validator's corpus and archive_corpus 0. Then `records` alone: 0.
