# 8749 — A comb places one character to a cell, between its border's tines

Session 3069. Status: **accepted**. Supersedes ADR 8694, which declined every comb by name until this slice.

## What the pages state

- Page 657, the `comb` element: "An element that causes a field to be presented with vertical lines between the
  character positions." "Comb fields must be single-line fields and do not support scrolling." "Each tine of the comb is
  the full height of the field. Each tine's color and width is that defined for the widget border's third (bottom)
  edge." "Rich text is not supported in comb fields."
- Page 657, `numberOfCells`: "When the value is 0 the XFA processor falls back upon the maxChars property of the
  associated text element. If that is also 0 or unspecified then the XFA processor draws one cell." "In languages using
  accents or other combining characters the combining characters count as characters but do not contribute to the cell
  count." Page 863 gives `maxChars` the grammar "0 | integer".
- Page 657: data longer than the cells "is preserved at the cost of a less than optimal appearance. For example if the
  form is being printed the excess data may overprint other text in the direction of text flow."
- Page 488: "In order to use a comb the widget must also be instructed to draw a right-handed (inside) border, because
  the comb is part of this border."

## Decision

`template::Comb` holds the resolved cell count: `numberOfCells`, else the container's `text` value's `maxChars` (read only
where a comb is stated, so no other form gains a note), else one. The layout carries it to `WidgetFrame::comb`
(`CombFrame`), whose cells divide the widget's region — the region its border is drawn about — into equal widths, and
`WidgetFrame::tines` says where the tines stand. The drawing strokes each tine across the region's full height with the
widget border's bottom edge, centred on the cell boundary and butt-ended so that it is exactly the field's height.

The value is one line: each character centred in a cell, a combining character (`LB9`'s `CM` or `ZWJ`, the class the
layout already keeps with its base) in its base's cell, on the baseline the plain setting gives its first line; extra
characters take further cells of the same width past the right edge, page 657's overprint.

**Choices where the standard is silent**, each named in the code:

1. **Where fewer characters than cells lie, and what `hAlign` does under a comb.** Page 657 states neither. The paragraph's
   `hAlign` places the run of filled cells: `right` against the last cell, `center` in the middle (the odd cell to the
   right), anything else from the first. The paragraph's margins and indent do not move the cells, which are the widget's.
2. **A comb whose widget draws no border.** Page 488 makes the comb part of the border, so no border drawn — none stated,
   one hidden, or one with no edge (page 38) — draws no tine; the characters are still placed in the cells, which page 657
   ties to the comb, not to its lines.
3. **Rich text or text that is not simply left to right.** Page 657 does not support rich text in a comb, and this layout
   does not order cells right to left; such a value is declined by name (`COMB_UNSET`) and set as a line, the tines drawn.

## Cost

A value's characters are positioned one by one, so a host shapes each alone: a cursive script loses its joins across
cells, which a comb's cells break anyway.
