# 9495 — The device winding lane takes a tile only while every partial sum is exact

Status: accepted. Session 3162. Answers review 2338's V05. Clauses: ISO 32000-2 §8.5.3.3.

## Context

The sampled coverage lane adds each fan triangle's ±1 into an `Rgba16Float` texture, which holds
integers exactly only to 2048. The bound was argued on the winding number a fan ends at. What has to
stay exact is every partial sum in draw order: past 2048 the next +1 rounds back to 2048, and the −1s
that follow end the sum nonzero where §8.5.3.3's winding number is 0. Admission priced triangles only
against the tile's area, which allows tens of thousands.

## Decision

`raster_gpu::winding::EXACT_TRIANGLES` (2048) is a lane test beside the price test, asked at both
places a triangle count is: `Encoder::triangles_admissible`. A sample's running total never exceeds
the triangles drawn, so a tile of at most 2048 is exact at every step; a larger one takes the
processor's lane, whose winding is an integer.

`raster-gpu/tests/winding_partial_sums.rs` draws 2100 coincident squares wound each way inside one
large square wound each way. With the bound lifted it painted 256 channels under the non-zero rule;
with it, none.

## Consequences

A glyph or path of more than 2048 triangles on the sampled lane is drawn by the processor. No page of
the corpus profile approaches that on one placement; the cost is a branch per admitted shape.
