# 10383 — A lock covers what its field does, the layers it stands in, and the page it stands on

Status: accepted. Session 3363. Findings 3362-C13 and C15. Clauses: ISO 32000-2 §7.7.3, §8.11.4.4 Table 103, §12.6.4, §12.7.6.3,
§12.8.2.4 Table 259. Extends ADRs 9971 and 10358.

## Context

A signature may cover named fields. What the update changed of a covered field was looked for in the field, its widget and its
appearance. Three ways to change it were not: a script in an object of its own that the field runs, the configuration that applies a
layer's usage, and a new catalog with another page tree that leaves the field's page out. The last was missed because the pages were
compared only where the catalog's object had changed.

## Decision

1. An object that `/A` or `/AA` of a covered field leads to is the field's: its script calculates or formats the value a person
   reads. In an appearance the same letters are names of resources and states, and are not followed.
2. Where the update changed the way a covered field's layers are applied (`/AS` of the configuration) or a group they name, whether the
   field still shows as signed is undecided, and said as that.
3. The pages of both states are compared whenever the trailer names another catalog or the catalog's object changed. A tree with a page
   that is no reference is not followed, and the answer is again undecided.

## Consequences

A group's own `/Usage` rewritten was reported already, so that half of C13 is refuted.

Tests: `revision::tests::what_a_lock_covers::a_locked_field_whose_script_changed_is_changed`,
`a_locked_field_whose_layers_are_applied_otherwise_is_undecided`, `a_locked_field_whose_page_another_tree_leaves_out_is_changed`.
