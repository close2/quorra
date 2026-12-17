# 8278 — Rich text justified, and lists laid out

Session 3009. Status: **accepted**. Context: ADR 7798's rich text layout declined a justified
paragraph (page 1190) and a list (page 1209) by name. This reads XFA 3.3 pages 59–60, 1190 and
1209–1219, and moves no ISO 32000-2 ledger row.

## What the pages state

- Page 1190: chapter 27's `text-align` takes `justify` and `justify-all`, the latter "expressing
  that all lines of the paragraph including the last line shall be justified". Page 59
  (`justifyAll`): "blank regions are inserted between layout units, one per breaking whitespace
  character in the original text, sized, until the line fills the region from left to right";
  page 60 (`justify`): "All lines are justified except the last one in the paragraph."
- Page 1218, *List Layout*: the single list indent is 0.5 in and the tag gap 6 pt; "List content
  then starts at a position calculated as the sum of the left margin plus the list indent. Both
  list item and non-list-item content align at this position"; the tag is right aligned the tag
  gap short of it, and "can grow to the left". Page 1217: an item outside any list has "minimal
  list indent". Page 1219: right-to-left layout mirrors all of it.

## Decision

1. **Justified rich lines are spread as plain text's are** (`layout/rich.rs`): a line's units
   (`text::unit_bounds`, UAX #14's) are joined wherever no white space lies between them, each unit
   keeps its runs together, and each breaking white-space character between units becomes one
   blank region of one size. The white space is replaced, not drawn, and so is any underline it
   would carry: page 59 inserts "blank regions" "instead of incorporating the supplied white space
   characters". A line that holds a tab is set from its margin (ADR 7869), and a line too full to
   spread sets at the left, as plain text's does.
2. **The last line** `justify` leaves is the paragraph's (`p`'s) last line that holds text, so that
   the empty record after a closing `br` (Example 27.3) is not it; a line ending at an inner `br`
   is spread, as page 60's plain-text paragraph spreads every line but its last. A choice where
   CSS2 and the pages say no more.
3. **Lists**: a paragraph's left edge moves by its nesting level times 36 pt (minimal: its tag's
   width and the gap), its tag drawn on its first line in its own style, right edge 6 pt short of
   the content, and the first line as tall as the tag needs. A list's own margins become the box
   of every paragraph inside it (`rich_text/markup.rs`), which Example 27.34's `margin-left` on an
   `ol` requires; CSS margins are not inherited, so the markup carried them to text directly in
   the list alone. The tags' characters are the markup reader's (ADR 7798's census, page 1212); a
   `list-style-type:none` tag draws nothing.
4. **Not built**: page 1219's right-to-left mirroring. The rich text layout sets every line left
   to right, page 60's right-to-left `justify` included; it is the layout's direction, not a
   list's, that is unread.
