# 9880 — A stroke takes a cone's own colours

Status: accepted, 2026-12-23; the built parts are `render-cpu`'s `shading.rs` (`cone`, `cone_shader`),
`stroke.rs` (`mark_brush`) and `fill.rs`, and `render-gpu`'s `scene.rs` and `shading.rs` (`cone`),
and `raster-gpu`'s `shading.wgsl` (`paints_circle`).
Context: review 3207, finding S02.

## The question

A radial shading whose circles do not contain one another paints a cone. ISO 32000-2 §8.7.4.5.4 gives a
point that lies on two of the blend circles the greater `s`, and paints nothing where no circle passes.
A library's two-point gradient decides neither, so in `render-cpu` and `render-gpu` a fill evaluates the
clause per pixel. A stroke with the same pattern was handed the gradient, and drew other colours than the
fill beside it.

The device's own shader solves the clause for each fragment, but it took the larger root first and asked
`/Extend` of that one only. Where the larger was past an unextended end the point was left unpainted,
though a smaller root lay on a circle that is painted. With two circles touching inside, the one root
was not asked for its radius at all, and points outside every circle took the end's colour.

## Decision

1. **A stroke evaluates the clause too**, in software and in the vello lane, over the box its ink can
   reach, by the raster a fill uses. The question whether a shading is a cone is asked in one function
   for both.
2. **The device's shader asks everything of each root**: a radius that is not negative, and an `s` in
   range or past an extended end. The larger root that passes is the answer.

## What was not chosen

Filling the stroke's outline as a path. A stroke has closed forms and thin-line rules of its own
(§10.7.4), and going through the fill would lose them for this one paint.

## Consequences

A stroke with such a pattern changes colour, or is painted where it was not, in all three lanes. A fill
with two circles that touch inside loses the colour the device lane put outside them. The raster costs
one evaluation per pixel of the stroke's box; the shader costs two comparisons more.
