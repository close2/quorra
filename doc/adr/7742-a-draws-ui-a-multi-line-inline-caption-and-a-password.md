# 7742 — A draw's ui, a multi-line inline caption and a password's echo

Session 2942. Status: **accepted**. Context: ADRs 7581 and 7717, `doc/todo/78` section 4b. It reads
XFA 3.3 pages 54, 643–644, 804–805 and 877–878, and moves no ISO 32000-2 ledger row.

- **A `draw`'s `ui`** (page 877: it "merely controls the manner in which the content is
  presented"): `Draw` reads its `ui`'s element, widget and `barcode`. A text widget (`textEdit`,
  `numericEdit`, `dateTimeEdit`) frames the draw's value in its own border and margin, page 54's
  default margin included, exactly as a field's; a `barcode` draws the value as ADR 7741's symbol.
  Every other widget — a check box, a list, an image, a button, a password or a signature over a
  fixed value — is declined by name and the value set as text; what it would show of a fixed value
  is not stated.
- **An `inline` caption of several lines** (page 643: "inline with, and prior to, the text
  content"): its lines before its last stand above the content, which moves down by their height;
  its last line lies on the content's first line's baseline and ends where that line begins, the
  first line indented by the last line's width (page 58's `textIndent`). One before a content that
  is not text stays declined.
- **A password** (page 805): its `passwordChar` — the first character written, `*` where none is —
  once for each character of its value, which is never set itself.

The `signature` widget stays declined by name.
