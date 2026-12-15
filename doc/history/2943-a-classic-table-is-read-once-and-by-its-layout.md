# 2943 — A classic table is read once, and by its layout where an entry keeps it

2026-12-15, `pdf-viewer-lane3`, branch `round-2943` on `main` `d1824a272`, rebased onto `e818fbe2f` (round 2938) before the gates. ADRs 7749 and 7750 (7751 to
7756 unused); no Q. A perf round: `doc/todo/42` item 1, the hybrid open ADR 7702 left.

- **Re-derived** (`callgrind_open`, release with line tables, one open of ITU-T H.264 on `main`):
  222.85 M; the `/XRefStm`'s inflate 42.89 M, and nearly all the rest the classic section of 114 685
  entries. No hybrid merge and no repair among the costs. The lexer read 4.82 M digits against 1.72 M
  for one reading: on disk the section's window doubled from 64 KiB and was read again from its start
  each time, seven readings, about 2.8 tables, at about 330 instructions an entry.
- **Built** (ADR 7749). The window is sized from the subsection's count when it runs out inside one
  (`note_subsection_reach`, capped at the section's entry budget); an entry that keeps §7.5.4's 20
  bytes exactly is read by them (`fixed_entry`) and any other is tokenised, so every repair is reached
  as it was. H.264 222.85 M → 110.13 M (window) → **72.00 M (−67.7 %)**; PDF 32000-2008 192.65 M →
  **32.31 M (−83.2 %)**. All 50 documents in `doc/` measured: the 20 with a classic table fell by 12 %
  to 83 %, none rose. Tests: `a_fixed_entry_reads_as_its_tokens`,
  `a_classic_table_longer_than_a_window_reads_the_same_on_disk_as_in_memory`.
- **Launch walk** (ADR 7750), the pre-run with its clocks on `d1824a272`: one figure of 49 left its band,
  lower: `opt_demo.pdf`'s open, 309.607 against 316 .. 324, now 306 .. 313 (the one row with a classic
  table). The other 48 stood, every clock, `read_kib` and `read_calls` among them.
- **Teaching**: page-lands Stage 1 re-read whole; its open now names the classic table's reading as
  growing with the file too (two sentences). Form-field Stage 6 re-read whole, unchanged. Both stamped.
- **Ledger**: §7.5.4 and §7.5.8.4 `implemented` before and after; §7.5.4's note now says both readings
  and the sized window, and its tests name the two new ones.
- **Left**: H.264's open is now its stream's inflate, where page one's furthest record is the fourth,
  so ADR 7702's partial inflate would pay on this shape and its costs are the next round's to weigh;
  round 2899's held `turn_path` rows (ISO p101, `issue19802`) by symbol, not reached.

**Gates.** `final.sh` over pdf-syntax and every reverse dependency (42 packages), one run, start and end
stamps equal: fmt 0, clippy 0, worker bins 0, Windows lint 0, pdf-model's corpus 0, raster_golden 0 and
drawn_while_read 0, launch walk 0 (49 figures banded, 0 outside, on `e818fbe2f`), fuzz check 0, fuzz `document`
0 and `linearize` 0. Nextest 100: 12 408 passed, 93 skipped, one SIGSEGV, viewer-gtk's
`a_clip_activated_through_the_worker_shows_its_pictures_and_escape_stops_them`, not in
`expected-failures-current.json` (empty); alone it passed three runs of three. Rustdoc 101 (a `[e]` in
`CLASSIC_ENTRY_BYTES`'s quotation read as a link) and conformance 100 (the census's unmarked site in
`fixed_entry`, and this record's placeholder). Two comments fixed them, and no code changed. After that:
fmt 0, clippy of pdf-syntax 0, the census 0, the teaching stamps 0. Conformance and rustdoc over the 42
packages were rerun on the final source: rustdoc 0, conformance 0; conformance was rerun alone on this
record as it stands: 0.
