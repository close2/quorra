# 9725 — One nesting count serves the dictionaries and arrays of a property list

Status: accepted. Session 3220. Review 3211 finding I01. Amends the reader ADR 9630 gives a cut to. Clauses: ISO 32000-2
§7.3.6, §7.3.7, §14.6.2; Annex C, which leaves the limit to the processor.

## Context

`inline_dictionary` reads a property list by recursion, bounded at eight levels. An array that is a dictionary's value
started the count again at zero, so `<</A[` repeated never reached the bound: the recursion was as deep as the stream was
long, and a stream of a few hundred compressed bytes overflowed the stack. That ends the process, on the page, in the
walk of a skipped form and in the archive survey alike, and no error handling can answer it.

Past the bound the two halves also resumed at the wrong token. A dictionary was returned with its body unread, and an
array ended at the first `]`, which is an inner one's; what was left reached the operator loop as operands.

## Decision

1. **One count for both constructions** (`INLINE_OBJECT_DEPTH`), handed on by each to the other. The division of a page's
   content (`divide`) already counted this way and now names the same constant.
2. **What is nested past it is stepped over to its own closer**, by a count of its own kind and never by recursion, and
   recorded as `model/content-object-depth` as before.

## Cost

An array directly inside a dictionary is now one level deep rather than none, so nine arrays inside each other in a
property list are cut where eight are read. The standard's own property lists use two levels.

## The other readers of a nested construction

Each either hands its depth on or counts without recursing, so none has the fault: `pdf-syntax`'s object parser (one
`depth` field for both kinds, which `inline_image` uses for its values), the plan's `step_over_dictionary`, the operator
loop's array count, the redactor's `collect_array` and `skip_dictionary`, the CMap reader's array, the converter's
`matching_close`, the Type 1 token list, and the Type 4 function's `compile_block`.

Tests: `pdf-model`'s `hostile_budgets`: `dictionaries_and_arrays_nested_in_turn_are_cut_by_name`; `content::reader`:
`a_property_list_nested_past_the_bound_ends_at_its_own_closer`.
