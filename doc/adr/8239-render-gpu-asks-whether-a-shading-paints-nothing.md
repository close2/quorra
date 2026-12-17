# 8239 — render-gpu asks whether a shading paints nothing

Session 3004. Status: **accepted**. Finding 2478-E06. Context: ISO 32000-2 Table 79, Table 80, §8.7.4.5.4, §11.4.6;
`pdf_render::Shading::paints_nothing`; `crates/render-gpu/src/scene.rs`.

## What was wrong

Table 79 ("nothing shall be painted" where an axial shading's two points coincide), Table 80 (two zero radii) and the
derived case of one circle twice are answered once, by `Shading::paints_nothing`, and `render-cpu` asks it. `render-gpu`
did not: it handed Vello the degenerate gradient. Measured: for the coincident axis Vello paints the whole shape, 64 800
channels of the 180-pixel square the test fills.

## Decision

`encode_fill` and `encode_stroke` return before encoding anything where the paint is a shading that paints nothing and
states no `/Background`, the same predicate `render-cpu`'s stroke asks (its fill asks it after the raster door, which a
`/Background` takes). The question is asked before a knockout's clearing: an object that paints nothing has a shape of
zero everywhere, so §11.4.6 leaves its backdrop.

## Tests

`headless_gpu::a_shading_the_tables_say_paints_nothing_paints_nothing_on_the_device`: the three cases, filled and stroked,
draw the page byte for byte as an empty one (64 800 channels painted before).
