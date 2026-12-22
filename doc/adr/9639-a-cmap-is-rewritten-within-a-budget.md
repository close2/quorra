# 9639 — A cmap is rewritten subtable by subtable, within a budget

Status: accepted. Session 3193. Review 3167 finding F06. Clause: ISO 32000-2 §9.6.5.4. Builds on ADRs 2723 and
3153.

## Context

A code Annex D encodes twice is given a glyph of its own by rewriting the program's `cmap`. The rewrite built one body
for each encoding record, though the format lets records share a subtable by stating one offset: 65 535 records over a
64 KB subtable asked for 4 GB. Subtables may overlap, and a format 4 subtable's segments may cover the same characters
any number of times.

## Decision

- One body for each distinct offset, and the records that share it in the source share it in the output. A subtable
  named by a Unicode record and by another is two bodies, since only the first is restated.
- The bodies together are held to the source table's length and 8 MiB. A restated subtable is under
  64 KiB, the most its length field states, so subtables that do not overlap reach it only by the hundred.
- The segments read, over all the table's subtables, may cover 16 × 65 536 characters. The bound is on the ranges and
  not on the subtable's stated length: that field is 16 bits wide, large subtables of real fonts overflow it, and
  refusing them for it would refuse programs that draw.
- Past either budget the program is one this rewrite declines, and the font keeps the refusal it had.

Tests: `twin_codes::a_subtable_a_thousand_records_name_is_written_once`,
`overlapping_subtables_past_the_budget_are_declined`,
`segments_covering_the_same_characters_over_and_over_are_declined`.
