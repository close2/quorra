# 3144 — The PNG predictor's rows are a function of their own, and the open labels one page

2026-12-21, `pdf-viewer-lane7`, branch `round-3144` stacked on `round-3131` (`807268db6`, base
`04b25a283`). ADRs 9350, 9351, 9352 (9353 to 9357 unused); Q2644. Lane 7, the perf lane.

- **ISO 32000-2's open** (`open_kinstructions` 19 038.3 against 18 503 .. 18 878): release builds
  of `6c8c7b458` and main counted by the walk's own command and diffed by function and instruction.
  All +336.9 thousand is `decode_with_parms_reported`'s per-row block, 38 instructions a row become
  41 over 112 269 predicted rows, from `552df04f5` (ADR 9128): the output `Arc` held across the
  loop cost the fat-LTO build a register. The row loop is now `unpredict_png_rows`,
  `#[inline(never)]`: 33 a row, **18 365.1**, which is under the band's floor by 137.9. The two
  heap floor (`open_heap_mib` 1.58 against 1.99) is ADR 9128 holding the stream once. No band moved; Q2644 asks the owner whether the three may be retaken (ADR 9350).
- **Review 2309's P09**: the open labels the page it opens at by one descent of the number tree
  (`tree::number_floor`, `PageLabels::label_of_one`), which answers only along a path whose
  `/Limits` and key order it has checked, and is the whole read's answer otherwise; the whole read
  is the `Preparation`'s fourth part or the first other page's label (ADR 9351). On ISO 32000-2 it
  saves about 4 thousand: that file's 1.62 million is resolving `/PageLabels` itself.
- **P07**: the sound helper is looked for on the opening thread, which hands the `Hearing` back
  with the viewer; the window holds none until it joins (ADR 9352).
- **P08, confirmed and not fixed**: the review's deferral raises posters at `Command::Presented`,
  and `viewer-gtk`'s host, which shows video and has a poster test, never sends `Presented`; its
  posters would never be raised. It stays queued with that reason.
- **Quiet turn walk**: NOT JUDGED — load 108 to 251 through the round.
- **Ledger**: §7.9.7 and §12.4.2 gain two tests each; every row stays `implemented`.
- **Teaching walks**: twelve stages re-read whole and stamped, none corrected — `how-a-page-lands-on-the-screen`
  (1, 7), `how-a-form-field-is-filled` (2, 3, the whole walk), `how-text-is-selected-and-copied` (2 to 5, the
  whole walk), `how-a-signature-is-verified` (5, the whole walk). None names the labels' read, the sound
  helper's lookup or the predictor's loop.

**Gates.** `final.sh` on the stack as it stands (`round-3131` is not in main; no merge or rebase): fmt 0, clippy
  0, bins 0, windows 0, nextest 0 (12 695 passed), doc 0, corpus 0, raster_golden 0, drawn_while_read 0, audit-diff
  0 (failed 0, expected 0), programs 0, fuzz 0; conformance 100, one test, `repair_census`, naming two new defaults
  (`tree.rs`'s `/Limits`, `page_label.rs`'s catalog), which are now marked and written as `PageLabels::read` writes
  them. Rerun after that edit: fmt 0, clippy 0 (`pdf-syntax`, `pdf-model`), nextest 0 (4 354 passed), conformance
  except `records` 0 (563 passed). **launch_path 101**, counted rows only: ISO 32000-2 `open_kinstructions` 18 361.3
  (floor 18 503) and `open_heap_mib` 1.583 (floor 1.99) outside, `peak_anon_mib` 13.7 inside; every other figure
  inside; no band moved (Q2644). **turn_path 101**, clock rows recorded and not judged (ADR 9366), load 16 to 26:
  four rows outside, `22060_A1_01_Plans.pdf` and `issue14415.pdf` turn and seventh, all inside the count rows' reach.
  The `records` test was then run alone, after this paragraph.
