# 9621 — A direct value is remembered by where it is written

Status: accepted. Session 3191. Findings 3184-N01, 3176-S1. Clauses: ISO 32000-2 §7.3.10, §7.8.3, §7.10.4, §9.6.4,
§11.6.5. Builds on ADRs 2528, 3425, 9598.

## Context

Two walks had no end on a graph a file may state.

The validator's reading of the names a page lends (`reach.rs`, ADR 3425) remembered the objects it entered. A
dictionary written directly has no number. A soft mask whose `/G` is a dictionary stating that mask overflowed the
stack, and a Type 3 font written directly, whose `/Resources` object states the same font, was queued for ever.

The redaction's rewriting of a shading's function (`located.rs`) counted the tree to a depth and a number, stopped
counting there, and then built the tree with neither. A stitching function naming itself overflowed the stack.

## Decision

**In the reading of lent names a value is remembered by its place**: the object holding it and the entries that lead
down to it. An indirect value's place is its number. A file writes a finite number of places, so the walk ends, and
two fonts sharing one `/Resources` are still two places, each read. ADR 9598's rule, to remember the array by its
number too, does not serve here: what a dictionary is read for depends on the font or form it was reached from.

**A function tree is built only if it was counted whole.** Past the 4096 functions or the 8 nested stitching functions
this viewer reads, the page is refused by name. The viewer draws no such shading, and its values stand for colours
inside the region, so writing it as it was would leave them in the file unsaid. An array where a function is asked
for is refused for the same reason: a function is a dictionary or a stream, and only a shading's own `/Function` may
be an array of them.

Tests: `a_direct_resource_its_own_objects_lead_back_to_ends_the_exemptions_reading`,
`two_direct_fonts_sharing_one_resources_dictionary_are_both_read`,
`a_function_that_leads_back_to_itself_ends_and_is_refused`.
