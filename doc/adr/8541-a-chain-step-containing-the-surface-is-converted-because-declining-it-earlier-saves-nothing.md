# 8541 — A chain step containing the surface is converted, because declining it earlier saves nothing

Session 3042. Status: **accepted; measured and declined**. Context: ADR 0656 (a chain step whose fill
admits every pixel of its band is dropped in `state_regions` rather than composed), ADR 6381 (a
chain's bound is the answer the draw acts on), `doc/todo/40`'s item that named the conversion of those
steps as the cheapest thing left on its page. `CLAUDE.md`: "An optimization must be justified by a
benchmark and explained by a comment."

## What was proposed

`MaskCache::build` converts every chain step's path to `tiny-skia`'s and measures its bound from the
converted path before `state_regions` declines the steps ADR 0656 drops, three in four on
`bug1721218_reduced.pdf`, the corpus's worst page for clip chains. The todo priced the conversion of
those steps at "a few per cent of what is left of that page" and proposed asking ADR 0656's question
of the **surface** before converting: §10.7.4 defines the region as "the set of pixels that would be
included by a fill operation", and a rectangle containing the surface contains every band and every
run of columns of it, so the test is strictly stronger and band-independent.

## What was built and measured

The construction was built whole: `admits_the_whole_surface` asked `pdf_render::clip_region` and then
`rectangular_mark` on the page's grid, as `state_regions` does, and the declined step bounded the chain
by the rectangle it was judged by, so ADR 6381's "admits nothing" held. A unit test held four chains
on a page, a strip and a window byte for byte in mask, band and bound against converting every step,
with fewer steps converted, and planting `Some(rectangle)` for the containment test failed it.

`callgrind_rasterise bug1721218_reduced.pdf 1 5`, release, `main` `121f5331d` against the change:
**150 297 280 642 → 150 228 566 796 instructions, −68.7 M, −0.046%**, the page's ink sum unchanged.
The premise did not hold by two orders of magnitude: a page-containing rectangle is five path
commands, and converting it costs about 14 M instructions a draw in all against some thirty billion.

## The decision

**Not taken.** A second place answering ADR 0656's question, with its own bound route and a test
switch beside it, is a cost in reading that a twentieth of a per cent on the worst page does not
justify, and on every other page the population is smaller. The construction is not kept; these
figures are the argument. Reopen only if a page is found whose chains state containing steps in
numbers that make the conversion a measured share of its draw — `clip_chain_census` prints the steps
ADR 0656 declines, and that count against this page's is the ceiling of what this could save.
