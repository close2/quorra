# 7701 — The PNG predictor walks the rows and the output in step

Session 2937, a measure round. Status: **accepted, built**. Rows: §7.4.4.4 (`implemented`,
unchanged). Context: ADR 7525, which unfiltered each row where it lands and left the loop's own cost
as the next measurement; ADR 0667, which hoisted the tag out of the byte loop; `doc/todo/42` item 1.

## The measurement

`crates/pdf-syntax/examples/callgrind_open.rs` under callgrind, built `--release` with line tables,
one open of ISO 32000-2 on `main`: **19.00 M instructions**. The stream decode is 18.39 M of it: the
inflate 9.39 M and §7.4.4.4's predictor about 9.0 M, 80 instructions for each of its 112 269 six-byte
rows. Nothing else in the open is above 5 %.

By line, the predictor's cost was the row's bookkeeping more than its bytes: slicing each row out
of the rest of the output (`split_at_mut_checked` behind a `mem::take`), capping it to `/Columns`,
cutting the row above to that length, and a `match` on the pair of the tag and the length. The
`zip` that adds the row above ran byte by byte, as six bytes are too few for a vector, and with three
slices of unknown relative length it tested the shortest on every byte.

## The construction

**Every whole row is one chunk of the data and one row of the output, both exactly as long as the
stride and the row say**, so the loop zips `data.chunks_exact(stride)` with
`out.chunks_exact_mut(row_len)` and never asks where a row ends. A chunk shorter than the stride can
only be the last, and it is the iterator's remainder, unfiltered by the same definitions against the
part of the row above it covers. A final chunk of one byte is a tag with no row, and it still validates
no tag (ADR 0667's statement about malformed input, kept).

Inside the loop, `Up` (type 2, every row of a `/Predictor 12` cross-reference stream) is asked
first and inline; the other types go through `unfilter_row`, which is the one `match` on Table 10's
types. `unfilter_up` cuts the row and the row above to the output's length before its `zip`, which
both callers already guarantee and which lets the compiler drop the per-byte test of the shorter slice.

## The result, variant by variant

All on ISO 32000-2 and PDF20_AN001-BPC, one open each, the same build profile:

| variant | ISO 32000-2 | AN001 |
|---|---|---|
| `main` | 19.00 M | 598.1 k |
| step in `chunks_exact`, every type through `unfilter_row` | 21.24 M | — |
| the same, `#[inline]` on `unfilter_row` and the cut in `unfilter_up` | 21.35 M | 602.2 k |
| **`Up` inline in the loop, the cut in `unfilter_up` (built)** | **16.19 M (−14.8 %)** | **593.2 k (−0.8 %)** |
| the same without the cut | 16.53 M | 593.8 k |

The second and third rows are the lesson: `unfilter_row` holds all four filters, the compiler declines
to inline it whatever the hint, and a call a row (with its saved registers) and the vectoriser's
length checks cost more than the slicing they replaced. Only `Up` taken inline paid. The predictor is
now about 6.2 M, 55 instructions a row, of which the six bytes' adds are about 22.

The output is byte-identical: `every_png_row_type_is_undone_by_its_own_definition` (all five types, eight
and sixteen bits, a short last row), `the_lazy_index_and_the_filed_table_agree` and the filter tests pass
unchanged.

## What it costs

`Up` is asked in two places, the loop and `unfilter_row`, which a reader has to see are the same
definition. That is the price of the 2.81 M, and the comment at the loop says so (CLAUDE.md, the
tension between principles 2 and 4).

## What was not done

- **A whole-stream pass for a run of `Up` rows** stays declined, as ADR 7525 declined it.
- **The output's copy into an `Arc<[u8]>`** (about 0.34 M, one `memcpy`): the output could be built in
  the `Arc` it is returned in, which moves an allocation the reservation census reads. Left.

ADR 7702 is the inflate's measurement; ADR 7703 moves the launch bands this changes.
