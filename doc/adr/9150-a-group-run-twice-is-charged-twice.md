# 9150 — A group whose elements are run twice is charged twice, nested groups included

Status: accepted. Session 3119. Answers review 2476's C01. Builds on ADR 9024 (a knockout group's
per-element passes charged) and the blit bound of `pdf_render::group_cost`. Clauses: ISO 32000-2
§11.4.4, §11.4.8, §C.1.

## Context

§11.4.4's result step for a non-isolated group composited under a blend mode of its own needs
Table 140's group alpha beside the group's colour. `render_cpu` takes it from a second run of the
same elements onto transparency: `remove_the_backdrop` encodes the whole list again, and
`knockout_on_backdrop` encodes each element's object again (`alone`). A second run reaches every
group nested in the elements, which runs its own elements twice in turn, so a chain of such groups
doubles at every level. `group_cost::walk` charged each group one band and recursed once, so its
demand — documented as an upper bound on what a backend spends — was short by a factor of up to
2^15 at `MAX_GROUP_DEPTH`: a 16-deep `/Multiply` chain on a 1000 × 1000 target demanded 16 M
pixels and the processor blitted the innermost group 2^15 times.

## Decision

1. `walk` charges the elements' demand once a run: twice for a non-isolated group under a mode
   other than Normal with no blending space of its own, once otherwise. The result step's own pass
   over the band (`blend::remove_backdrop`) is charged beside it for a non-knockout group; a
   knockout group's passes are ADR 9024's.
2. A knockout group's shapes are run once and its objects twice; charging the whole list twice
   errs upward, the direction a demand may err in. A GPU backend's construction is charged the
   same, as ADR 9024 already does.
3. The tests derive the figure from the construction: level `k` of an `n`-deep chain runs
   `2^(k-1)` times and each run costs two bands, so the chain costs `2 × (2^n − 1)` bands; the
   16-deep chain on 1000 × 1000 demands 131 G and is refused before it is drawn.

## Consequences and what is left

A page nesting non-isolated groups under modes of their own demands more of
`MAX_GROUP_BLIT_PIXELS`. The census that sized the bound was not rerun, for ADR 9024's reason; the
one curated page known to reach this construction (`issue12798_page1_reduced.pdf`, ADR 1206) holds
two such groups, so it demands at most a few more page areas. The processor's spend counter
(`render_cpu`'s `COMPOSITED_LIMIT`) already counted every rerun as it was drawn; the demand now
refuses the same pages before drawing rather than after spending.
