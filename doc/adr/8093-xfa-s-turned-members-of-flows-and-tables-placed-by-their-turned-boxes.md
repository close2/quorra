# 8093 — XFA's turned members of flows and tables, placed by their turned boxes

Session 2986. Status: **accepted**. Context: ADR 8053 (turned containers, placed unturned and drawn
turned), which declined a turned member of a flow by name; ADR 7669 (tables). It reads XFA 3.3
pages 55, 280–282, 286, 291 and 329, and moves no ISO 32000-2 ledger row.

## What the pages state

Page 286: "Flowing layout accommodates rotated containers by using the adjusted axes of the
container to determine layout." Its Example 8.16 turns two vertically growable fields a quarter
in an `lr-tb` subform, and its figure shows them side by side from the content area's top-left
corner, each as wide as it grew tall and as tall as its stated width. Page 55's "Rotating Flowed
Content" sends the reader to page 286. Page 329's table is a flowing layout too: its cells are laid
out "with their natural sizes", each row expanded "to the height of the tallest cell", each column
"to the designated width, or ... the width of the widest cell".

## The construction

- **A member of a flow carries its turn**, as a positioned object does (ADR 8053): it is laid out
  unturned in its own coordinates, its own width still the one its text wraps at, and turned about
  its anchor point. Any point would do — the flow ignores offsets and anchors (page 280), and a
  turn about another point differs only by a move — so the anchor point is kept for one rule.
- **The flow places the turned box.** `Node::footprint` is the box the extent covers under the
  node's own turn; `tb`, `lr-tb` and `rl-tb` read it wherever they read an extent — the line's
  width, the line's height, the next member's place, the alignment across the region — and the
  member is moved so that this box lands where the flow puts it. `Node::moved_by` carries the turn's
  point with the extent, so the box moves rigidly.
- **A table measures and allots the turned box.** A cell's natural size is its footprint, so a cell
  turned a quarter or three quarters gives its row its unturned width and its column its unturned
  height. Its allotment is then a turned box too: its own width is its row's height and its own
  height its columns' width, so that turned it fills its cell (page 329). A row outside a table
  sets its cells side by side by the same box.
- Pagination already reads footprints and moves a turned subtree whole (ADR 8053, page 291); a
  turned flow member is now one of those.

## What is declined, by name

Nothing new. An angle that is not a multiple of 90 stays declined and placed unturned, in a flow as
anywhere (page 732), and a page-aligned leader in such content keeps its margin's grid (ADR 8053).
The page-aligned leader's test of text laid unturned now uses that angle, since a turned member of
a flow is no longer laid unturned.

## Costs

`flow`, `place_flowed`, `row` and the table's measure read `footprint()` instead of `extent`: for an
unturned node they are the same box, so nothing unturned moves. A cell's allotment reads the cell's
`rotate` before it is laid out, which `close` did not need before.
