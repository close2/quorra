# 2891 — A retraced edge painted whole-pixel, and a form's run held to its host's wall

2026-12-14, `pdf-viewer-lane7`, `round-2891` (`main` at 1cad6c1b5), a clause round: ADR 7302 built,
then round 2887's flaky form-calculation test. ADR 7333.

- **ADR 7302 is built.** `render_cpu::scan::aliased::runs` sorts its edges and no longer cancels a
  pair stated twice in opposite directions. §10.7.4's NOTE 1 reads "intersects" as "every pixel
  through which its boundary passes, even if the interior of the filling region is empty", so a
  retraced subpath and a zero-width spike now paint the pixels their edges pass through. The centre
  test is unchanged. The anti-aliased branches keep ADR 2330 §4's departure. The retraced-subpath
  test now expects the pixels its two segments pass through, from an open-bounds Liang–Barsky clip.
  A new spike test expects the square's 16 pixels and the spike's 10, counted by hand. Both fail on
  the old converter. Cost on 2887's probe page (callgrind, one thread, four draws less one, over
  three): 262.4 M → 259.8 M instructions a draw (−1.0%), with identical pixel sums.
- ADRs 7270 and 2330 carry amendment lines. §10.7.4's note now confines the departure to the coverage
  lanes, and `pdf_render::collapsed`'s module comment says the same.
- **The flaky test was a clock, not a race** (ADR 7333). Round 2887's stderr said "the activation
  ended on its steps limit", which is how a run stopped by a clock ends an activation. Three clocks
  stood over the run: the 250 ms deadline, the form realm's 100 ms wall, and the one-second sequence
  budget. A form's run carried no wall, so no host could move the realm's 100 ms. `FormRun` now
  carries its host's wall (wire `VERSION` 4), and the worker builds its form realm under it. The test
  gives both sides a runner with deadline and wall out of the way. A new `form_script.rs` test shows
  the stated wall reaching a form's JavaScript; it fails at 0.11 s on the old realm.
- Probe: the test pinned with eight busy loops, and the script worker alone at lower priority through
  `PDF_SCRIPT_WORKER`. The old test failed 3/3 with worker `nice 19`, each with 2887's line. With the
  deadline lifted alone it still failed at `nice 10`, on the realm's wall. With both fixes, `nice 10`
  and `nice 19` stop it only on the sequence budget, which counts the worker's first start. Under the
  brief's probe (eight loops at equal priority) the fixed test passed 10 of 10.
- Teaching: `how-a-form-field-is-filled.md` Stage 4 was read whole against `client.rs` and stamped.
  Nothing in it changed.
- Ledger: §10.7.4 `departed` → `departed` (note; one test renamed, one added). Trap 339. No question
  was filed. Owner audit files: none edited.
- Left: the sequence budget needs a command across the confined wire (viewer-core, viewer-confined).
  `viewer-confined`'s twin test keeps the deadline and the wall.

**Gates.** The round's gate script on the final source (stamps equal, 960334808708c29d): fmt 0, clippy 0,
bins 0, windows 0, nextest 0 (12144 run, 12144 passed, 93 skipped; audit-diff: failed 0, expected 0),
doc 0, model_corpus 0, raster_golden 0, drawn_while_read 0, fuzz 0. Conformance 100, on this
paragraph's placeholder alone; rerun alone on these figures, it exited 0 (540 of 540).
