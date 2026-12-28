# 10814 — A shape on the page is changed by its points

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3459. Clauses: ISO 32000-2 §8.4.3, §8.5.2, §8.5.3, §8.5.4, §8.7.4. Stands on 10810.

## Context

**Elsewhere.** PDF-XChange: *Edit path*, a tab with points and handles, add, bend, close, break apart [X-page]. Foxit: draw, bend, clip, shear, and
shadings with their points [F-manual]. FlexiPDF: a drawn shape becomes a clip [S-clip]. Acrobat: *not found*.

**How it goes wrong.** What looks like one drawing is hundreds of paths; a line is often a thin filled rectangle, and widening it means moving points.

**Better in a specialised tool.** Inkscape and its like, by a wide margin; but they take the page into their own format, layers and colours included
as far as they can [V-inkscape], and text comes back as pieces [U-inkfont].

**Ours.** Paths are cut and closed again by redaction (`crates/pdf-transform/src/redact/paths.rs`), so reading and writing them in place is there.
Nothing in a window.

## Decision

1. **First and enough for most**: a held shape has *line colour, fill, line width, dashes* in the bar, moves, sizes, turns, is deleted (10810). That
   is a changed state before the operator and needs no points.
2. **Double click opens the points** for a path of up to 500 of them: drag a point, drag a handle, Delete takes one out, a click on the line adds one.
   Shift keeps to 15 degrees, snapping as 10833.
3. **A thin rectangle is spoken of as a line** if it is more than twenty times as long as wide: its width is a field, its ends are two points.
4. **New shapes** drawn by a person are annotations (10828) and can be put *into the page* by the switch of 10805. There is one set of drawing tools,
   not two.
5. **Shadings** keep their geometry and move with the shape; their colours can be changed where they have two stops. Meshes are moved, not opened.
6. **For real drawing**: *Edit in…* (10812) hands the held group over as SVG or a one-page PDF and takes back what is saved, as a form in the same
   place.

**Systems.** None.

**Beneath.** 10810. For 6 the page needs to be written as a file of its own (`split.rs`) and read back as a form (10826). **Size:** 1 round for the
first point, 4 for the rest.

**Scope.** As 10810; 6 is near the ratified amendment about content a document already holds, and not covered by it.

**Left to the owner.** Whether points 2 to 5 are wanted at all. We would build 1 and 6 and wait for a wish.

## Not chosen

*A drawing program in the reader.*
