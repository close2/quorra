# 7685 — XFA's borders, fills and figures drawn

Session 2935. Status: **accepted**. Context: ADRs 4294 (the layout tree becomes a display list),
7613 (pagination's cuts) and 7669, `doc/todo/78` section 4b's drawing slice. It reads XFA 3.3 pages
37–39, 50, 232, 597–598, 604–605, 629–631, 655–656, 663–665, 687–689, 734–735, 768–771, 806–807,
820, 824, 836 and 839, and moves no ISO 32000-2 ledger row (Annex K's rows stay `implemented`; the
layout and its conversion are in none of them).

## What is built

- **The template** (`xfa_form::template::drawing`) reads a `border`'s edges, corners, `hand`,
  `break`, `margin`, `presence` and `fill`; each `edge`'s and `corner`'s thickness, stroke, colour,
  presence, cap, join, radius and inversion; a `fill`'s colour and its one type element with that
  element's own colour and type or rate; a `draw`'s `line`, `rectangle` or `arc`. An omitted
  property takes its default (page 598); a value no grammar lists is noted (`Noted::AttributeUnusable`).
- **The layout** carries each node's border and figure, and where pagination cut it: `Node::cut`,
  set by `cut_to` when a piece's extent was clipped at the band's top or bottom (page 629 needs it).
- **The conversion** (`pdf_model::xfa::generated::drawing`) draws, for every visible node and
  before its text, the border's fill and then its edges and corners, then a draw's figure. The
  module comment states every rule with its page.

## Where the pages disagree with each other

- **An absent fill.** Page 39 says an omitted or empty `fill` is "a solid white fill"; page 734,
  the element's own entry, says that without a fill element the object is drawn with no fill at all. Page 734 is taken: it is the property's definition, and the two agree on the empty `fill`
  (white, page 734's second paragraph). A white rectangle under every bordered object would also
  hide a page area's background that page 288 draws first.
- **The thickness's side.** Page 38 says a border's stroke grows "toward the inside", so that it
  fits the nominal extent; page 629's `hand`, default `even`, centres it. `hand` is the attribute
  that decides it and is read; page 38's sentence is what `right` does, and a template that wants
  it states `right`.
- **`break`'s spelling.** Page 629's grammar writes `close`, its paragraph `closed`; both read as
  the default.

## Choices where the pages state nothing (CLAUDE.md principle 5)

Each is the module comment's, repeated here with its reason.

1. **Dash lengths** — pages 665 and 689 name shapes. A dash three units, a gap two, a dot round and
   a unit across; the unit the thickness or one point, so a hairline's dashes are visible.
2. **3-D shades** — pages 665 and 689 say what the stroke appears to do. Light from the top left;
   the dark shade halfway to black, the light one halfway to white; `lowered`/`raised` shade a
   closed outline by side, `etched`/`embossed` by the two halves of the thickness; a line and an
   arc enclose nothing, so `lowered` is drawn as `etched` and `raised` as `embossed`; a corner takes
   the shade of the side before it.
3. **A pattern's interval** — page 806: application-defined. Half-point strokes four points apart;
   at most 4 096 strokes a direction, the interval widened past that so a hostile `medium` cannot
   grow the list without bound.
4. **A stipple** — page 839 gives the rate as the stipple colour's share of the blend and states no
   dot arrangement: the blend is drawn as its average colour.
5. **A radial fill's extent** — "the outer edges" (page 820): the ellipse the region bounds, meeting
   each side's middle, the end colour continuing to the corners.
6. **A circular arc** — page 604 says the radius "is equal to the smaller dimension of the content
   region", which would draw a circle twice the region's size. Read as the circle that dimension
   across; this is a reading of a defective sentence, not a match with anyone, and a template that
   draws past its region would show it.
7. **An arc's fill** — the region the arc and its chord enclose, as §8.5.3.3 closes an open path to
   fill it; page 604 states only "the region enclosed by an object".
8. **A rectangle with no edge** — drawn with the defaults' edge (page 598); page 38's "not rendered"
   is stated for a border.
9. **Colours a type element leaves unstated** — `linear`, `radial`, `pattern` and `stipple` give
   their `color` no default (page 656 leaves it to the context): black, the default pages 663 and
   687 give an edge and a corner.
10. **Corners where thicknesses differ** — each edge and corner is placed by its own thickness and
    `hand`; where an edge and its corner differ in thickness their strokes meet at the corner's trim
    point without blending.

## What is left

A widget's own border (a `textEdit`'s, a `checkButton`'s, page 629's list) belongs to each `ui`'s
drawing, next in section 4b with captions' placement on the page, images and barcodes.
