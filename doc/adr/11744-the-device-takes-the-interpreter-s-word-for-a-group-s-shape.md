# 11744 — The device takes the interpreter's word for a group's shape

Status: accepted and built. Session 3565. Amends raster's ADR 0074 at its own "Revisit when", and ADR 0492 for one group more. Closes 2338-V02 of the audit.
Clauses: ISO 32000-2 §8.5.4, §10.7.4, §11.3.7.2, §11.6.4.3, §11.6.4.4, §11.4.4.
Code: `raster/crates/raster-scene/src/scene/command.rs`, `raster/crates/raster-gpu/src/encode/layer.rs`, `crates/render-raster/src/scene/groups.rs`, `crates/render-cpu/src/groups.rs`.

## Context

§8.5.4 has the clip influence "the shape of a transparency group", by the one "in effect at the time the group's results are painted" among others, and §10.7.4 makes that an intersection of
sets: where a group ends inside a pixel and its clip ends at the same place, the pixel is covered once and not by the square of it. A buffer holds one number for a pixel, the alpha, and the
intersection can be had only where that is the shape too. The interpreter knows where (`Command::Group`'s `alpha_is_shape`), for it has the alpha source of §11.6.4.3 and the samples of the pictures.

The processor asked it. The device worked it out from the scene, which has neither: a group with an opaque picture or an opaque ramp, and one painted with the alpha source *shape*, were
multiplied. So the two drew the edge of such a group differently, and the device was the wrong one.

In one case the processor was. Of a group that is not isolated and is composited under a mode of its own, the backdrop is taken out again (§11.4.4), and what is left is the group's own alpha. The
device intersected that and the processor multiplied it.

## Decision

`GroupSpec` has `alpha_is_shape`, and the interpreter's word goes into it. The device takes the intersection where it is stated or where it can be seen in the scene, which stays for a caller
that states nothing. The processor intersects wherever its buffer holds the group alone.

A group that is not isolated and is composited under Normal is a product still, on both: its buffer holds the page as well, and its shape is not in it (`doc/todo/11`, item 4).

## How it is held

`crates/render-raster/tests/group_shape_meets_clip.rs` asks both of one page and holds each to the clause's number; `raster/crates/raster-gpu/tests/group_clip_is_a_set.rs` holds the
device's two roads.
