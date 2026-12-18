# 8406 — An open choice list shows its rows and highlights its selection

Session 3025. Status: **accepted**. Context: "a choice list displayed open whenever the field is
visible" held back four linked documents (two alone). Page 653's `open="always"` displays the list
"whenever the field is visible", and `multiSelect` too; page 483: "the current selection is
indicated by highlighting that item. If there is no current selection … no items are
highlighted". Page 198: a multiple-selection list binds a data group, and its value "is the
concatenation of the values of all of that node's children, with newlines between them", a value
no item saves not being displayed.

## Decision

1. **The list is the field's text**: each displayed item one row, in the field's font and
   paragraph, from page 758's display items (or `bindItems`' labels), the saved items choosing the
   rows its value selects. The merge now fills a multiple-selection field's value as page 198
   states; it held none before.
2. **`WidgetFrame::selected`** carries each selected row as a rectangle, as wide as the widget's
   margined region and as tall as the line, cut to that region; the host fills it under the text.
3. **Choices**, the pages stating that the list is shown and the selection highlighted and nothing
   of how: a row does not wrap, and a line break inside an item is a space, so each item is one
   row; rows past the region are cut, the list shown scrolled to its top; the highlight is a light
   grey (204 of 255), legible under text of any dark colour. Rich text in an open list stays
   declined by name.
