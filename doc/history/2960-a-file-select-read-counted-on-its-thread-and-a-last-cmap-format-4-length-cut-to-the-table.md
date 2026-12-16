# 2960 — A file-select read counted on its thread, and a last `cmap` format 4 length cut to the table

2026-12-16, `pdf-viewer-lane4`, `round-2960` (`main` at 57423e0d9), a normal round. ADRs 7885, 7886.

- **The flake (ADR 7885).** CI run 49695529403 failed `host_mappings`' `a_typed_path_is_read_once_at_its_commit`
  (3 reads, 1 claimed). Class: a second reader the test does not own. `chosen_reads` was one process-wide
  counter and `cargo test` runs a binary's tests on threads of one process; `table_231_bit_21_…` reaches
  `read_chosen` three times. The two run alone together failed 154 of 300 (read 1 to 4); nextest, a process a
  test, never showed it. The claim (ADR 1216, ADR 3041) was right, the instrument wrong: the count is now the
  calling thread's, which misses none of its reads since every route hands the bytes back. 0 of 300 after.
- **Rows, re-derived** (`archive_corpus` on `main`, sorted). The default profile's largest is
  `fonts/sfnt-programs-follow-their-format`, 17 pdf.js and 17 `doc/corpora` files at both parts; the larger
  counts are authorisation rows (`no-javascript-action` 56) and `as-shown`'s fence on undefined operators (31),
  profiles' choices. ADR 7679 answered the pdf.js programs; 13 corpora files stop on a format 4 subtable cut short.
- **The row taken (ADR 7886).** All 66 such subtables are their `cmap`'s last, state `length` 8 bytes past what
  their segments read, and run 6 past the table. Both `cmap` pages put a subtable inside its table, so the field
  is cut to the table's end where the subtable is last and its arrays lie inside; every other byte is proved the
  source's and every code asked again. The refusal and rewrite sentences and the §9.9 ledger note name it.
- **The 13 by `quorra-transform`.** No sfnt refusal remains. veraPDF passes every output written but `029016`
  (both parts): 6.2.2-1 on page 18's unfiltered 1.5 MB inline image, whose data holds a delimited `EI` 167 KB
  in; its stated extent (920 × 570 × 3) ends at the real one, §8.9.7's reading, so the difference is veraPDF's.
- **Corpus** (against `main`'s run, sorted). Only `doc/corpora`'s sweeps moved, in all eight: the sfnt row lists 4
  where 17 (5 where 18, with `435321`): `499039`, `498264`, `UMURF-Issue04_2007`, `F001u_3_7j`; `output-fails`
  on `conformance/adheres-to-the-base-standard` lists 2 where 1, `wp592` beside `T02-05-01_013`. Converted:
  `as-if-printed` 440→451 (2b), 450→461 (4); `state-every-loss` 404→415, 411→422; `as-shown` 405→414,
  414→423; `no-data-loss` 344→353, 341→350; either-part lines by the same. Nothing else moved.
- Tests: three in `sfnt_followed_tests.rs`. Teaching: `how-a-form-field-is-filled.md` Stage 4 and
  `how-a-signature-is-verified.md` Stage 3 (`policy.rs`), `how-a-document-becomes-pdfa.md` Stage 3 and the whole
  walk (`rewrite.rs`), re-read whole, nothing to correct, stamped. Ledger: §9.9 note, no status. No audit file.

**Gates.** `final.sh` (both stamps 13aa561aad066ad9), `-p` set `pdf-font`, `pdf-archive-convert`, `viewer-host`
and every reverse dependency of the first and last (33 crates): fmt 0, clippy 0, bins 0, windows 0, nextest 0
(9 964 of 9 964, 85 skipped), audit-diff 0 (failed 0, expected 0), doc 0, fuzz 0, gates bins 0, `pdf-model`'s
corpus 0, raster_golden 0, drawn_while_read 0, the validator's corpus 0 and the same lines, the converter's
corpus 0 with the lines above changed. Conformance 100, failing only this paragraph's placeholder; rerun alone
after it was written: 0 (551 of 551).
