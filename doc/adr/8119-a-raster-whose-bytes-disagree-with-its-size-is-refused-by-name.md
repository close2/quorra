# 8119 — A raster whose bytes disagree with its size is refused by name

Session 2989. Status: **accepted**. Finding 2482-I05. Context: `crates/raster-compare/src/lib.rs`,
`pdf_render::Raster` (public fields, no constructor check).

## Decision

`compare_with_tile` checks that each raster's `data` is `width × height × 4` bytes, after the size
and format checks, and returns `CompareError::PixelBytes` otherwise. A short buffer panicked on an
index inside the comparison; a long one was compared over its first pixels only.

The structural map's entries for a row of a tile are taken as one slice. Where `ssim::Bands` hands
out fewer than the row needs, `CompareError::MapIncomplete` says so. The entry used to default to
1.0, the passing value, so a defect in the map would have read as perfect similarity. It is a
defect of this crate, never of the rasters, and is named as one. `CompareError` is `#[non_exhaustive]`,
so no caller's match changes.

## Test

`pixel_bytes_that_disagree_with_the_size_are_refused` (one byte short, four bytes long).
