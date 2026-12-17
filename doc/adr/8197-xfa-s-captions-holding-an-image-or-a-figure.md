# 8197 — XFA's captions holding an image or a figure

Session 2999. Status: **accepted**. Context: ADR 8134 (captions of rich text) and ADR 8175 (inline
captions of rich text), which declined a caption holding an image or a figure by name. It reads XFA
3.3 pages 54–55, 643–645 and 1513, and moves no ISO 32000-2 ledger row.

## What the pages state

Page 645: a caption's `value` is "\[a] content element that encloses a single unit of data
content", and the `value` grammar lists `image`, `arc`, `line` and `rectangle` beside the text
elements. Pages 643–644 place the caption "in a rectangular region that spans the height of the
margined nominal extent" (left, right) or its width (top, bottom), `reserve` its width or height,
and an absent `reserve` "just enought to hold the content of the caption". Page 643's `inline`:
"The caption appears inline with, and prior to, the text content." Page 54: an image's `w` and `h`
are mandatory and a processor may default an absent one to 0; page 1513 gives a draw of a figure
no natural size but its stated `w` and `h`. Page 55: clipping when "the container is a caption" is
implementation-defined.

## The construction

- `template::Caption` reads its `value`'s figure and image with the readers a `draw` uses.
- **The caption's region is placed as for text**, and its image or figure fills it less the
  caption's margin: `layout::Node::caption_graphic`, a `CaptionGraphic` of an image (its `aspect`
  maps it there, page 750) or a figure and its region. A caption cannot state `w` or `h`, so its
  image or figure has the natural size 0 that page 54 allows: with no `reserve` its region is the
  caption's margins alone. An `invisible` caption takes its region and draws nothing (page 732).
- `pdf-model` draws it as it draws a draw's, after the node's image and before its figure; a figure
  drawing is one `Painter::figure` for both. A caption's image or figure moves whole with its piece
  when pagination cuts the node, as the node's image does (page 291).

## What is still declined, by name

An inline caption holding an image or a figure: page 643 places text before text and states no
place in a line for either. A caption whose `value` holds an element its grammar does not list now
has its own remark. No document in either census holds a caption of an image or a figure, so the
old decline's wording was checked against no template; the test and a rendered page are the
evidence.
