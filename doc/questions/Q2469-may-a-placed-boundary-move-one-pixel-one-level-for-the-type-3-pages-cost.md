# Q2469 — May the CPU raster place a settled boundary again, at one pixel moved one level on one page?

Source: round 2968; ADRs 7917 and 7949.
Status: **open** — answered when `A2469-may-a-placed-boundary-move-one-pixel-one-level-for-the-type-3-pages-cost.md` exists beside this file.

## What the round found

ADR 7917 argued that a tiling copy's mark is the first copy's translated, so the boundary the exact
union finds for one copy can be placed again for every other. Round 2968 measured it, built it, and
took it back out for this question. The session worked in `~/scratch/agent/r2968/`, which keeps the build whole as placed-built.patch with placed-built.rs.

- **Gain.** `ContentStreamNoCycleType3insideType3.pdf` p1 (ADR 7877's page): 31.27 G → 2.96 G user
  instructions, −90.5 %. Over the corpus's 974 first pages, 6 119 of 6 466 union marks repeat, but
  6 096 of them on that page: elsewhere 23 of 367. The gain is one page.
- **Cost where nothing repeats.** `issue14415.pdf` +0.069 %; `inks.pdf` and `rotated_ink.pdf` within
  the runs' spread.
- **Exactness.** A placed boundary differs from the union's own by the rounding the copy's traced
  coordinates carry. The exactness test moves a 24-piece mark into another binade: the boundaries
  differ in their bits, no pixel's level does. On the page, one pixel of 504 000 moves one level in
  two channels against `main`, so `raster_golden` names that page alone and its digest would be
  regenerated. Every other first page, and every strip-division figure, draws as on `main`.

## The ask

**May `render-cpu` take that move — one pixel, one level, on that page, inside the one level ADR 1758
already allows a strip division — for −90.5 % of the page's instructions, with its golden digest
regenerated?** Yes / no.

*Recommendation: yes.* The move is the rounding the copy's own coordinates already carry, not a
cheaper answer; the oracle's area stays exact to that rounding; and the page is the corpus's one
document past the walk's 30 s detector under load (Q2460). Against it: the gain is one page, and a
strip may now settle afresh a copy another division would have placed, a new sub-level source of the
dependence ADR 1758 bounds.

## Meanwhile

Nothing changes: `main` settles every copy, and the page costs what ADR 7877 states. A yes is applied
from the patch, with the exactness test, a `raster_golden` regeneration naming only that page, and
the teaching walk's Stage 5 re-read.
