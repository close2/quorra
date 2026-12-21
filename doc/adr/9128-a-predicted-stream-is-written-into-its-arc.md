# 9128 — A predicted stream is written into the `Arc` it is handed on in

Session 3116. Status: **accepted, built** (`pdf-syntax`'s `filter.rs` `apply_predictor` and
`tiff_predictor`; tests `pdf-syntax` `tests/predicted_once.rs`). Review 2493's Y08. Clauses: ISO
32000-2 §7.4.4.4. Context: ADR 6349, `CLAUDE.md` principles 2 and 3.

## The question

The review named two copies of the largest rasters. The first, `Arc::from(rgba.as_slice())` in the
image decode, was removed by ADR 6349: a route writes its raster where the display list keeps it.
The second stood: both predictor functions built their output in a `Vec` and ended with
`Arc::from(out.as_slice())`. An `Arc` keeps its counts in front of its bytes, so it cannot adopt a
`Vec`'s allocation, and the conversion copied: a stream at the chain's budget peaked at twice its
decoded length.

## The decision

The PNG predictor collects its zeroed output straight into an `Arc<[u8]>` (a `repeat_n` states its
length, so the collection allocates once at that length) and undoes every row in place through
`Arc::get_mut`, which cannot answer `None` on an `Arc` made a line before. The TIFF predictor makes
its one copy of the data as the `Arc` and undoes it in place the same way.

Measured with the counting allocator, counted from the call, over 64 MiB of predicted data (16 384
rows of 4 095 one-byte samples): **PNG 134 189 238 bytes before, 67 096 758 after; TIFF 134 185 143
before, 67 092 663 after**, for an output of 67 092 480. The tests bound the peak at 1.25 times the
output; the code before the change was killed at that bound.

## Cost

None in readability beyond the `get_mut` line and its comment.
