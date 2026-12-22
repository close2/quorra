# 3216 — A file read in part says so, and an open is back inside its band

2026-12-22, `pdf-viewer-lane7`, branch `round-3216` on `land-O` with round 3195. ADRs 9717 to 9719; no question. Review
3212's R05, R06 and R07, and `launch_path`'s counted rows. Every new test but the two named below was run on the old
source and failed there.

- **R05** (ADR 9717): each bound of this reader a file runs past is said to the person reading, once a document, in a
  sentence of its own: what was counted, the figure, what is unread. `viewer-core`'s `reader_cuts` has one test for each of
  the four classes, and one that a bound the page's report names is not said twice, which passed before too.
- **R06** (ADR 9718): an sfnt whose records claim its bytes too many times over, and a CFF program whose Font DICTs locate
  too many Private DICTs, record `font/sfnt-table-bytes` and `font/cff-private-dict-bytes`. The validator lists both, and
  an archive that needs the program as drawn is refused by the bound's name.
- **R07** (ADR 9718): the `cmap` test counts the comparisons of the sort. With the old search put back it fails at
  2 147 385 345. `cost::of` refuses a name nothing counts; one sibling test was found so and given a control.
- **The counted rows** (ADR 9719), thousands of this program's own instructions, before and after:

  | | open | first frame |
  |---|---|---|
  | `xfa_filled_imm1344e` (168..173, 3194..3260) | 174.1 → 169.8 | 3262.8 → 3213.6 |
  | `opt_demo` (306..313, 2860..2918) | 313.5 → 312.2 | 2917.6 → 2879.3 |

  The trailer is taken whole, no empty work is held, two compositing spaces are compared by variant, and an sfnt's
  directory is read once. `equality_agrees_with_the_order` holds the new comparison to the old and passes on both.
  No band moved.
- **Left.** 3216-S1: a test of `pdf-font` that holds a two-second clock. 3216-S2: the guard on an object that loads itself
  hashes a thread's identity at each load; taking it out puts two open rows at their low edges, which is the owner's to
  decide. `ISO_32000-2_sponsored_EC3`'s open row and heap row stand below their bands, as they did before this round.

**Gates.** `final.sh` over the crates changed and every reverse dependency (37 packages), on `land-O` with round 3195,
not on `main`'s tip: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (12612 of 12612), rustdoc 101, conformance
without `records` 100 (571 of 572), programs 0, `turn_path` 0, `launch_path` 101, fuzz 0, `corpus` 0, `raster_golden` 0
(974 held, 0 moved), `drawn_while_read` 0. The stamp moved between start and end by ADR 9719's table and this record
alone. Rustdoc's red was this round's: two links in one doc comment of `compositing.rs`. The link brackets were taken
out after the walks, which saw the same code, and on that source fmt, clippy of `pdf-colour`, rustdoc over all 37 and
conformance ran again: fmt 0, clippy 0, rustdoc 0, conformance 100 (571 of 572). Conformance's one red is `teaching`'s
stamps, red on the base; two stages red for this round alone, `how-a-signature-is-verified.md` 1 and 2, were re-read
whole and stamped. `launch_path`'s two figures outside are `ISO_32000-2_sponsored_EC3`'s open and heap, both below. The
table's figures are callgrind's, one child each; the gate read 169.8, 3213.6, 312.1 and 2879.2. Then `records` alone:
exit 0.
