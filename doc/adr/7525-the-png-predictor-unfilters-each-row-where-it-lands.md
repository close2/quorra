# 7525 — The PNG predictor unfilters each row where it lands

Session 2915, a measure round. Status: **accepted, built**. Rows: §7.4.4.4 (`implemented`,
unchanged). Context: ADR 7485 and the record of round 2910, which left the decode of the
cross-reference stream as what is left of the open; `doc/todo/42` item 1; ADRs 0180, 0667 and 0795,
whose measurements this one stands on.

## The measurement

`crates/pdf-syntax/examples/callgrind_open.rs` under callgrind, built `--release` with line tables,
one open of ISO 32000-2 (the open's decodes unfilter 112 269 rows, one `memset` call each in the old code). The run was
25.26 M instructions; the stream decode was 24.65 M of it, and `flate` 9.39 M of that, so
**§7.4.4.4's predictor and the copies around it were 15.26 M**: 136 instructions a row.

The 15.26 M splits by what the profile attributes to each line of `apply_predictor`:

- **Copies and zeroing: 6.3 M, 41 %.** Each row was copied into a scratch buffer
  (`copy_from_slice`, one `memcpy` call), zeroed past its end (`fill(0)`, one `memset` call, an empty
  slice in every row but the last), unfiltered there, and copied again into the output
  (`extend_from_slice`, a second `memcpy`). 224 540 `memcpy` calls cost 3.82 M in the library and
  about 0.9 M at the call sites, and 112 269 `memset` calls 1.68 M. The whole-buffer copies are not in
  this figure: the inflate's `Arc::from` and the predictor's own are 0.5 M each at most.
- **The per-row arithmetic and its loop: 9.0 M, 59 %.** Splitting the chunk, matching the tag, and
  the `zip` that adds the row above, 80 instructions a row, 13 a byte of the six a row holds.

So the copies are the smaller share but the cheaper one to remove, and the arithmetic's cost is the
fixed price of a loop entered 112 269 times, not of the bytes in it.

## The construction

A row is unfiltered **where it lands in the output, and the row above is the output's own previous
row**. The output is one allocation sized before the first row is read (every chunk gives up exactly
its tag byte), split into one slice a row with `split_at_mut_checked`, and the slice a finished row
was written into is the next row's `above`. The first row's `above` is a row of zeros, sized to what
the data can fill and not to what `/Columns` states (ADR 0795).

`Up`, which a cross-reference stream's `/Predictor 12` selects on every row of the file measured, is **a `zip` of the row, the row above and the
output**: it writes the sum and copies nothing. The other types copy the row once, into the output, and
unfilter it there, as the old code did in the scratch buffer. `None` is still returned for an undefined
tag, and an empty row still validates none.

## The result

| | before | after |
|---|---|---|
| ISO 32000-2, the whole open | 25.26 M | 19.00 M (−24.8 %) |
| ISO 32000-2, predictor and copies | 15.26 M | 9.0 M (−41 %) |
| PDF20_AN001-BPC, the whole open | 612.4 k | 598.2 k (−2.3 %) |

Both are counts of one open by the `callgrind_open` example, which `doc/todo/42` item 1 names as the
instrument, built at the same source but for this function. The output is byte-identical: the new test
`every_png_row_type_is_undone_by_its_own_definition` applies Table 10's five row types forward by
their definitions, at eight and sixteen bits and with a short final row, and the reversal must return
the image; `the_lazy_index_and_the_filed_table_agree` and the filter tests pass unchanged.

## What was not done

- **No whole-stream pass for the case where every row is `Up`.** It would remove most of the 9.0 M and
  would be a second implementation of the filter chosen by what one kind of stream happens to contain.
  The remaining cost is the loop's, and a clearer construction of it was not found.
- **The inflate** (`miniz_oxide`'s and `zlib-rs`'s own work, 9.39 M) is out of this round's scope.
- **The 1.4 M `memset` in `inflate_buffer`** is the decoder's spare capacity being zeroed by the
  library; it belongs to the inflate.

ADR 7526 moves the launch bands this changes.
