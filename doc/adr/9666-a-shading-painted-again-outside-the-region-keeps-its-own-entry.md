# 9666 — A shading painted again outside the region keeps its own entry

Status: accepted. Session 3197. Review 3201 finding T29. Clauses: ISO 32000-2 §7.8.3, §8.7.3.1, §8.7.4.2, §12.5.6.23.
Amends ADRs 1363 and 3861; the harm is the one ADR 4038 states for a form that falls back to the page's resources.

## Context

A shading whose data lie in the region is replaced under its own name in the resources of the stream that painted it.
Where that stream paints the same name again under another transform, outside every region, that draw showed the
replacement's holes on a mark no annotation identified.

## Decision

- The walk notes, for each stream, the entries it drew outside every region and where they were placed.
- **`sh` is placed by the transform in force**, so two draws of one name can differ. Where a draw outside the region is
  placed otherwise than the draws in it, the replacement is added under a new name (`RedactShading`*n*), the operands of
  the draws in the region name it, and the producer's entry stays.
- **A pattern is placed against its parent content stream** (§8.7.3.1), whatever transform it is painted under. Every draw
  in one stream has one placement, and data located in the region alone is seen by none of them outside it, so one
  replacement serves them all. No second name is made: it would keep data nothing shows.
- **An axial shading has no data located in a region**, so nothing is renamed for it.
- An entry any stream of the page still draws as the producer wrote it does not have its object replaced in place.

Two placements the region meets still take the union of what each destroys, as ADR 1363 decided.

Test: `redaction_walk_state::a_shading_painted_again_outside_the_region_is_the_producer_s_there`.
