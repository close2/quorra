# 7798 — XFA's rich text laid out in the positioned and flowed layout

Session 2949. Status: **accepted**. Context: ADR 7581 (`para` and line breaking), ADR 7797 (the
reader), `doc/todo/78` section 4b. It reads XFA 3.3 pages 43–46, 56–61, 182, 217–220, 708 and
chapter 27, and moves no ISO 32000-2 ledger row (Annex K's rows stay `implemented`).

## What is built

- **Where it comes from.** `xfa_form::xml::Tree::markup` keeps each `exData`'s content as its
  packet writes it, because the tree keeps an element's direct character data only and pages 218
  and 220 send a processor to the original XML for the markup. A `draw`'s `exData` of `text/html`
  is `Fixed::Rich(markup)`; a field's is `Container::rich_default`, the default page 182 shows
  where the data does not fill the field (page 45's Example 2.13).
- **What is set** (`layout/rich.rs`): each run in the font its markup computes over the object's
  (pages 43 and 45: the markup takes precedence) — its family list's first name as the typeface,
  its size, weight above 500 as bold, italic, colour; each paragraph by its `text-align`, margins,
  `text-indent` and `line-height`, the `para`'s where it states none, `text-valign` on the body;
  page 61's greater of one paragraph's space below and the next one's above between them, a
  paragraph's `margin-bottom` and `margin-top` being those spaces; a line as tall as its tallest run
  or the line height, the baseline its tallest descent above the bottom (ADR 7581).
- **Line breaking** is ADR 7581's one algorithm (`text::break_measured`), each byte range measured
  in its run's font, so a larger word moves to the next line where smaller text would have fitted.
- **Declined by name**, not drawn as plain text: a decoration, a raised or lowered run, spaced,
  scaled or stretched glyphs, pair kerning, a tab or tab stops, a list, a justified rich line, a
  property chapter 27 names that the reader does not carry out, an attribute read as absent, markup
  that is not well formed, an `exData` of another content type in a field, and rich text a field
  takes from its data (pages 218–219: the merge keeps the data's plain characters only).

## The choices, each a choice

- **Margins add.** A CSS margin is a box inside the body's, and the `para`'s margins are the
  container's: the three add. Page 45 makes the markup override what the container states; it does
  not say a paragraph's margin replaces the container's.
- **A stated zero is not told from an absent value** for `text-indent` and the vertical margins:
  the reader computes both to zero, so a zero leaves the `para`'s value.
- **The family list's first name is the typeface**, as a `font`'s `typeface` is one name; the host
  decides the face as it does for every typeface (page 58).
- **`line-height` keeps page 61's rule** — the greater of the font's and the stated — rather than
  CSS's exact distance; chapter 27's *Line Spacing* (page 1191) derives it from the tallest thing
  on the line where none is stated, which agrees.
