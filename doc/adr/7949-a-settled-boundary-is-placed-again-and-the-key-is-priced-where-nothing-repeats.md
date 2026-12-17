# 7949 — A settled boundary is placed again, and its key is priced where nothing repeats

Session 2968, the performance lane. Status: **accepted** for the measurements; the construction was
built, measured and taken back out, and is **held for the owner's answer to Q2469**. **Amended**: the owner answered yes (A2469), and ADR 8221 applies it. The session worked in `~/scratch/agent/r2968/`, which keeps the build whole as placed-built.patch with placed-built.rs. Rows: §8.7.3.1, §10.7.4
and §8.5.3.3.2 (unchanged). Context: ADR 7917 (the construction, argued and
deferred until this was measured), ADR 7877 (the page's cost), ADR 2122 (the exact union), ADR 2253
(a folding stroke is drawn by one strip), ADR 1758 (what a strip division may move).

## 1. Measured before building: the hit rate

A probe in `area::fill_union`, kept out of the tree, counted the marks the union settles in a band and
those whose user-space path and linear part (as bits) the band had settled before, with the union's
pair tests (`Pairs::compare`'s work) beside each.

| where | bands with a union mark | marks | repeats | pair tests | in repeats |
|---|---|---|---|---|---|
| `ContentStreamNoCycleType3insideType3.pdf`, 1 and 24 threads | 1 | 6 099 | 6 096 | 100 054 183 | 100 019 389 |
| `pdf-model`'s corpus walk, 974 first pages | 38 | 6 466 | 6 119 | 101 821 716 | 100 041 456 |
| the walk without that page | 37 | 367 | 23 | 1 767 533 | 22 067 |

So the copies do reach the union as translates (three distinct marks on that page), all in one band,
and outside that page almost nothing repeats: two other bands, 23 marks.

## 2. Measured: what the key costs where nothing repeats

`examples/open_one` at scale 1, one thread, `perf stat -e instructions:u`, `main` (`98dea3e93`) and
this change alternated, two runs an arm:

| page | `main` | this change |
|---|---|---|
| `ContentStreamNoCycleType3insideType3.pdf` | 31 268 722 941 / 31 268 711 362 | 2 962 622 955 / 2 962 577 321 |
| `issue14415.pdf` (175 marks, none repeating) | 262 688 486 / 262 687 799 | 262 870 053 / 262 868 666 |
| `inks.pdf` (15) | 183 268 938 / 183 269 318 | 183 264 555 / 183 263 813 |
| `rotated_ink.pdf` (2) | 14 196 659 / 14 196 398 | 14 196 571 / 14 197 021 |

Measured on the built construction (section 3): −90.5 % on the page ADR 7877 named; +0.069 % on `issue14415.pdf`, and on the other two less than the
runs' own spread. Two keys were priced first and dropped: SipHash over every point, 1.2 to 1.9 % of a
page where nothing repeats (callgrind, `probe_lookup`); and a derived `Hash` on the glance, nine fields
through SipHash, +0.18 % on `issue14415.pdf`, the whole of it the hasher's rounds (callgrind by
function). The glance now folds its fields into one word.

## 3. The construction as built

In the patch, `render-cpu/src/area/placed.rs`: a band holds, per glance (point count, first and last point,
linear part), the boundaries it settled; a mark whose points and verbs are the same bits under the same
linear part is given the held boundary moved by the difference between where the two first points
trace, each coordinate summed in `f64` and rounded once, so shared vertices stay shared and the
boundary closes to the bit. A glance's first sighting holds nothing, so a mark drawn once copies no path
and no boundary; the second copy is settled and kept; `HELD_EDGES` (2^20 edges) bounds the holder, and
it is dropped with the band. A declined mark is never kept.

**Exactness, as ADR 7917 §4 stated it.** A placed boundary differs from the union's own by the rounding
the copy's traced coordinates carry. `a_placed_boundary_measures_what_a_found_one_does` moves a
24-piece ring into another binade: the boundaries differ in their bits and every pixel's level agrees.
On the page, one pixel of 504 000 moves one level in two channels against `main`; the three pages where
nothing repeats draw the same bytes. `raster_golden` names that page alone among 966 first pages, and
every strip-division figure is `main`'s. That is a new, sub-level source of the strip division's
dependence ADR 1758 bounds: a strip settles afresh the first copy it holds, which another division
might have placed.

## 4. Why it is held

The gain is one page: outside it 23 of 367 union marks repeat (§1). Against it, `render-cpu` is the
oracle, and the page's golden digest would move by one pixel, one level, in two channels. Whether that
rounding is worth −90.5 % of the page is the owner's (Q2469); until the answer, `main` settles every
copy and the page costs what ADR 7877 states.

## Left

Q2469. A yes applies the patch with its two tests (`a_placed_boundary_measures_what_a_found_one_does`,
`only_the_same_mark_under_the_same_linear_part_is_placed`), regenerates that one digest, cites the
exactness test in §10.7.4's row, and re-reads Stage 5 of `how-a-page-lands-on-the-screen.md`.
