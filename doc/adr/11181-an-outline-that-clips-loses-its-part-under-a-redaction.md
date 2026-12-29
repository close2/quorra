# 11181 — An outline that clips loses its part under a redaction

Status: accepted. Session 3478. Finding 3406-N01. Amends the rule that a clip crossing a region stays whole and is named. Clauses: ISO
32000-2 §12.5.6.23, §8.5.4, §10.7.4. Code: `Walk::cut_clip` in `crates/pdf-transform/src/redact/shading.rs`.

## The question

A shape can be drawn by filling it, or by clipping to it and filling a rectangle. A redaction took the fill in both and left the
clipping path of the second in the file, with a sentence that it stays. "[R]emove all traces of the specified content" does not
distinguish the two.

## Decision

1. **The boundary is cut as a fill is**, against the same region and by the same arithmetic. Nothing painted under a region is left, so
   nothing that is left is seen through the part that goes.
2. **A boundary wholly under regions becomes a path without area, in the middle of the region.** An empty path would let everything
   through, and one at the origin would let one pixel through there (§10.7.4 has a shape without area paint the pixels it touches).
3. **A rectangle stands.** It says where something was and not what; one that shaped a mark is counted as before.
4. **It stands whole and is named** in a tiling pattern's cell, whose one stream is every tile's; where another operator stands between
   the path's own; and where the transform is singular, or the pieces are too many to be exact.

## What it costs

A curve that is cut is written as pieces of itself, and a renderer draws each by its own lines: a pixel on such an edge may move by two
levels of 255. The seams were looked at on the processor's renderer alone.

Tests: `an_outline_that_clips_loses_its_part_under_the_region`, and the rows of `whatever_the_file_still_holds_is_said` that say *gone*.
