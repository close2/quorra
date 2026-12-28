# 9956 — A pattern's cell draws the producer's objects

Status: accepted. Sessions 3268 and 3271. Audit 3266 finding C11, audit 3270 finding C06. Amends ADR 3861. Clauses:
ISO 32000-2 §12.5.6.23, §8.7.3.1. What the report names is ADR 10538's.

## Context

A page's removal writes a cut shading as a new object, and ADR 3861 lets that object take the original's place where the
output draws the original nowhere else. In that search a redacted page's own draws do not count, because its streams name
the copy. A tiling pattern's cell is the exception: no removal rewrites one, so a cell that is kept goes on naming the
original. A page that cut a shading and painted the same shading through a pattern so showed the page's holes in every
tile, the ones clear of the region too.

A second fault stood in front of it: what the walk of a cell asked of a shading joined the page's own request for that
shading, and the page's copy lost what lay under a tile.

## Decision

**What a tiling pattern's stream reaches counts as drawn, on a redacted page as on any other.** The original keeps its
place and the page's own draws name the copy beside it. And a cell is walked with a list of requests of its own, which is
dropped with the walk.

**The report names what was kept.** The producer's shading, pattern or form that a removal cleared a copy of, and that
stays in the file because something else draws it, is named in a warning as a shared image's original is, unless what
keeps it is certain to show it whole ([ADR 9964](9964-shown-elsewhere-means-the-covered-marks-are-shown.md)).

## Cost

The original shading stays in the file, whole, where a kept cell names it. A tile shows the part of the cell the region
covers, but nothing says that it shows the part of the *shading* the page's own cut took, so what is in the file and on no
page is said rather than ruled out.
