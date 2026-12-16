# 7869 — XFA's tabs set at their stops, and a predefined pattern read as its alternatives

Session 2958. Status: **accepted**. Context: ADR 7798 (rich text laid out), ADR 7845 (decorations
and embedded fields), ADRs 1660, 1679 and 1722 (a field appearance's tabs and leaders), ADR 2434
(picture clauses). It reads XFA 3.3 pages 61–65, 155–158, 222, 527, 802, 955, 1155–1156, 1177–1178
and 1205–1208, and moves no ISO 32000-2 ledger row.

## Tabs in rich text (pages 61–65, 802, 1205–1208)

- **What the clauses state.** Chapter 27's `xfa-tab-count` advances "by a specific number of
  tab-stops relative to the current position" (page 1206); `tab-interval` sets default stops at
  "every multiple of the specified measurement value", "in effect only beyond the positions
  specified by" `tab-stops` (page 1205); `xfa-tab-stops` has `tabStops`'s grammar (page 1208), whose
  stops are left, right, centre, decimal, `before` and `after` (pages 62 and 802), each with an
  optional leader (page 63). "The cursor position starts at the left margin ... a br element
  restarts the cursor position at the left margin" (page 1207). `para`'s `tabDefault` and
  `tabStops` are the container-level counterparts (pages 61 and 1206), read now by `Para`.
- **What is built** (`xfa_form::layout::tabs`, `layout::rich::tabbed`). The markup's stops and
  interval where it states them, the `para`'s otherwise (page 45). Each tab advances its count of
  stops from where the text has reached; the text after it is placed by the stop's alignment — a
  decimal stop puts the radix character's left edge at the stop ("left-aligned with the tab stop
  position", page 1207) and the right edge of text without one; the room crossed is filled with
  the stop's dots or content, whole repetitions on the margin's grid (ADR 1722), dots drawn as the
  font's full stop, which page 63 permits ("free to draw the rule graphically or using text").
  This layout sets text left to right, so `after` and every default stop are left stops and
  `before` a right one (pages 61 and 802).
- **Declined by name**: a rule leader, drawn "in the current text color" (page 63) — a line the
  layout's runs of characters do not carry; its room is left blank and the text still reaches its
  stop. A `tabStops` leader aligned to the page, laid on the margin's grid instead and said.

## The choices, each a choice

- **No stop beyond, no advance.** Where no stop lies beyond the text, the tab advances by nothing:
  page 61 sets no default stops where nothing declares one, and a field's appearance reads it the
  same way (ADR 1679).
- **Never set back.** Text a right, centre or decimal stop would place over what precedes it starts
  where that ends; chapter 2 does not say what a stop too near the text before it does.
- **A tab whose text cannot start on its line breaks before it.** Where the first unit after a tab
  would pass the room, the line breaks and the text starts at the margin, rather than its unit
  being split at the stop; text after a tab that passes the room otherwise breaks as any record.
- **A line that holds a tab is set from its margin** whatever the paragraph's `text-align`: its
  stops are distances from that margin, and aligning the line would move the text off them.
- **The radix** is the decimal symbol of the locale the object's container states, or of the
  prevailing one (page 62: "“.” or “,” depending upon the locale"); page 1207 makes the choice
  implementation-defined for rich text, and a `draw` takes the prevailing locale's.

## A predefined pattern of alternatives (pages 955, 1155–1156)

- **The cause.** A `localeSet`'s pattern is "the format of a number pattern" (page 955), a picture
  clause, and page 1155 lets a picture clause be "picture-clause|picture-clause": an en_US currency
  pattern is `$z,zz9.99|($z,zz9.99)`. The reader read a predefined clause's body as one clause,
  so `num.currency{}` was refused on its `|` and the field shown unformatted.
- **The fix.** A predefined clause that stands alone in its alternative is replaced by its
  pattern's alternatives, each read in the clause's category and locale; `num.integer{}` takes each
  alternative's integer part — the radix and the fraction digits after it removed, a closing
  bracket kept (page 1156). A pattern of alternatives beside literals or other clauses has no one
  reading as a sequence and stays refused by name.
- **The fixture** round 2955 left as a date is page 222's Example 5.9 again, its picture
  `s$zz,zz9.99`. It was refused for want of a `localeSet` (page 158 has a form carry its locales
  resolved), not by the picture reader: the test now states en_US's symbols.

## Left

Plain text's tab (page 61, U+0009 against `para`'s stops), on the same `tabs` module; a rule leader;
UAX #14 beyond LB18.
