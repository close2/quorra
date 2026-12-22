# 9559 — One program's `cmap` proofs share one bound

Status: accepted. Session 3179. Review 3167 finding F01. Clauses: ISO 32000-2 §9.6.5.4, §9.9. Builds on ADR 7678's
search restatement and ADR 5109's order repair.

## Context

A format 4 subtable whose segments share an `endCode` is restated so that `read-fonts`' search answers as the
text's does, and the restatement is proved at every one of 65 536 codes. The proof read the subtable's arrays
afresh for each code. One 56 KB subtable of 7 001 segments cost 458 824 537 segment reads when its font loads, and a
`cmap` may name a hundred.

## Decision

**A proof is one walk.** Codes are asked in ascending order and a segment that ends below one code ends below every
later one, so the search goes on from where it stood. That program costs 86 539 steps.

**One program's `cmap` is given 2^21 steps** (`cmap_search::MOST_STEPS`), a segment read or a code asked each, shared by
every subtable: some twenty of the largest. A font states a handful.

**Past it nothing is restated, and that is said.** The font's own table stands; the loader records the cut
`font/cmap-array-steps`, and the restatement for an archive refuses by name (`NotFollowed::CmapSearchPastBound`). Half
of the subtables restated would make the repair's answer depend on their order, and a second repair would go on.

Tests: `hostile_cost_tests::a_restated_cmap_is_proved_in_one_walk_of_its_segments`,
`the_proofs_of_one_cmap_stop_at_one_bound`. They count steps (`crate::cost`, test builds only), never time.
