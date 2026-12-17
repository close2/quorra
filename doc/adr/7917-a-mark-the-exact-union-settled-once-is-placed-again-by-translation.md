# 7917 — A mark the exact union settled once is placed again by translation

Session 2964, the performance lane. Status: **deferred** — argued here, not built: the construction's
saving rests on a hit rate no measurement has yet stated, and an optimisation is justified by a
benchmark, not by a bound; section 5 names the measurements that reopen it. ADR 7949 states them, and
the construction is held for the owner's answer to Q2469. **Amended**: the owner answered yes (A2469), and ADR 8221 builds it. Rows: §10.7.4, §8.5.3.3.2, §8.7.3.1 and §10.7.2 (unchanged). Context: ADR
7877 (the page's cost), ADR 2122 (the exact union), ADR 1348 (a folding stroke as pieces), ADR 1082 (a
pixel owed its area), ADR 0828 (`MAX_TILE_COPIES`).

## 1. The question

`ContentStreamNoCycleType3insideType3.pdf` spends 91.1 % of 31.43 G user instructions in
`render_cpu::area::union::Union::settle_as`, reached 6 104 times: 3 052 tiling cells, each stroking
`ba` 1.4 pixels high with a 0.36-pixel pen, which folds, so each glyph is a union of convex pieces
measured from its boundary (ADR 7877). About 4.9 M instructions a mark. What does the exact union buy
on a mark this small, what does the standard permit, and is there a cheaper construction that keeps
the exactness where it is visible?

## 2. What exactness buys on a mark this small

On a mark a pixel and a half high every pixel it touches is a partial pixel: there is no interior
to hide an error in, so the whole mark is the part §10.7.4's area reading (ADR 1082) is about. The
converter the union declines to places the boundary to a quarter of a pixel and is out by up to the
band that quarter sweeps inside a pixel — 50 levels at `issue14415.pdf` 4x (ADR 2106 §4) — which on
this mark is the same order as the mark's whole ink. And the page lays 3 052 such marks side by side,
so an error that is not zero-mean shifts the tone of the whole patterned area. The exact union is
therefore *most* visible exactly where it is most expensive per unit of ink. Dropping it for small
marks is not the construction this ADR proposes.

## 3. What the clauses permit, and why none of it is the lever

- **§10.7.2**: "PDF processors may choose to ignore any flatness tolerance specified within a PDF
  file." A permission about the flattening of curves; the pieces are cut at a tolerance a fraction of
  a pixel, which is what keeps a pixel within a level (`stroke/folding.rs`, `push_wound_positively`).
  A coarser tolerance trades levels for chords and is itself the error section 2 rules out; the cost is the
  pairs of overlapping pieces, not the flattening.
- **§10.7.3** is "the quality of smooth shading (Type 2 patterns and the sh operator)": a colour
  tolerance, with no bearing on a stroke's area.
- **§10.7.4**: "Scan conversion of character glyphs may be performed by a different algorithm from
  the preceding one." These marks are glyphs stroked (§9.6.4 c)), so a different algorithm is
  permitted — but a permission to differ is not a warrant to be less exact, and the oracle's
  comparison rests on the CPU raster stating the set's area.

So the standard permits a cheaper *answer*, and this program declines to give one. The lever has to be
a cheaper way to the *same* answer.

## 4. The construction: the boundary found once and placed again

§8.7.3.1 replicates the cell "at fixed horizontal and vertical intervals", and each copy is the cell's
commands under a displaced matrix (`pdf_render::Cell::repeat`). A copy's mark is the first's
**translated**: the same path under the same linear part, the same stroke. The union's boundary is
determined by the set, and the set of a translated mark is the translated set, so the boundary found
for one copy is every copy's, displaced. Proposed:

1. A per-draw cache in `render_cpu`, keyed by the mark's pieces **relative to their first vertex**
   with the linear part of the matrix and the stroke's parameters, holding the boundary found;
2. a hit places the cached boundary at the new first vertex and hands it to the accumulator, which
   measures it exactly as it measures any simple path; a miss runs `settle_as` as now;
3. bounded in its own unit (the boundaries' vertices held), dropped with the draw, so that what a page
   draws never depends on what was drawn before it.

**Exactness, stated honestly.** The predicates are exact on a grid of `2^-21` pixel; a copy's device
coordinates are traced in `f32` under its own translation, so two copies' relative coordinates differ by
the tracing's own rounding, about `2^-14` pixel at a coordinate near 1 000 — coarser than the grid. A
key that asked bitwise equality on the grid would almost never hit; the key has to be the *user-space*
mark and the linear part, and a hit then differs from a fresh settlement by that rounding times the
boundary's length, a ten-thousandth of a pixel's area, well under a level. That is the rounding the
traced coordinates already carry, so the construction is as exact as its input; but it is a statement
the tree does not make now, and a test against the set walk (ADR 2122 §4) owes it.

## 5. Why it is not built here

The bound is large — 6 104 settlements of two shapes could become two, so up to 28.6 G of the page's
31.4 G — but a bound is not a benchmark. What decides it is measured, not assumed: whether the copies
reach the stroker as translates at all (the cell's commands under `Cell::repeat`'s displaced matrix),
how often the key hits across the corpus's tilings, and what the key costs on the many pages where it
never hits (the first-draw path of every folding stroke pays the hash). Each is a number for a round
that builds it: `examples/open_one` on this page and `callgrind` on `inks.pdf`, where no mark repeats.

## Left

The construction of section 4 with its benchmark and its exactness test; until then this page's cost stands as
ADR 7877 states it.
