# 10047 — A mask past the raster budget is drawn in bands

Status: accepted. Session 3287. Review 3174 finding H10. Clauses: ISO 32000-2 §11.5.3; ECMA-388 sections 13.4.1, 13.8. Extends ADRs 4927 and 4999.

## Context

ADR 4999 draws a region past the job's budget in bands. A luminosity mask, or one with a transfer function, is an image of the
mask's values (ADR 4927), and it was drawn whole. A mask over an A0 page at 600 dots an inch took 2.2 GB, where the same page
as a region would have been drawn within the budget.

## Decision

**Past the budget the mask's brush is a visual brush of one image a band**, mapped one to one onto the page as an alpha mask's
is. Each band is a window of the page's own grid and begins on the row the last one ends on. One band's pixels are held at a
time. A mask within the budget is written as before, byte for byte.

## Consequences

An `ImageBrush` takes one image, which is why the brush changes and not only the drawing. The read-back test holds over the joins,
upright and turned.
