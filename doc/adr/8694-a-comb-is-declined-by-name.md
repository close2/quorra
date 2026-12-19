# 8694 — A comb is declined by name

Session 3062. Status: **accepted**. Context: ADR 8693 lets a prototype reference pass through a `proto`, and
`xfa_bug1721600` then generated its page one with Designer's `a_Date_Field` style inherited: a `dateTimeEdit` stating
`<comb numberOfCells="8"/>`. Nothing in `xfa_form` read a `comb`, so its merged value was set as one line of text across
the cells and over the next column — silently, where the form specifies something else.

## What the pages state

- Page 657, the `comb` element: "An element that causes a field to be presented with vertical lines between the
  character positions"; "Each tine of the comb is the full height of the field. Each tine's color and width is that
  defined for the widget border's third (bottom) edge"; `numberOfCells` "Specifies the number of character positions
  available for input or display", falling back on the `text` element's `maxChars`, else one cell.
- Page 657: "When merging with data from an XML data document the data may exceed the number of cells and/or
  characters allotted. In this case the data is preserved at the cost of a less than optimal appearance. For example if
  the form is being printed the excess data may overprint other text in the direction of text flow." So an overrun is
  the form's own appearance; what this layout gets wrong is the placement, one character to a cell, and the tines.
- Page 488: a date-time widget's comb "is part of" its right-handed border.

## Decision

`Widget::comb` records whether a text widget states a `comb`. A field or a draw with one is declined by name
(`layout::COMB`), as every construction this layout does not place is (ADR 8447's rule: said, never drawn wrong
silently), and a value it holds is still set as a line of text for whoever draws the generated page regardless. An empty
comb is declined too: it presents no character, but its tines are part of what page 657 says it shows, and none is
drawn. `xfa_bug1716816` draws lines of its own where its comb's tines fall, which hides the omission on that form and
says nothing about the next.

Building the comb itself — the cells from `numberOfCells` or `maxChars`, a combining character sharing its base's cell,
the tines from the bottom edge — is the next slice for the forms it holds (`doc/todo/78`).
