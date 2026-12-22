# 9638 — A rename reads the objects a file holds

Status: accepted. Session 3193. Review 3167 findings F05 and F18 (its first loop). Clauses: ISO 32000-2 §7.5.5,
§9.8.1. Builds on ADRs 2476, 2487 and 5647.

## Context

After a route renames a descriptor, every other font dictionary that names it must be found (ADR 2476). The walk asked
for each number from 1 to the trailer's `/Size`. That entry is one integer: a file of a few hundred bytes may state
100 000 000 and hold six objects. The direct font dictionaries met on the way were each compared with all those before.

## Decision

- The walk takes the numbers the cross-reference has an entry for. An object with no entry is null (§7.3.10), so a
  number without one names no font.
- Direct dictionaries are told apart by a digest and then by equality, in the collection that already does so for the
  fonts written out (ADR 5647), made generic over what is known of each font.

Tests: `bystanders::the_walk_asks_for_the_objects_the_file_holds_and_not_for_its_size`,
`direct_fonts_are_told_apart_without_comparing_each_with_all`, and the integration test
`a_size_far_past_the_files_objects_costs_a_renaming_conversion_nothing`.
