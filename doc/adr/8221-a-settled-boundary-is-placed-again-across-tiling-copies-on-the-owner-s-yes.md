# 8221 — A settled boundary is placed again across tiling copies, on the owner's yes

Session 3002. Status: **accepted** and **built**. Applies A2469 (the owner's yes to Q2469) to the
construction ADR 7949 built, measured and held. Rows: §10.7.4 (the exactness test joins its
evidence), §8.7.3.1 and §8.5.3.3.2 (unchanged). Context: ADR 7917 (the construction argued), ADR 7949
(its hit rate, its key's price, the build), ADR 1758 (what one coverage may move), ADR 7877 (the
page's cost).

## What A2469 allows, and what it does not

> Yes — allow `render-cpu` to reuse a settled union boundary across tiling copies (moving 1 pixel of
> 504,000 by 1 level in 2 channels on `ContentStreamNoCycleType3insideType3.pdf` p1, within
> `ADR 1758`, for −90.5% instructions) and regenerate its `raster_golden` digest.

The answer names one page's digest. Any other first page that moved would be outside it and a new
question, not a regeneration.

## What is built

`crates/render-cpu/src/area/placed.rs` as ADR 7949 section 3 describes it: a band holds, per glance
(point count, first and last point, linear part, folded into one word), the boundaries it settled from
the second sighting on, within `HELD_EDGES`; a copy whose points and verbs are the same bits under the
same linear part is given the held boundary moved by where the two first points trace, each coordinate
summed in `f64` and rounded to `f32` once. `area::fill_union` asks the holder before it settles a mark
and keeps what it settles. The holder lives in a band's buffers and is dropped with them.

## The exactness test, from ADR 1758's bound

ADR 1758 section 3 derives that one coverage moved by a rounding far below a level crosses at most one
rounding step. `a_placed_boundary_measures_what_a_found_one_does` holds a placed boundary to exactly
that: a 24-piece ring moved into another binade is placed from the first copy's boundary; the placed
and the found boundaries must differ in their bits (else the test measured nothing), the placed one
must close to the bit, and every pixel of the copy must be within one level of what the found boundary
leaves. Calibrated: the placement displaced by 0.05 pixel fails it, 8 levels at the first pixel named.

## Measured

`raster_golden`, regenerated with the change: held 973, moved 1 — that page, "raster only (a
rasteriser change under an unchanged list)" — digest `fce8eaa4040088fe` → `0e7c2e77d283915a`, the
digest round 2968's build gave. Instructions on that page, Q2469's method (`examples/open_one` at scale
1, one rayon thread, `perf stat -e instructions:u`, `main` and this change alternated, two runs an
arm):

| page | `main` (`2da4df9f3`) | this change |
|---|---|---|
| `ContentStreamNoCycleType3insideType3.pdf` p1 | 31 265 654 687 / 31 265 620 294 | 2 964 351 294 / 2 964 355 649 |

−90.5 %, as Q2469 stated. The two pictures differ in one pixel of 504 000, (153, 59, 178) against
(153, 58, 177): one level in two channels, the move A2469 allowed.

## Left

Nothing of A2469's.
