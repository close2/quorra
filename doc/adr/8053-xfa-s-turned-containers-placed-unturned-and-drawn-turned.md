# 8053 — XFA's turned containers: placed unturned, drawn turned, paginated where they lie

Session 2981. Status: **accepted**. Context: ADR 8013 (the page-aligned leader, which declined
rotated text), ADR 4278 (the layout's tree of absolute nodes), ADR 7605 (pagination's galley). It
reads XFA 3.3 pages 55–56, 267, 286, 291, 732 and 1510, and page 65's rotated leader; it moves no
ISO 32000-2 ledger row.

## What the pages state

Page 732's `rotate` "[c]auses the object to be rotated about its anchor point by the specified
angle. The angle is measured in degrees counter-clockwise with respect to the default position. The
value must be a positive or negative multiple of 90", in the direction of "positive angles in
PostScript, PDF, and PCL". Page 55: "Container elements may be rotated about their anchor point",
and Example 2.15, "A field rotated 90 degrees rotates its contents". Page 56: a container positions
or flows its content "using its own coordinate space". Page 286: "Flowing layout accommodates rotated
containers by using the adjusted axes of the container". Page 291: "Text within rotated containers
cannot be split". Page 65: rotated text's page-aligned leader "aligns with the edge that corresponds.
For example if the text is rotated so that right becomes top, then the leader is aligned as though
it starts at the top of the page."

## The construction

- **Placed unturned, turned as drawn.** Each `layout::Node` gains `turn: Option<Turn>` — its own
  quarter turns and the anchor point, in the coordinates of its extent, which every move carries.
  Its extent, content, text, widget and image stay where an unturned object would put them;
  `Page::matrix` composes the node's turn with each ancestor's, inward first, into a `Matrix` on
  the page's coordinates. Page 56's "own coordinate space" is exactly this: a member of a turned
  container is placed in that container's unturned space, and turns with it.
- **The direction** is counterclockwise as the page is seen, with y down (page 267): a quarter turn
  takes a point right of the anchor to one above it.
- **The parent sees the turned box.** A positioned parent's content is the box its members'
  nominal extents fill (pages 264 and 277): a turned member's is its turned footprint.
- **Pagination by footprint.** The galley holds each node's footprint and, for a node that is
  turned or lies in one that is, the outermost turned node it lies in. Cuts, adhesion, overflow,
  break positions and band assignment read footprints; every node of a turned subtree is whole
  (page 291), goes to the first band its outermost turned node's footprint reaches, and is moved
  uncut. Without this, a turned object whose unturned extent fits above a cut while its turned
  footprint crosses it would be left on the page it overhangs.
- **The host** (`pdf_model::xfa::generated`) maps each node's matrix into user space — out of the
  y-up list, turned, back — and draws every command of the node, its border, fill, figure, widget,
  image, barcode, glyphs and decoration bars, under it.
- **The page-aligned leader** (ADR 8013's decline) now takes the corresponding edge: the page edge
  the text's own x axis points toward under its matrix, crossed by the line at one own x, which is
  the grid's origin. Built for every quarter turn, page 65's "right becomes top" one of them.

## What is declined, by name

- **A turned member of a flow** (page 286's adjusted axes) keeps its existing decline and carries
  no turn: it is placed and drawn unturned, never drawn turned where it was placed unturned.
  Building it touches the flow, the table rows and the paginated root's galley together, and the
  census holds no such member outside a table row.
- **An angle that is not a multiple of 90**, which page 732 does not allow: "is rotated by an angle
  that is not a multiple of 90 degrees, which page 732 requires; it is placed unturned".
- **A page-aligned leader in text laid unturned** against its stated `rotate` (either case above)
  keeps its margin's grid, declined as before under a message that now says "laid unturned".

A turned object taller than the content area it moves to is placed whole past its end. Page 291
forbids the cut, and this is what an unturned widget already does there.

## Costs

`Node` and `drawing::node` change shape: every struct literal names `turn`, and `drawing::node`
takes the node's transform. A leader or trailer piece's nodes now move by `Node::moved_by`, which
moves widgets, images and barcodes with the rest: the hand-written shift there moved only the
extent, content and text.
