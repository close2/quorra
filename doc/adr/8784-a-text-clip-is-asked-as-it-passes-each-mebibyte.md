# 8784 — A text clip is asked of the list bound as it passes each mebibyte

Session 3073. Status: **accepted** and **built**. Context: ISO 32000-2 §9.3.6 Table 104, §9.4.3
Table 107; CLAUDE.md principle 3; review 2498 entry R14 (review 2491's Q01 and Q02 in outline bytes);
ADR 5607. Code: `crates/pdf-model/src/content/list_budget.rs` (`CLIP_SEGMENTS_BETWEEN_ASKS`,
`ListBudget::glyph_due`), `content/text/show.rs` (`glyph_spent_the_list`). Test: `pdf-model`
`syntax_suite` `hostile_budgets::a_text_clip_of_long_outlines_is_asked_of_the_list_bound_within_a_glyph`.

## Context

ADR 5607 built Q01 and Q02 in R14's unit: a show asks the bound every 64 glyphs with the clip under
construction as segment bytes. Between two asks, modes 4 to 7 copy up to 64 whole outlines into the
clip, and one outline may be 10^5 segments, so a show could pass the bound by 64 outlines. R14's test
asks for no more than one.

## Decision

A show also asks when the clip has grown by a mebibyte of `PathCommand`s since the last ask. One
show then passes the bound by at most that mebibyte and one glyph's outline. The cost on an honest
page is one subtraction and comparison per glyph; a clip that reaches the trigger pays one ask per
mebibyte it copied. A clip shorter than at the last ask is a later text object's and restarts the
count.

## Consequences

Planted fixture, one string of 256 codes of a 60 000-segment glyph in mode 7 under the 32 MiB test
bound: see the record for the refusal's charge past the bound before and after.
