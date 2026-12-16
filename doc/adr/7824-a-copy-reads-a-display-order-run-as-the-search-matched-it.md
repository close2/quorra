# 7824 — A copy reads a display-order run as the search matched it

Session 2952, an audit round (review 2368, finding X05). Status: **accepted and built**
(`Order::reading_text` and `units_in_reading_order` in `crates/viewer-core/src/select.rs`;
`Viewer::copied_text` in `viewer/geometry.rs`, used by `copy`; the tests
`select::tests::a_run_stored_in_display_order_is_copied_in_reading_order` and
`copy_and_find_agree::a_word_stored_in_display_order_is_copied_as_it_is_found`). Extends ADR 1465.

## The question

`select::Order` decides, from the glyph boxes, that a right-to-left run was stored in display
order, and `find` matches a typed needle against it spelled as displayed. The copy took the stored
slice, so a person found a word and pasted it backwards.

## The reading

ADR 1465 kept the readback in stored order because a match is a range of it. That reason binds the
search and the selection — `Selected::text` is a slice of the readback (ADR 0257) — and not a copy,
which is a new string. The standard states nothing about copying untagged text stored in display
order; §14.8.2.5.3 reverses a `ReversedChars` show string per code, "the characters as found in the
show string operator".

## The decision, a choice

A copy puts each display-order run in reading order by Unicode Standard Annex #9's rule L2 over the
levels a right-to-left paragraph resolves for it — the rule that spells the needle, applied back —
so a number or Latin word inside the run reads left to right. The units are the page's codes, so a
code reading back as two letters keeps their order. What lies outside a run keeps its place: the
line's paragraph direction is not stated, and `find` admits both for the same reason. The selection
and the search ranges are unchanged.

## What it leaves

Only the page-order copy reads a display-order run in reading order. The logical-order copy takes the
structure's pieces of the stored text (`Viewer::logical_selection`) and does not reorder them; a
tagged page that stores a right-to-left run in display order is a case this decision does not reach.
