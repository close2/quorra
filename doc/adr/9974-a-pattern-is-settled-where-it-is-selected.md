# 9974 — A pattern is settled where it is selected, and asked wherever it is painted

Status: accepted. Session 3273. Review 3272 findings C08 to C11. Clauses: ISO 32000-2 §8.5.4, §8.7.2, §8.7.3.1, §8.9.6.2, §8.10.1, §12.5.6.23.
Amends ADRs 3946 and 1363.

## Context

A redaction asks what a pattern shows under the region: a tiling cell's image there is cleared, a shading's located data
destroyed, or the page refused. The walk kept the pattern's name and looked it up at each mark, in the resources and
against the origin of the stream the mark stood in. A form inherits the colour its page selected (§8.10.1), so a mark in a
form was asked about a pattern at another place, or about another pattern. A stencil mask was not asked at all, a stroke
that sets the clip was asked under the clip it was about to set, and a tile too far from the origin was looked for
somewhere else. Each left the covered content in the file with nothing said.

## Decision

1. **`scn` and `SCN` settle the pattern**: the entry their stream's resources hold and the space that stream began in stand in
   the graphics state with the name.
2. **What a mark in a form asks of a pattern the page selected is answered in the page**, whose resources name it, when the walk
   is back there. A cell that asks so is one whose own marks meet the region, since a cell is not rewritten.
3. **A stencil mask painted in a pattern is asked as a path is**, over the box it is placed in, no part of it being certain.
4. **The clip is narrowed after the marks are asked about**, as §8.5.4 orders it.
5. **A tile whose index is past a million is not placed, and refuses the page.** A `/BBox` is read from any two opposite corners.
6. **A stroke cut in a form whose colour an enclosing stream named by a name of its own resources is refused.** The cut is
   written as a fill, and a fill restates the colour by name.

## Not chosen

Adding the page's pattern or colour space to the form's resources for the sixth: the pattern would be placed against the
form's origin and move.

## Consequences

A form that strokes under the region in a colour space only its page names is refused by name where it was written with a
colour that did not resolve. One whose resources hold the same entry under the name is written as before.
