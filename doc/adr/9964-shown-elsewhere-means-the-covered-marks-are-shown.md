# 9964 — Shown elsewhere means that the covered marks are shown

Status: accepted. Session 3271. Audit 3270 findings C05 and C06. Clauses: ISO 32000-2 §12.5.6.23, §8.7.3.1. Amends ADR 3946. Decision 3 is amended by
ADR 10538.

## Context

A tiling pattern's cell is one stream, drawn at every tile. A removal does not rewrite it, so where a region covers a tile
the cell's marks can stay only because another tile shows them: they are then content of the page outside the region. ADR
3946 asked for a tile that is clear of every region and that the painted path's box meets. A box that meets a tile by a
hundredth of a point shows none of its marks. The covered marks then stayed in the file, shown nowhere, and nothing was
said. §12.5.6.23 has the content removed.

## Decision

1. **The part of the cell the regions cover is carried to the other tiles, and the cell is kept only where one shows that
   part, clear of every region.** Its own marks are not measured: the box of what the region covers is taken.
2. **What a path shows is what is certain to be painted**: a rectangle whose sides are parallel to the page's, or the
   rectangle a straight stroke covers, inside every rectangle in force as a clip, inside the box of each form and cell it
   is in and inside the page, with an alpha above zero and no soft mask. Of several rectangles in one path, one counts
   where no other can take from it. Everything else, a glyph or a curve or a slanted side, is certain of nothing, and the
   page is refused by name.
3. **The same measure decides whether a kept form is reported.** A form object kept for a placement that the region misses
   is named in the report unless a placement is certain to show it whole.
4. **An image in a cell drawn once is cleared in place only where no other marks of the page show that cell at another
   tile.** They would lose samples that lie outside the region. The page is refused by name.

## Not chosen

Rewriting a cell for a page. It is what would refuse the fewest pages, and it is a construction of its own: the pattern
would be drawn as marks, tile by tile.

Interpreting the cell to find exactly which marks are covered. The box errs only towards refusing.

## Cost

Pages are refused that were redacted before: a patterned area that is not a rectangle, with a region on it. What is not
seen is marks painted later over a tile that counts as showing, and a layer that hides it. Both leave marks in the file
that a reader cannot see, as any page with covered content does.
