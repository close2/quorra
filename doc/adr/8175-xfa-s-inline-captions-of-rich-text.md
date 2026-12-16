# 8175 — XFA's inline captions of rich text

Session 2996. Status: **accepted**. Context: ADR 8134 (captions of rich text), which declined an
inline caption of rich text by name. It reads XFA 3.3 pages 643–644, and moves no ISO 32000-2 ledger
row.

## What the pages state

Page 643's `inline`: "The caption appears inline with, and prior to, the text content." Page 644:
"When the caption is placed inline the reserve property is ignored."

## The construction

- **A rich caption is placed inline as a plain one is**: its lines before its last stand above the
  content, `lead` tall, and its last line lies on the content's first baseline, the content's first
  line beginning where it ends, `last` in.
- `rich::Block::last_line` gives the lead and the last line's width between its paragraph's margins;
  `set_lines` sets the block and says how many runs end it and the last line's own baseline, which a
  raised or lowered run's (page 1199) does not state. A plain caption's last line is the runs on its
  lowest baseline (`LastLine::of_plain`), as before.

## What is still declined, by name

An inline caption before a content that is not text, and a caption holding an image, a figure or an
element the `value` grammar does not list (ADR 8134).
