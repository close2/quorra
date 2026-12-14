# 7422 — Two identical circles paint nothing

Session 2902, an audit round. Status: **accepted**. Row: §8.7.4.5.4 (`implemented`, unchanged).
Context: review 2333's K01; ADRs 2310, 2350 and 3074.

## What held, narrower than filed

The processor's oracle evaluates an opaque radial ramp per pixel through
`pdf_render::blend_parameter` (ADR 2310), which already finds no circle for two identical ones. The
finding held on its two other doors: a ramp below full alpha, which keeps `tiny-skia`'s gradient
(ADR 2350), and a stroke (ADR 3074). There `tiny-skia`'s degenerate branch painted a disc in the first
colour and, extended, the rest in the last; the graphics device painted nothing. Watched: a `sh`
under `/ca 0.5` and `/Extend [true false]` painted 1264 pixels on the processor and none on the
device.

## The derivation

§8.7.4.5.4: "The appearance of the shading shall be as if an infinite number of such circles are
painted in turn, each with an infinitely narrow stroke." With `c0 = c1` and `r0 = r1`, every blend
circle for every `s` is that one circle, and the extensions add no other: a radius that never changes
never reaches zero and never grows past the bounding box. The shading is one ring of no area, so no
point of the page is painted. Table 80 states the both-radii-zero case outright; this one is derived,
and the comment says so.

## The decision

`pdf_render::Shading::paints_nothing` answers it beside the two stated cases, so every caller that
already asks answers it alike: the processor's fill and stroke, and the XPS writer, which hands such a shading to the oracle's raster region. The comparison is
exact equality, as the coincident axis's is: circles a rounding apart are a family with an interior,
and `blend_parameter` draws them.
