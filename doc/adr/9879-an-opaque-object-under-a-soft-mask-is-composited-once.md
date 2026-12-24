# 9879 — An opaque object under a soft mask is composited once

Status: accepted, 2026-12-23; the built parts are `one_object.rs` (`composites_as_one`), `scan.rs`
(`Clip::carries_a_value`), `thin_segment.rs` (`thin_dots`), `render-raster`'s `stroke.rs` and
`raster-gpu`'s `encode/fill.rs` (`draws_a_portion_twice`), and `render-gpu`'s `scene.rs` (`encode`).
Context: ADRs 3006, 9686; review 3237, finding C03.

## The question

An object drawn in portions, such as a fill and the zero-height subpath in it, or a stroke and its dots,
is drawn as one union where drawing the portions in turn would composite one over another. An opaque
colour under the Normal blend was exempt, since `(1 − a)(1 − b)` of the backdrop survives either way.
Under a soft mask of value `m` that is `(1 − m)²` where the clause owes `(1 − m)`: at half a mask a
crossing came out three quarters dark.

## Decision

1. **A soft mask withdraws the exemption.** ISO 32000-2 §11.3.7.2 multiplies the mask into the object's
   alpha, so an opaque colour under one is a translucent colour, and §11.6.2 has the portions of one
   object not composited with one another.
2. **A clip does not withdraw it.** Its value is a coverage, for which both ways of drawing were already
   the same.
3. **Both rasterisers ask it**, the software one of its clip and the device one of its mark.
4. **The layer a mask is applied in carries the object's blend mode.** The vello lane draws a masked
   object in a transparent layer of its own and multiplies the mask into that. The mode was left on the
   object inside, where §11.3.5 finds no backdrop to blend with, so every mode was drawn as Normal
   under a mask. It is now the layer's, and the object is drawn under Normal inside.

## What was not chosen

Drawing every object as a united shape. It takes a second raster for each, and the exemption covers
nearly every mark on nearly every page.

## Consequences

An opaque object of overlapping portions under a soft mask takes one more raster and is lighter at the
crossings. A blended object under a soft mask is blended in the vello lane, as it was in the other two.
