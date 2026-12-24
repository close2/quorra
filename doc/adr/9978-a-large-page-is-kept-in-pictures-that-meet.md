# 9978 — A large page is kept in several pictures that meet

Status: accepted, 2026-12-24; built in `fonts/photographed/pictures.rs` (`parts`, `drawn`). Context:
ADR 9870. Tests: `tests/archive/the_picture_is_always_had.rs`
(`a_page_three_metres_wide_is_kept_at_full_sharpness_in_pictures_that_meet_without_a_seam`),
`pictures_tests.rs`.

## The question

A page wider than one raster may be was refused. A picture in one piece is also what a reader finds hard to
open: a page of 14 400 units a side, the largest ISO 19005-2 section 6.1.13 admits, is 60 000 pixels a side
at 300 dots to the inch.

## What the standard decides about a shared edge

ISO 32000-2 §10.7.4 fills an image over a half-open region: "only those pixels whose centres lie within the
region shall be painted". Two pictures that state one edge therefore paint every pixel once, and §8.9.5 gives
neither a sample beyond its own. A reader that follows both shows no seam. A reader that averages an image's
edge over the pixel it falls in, as this one does below the image's own size, lets the paper show through at
such an edge. The standard asks neither for nor against pictures that overlap.

## Decision

1. **Above 2^25 pixels a page is drawn in squares of 4096.** One part is 128 MiB while it is drawn.
2. **Each part repeats 64 pixels of the next to its right and below it, and the later is painted over the
   earlier.** Both are drawn from the same marks on the same grid, so what is repeated is the same picture.
   This is a choice of this converter's. Sixty-four is what a reader averages at a sixty-fourth of the size.
3. **A part that holds only paper is left out** where the page has others.
4. **Four parts are drawn at a time.** The largest page, 225 parts, took 17 s so and 45 s one after another,
   on the same busy machine. More at once would hold more than half a gibibyte of samples.

A part drawn alone and the same part cut from the whole page differ by at most one level in 255, in a few
samples of a hundred thousand: a coordinate is an `f32`, and moving it rounds its last bit.

## Rejected

**One image for the page whatever its size.** It needs no edge, and many readers refuse or run out of memory
at it. **Parts that only touch.** Correct by the clause, with a seam in any reader that averages.
