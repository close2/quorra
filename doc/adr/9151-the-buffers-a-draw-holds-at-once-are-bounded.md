# 9151 — The surface-sized buffers one processor draw holds at once are bounded

Status: accepted. Session 3119. Answers review 2476's C03. Builds on ADR 8564 (every buffer
reserved fallibly) and sits beside `render_cpu`'s composited spend and `pdf_render`'s blit bound.
Clauses: ISO 32000-2 §11.4.1, §11.4.4, §11.4.6, §11.7.2, §C.1, §C.3.

## Context

Every group level of the processor holds a buffer the size of the surface while its elements draw,
and some constructions hold more: the result step's second run (one more), a non-isolated knockout
group (four more, six under a mode of its own), a four-component blending space (one more), a
computed mode's layer and a soft mask's halves. Nothing summed them. `MAX_GROUP_DEPTH` bounds the
nesting and the blit bound the time; a 16-deep non-isolated `/Multiply` chain on a gibibyte target
holds 32 GiB at its deepest point. ADR 8564's fallible reservation does not help on an
overcommitting kernel, which grants each reservation and kills the process when the pages are
touched.

## Decision

1. `render_cpu`'s `live_surfaces` module keeps one ledger per draw, shared by its strips and nested
   masks as the composited counter is. `LiveSurfaces::hold` is asked before buffers are made, with a
   count and the surface; the returned `Held` gives them back on drop, on every path out.
2. Held at four places: the group's finished buffer for the whole `draw_group`; what a construction
   keeps beside it for the length of `group_buffer`; a computed mode's layer while it composites; a
   soft mask's one or two halves while they are evaluated.
3. Past the bound the draw fails with `CpuRasterError::LiveSurfaces { demanded, limit }`, said by
   name: never a partial page, never a silent drop.
4. **The bound is 4 GiB (`LIVE_SURFACE_BYTES = 2^32`), argued rather than censused.** The most a
   level holds while deeper levels draw is seven surfaces (the knockout group under a mode of its
   own); its other moments hold three at most. Sixteen levels of seven is 112 surfaces, which at
   3840 × 2160 is 3.72 GB, under the bound: no page a screen-sized draw can state is refused,
   whatever it nests. What is refused is deep nesting on a target several times a screen. §C.3
   declines to characterise memory limits, so the number is this project's choice, recorded here.

## Consequences and what is left

Two kinds of buffer stay outside the ledger, each bounded elsewhere: the group buffers a mask cache
keeps between groups (two a cache) and the clip and soft-mask caches (`MASK_BUDGET`). The other
backends hold their own buffers on the device or in their own libraries; this bound is the
processor's.
