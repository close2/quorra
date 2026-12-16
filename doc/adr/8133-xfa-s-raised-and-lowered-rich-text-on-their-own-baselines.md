# 8133 — XFA's raised and lowered rich text, each run on its own baseline

Session 2991. Status: **accepted**. Context: ADR 7798 (rich text laid out), which declined a raised
or lowered run by name. It reads XFA 3.3 pages 1191, 1199, 1204 and 1205, and moves no ISO 32000-2
ledger row.

## What the pages state

Page 1199's *Baseline Adjustment*: "A region of text may have its baseline position raised or
lowered within a line of text via the use of the \[CSS2] vertical-align style attribute. The font
size of the text is not affected." A measurement raises "for a positive measurement or lowered for
a negative measurement in relation to the calculated baseline for the surrounding line of text";
`baseline` and zero leave the run on that baseline. Pages 1204 and 1205 move the baseline of `sub`
and `sup` by 15% and 31% of the font height and set 66% of it, which the reader already carried in
`Character::rise`. Page 1191: "By default, line-spacing is derived from the tallest object on any
given line."

## The construction

- **Each run carries its rise.** A record's span, and so each segment of a line, holds the
  measurement in points, resolved against the containing element's size as the run's own size is.
  A leader's segment holds zero: page 63 sets a leader on the line's baseline.
- **The line makes room for it.** A run reaches as far above the line's baseline as its font's
  ascent plus its rise, and as far below as its descent less its rise; the line's metrics are the
  greatest of those, which is the "tallest object" of page 1191 read as the extent each object
  covers. A stated `line-height` still takes the greater of itself and that height (page 61).
- **The host draws it where it lies.** `TextRun::baseline` is the run's own: the line's baseline
  less the rise, since the page's y runs downward. Its decoration lies on that baseline (page 1208).

## What is declined, by name

Nothing new; the decline "raises or lowers rich text" is gone. A rise that a container's `font`
states (`baselineShift`, page 57) is plain text's and is not read by this layout.

## Costs

One field on `Span` and `Segment`, and the line's metrics are built from each segment's shifted
reach instead of its font's alone; a line with no raised run measures as before.
