# 3080 — Five audit findings: a clause, a row, a cursor, a record and a gap

2026-12-19, `pdf-viewer-lane6`, branch `round-3080` on `main` `4eb2a46a0`. ADRs 8838 to 8842 (8843 to 8845
unused); no question. Lane 6, audit queue Q056: 2311-T02, 2312-A03, 2318-X01, 2318-X03, 2320-L09.

- **2311-T02** (ADR 8838): held, though the table was by now called the tests' own. The blending tests' space is
  §10.4.2.5's formula, sampled at 0, ½ and 1 per axis, exact in `[0, ½]⁴`; each expected value is computed from the
  clause. Half of registration black: 76.0 of 255 before (the copied table), 1 after; cyan alone `(0, 173, 239)`
  before, `(0, 255, 255)` after. ADR 0251's 76.0 was the table's.
- **2312-A03** (ADR 8839): held. `pdf-model`'s crate-map row and crate doc name `xfa/`, `media/`, `submission.rs` and
  `pdfua/`. New gate `crate_map::a_crates_row_names_every_large_subtree`: before, `xfa` and `pdfua` were unnamed;
  after, none. It holds `pdf-model` alone; other rows the same reading finds silent are listed for later. The move is
  priced: `pdfua/` is the cheapest cut, and `xfa/` and `media/` wait on `view`. The owner's to decide.
- **2318-X01** (ADR 8840): held. A cursor per group, name and kind in `Data::unconsumed` and `free_attribute`,
  cleared when `give_back` frees a packet node. Choice and unordered sets order each member's `unconsumed` answer.
  8 192 records: 33 574 912 inspections planted back, at most 4 × N after; a choice set of 8 192, at most 8 × N. XFA
  page-one census: identical before and after (17 lines).
- **2318-X03** (ADR 8841): held. `Datasets` reads the record by `merge::find_records` under the config's rule (page
  531: the first data *group*) and global data by `merge::global_values` (page 176: no deeper than a record). A packet
  whose only element is empty now has no record, and a save says so. Two tests that wrote into an empty `<order/>` now
  mark it `xfa:dataNode="dataGroup"` (page 150, Example 4.31) and expect the merge's re-normalised Data DOM.
- **2320-L09** (ADR 8842): held, except the page-tree row, which ADR 7294 had answered. `Site::has_a_built_answer`
  counts the photograph (`fenced::ROWS`); `Site::is_a_gap` leaves out the fence and `not-this-target`.
  `--remedy-sites` prints the photograph's conditions, or a settled refusal's own word. `archive_unbuilt` asks
  `is_a_gap`, and its doc no longer claims to count the converter's refusals (the corpus sweeps count those).
- **Ledger**: §10.4.2.1, §10.4.2.5, §11.4.7 and §K.2 stay `implemented`; §K.2 gains the two X03 tests. Owner audit
  files: none. **Left of Q056**: nothing; the other crate-map rows (A03's gate list) and the shipped press's corners
  (2308-D01) are other findings' work.

**Habit.** Run the before-census from a binary built before the first edit, and keep the binary: the release build
reads the sources while compiling, so an edit made during that build would end up in the "before" census.
**Teaching**: re-read whole and stamped, unchanged: the page walk's whole walk and Stage 4, the form walk's and the
text walk's whole walk, and the PDF/A walk's whole walk and Stages 1 to 5.

**Gates.** `final.sh` covered xfa-form, its 32 reverse dependencies and pdf-render, adding fuzz, the three pdf-model
walks and the census. It ran on the final source with both stamps equal: fmt 0, clippy 0, bins 0, Windows lint 0, nextest
0 (10 357 of 10 357), audit-diff 0 failed of 0 expected, doc 0, fuzz 0, corpus 0, raster_golden 0 (974 held, 0
moved), drawn_while_read 0, census 0 (identical), and conf 100 (564 of 565; the failure was this paragraph's
placeholder). Run before it: `repair_census` 0. Conformance alone was rerun on this record: exit 0 (565 of 565).
