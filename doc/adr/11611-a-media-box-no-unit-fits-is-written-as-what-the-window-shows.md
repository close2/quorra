# 11611 — A media box no unit fits is written as what the window shows

Status: accepted, 2027-01-01. Built in `larger_units.rs`. Extends ADR 2888 and ADR 3142. Clauses:
ISO 32000-2 §§7.7.3.3, 8.3.2.3 and 14.11.2.1; ISO 19005-2 section 6.1.13. Tests: `tests/archive/finer_remedies.rs`.

## The problem

ADR 2888 counts a page past 14 400 units in units twice, four or eight times as large. A page 14 402 units wide with a crop
box 4 wide fits none of those: halved, the crop box is 2, under the least of 3. And a page with an annotation or a pattern is not counted
anew at all, since their coordinates would keep the old units.

## What can be done, by what each costs

1. **Another unit than a power of two.** Nothing is lost. The boxes are no longer the producer's digits with the exponent
   moved, but a decimal is written exactly where the scale has few digits.
2. **The media box written as the crop box.** §14.11.2.1 clips the page to the crop box, so the window and a print of the page show the
   same. What goes is the statement of a larger sheet, and the margin for a process that ignores the crop box.
3. Restate every annotation, pattern, bead and destination in the new units. Loses nothing, and edits many objects of the producer's.
4. Tile the page into several. That composes pages nobody produced (ADR 0816).
5. A picture of the page, which loses its text.

## Decision

The first wherever the range admits any unit, by the decimal with the fewest digits; then the second, at the loss
`page-boundary`, which both as-shown and at-least-a-scan take and no other shipped profile does. A box inside the media box is written as its intersection with the new one. The report
names each box whose rectangle moved, before and after.

A page with no crop box narrower than its media box, or one past the range itself, stays refused by name.

## Not built

The third.
