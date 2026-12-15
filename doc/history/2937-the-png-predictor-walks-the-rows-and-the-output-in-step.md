# 2937 — The PNG predictor walks the rows and the output in step

2026-12-15, `pdf-viewer-lane3`, branch `round-2937` on `main` `d2c39c30d`. ADRs 7701 to 7703 (7704 to
7708 unused); no Q. A perf round: `doc/todo/42` item 1's decode, left by round 2915.

- **Re-derived** (`callgrind_open`, release with line tables, one open of ISO 32000-2 on `main`): 19.00 M;
  the stream decode 18.39 M, of it the inflate 9.39 M (`zlib-rs` 7.37 M, the library's zeroed decoder
  state 1.19 M, the buffer's two copies about 0.7 M) and §7.4.4.4's predictor about 9.0 M, 80
  instructions a row. Nothing else above 5 %. The inflate ranked first by 0.4 M, so it was measured first.
- **The inflate** (ADR 7702, nothing built). A lookup-driven partial inflate saves only what lies past the
  furthest record page one asks for. Over the 34 stream-table documents in `doc/`, that record is at
  96 % or more of the stream in 28 (ISO 32000-2: 109 149 of 110 219), because producers number the
  catalogue and the page tree last; it would cost the open its section repairs and hold the
  decompression budget across calls. The hybrid ITU-T H.264 (222.8 M an open, about 174 M in
  `read_section` outside its `/XRefStm`'s 42.9 M decode) is the next measurement.
- **The predictor's loop** (ADR 7701, built). The rows and the output walked in step by `chunks_exact`,
  the short last chunk as the remainder, `Up` inline in the loop and the rest through one
  `unfilter_row`, and `unfilter_up`'s inputs cut to the output's length. ISO 32000-2 19.00 M to
  **16.19 M (−14.8 %)**, AN001 598.1 k to 593.2 k (−0.8 %). Two variants that called `unfilter_row` for
  every row measured worse (21.24 M, 21.35 M); without the cut, 16.53 M. Output byte-identical by
  `every_png_row_type_is_undone_by_its_own_definition` and `the_lazy_index_and_the_filed_table_agree`.
- **Launch walk** (ADR 7703), the pre-run with its clocks. Four figures left their bands, all downward,
  each running the predictor: ISO 32000-2's open (21046.0 at the last move to 18690.4 thousand) and frame
  (87048.5), WTPDF's open (8566.3), `bug1815476.pdf`'s frame (42796.6). The other 45 stood, every clock. My `flock -o walk.lock` around `bounded.sh
  --lock` held the old lock while the walk queued on the heavy-walk lock, blocking two lanes 22 minutes;
  killed by PID, the walk kept its place.
- **Teaching**: page-lands Stage 1 re-read whole against `filter.rs`; unchanged, re-stamped. **Ledger**:
  §7.4.4.4 and §7.5.8 `implemented` before and after; no row touched.
- **Left**: the hybrid file's open (ADR 7702); the predictor output's copy into its `Arc` (0.34 M).

**Gates.** The round's gate script, over pdf-syntax and every reverse dependency (42 packages), one run on the
final source (start and end stamps equal): fmt 0, clippy 0, worker bins 0, Windows lint 0, rustdoc 0, pdf-model's
corpus 0, raster_golden 0 and drawn_while_read 0, launch walk 0 (49 figures banded, 0 outside), fuzz check 0, fuzz
`document` 0 (50 000 runs) and `linearize` 0, on the corpus as it stood (no seeding step). Nextest 100: 12 322 passed,
93 skipped, one failed, `viewer-confined`'s `a_superseded_preparation_stops_and_the_next_is_prepared_after_it`
at its "the first document has its thread" assertion, under the machine's load; alone it passed three runs of three,
and it is not in `expected-failures-current.json` (empty). Conformance 100, two tests: this record, which had no
**Gates.** yet, and `the_bounded_wrappers_self_test_holds` ("run 2 found the lock free or its caller's"), the
self-test the habits say fails under load; conformance was rerun alone on the source and this record: 540 passed, 0 failed.
