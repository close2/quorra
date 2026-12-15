# 2915 — The PNG predictor unfilters each row where it lands

2026-12-15, `pdf-viewer-lane3`, branch `round-2915` on `main` `5a50a9d75`. ADRs 7525 and 7526 (7527 to 7532
unused); no Q. A measure round: `doc/todo/42` item 1's next measurement, left by round 2910.

- **Measured** (`callgrind_open`, release with line tables, one open of ISO 32000-2). The run was 25.26 M; the
  stream decode 24.65 M, of it the inflate 9.39 M and **§7.4.4.4's predictor and its copies 15.26 M**, 136
  instructions a row over 112 269 rows. By line: the row copies and the zeroing around them 6.3 M (41 %) — two
  `memcpy` calls and one `memset` a row, 224 540 and 112 269 of them — and the per-row loop and arithmetic 9.0 M
  (59 %), 80 a row.
- **Taken** (ADR 7525). The output is one allocation sized from the data (a tag byte leaves every chunk), each row
  is unfiltered where it lands, and the row above is the output's own previous row. `Up`, which a cross-reference
  stream's `/Predictor 12` selects on every row, is a `zip` of the row, the row above and the output and copies
  nothing; the other three types copy the row once, into the output. The first row's zeros stay sized to the data,
  not to `/Columns` (ADR 0795).
- **After**: ISO 32000-2 19.00 M (−24.8 %), predictor and copies 9.0 M (−41 %); PDF20_AN001-BPC 612.4 k to 598.2 k
  (−2.3 %). Not taken: a whole-stream pass for the all-`Up` stream (a second implementation chosen by what one kind
  of file holds), and the inflate (out of scope).
- **Test**: `every_png_row_type_is_undone_by_its_own_definition` filters an image forward by ISO/IEC 15948's five
  definitions, at 8 and 16 bits with `bpp` 3 and 6 and a short last row, and requires `apply_predictor` to return it.
- **Launch walk** (ADR 7526), the pre-run before the bands moved. Three figures left their bands, all downward: the
  1023-page row's `open_kinstructions` (23293.5 to 21046.0 thousand) and `frame_kinstructions` (91654.2 to
  89406.9), and `bug1815476.pdf`'s open (1489.5). The other 46 stood. The walk's saving, 2.25 M, is smaller than
  callgrind's 6.26 M because the gate counts the program's own object and the copies were `libc`'s; the two do not
  match exactly and the ADR says so.
- **Teaching**: page-lands Stage 1 re-read whole against `filter.rs` as it now stands; it says the decode is what still
  grows with the file, which holds, so nothing changed and the stage is re-stamped.
- **Ledger**: §7.4.4.4 `implemented` before and after; no row touched.
- **Left**: the inflate (9.39 M, `zlib-rs`'s) and the predictor's loop (9.0 M); `doc/todo/42` item 1 says so.

**Gates.** The round's gate script, over pdf-syntax and every reverse dependency (42 packages): fmt 0, clippy 0, worker bins 0,
Windows lint 0, nextest 0 (12 243 passed, 93 skipped; none of `expected-failures-current.json`'s, which is empty), rustdoc 0,
pdf-model's corpus 0, raster_golden 0 and drawn_while_read 0, launch walk 0 (inside the moved bands), fuzz check 0, fuzz `document`
0 (50 000 runs) and `linearize` 0. Conformance 100 on that run, two tests: the reservation census, which met the new output
allocation (its `READ` entry written, the two stale `held` entries removed), and this record, which had no **Gates.** yet. The seeding
step before the fuzz runs was killed after 49 minutes in disk wait (143); both fuzz runs ran on the corpus as it stood. The census
fix and this record came after the run's start stamp, so conformance was rerun alone on the source and the record as they stand: 540 passed, 0 failed.
