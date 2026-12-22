# 9540 — A shared function is charged the tree it stands for

Session 3176. Status: **accepted** and **built**. Amends ADR 5686. Context: ISO 32000-2 §7.10.4; review
3170's C03. Code: `crates/pdf-colour/src/function.rs` (`Extent`, `Budget::admit_again`). Tests: that
module's `a_built_function_is_walked_in_at_most_the_functions_it_was_charged`; `pdf-model`'s
`tests/hostile_functions.rs`: `a_shared_member_is_charged_the_tree_it_stands_for`,
`a_shared_tree_within_the_budget_is_built`, `a_chain_listed_as_siblings_is_refused_by_its_height`.

## Context

ADR 5686 built a member named twice once and shared it, and charged each naming one function. That bounds
the edges of a graph, while `held_values`, `evaluation_cost`, `breakpoints`, `may_fault` and
`evaluation_fault` walk the tree the graph stands for: eight stitching functions naming the next twenty
times each cost 161 of a budget of 4096 and 2.5 × 10^10 visits. A shared member was also reused below
where it was built without its height being looked at, so a chain listed as siblings under one root could
be thousands of levels tall, past the eight every walk and every evaluation recurses to.

## Decision

**A naming is charged what it stands for.** Each function carries an `Extent`: the functions of its tree, its
height, and what it holds, each computed from its members' own when it is built, one addition a naming. A
member named again is charged its whole tree, and is refused where its height would pass
`MAX_STITCH_DEPTH` from there. `MAX_FUNCTIONS` and `MAX_STITCH_DEPTH` are then true of the built tree in
whatever order it was built, which is what every walk over one relied on.

**And the measures are stored rather than walked for.** `held_values` is a load, where every `q` and `Q`
walked a tint transform's whole tree for it. `evaluation_cost` and `may_fault` read type 4 programs, so
each is computed when first asked and kept, once for a member however often it is named. `breakpoints`
depends on the path and `evaluation_fault` on what has been evaluated, so those two walk, over at most
`MAX_FUNCTIONS` members.

What a tree holds is still charged once for each table (`MAX_HELD_VALUES`), since sharing is real there.

## Consequences

The trees refused are those ADR 5686 newly admitted and ADR 0261's count refused: more than 4096
functions counted as §7.10.4's evaluation meets them. A `Function` is 128 bytes where it was 120.
`pdf-transform`'s redactor already counts nodes this way (ADR 2528), so its count is the reader's again.
