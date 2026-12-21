# 3124 — Six findings of four audits are answered: a fold, a sweep, a depth, a split, a language, an offset

2026-12-21, `pdf-viewer-lane6`, branch `round-3124` on `main` (`6c8c7b458`). Audit Q061.
ADRs 9190 to 9193; ADRs 9194 to 9197 and Q2624 are unused.

- **2478-E01, confirmed, fixed.** `pdf_render::repeated_subpaths`' proof rests on `B + L` covering the plane
  once, which a rectangle does only at one step each way; Table 74's NOTE 2 lets the steps differ. The fold now
  refuses unless `/BBox` is one step wide and tall within its tolerance. Test
  `repeat::tests::a_box_that_does_not_tile_the_plane_is_not_folded` (`/BBox [0 0 20 10]`, steps 20), failing first.
- **2478-E03, confirmed, fixed** (ADR 9190). `clip_region`'s mark-against-area and, under even-odd,
  mark-against-mark comparisons were pairwise: 120 000 hairline rules took 20.8 s. A sweep over vertical sides
  with a coverage segment tree answers the same in 0.6 s. Tests
  `collapsed::tests::a_grid_of_many_hairline_rules_is_one_fill_and_decided_in_a_sweep` (failing first) and
  `the_sweep_agrees_with_comparing_every_pair` (against the pairwise oracle on a small grid).
- **2480-F04, confirmed, fixed** (ADR 9191). Sixteen calls each under a 190-operator chain overflowed a
  256 KiB thread (SIGABRT). `MAX_EVALUATION_DEPTH`, 528, counts depth across calls and stops by name,
  `Stop::Exceeded("evaluation depth")`. Test `chapter_25::a_recursive_call_under_a_deep_tree_is_refused_by_name_and_never_overflows_the_stack`.
- **2481-A04, confirmed, fixed.** `tree::chunked` dropped a character over 255 bytes; `split_long` cuts it at
  `char` boundaries, sharing its box along the reading direction. Test
  `tree::a_replacement_longer_than_a_run_is_still_in_the_pages_text`, failing first on the old `chunked`.
- **2481-A06, confirmed, fixed** (ADR 9192). `DrawnText::language` carries the catalog's `/Lang` across the
  wire (greeting `PDFVCF29`: `PDFVCF28` is round 3122's, which landed first) and the page node states it. Test `tree::an_untagged_pages_text_carries_the_catalogs_language`.
- **2483-J03, confirmed, fixed in the client; the host half is open** (ADR 9193). `ScriptWorker::with_local_offset`
  takes the host's function from moment to offset and every request carries it; none stated reads UTC, as a
  written choice. Test `end_to_end::a_script_reads_the_readers_local_time`. Open: `viewer-host` states none (the
  tree holds no zone reader), and `pdf-script`'s per-date hook ignores its moment.
- Ledger: §8.7.3.1, §8.5.4, §10.7.4, §14.9.4, §14.9.2.3 rows unchanged (`implemented`, `departed`). Owner audit
  files: none edited. Stamps: re-read whole and stamped, nothing corrected — `how-a-page-lands-on-the-screen.md`
  Stage 7, `how-a-form-field-is-filled.md` Stage 4, `how-text-is-selected-and-copied.md` Stage 3.

**Gates.** `final.sh` (the 42 crates the six touched crates reach, by `cargo tree -i`; fuzz, since public items
changed; pdf-model's corpus, raster_golden and drawn_while_read, since the tiling fold decides what a page draws;
audit-diff), one run on `main` `6c8c7b458`, both stamps equal: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0
(12944 of 12944; audit-diff 0 failed, 0 expected), doc 0, conf 0 (563 of 563, `records` left out), fuzz 0, corpus 0,
raster_golden 0 (unmoved, so no Q), drawn_while_read 0, audit_diff 0. `records` then run alone after this paragraph.
