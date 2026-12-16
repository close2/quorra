# 8118 — Structural similarity takes the alpha plane where a raster is not opaque

Session 2989. Status: **accepted**. Finding 2482-I04. Context: ADR 1481 (the banded map),
`crates/raster-compare/src/ssim.rs`.

## What was wrong

The index is computed on Rec. 709 luminance multiplied by alpha: the pixel composited onto black.
An opaque black mark and a transparent pixel both read 0, so a dark mark on a transparent raster
compared as structurally identical to no mark (the tile read 1.0). Any single backdrop has a colour
it cannot see; black is merely the one chosen.

## Decision

Where either raster has a pixel whose alpha is not 255, the index is taken a second time on the
alpha plane, and each entry of the map is the lower of the two. Coverage then sees every mark the
composite cannot, and the composite still sees a lighter mark over a covered ground.

Two opaque rasters have uniform, equal alpha planes, whose index is 1.0 everywhere; for them the
second index is not computed at all, so the map is luminance's to the bit
(`an_opaque_comparison_is_luminance_alone`). Every page raster a gate compares today is opaque (a
backend imposes §11.4.7's white), so no gate figure moves; the cost is one pass over the alpha bytes.

## Test

`a_black_mark_on_a_transparent_raster_is_a_structural_difference`: the tile the square fills reads
under 0.2, where it read 1.0; the same mark in white is still seen.
