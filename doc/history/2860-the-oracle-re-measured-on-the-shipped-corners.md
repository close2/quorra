# 2860 — The oracle re-measured on the shipped press's corners

Lane 3, in `pdf-viewer-lane3` (`main` at `224a2b07e`). A measurement round: ADR 6517 point 6 left the
oracle to be re-measured against `DeviceCMYK`'s corners once they were the shipped press (A2260). ADR 7085.

**The measurement.** `tools/state.sh oracle` on the pinned `mupdf`, whole walk: 1981 pages, 1034 agreeing, 47
contradicted, 839 ambiguous, exit 0, every held list where it was. The nine pages `DeviceCMYK` decides were
re-run filtered on the same references with the swatch planted back for the old column (a planted run, reverted;
its figures reproduce the notes' own, which is the control). Ours at worst, mean / worst tile / differing:
`function_based_shading_cmyk` p1 2.73 / 10.67 / 17.31% → 3.76 / 13.51 / 20.42%, p2 5.15 / 19.31 / 29.39% → 5.88 /
19.42 / 35.10%; `postscript_type4_many_outputs` 7.30 / 18.04 / 37.25% → 8.17 / 19.55 / 42.38%; `transparent` 0.64 /
3.01 / 3.34% → 0.74 / 3.69 / 5.97%; `type4psfunc` 0.31 / 6.70 / 1.29% → 0.41 / 7.54 / 2.23%; `IOGP-373…` 4.01 /
9.67 / 35.02% → 5.31 / 9.75 / 41.40%; `visibility_expressions` 3.86 / 49.99 / 6.38% → 4.00 / 49.76 / 6.40%;
`cmykjpeg` (ambiguous) 0.40 / 12.03 / 2.07% → 0.45 / 12.22 / 2.61%. The press is further from the three profile
readers than the swatch was, and no page changed list.

**The formula, tried again.** §10.4.2.5's formula planted for one full walk: 1034 and 47 → 1032 and 49
(`freeculture.pdf` p313 and `issue9017_reduced.pdf` p1 newly contradicted). The corners stay (§10.4.2.1).

**What a movement made false, and is corrected.** `transparent.pdf` is not "two levels of one channel" any more:
ours (27, 30, 37) against `ghostscript` (25, 35, 46) crosses `JUST_NOTICEABLE` in green and blue, 5.7325 of the
5.97 printed. `IOGP-373…` now fails the mean too (5.31 against 5.00), and `poppler` no longer matches ours there.
The worst tile fails on four of the five pages. The light and dark tints of the black probe are 0 to 2 and 12 to
17 levels from the profile readers, not 2 to 3 and 7 to 11. The two-camp wording is three presses (ADR 6661).
Edited: the `CONTRADICTED_DEVICE_CMYK_CONVERSION`, `CONTRADICTED_VISIBILITY_EXPRESSION` and
`AMBIGUOUS_DEVICE_CMYK_CONVERSION` notes in `oracle.rs`, `CMYK_CORNERS`'s comment, the ledger's §10.3.2 and §10.4
notes, and `overtaken::READ` for the three lists (the sweep prints none of them afterwards).

**Left as it was.** The ablated column of the contradicted note (a `/DefaultCMYK` takes the ICC route and does not
read the corners); the fixture presses of `test-scenes`, `pdf-render`'s blending tests, `render-cpu` and
`render-raster`, which say they are their own; `soft_masks.rs`'s 0.466, already current. No source line changed:
no golden can move, and none was run to move one. `doc/traps/oracle-and-references.md` keeps its figures, each an
incident's own. Teaching: `how-a-page-lands-on-the-screen.md` Stage 3 re-read whole against the files, nothing in
it states a corner, stamped unchanged.

**Gates.** `final.sh`, one stamp, resumed once after a usage stop: fmt, clippy, bins, windows, doc, fuzz, oracle walk
(1034 / 47 / 839), `pdf-model` corpus, raster_golden, drawn_while_read 0; nextest 100 (9971 of 9972) and conformance 100
(539 of 540), each only this paragraph's placeholder, `audit-diff` failed 1, expected 0. Rerun on this record: conformance 0.

**Left, in order.** Nothing is owed by ADR 6517 point 6 or A2260. A reference's own press is the reference's.
