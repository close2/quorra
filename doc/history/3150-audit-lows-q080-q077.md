# 3150 — Audit lows of Q080 and Q077: eleven entries fixed, two left

2026-12-21, `pdf-viewer-lane5`, branch `round-3150` on `main` `81b06b9bf`. ADRs 9399 to 9406; Q2650.
Lane 5. Reviews 2377, 2378, 2388 and 2389, each entry checked first; each fix has a test that fails on
the old code. The owner's audit files are untouched.

- **2377-M04.** A datum is one datum by its EPSG code through the Dataset's aliases and Esri's
  (`tools/epsg-table.py` writes `DATUM_ALIASES`; `--check` passes). §12.10.4's EXAMPLE 1 names
  `D_North_American_1983` and is now EPSG 6269 (ADR 9406). Q2650 asks whether Esri's names may be carried.
- **2377-M06.** `/PtData` is read in both spellings, and on image and form regions (ADR 9405).
- **2377-M07.** Two history sentences in `measurement.rs` are deleted.
- **2378-A08, A09, A10.** A refused attachment is worded by its cause, a stated `/Size` is compared with the
  decoded length and said, and `/RF` related files are handed over beside the file (ADR 9399).
- **2378-A11.** A collection's `/S` and `/A` are paired by position (ADR 9400).
- **2388-Y03.** `quorra_structure_drawn` and `_drawn_line` carry an untagged page's drawn text across the
  C ABI, in the header and the .NET declarations; the counts are 476 and 460 (ADR 9401).
- **2388-Y04.** `Open::articles` reads the threads once; artifacts are found by binary search (ADR 9402;
  argued by complexity, since no corpus row is a threaded untagged document).
- **2388-Y08.** The document memo files entries by stream address with an ordered index (ADR 9403).
  User-space instructions, n distinct 1×1 images drawn twice on one `FontCache`: 12.20 G to 8.33 G at
  n = 20 000, 56.2 G to 40.3 G at n = 40 000; the fresh-cache path 14.83 G to 9.79 G.
- **2389-S07.** A unit refused before the first decoded one is silence in front of it (ADR 9404).
- **Left.** 2389-S05 (`/Mix true` wants a second voice in the sound device and the host player, which
  lane 7 owns) and 2389-S04 (helper confinement) are not started; the queue says so.
- **Ledger.** 7.11.4.2, 12.10.3 and 12.10.5 gain tests and notes and stay `implemented`.
- **Teaching walks re-read whole and stamped:** `how-a-page-lands-on-the-screen` Stages 3 and 7,
  `how-a-form-field-is-filled` Stage 3 and the whole walk, `how-a-signature-is-verified` Stage 5 and the
  whole walk, `how-text-is-selected-and-copied` Stages 2 to 5 and the whole walk. Only Stage 3 of the
  last gained a paragraph, on an untagged page's drawn text, with ADRs 9401 and 9402 in its note.

**Gates.** `final.sh` over 33 packages (the changed crates and every reverse dependency), on `main`
`81b06b9bf`, the stamp equal at start and end: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0
(9745 passed, 87 skipped), rustdoc 0, fuzz 0, corpus 0, raster_golden 0 (974 held, 0 moved),
drawn_while_read 0; audit difference `failed 0, expected 0`. Conformance without `records` failed one
test, `repair_census`, on two sites of this round's own code; each is now marked `// not a repair:` (two
comment lines, no code), and clippy of `pdf-model` 0, fmt 0 and conformance without `records` 0 (566 of
566) were rerun on that source. Then `records` alone: exit 0.
