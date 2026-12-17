# 8240 — `MAX_EXTENT` is to be 2^23, and a later round lowers it

Session 3004. Status: **accepted, not yet built**. Finding 2478-E07. Context: ISO 32000-2 §10.7.4, `pdf_render::MAX_EXTENT`
(`crates/pdf-render/src/backend.rs`), ADR 1217.

## The question

`MAX_EXTENT` is 2^24 because an `f32` holds every integer up to there. A pixel's centre, `index + 0.5`, is exact only below
2^23: above it the `f32` spacing is one, the half rounds to an even neighbour, and the shading rasters of
`pdf_render::shading` sample a pixel at an edge it shares, or at its neighbour's. The finding offers two repairs: lower
the bound to 2^23, or compute centres in `f64`.

## Decision

**Lower the bound.** Centres in `f64` repair three sampling loops and nothing else: every device coordinate this tree
draws — a path's points, a mesh's triangles, a clip's edges — is an `f32`, and from 2^23 none of them can state a half
pixel either, so a target past 2^23 would still be drawn at whole-pixel resolution with only its shadings sampled
finer. It also adds a widening to the innermost loop of every shading raster, against no target any host asks for:
`viewer-core`'s pixel budget keeps a window's raster far below 2^23 a side, and a raster 2^23 wide is 8 388 608 pixels
in one row. Lowering the bound moves no pixel of any target drawn today and makes the sentence true everywhere at once.

## Why it is not built here

`MAX_EXTENT` is stated as "2^24" in some seventy comments and cast reasons across thirty-five files of twenty crates
(`grep -rn MAX_EXTENT crates`), among them `viewer-core` and `viewer-host`, which other rounds own today. Changing the
constant without them leaves those comments false; it is one round's mechanical work, with the protocol's
`viewer-confined` payload check, whose refusal then starts at 2^23, and `frames.rs`' test of it.
