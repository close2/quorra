# 8293 — Rich text right to left

Session 3011. Status: **accepted**. Context: ADR 8278 set justified rich text and lists, and every
rich line left to right. This reads XFA 3.3 pages 56–60, 153, 281–282, 1209 and 1215–1219 with
Unicode Standard Annex #9, and moves no ISO 32000-2 ledger row.

## What the pages state

- Page 57: "The initial flow direction depends on the locale", and inside a paragraph "the text
  layout engine divides the paragraph into segments, such that within each segment the flow is all
  in one direction", by UAX #9. Page 58: a line "starts at either the left or right margin, depending
  upon the direction of flow"; "The first line indent is at the left for left-to-right text flow or
  at the right for right-to-left text flow"; then "the layout units within the line are reordered in
  accordance with the direction of the segment in which each is embedded".
- Page 60 (`justify`): the last line "is left aligned if the initial flow direction of the line is
  left to right and right aligned if the initial flow direction is right to left". Page 282: an
  unstated `hAlign` "takes the default value which is left for Left-To-Right layout and right for
  Right-To-Left layout", and a draw or field flows right to left where "the locale property of the
  draw or field names a locale in which text normally flows right-to-left".
- Page 1219: "the direction is determined from the container's locale"; "List content is placed at
  a position measured as the sum of the right margin plus the list indent. The item gap is measured
  to the right of list content and the item tag is left-aligned at that position."
- Chapter 27 adds no direction property; page 1188's note says flow direction is "invisible to rich
  text markup".

## Decision

1. **Direction** (`layout/direction.rs`): the object's locale — a draw's own, else its container's
   (page 153; `Draw` now reads `locale`), else the prevailing one. **Which locales flow right to left
   is a choice**: the pages name none. A script subtag decides where stated (Arab, Hebr, Syrc, Thaa,
   Nkoo, Adlm, Rohg, Mand, Samr); otherwise the languages CLDR gives `characterOrder` right-to-left,
   with `iw` and `ji`. The paragraph level is the locale's, handed to UAX #9 by HL1, not found by P2.
2. **Resolution** is `unicode-bidi` (ADR 1413's crate, already linked wherever `xfa-form` is; it
   names no PDF type, so A1607's boundary holds). A `p` is resolved whole, its `br` records joined by
   U+2028 (white space, as a line break is). Lines are broken in stored order; rule L1 is applied per
   line here, and rule L2 over the line's runs cut at level changes, blank regions of a spread line
   moving with the white space they replace (level carried per unit).
3. **The host draws a right-to-left run** (`TextRun::right_to_left`): text kept in stored order, drawn
   last character first, each by `pdf_font::shaping::mirrored` (rule L4). Arabic joining is not done
   by `pdf-model`'s XFA conversion: a shaped face's `GSUB` is not read there.
4. **Alignment**: a stated `left`/`right`/`center` is kept; unstated is right (page 282); an unspread
   `justify` line (the last, or one too full) starts at the right margin (pages 58 and 60).
5. **Lists** mirror as page 1219 states, the tag ordered by UAX #9 in a right-to-left paragraph of
   its own ("1." shows its digit right of the period).
6. **Not built, declined by name**: a line holding a tab in a paragraph that resolves anything right
   to left (pages 61–62's before/after stops); it is set from the left margin in stored order. Plain
   (non-rich) text and the subform's `rl-tb` relation (page 60's "relative to the containing
   subform's layout attribute", the tiled-flow reading the owner holds) are unchanged.
