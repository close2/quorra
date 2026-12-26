# 10435 — A value a field says twice is filled in once

Status: accepted. Session 3378. Finding 3375-C04. Clauses: ISO 32000-2 §12.7.4.3 Table 228, §12.7.5.3 Table 231, §12.7.5.4
Table 234, §12.8.2.2.2 Table 257. Extends ADR 10385.

## Context

Filling in a field was four entries: `/V`, `/AP`, `/AS` and `/M`. Two fields have an entry more that the standard then requires. A list
with several items chosen states them in `/I`, and a rich text field its text in `/RV`. Both were changes no level permits.

## Decision

`/I` and `/TI` of a choice field, and `/RV` of a field with the `RichText` flag, are filling in where they came with a `/V` and say what
it says (`revision/filling.rs`): the items `/I` numbers are the ones the value names, by either of an option's two strings, and the
characters of `/RV` are the value's, white space aside. One that names other items or says another text is a change.

At level 3 a rich text may change its style, which is how the widget looks, and not its words. An `/I` that the update left as it stood
beside a new value is no change: "the V entry shall be used" where they differ.

## Consequences

`/I` that changes alone stays a change, though two options of one export value could make it an honest one.

Tests: `what_an_added_object_needs::several_items_chosen_in_a_list_are_a_field_filled_in`,
`a_rich_text_field_filled_in_is_a_field_filled_in`.
