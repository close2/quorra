# 8134 — XFA's captions of rich text, set in the caption's region

Session 2991. Status: **accepted**. Context: ADR 7798 (rich text laid out) and the caption's region
(pages 643–644), which declined every caption whose content is not plain text by one sentence. It
reads XFA 3.3 pages 43, 45, 643–644 and 708, and moves no ISO 32000-2 ledger row.

## What the pages state

Page 643 gives `caption` a `font`, a `para` and a `value`, "A content element that encloses a single
unit of data content". Page 708's `exData` of `text/html` is rich text, and pages 43 and 45 make
its markup's formatting take precedence over the containing element's `font` and `para`. Page 644
places the caption's region left, right, above or below the content, `reserve` wide or tall, or just
large enough for the caption where `reserve` is absent; an `inline` caption takes no region and
precedes the text content on its first line.

## The construction

- **A caption's rich text is read and measured as a draw's is**, over the caption's own `font` and
  `para`: `rich::read` with the caption's font, `measure_rich` with it and the caption's para, its
  lines broken at the region's width less the caption's margins, as plain caption text is. What the
  markup states and the layout does not set is declined by name under the object's name.
- **Its block is set in the caption's region** by the rich block's own `set`, so `text-valign` or
  the caption's `vAlign` places it, and each run keeps its font, decoration and rise (ADR 8133).
- `Captioned` holds the caption's text as `Measured`, plain or rich, as an object's content is held.

## What is declined, by name

- An **inline caption of rich text**: its earlier lines stand above the content and its last ends
  where the content's first line begins (page 643), which this layout sets from a plain block's
  lines; a rich one is declined by name and not drawn.
- A caption holding an **image, a figure or an element the `value` grammar does not list**, now by a
  sentence of its own.

## Costs

`measure_rich` takes the font it measures over, since a caption's is not its object's.
