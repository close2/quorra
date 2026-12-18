# 8561 — A tiled target sums its residue and says a short tile

Session 3044. Status: **accepted**. Finding 2475-R09. Context: ADR 1472, `crates/render-raster/src/tiles.rs`, `finish.rs` (`draw`).

## What was wrong

Over a tiled target `last_clip_residue` kept only the last tile's pair, and `copy_tile` dropped a misplaced row and copied a short tile's rows, leaving zeroes without a word. The module comment said the host holds the target's raster and one tile, where a converted page holds several whole-target rasters.

## Decision

The pair is summed over tiles. `copy_tile` refuses a tile that is not `width × height × 4` bytes or a row outside the raster as `QuorraRasterError::Stitch`, naming the tile's place, size and bytes. The module comment names what `finish` holds beside the picture.

## Tests

`tiles::tests::a_tile_one_row_short_is_said`: `render_in_tiles` with a draw one row short answers `Stitch` (before: Ok with zeroes). The sum has no device test: it needs a target past the adapter's 16 384-texel side, about 1 GB of raster, for a one-line addition.
