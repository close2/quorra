# 8317 — Plain text right to left

Session 3014. Status: **accepted**. Context: ADR 8293 set rich text's direction and left every plain
(non-rich) text — a draw's or field's `text`, a caption — left to right. This reads XFA 3.3 pages
56–62, 282 and 802 again for plain text, and moves no ISO 32000-2 ledger row.

## What the pages state

- Page 57 states the flow-direction rule for "a paragraph", plain or rich: the initial direction
  is the locale's, and the paragraph is divided by UAX #9 into segments of one direction. Page 56
  makes a record end at a line break; page 282 makes an unstated `hAlign` right for right-to-left
  layout; page 58 puts a right-to-left line, and its first-line indent, at the right margin.
- Page 61 reads plain text's tab as a rich tab of one stop (ADR 7869 builds it so, in
  `rich::plain_tabbed`).

## Decision

1. **One resolution for both.** Plain text whose direction is not simply left to right — its
   object's locale flows right to left (ADR 8293's choice of locales), or a character in it resolves
   to a right-to-left level — is measured by `rich::measure_plain`: each U+2029 paragraph's records
   (split at a line feed) become rich records of one span in the object's font, and the paragraph
   goes through the same per-paragraph code as rich text (`rich::Measuring`), so UAX #9's
   resolution, rules L1 and L2, the right margin, page 60's `justify` and the result's setting are
   rich text's, not a copy. The `para` is the paragraph's whole formatting (`Resolved::plain`), its
   unstated alignment page 282's by the same function rich text uses (`para_align`).
2. **Left-to-right plain text is unchanged**, measured and set by the plain path as before:
   `direction::reordered` answers ASCII text in a left-to-right paragraph without a resolution.
3. **A right-to-left line holding a tab stays declined by name**, now for plain text too, with its
   pages: page 61 only says the next stop "could be the next tab stop on the right or the next tab
   stop on the left", and page 802 measures every stop "from the left margin" while the stated
   stops' region for right-to-left text "starts at the right margin"; neither says where the cursor
   stands after the text before a tab or where an aligned group's opposite-direction segments stand
   against the stop. The line is set as a left-to-right one is.
4. Not changed: the subform's `rl-tb` relation for `justify` (page 60, the owner's tiled-flow
   reading) and radix alignment, still declined by name.
