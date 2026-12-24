# Review 3249 — drawing and colour, read and fixed

2026-12-23. The open entries of the audit queue for the rasterisers, `pdf-render` and `pdf-colour` were taken up, and the code around
each was read as it stands. The fixes are in the same change; this file says what was found by reading, and what was left.

## Found by reading, and fixed

| id | severity | what | where |
|---|---|---|---|
| 3249-F01 | medium | The vello lane drew an object under a soft mask in a layer that begins transparent and left the blend mode on the object, so every mode was Normal under a mask. | ADR 9879 |
| 3249-F02 | medium | The device's radial shader asked `/Extend` of the larger root alone, so a point whose smaller root is painted was left bare; and it did not ask the radius where two circles touch inside, so a point outside every circle was painted. | ADR 9880 |
| 3249-F03 | medium | The walk that marks the rows a page may not be cut in stopped after sixteen clips of a chain and recorded what it had passed, so the outer clips of a deep chain were cut through. | ADR 9884 |
| 3249-F04 | medium | A segment after an `h` whose subpath the dash rule opens ran on as part of that subpath, where Table 58 of ISO 32000-2 begins a new one. | `pdf-render` `closing.rs` |
| 3249-F05 | low | Marks that begin and end alike were searched among one after another with no bound on their number. | `render-cpu` `area/placed.rs` |

## Queue entries fixed

3198-R10 to R12 (ADR 9877), 3198-R14 (ADR 9878), 3198-R15, 3237-C03 (ADR 9879), 3207-S02 (ADR 9880), 2373-P04 (ADR 9881), 3202-L06
(ADR 9882), 3223-T09 and the form half of 3231-S01 (ADR 9883), 3211-I17, 2373-P05; and 3202-L19, a ledger row.

## Refuted, or fixed before

2333-K01, 2311-T02, Q070, Q074, Q075, Q076.

## Left

- 3198-R13 is written and waits for Q2757, since it moves lines of `raster_golden`.
- 2333-K02 to K05 are in files another round holds. 3211-I10 waits for Q2721 and 3198-R01 for Q2708.
- 2373-P03: the dasher of `tiny-skia` adds in `f32`; it needs a dasher of our own.
- 3223-T20, T25, 3203-F01, F07, F09, 3242-C01, and the entries read by place in tiling patterns, pages, Type 3 fonts and JPEG 2000.
- A `/BC` of one item too many with one that is no number still shifts, and `group_cost` counts up to two of the black half's own masks
  too few. Both are low.
