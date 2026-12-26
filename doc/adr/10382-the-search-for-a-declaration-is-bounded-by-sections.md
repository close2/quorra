# 10382 — The search for a declaration's update is bounded by the sections it reads

Status: accepted. Session 3363. Finding 3362-C12. Clauses: ISO 32000-2 §7.5.6, §7.12. Amends ADR 10357.

## Context

ADR 10357 opens up to 64 earlier states to find the update that declared an extension. Opening one reads the cross-reference section
of every update before it, and each signature of the file is compared by itself. A file of a thousand updates, a thousand of them
signatures, asked for 64 times what the comparisons themselves read.

## Decision

The states of one search have at most 4096 sections between them, beside the bound of 64. A file of sixty updates is inside it with
every state opened. Past it the declaration is a change, as it is past 64.

## Not chosen

*One walk over all revisions* (`Document::each_revision`). It reads each section once and copies the whole table for each revision,
those before the signature too. That is the same order of work for the files that matter, and a new public method.

## Consequences

A file of some four hundred updates that writes its catalog each time is no longer followed to the declaration after about ten of them.
None of the held signed files has more than 64 updates.

Test: `revision::tests::what_a_change_costs::the_states_a_declaration_is_looked_for_in_are_bounded_by_their_sections`.
