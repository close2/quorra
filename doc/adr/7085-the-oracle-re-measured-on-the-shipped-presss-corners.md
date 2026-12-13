# 7085 — The oracle, re-measured on the shipped press's corners

Session 2860. Status: **accepted**. Takes ADR 6517 point 6 (A2260): "the oracle is re-measured against
these corners in a round of its own". `CLAUDE.md` principle 5; ISO 32000-2 §10.3.2's NOTE, §10.4.2.1,
§10.4.2.5. ADRs 0484, 0510, 6517, 6661. Round 2807 (ADR 6661) had already re-derived the closed-form
tables, the sampled colours and the `visibility_expressions.pdf` gate line on the corners; this ADR
re-runs what the gate itself prints for every page that `DeviceCMYK` decides, and brings current each
sentence that still held a figure from the previous table.

## 1. The instrument and the control

The walk is `tools/state.sh oracle` on the pinned `mupdf` 1.28.0 build, `poppler` 25.03.0, `ghostscript`
10.05.1 and `hayro`; filtered by `PDFVIEWER_ORACLE_ONLY` it is the same code on nine documents. A filtered
run on `PATH`'s `mutool`, which is built without colour management, stops at the walk's own guard (ADR
4273), so a filtered run sets `PDFREF_MUTOOL` to the pinned build first. The *old* column is the same walk
with ADR 0009's swatch put back into `CMYK_CORNERS`, planted for one run and reverted: its figures
reproduce the notes' own to the hundredth (postscript 7.30 / 18.04 / 37.25%, IOGP 4.01 / 35.02%), which is
the control that the planting changed the corners and nothing else.

## 2. Each figure, old → new (ours at worst: mean / worst tile / differing / ssim)

| page | swatch | shipped press |
|---|---|---|
| `function_based_shading_cmyk.pdf` 1 | 2.73 / 10.67 / 17.31% / .9959 | 3.76 / 13.51 / 20.42% / .9940 |
| `function_based_shading_cmyk.pdf` 2 | 5.15 / 19.31 / 29.39% / .9957 | 5.88 / 19.42 / 35.10% / .9952 |
| `postscript_type4_many_outputs.pdf` 1 | 7.30 / 18.04 / 37.25% / .9942 | 8.17 / 19.55 / 42.38% / .9954 |
| `transparent.pdf` 1 | 0.64 / 3.01 / 3.34% / .9956 | 0.74 / 3.69 / 5.97% / .9952 |
| `type4psfunc.pdf` 1 | 0.31 / 6.70 / 1.29% / .9998 | 0.41 / 7.54 / 2.23% / .9952 |
| `IOGP-373-07-02-2026-07-v74.pdf` 1 | 4.01 / 9.67 / 35.02% / .9881 | 5.31 / 9.75 / 41.40% / .9853 |
| `visibility_expressions.pdf` 1 | 3.86 / 49.99 / 6.38% / .9529 | 4.00 / 49.76 / 6.40% / .9527 |
| `cmykjpeg.pdf` 1 (ambiguous) | 0.40 / 12.03 / 2.07% / .9884 | 0.45 / 12.22 / 2.61% / .9885 |

Every page keeps its verdict and its list, and the walk exits 0 with every page where it was: 1981 pages,
1034 agreeing, 47 contradicted, 839 ambiguous. The press is 47 to 48 levels from the camp that loads a SWOP
profile and 12 from `poppler`'s swatch (ADR 6661), so ours is further from the three references that vote
than the swatch was, and every measure but two moved that way. No pixel moved in this round: it edits
comments, notes and one table of ADR numbers.

## 3. What a figure's movement changed in a sentence

- `transparent.pdf` is no longer "two levels of one channel". Ours (27, 30, 37) against `ghostscript`
  (25, 35, 46) is 2, 5 and 9 levels, so green and blue cross `JUST_NOTICEABLE` (4) and the differing fraction
  is the mark's area over two, 5.7325 points of 5.97, with the silhouette's red edge 0.2413. At four levels
  in every channel the page would report 0.24% and agree.
- `IOGP-373…` now fails the mean as well, 5.31 against 5.00; `poppler` is no longer "the same to the unit"
  as ours there, since it draws the swatch ((114, 23, 116) and (51, 93, 180)) and ours draws the press
  ((108, 22, 105) and (44, 87, 167)).
- The two-camp wording is three presses (ADR 6661): on `function_based_shading_cmyk.pdf` page 2 ours is
  3.64 of 255 from `poppler` over the red, green and blue channels and 7.8 from `mupdf` and `ghostscript`.
- The worst tile fails on four of the five pages, not three; the mean on three.
- In the light tint of `visibility_expressions.pdf` the press is 0 to 2 levels from the three profile
  readers, in the dark one 12 to 17, and the press owns 4.413 of a 6.359% differing fraction against `mupdf`.

## 4. The formula, tried again

§10.4.2.5's formula planted in `cmyk()` for one full walk moves 1034 agreeing and 47 contradicted pages to
1032 and 49, newly contradicting `freeculture.pdf` page 313 and `issue9017_reduced.pdf` page 1: the same
two pages' worth of cost the swatch measured (802 and 88 to 800 and 90, ADR 0484), on a walk more than
twice the size. The corners stay, as §10.4.2.1 ranks them.

## 5. Brought current, and what stays

`CONTRADICTED_DEVICE_CMYK_CONVERSION`'s note (the gate's lines, the bottle's channels, IOGP's samples, the
camps), the ledger's §10.3.2 and §10.4 notes, `CMYK_CORNERS`'s comment, and `overtaken.rs`'s `READ` numbers
for the three lists. The *ablated* column of that note, which names a press through `/DefaultCMYK`, is
ADR 0510's and does not read the corners. The `soft_masks.rs` quotation (0.466) had been corrected already;
the fixture presses in `test-scenes`, `pdf-render`'s blending tests, `render-cpu`'s `four_component_page`
and `render-raster`'s `headless_quorra` are their own tables and say so. ADR text and `doc/history/` keep
their chronology.
