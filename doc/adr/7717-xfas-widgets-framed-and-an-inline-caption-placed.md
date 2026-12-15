# 7717 — XFA's widgets framed, check boxes drawn, and an inline caption placed

Session 2939. Status: **accepted**. Context: ADRs 4294, 4409, 7581 and 7685, `doc/todo/78` section
4b's drawing slice. It reads XFA 3.3 pages 38, 53–54, 58, 643–644, 650–651, 653, 759 and 877–878,
and moves no ISO 32000-2 ledger row (Annex K's rows stay `implemented`; the layout and its
conversion are in none of them).

## What is built

- **The template** (`xfa_form::template::drawing::widget`) reads the widget a `ui` holds — its own
  `border` and `margin`, and whether that `margin` states no inset — and a `checkButton`'s
  `shape` and `mark` beside its `size`. `Container::widget`.
- **The layout** gives a field's node a `WidgetFrame`: the region the widget fills (the content
  region less the caption's, page 53), its border, and a `CheckBox`. The widget's margin insets
  the value and adds to the natural size (pages 53–54); a text widget in a border whose `margin`
  states no inset takes twice each side's thickness and the font's descent on top (page 54). A
  check box is asserted where the value is the first `items` value, the on value (page 759).
- **The conversion** draws the widget's border about that region after the field's border and
  before the value (page 38: the widget draws on top of the border), then the check box.
- **An inline caption** (page 643, "inline with, and prior to, the text content") of one line takes
  no region — page 644 ignores its `reserve` — and is set before the content's first line, on its
  baseline; the content's first line is indented by the caption's width, the indent page 58 gives
  `textIndent`. A caption of more than one line, or one before a content that is not text, stays
  declined by name.

## Choices where the pages state nothing (CLAUDE.md principle 5)

Page 651 says the marks' descriptions "are deliberately vague to allow latitude for the
application".

1. **Where a check box lies** in a widget larger than it: placed by the field's `hAlign` and
   `vAlign` (pages 59–60), the alignment its value would take; the pages say nothing.
2. **The outline**: the defaults' edge, half a point of solid black (page 687), stroked inside the
   `size` square so that it fits the extent `size` names, as page 38 fits a border's stroke.
3. **The mark**: in the outline's square inset by a fifth of `size`, in the field's font colour
   (page 651 imagines a circle "taken from a font"); a cross and a check stroked a tenth of `size`
   wide with round ends, a circle, square, diamond and five-pointed star filled.
4. **A check box with no `items`**: page 759 states the off and neutral defaults and not the on
   value, so such a box is drawn unasserted and declined by name where its value is not empty.
5. **A choice list displayed open** (`always`, `multiSelect`, page 653) is drawn closed — its value
   alone — and said to be; what an open list looks like on a page is not stated.

## What is left

A `draw`'s `ui` (page 877 lists it) is not framed; a barcode's drawing (`xfa-barcode`), a
signature widget and a password's obscured value stay declined by name.
