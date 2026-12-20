# 3097 — A page whose structure was read in part says so

2026-12-20, `pdf-viewer-lane6`, branch `round-3097` stacked on `round-3094` (`c06750b02`, on `round-3089` and `main`
`c7ae6b6e1`). ADR 8974 (8975 to 8981 unused); no question. Lane 6, audit queue Q058: 2325-Y05.

- **2325-Y05** (ADR 8974): fixed. Four bounds cut the accessibility answer without saying so, and each one is now
  part of the answer. `viewer_core::StructureCut` on `PageStructure::cut` has five flags: `depth` (`MAX_DEPTH` 64),
  `nodes` (`MAX_NODES` 8192), `children` (`pdf-model`'s `MAX_CHILDREN` on one `/K`), `page_route` (a route from the
  page to its elements: the parent tree's array, `/Annots`, appearance states, form `/XObject`s, forms nested past
  `MAX_DEPTH`, `unkeyed_widget_owners`' search), and `recovered`, worded as a recovery, where the parent tree and the
  `/K` chain disagree and the whole tree was read. Each flag is set only where its bound bites. The fix starts in
  `pdf-model`: `Tree::identified_children_reading` and `Tree::page_elements` (`PageElements`) keep the flags that
  `identified_children` and `elements_on_page` drop, and those two stay as prefix-only reads. Each hop carries the cut.
  The confined protocol adds one byte after the tagging byte, and the host refuses an unknown bit. The C ABI adds
  `quorra_structure_cut` and five `QUORRA_STRUCTURE_CUT_*` bits, an additive change, so `QUORRA_ABI_VERSION` does not
  move (the .NET interop declares the function and the constants). The AccessKit publisher adds one sentence per bound
  to the page's status group, through `PageNotes` and `build_noted`.
  Tests: pdf-model `a_fan_out_past_the_bound_is_said_rather_than_dropped`; viewer-core `tests/structure_cuts.rs`
  (9000 paragraphs, a 70-deep chain, a 65 537-wide `/K`, disagreeing chains, and a page inside every bound read
  whole); viewer-confined `a_cut_with_a_bit_no_build_writes_is_refused` and the round trip; viewer-accessibility
  `a_page_read_in_part_says_where_it_was_cut`; viewer-ffi's C program reads the cut and is refused past the last
  entry, and the header, interop, query-list and entry-point counts agree. `doc/todo/31`'s owed `MAX_NODES` entry
  is removed.
- **The greeting**: `MAGIC` moves `PDFVCF25` to `PDFVCF26` once, covering this byte and round 3094's language runs,
  which were added without moving it; `doc/ui-boundary.md` names it. Round 3091 (lane 5) also moves it to
  `PDFVCF26` on its own branch, so whichever of the two lands second takes `PDFVCF27`.
- **Ledger**: §14.7.2, §14.7.5.4 and §14.8.2.5 stay `implemented`. Owner audit files: none.
- **Teaching**: re-read whole: the page walk's whole walk and Stage 7, the form walk's Stage 1, and the text walk's
  whole walk and Stages 2 to 5. One sentence was added to the text walk's Stage 3 (the walk's bounds, said in
  `PageStructure::cut` and the status group, ADR 8974), and the rest are unchanged. All eight are stamped.

**Gates.** `final.sh` ran once on the final source and covered pdf-model and its 31 reverse dependencies, plus fuzz,
the Windows lint, and pdf-model's `corpus`, `raster_golden` and `drawn_while_read` under `--profile gates`. Both stamps
were equal. fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0, doc 0, conf 0, fuzz 0, corpus 0, raster_golden 0,
drawn_while_read 0, audit_diff 0. nextest: 9 588 of 9 588 passed. The hung marker had been cleared, so viewer-device's
hardware tests ran with the rest, 14 `renderer::gesture`, `sharp` and `thread` tests among them. The failures match
`expected-failures-current.json` (empty), so the manifest is unchanged. corpus: every ratchet at its ceiling.
raster_golden: 974 held, 0 moved. `records` alone was run on this record: exit 0.
