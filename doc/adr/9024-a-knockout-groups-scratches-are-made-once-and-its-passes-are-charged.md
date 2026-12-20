# 9024 — A non-isolated knockout group's scratches are made once, and its per-element passes are charged

Status: accepted. Session 3103. Answers review 2327's H08 and review 2476's C02 together. Builds on
ADR 0307 (the collapse at the `Do`), ADR 1305 (the second accumulation under a group's own mode)
and the blit bound of `pdf_render::group_cost`. Clauses: ISO 32000-2 §11.4.6, §11.4.8, §C.1.

## Context

§11.4.6 composites each element of a knockout group "with the group's initial backdrop rather than
with the stack of preceding elements in the group". `render_cpu`'s `knockout_on_backdrop` did so
with three scratches made fresh for every element — a clone of the backdrop, a new pixmap for the
stated shape, and a clone of transparency under a blend mode of the group's own — each the size of
the surface, then stage b)'s weighted average over the surface. The cost was elements × surface in
allocations and copies, whatever the elements' size. `group_blit_demand` charged the group one blit
and nothing for those passes, so the one bound for this kind of work did not see them.

## Decision

1. **The scratches are made once per group and restored over the rows an element touched.**
   `blend::knockout_average` now answers the rows holding a pixel it did not skip. Its skip is
   `shape alpha == 0 && composed == backdrop`, so outside those rows each scratch already holds
   what a fresh one would — the stated shape's other channels are never read — and restoring the
   touched rows from the backdrop and from transparency gives the next element exactly the buffer a
   new copy would. The result is bit-identical: `examples/knockout_elements` prints the same
   digests before and after, and `raster_golden` holds every line without regeneration.
2. **Measured by instructions, not wall time**: the machine's load average stood near 95 during
   the round, which swung the same binary's wall time by a factor of ten. Under callgrind,
   `knockout_elements --once` (500 elements of 10 by 10 at 1600 by 1000, one draw under Normal and
   one under Multiply) counted 42.85 G instructions before and 24.72 G after. A row-at-a-time
   pre-check of the average was tried and dropped: it counted 49.81 G, more than either.
3. **The blit bound charges the passes that remain.** The average still reads the group's band
   once an element, twice under a blend mode of the group's own. `group_cost::walk` adds
   `elements × band` (× 2 under a non-Normal mode) for a non-isolated knockout group drawn without a
   blending space of its own, beside the group's one blit. That is what `render_cpu` spends; a GPU
   backend's construction is charged the same, which errs upward as the module says a demand may.

## Consequences and what is left

A page with many elements in one non-isolated knockout group now demands more of
`MAX_GROUP_BLIT_PIXELS`. The census that sized the bound (`group_blit_census`) was not rerun: the
corpus cache is not on this machine. A group would need more than 21 000 elements on a 1600 by 1000
band to cross the bound alone. Making the average itself proportional to an element's bounds needs
a conservative device bound for every command kind, soft masks included; it is not taken here.
