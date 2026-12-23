# 3189 — A page turn's work is counted at the merge

2026-12-23, `pdf-viewer-lane4`, `round-3189` at `319a2b254`. Review 3185's group F6, from a brief of the orchestrator.

- **K13.** Every row of `turn-path.toml` states `interpret_kinstructions`, the instructions its page's interpretation executes, by
  callgrind as the difference of two children ([ADR 9609](../adr/9609-a-turn-page-s-interpretation-is-counted-at-every-merge.md)).
  First bands from five runs, one per cent each side; the shared-resources turn a tenth, its noise being that of two children
  of 1272 million. The planted second interpretation turned the gate red on eleven rows of twelve; `images.pdf`'s decode is
  answered by the document's memo the second time. About 2 min 50 s of processor time a run.
- **K12.** Round 3229 had fixed it; its tests were read, nothing was changed.
- **K14.** A daily record names the commit the next range starts at, and a day that left a clock row unjudged leaves the start
  where it was ([ADR 9610](../adr/9610-the-next-day-s-range-starts-where-every-clock-row-was-judged.md)).
- **K15.** The run waits out its own load before each walk, and one stopped between its walks records what it took
  ([ADR 9611](../adr/9611-a-day-s-run-waits-out-its-own-load-and-records-what-it-took.md)). Three new tests in
  `daily_clocks.rs` failed on the old script for these two.
- **`peak_anon_mib` of the signed form.** Not 2 MiB pages (none in eighteen children) and not the program: the figure
  follows the device's part it subtracts, correlation -0.98. `peak_heap_mib` says it steadily.
  [Q2689](../questions/Q2689-which-figure-judges-page-one-s-memory-on-the-signed-form.md) asks; no band moved.
- **`/Rotate 90.0` on a page tree node.** Four tests, over a page moved, split off, updated and linearised: red with
  `as_integer` at the three readers, green as the tree is.
- **Uncounted still.** The sandbox worker's decode, and everything after the display list: the clocks hold them, once a day.
- **Ledger.** No row touched.

**Gates.** On the tree as handed over, `final.sh`: fmt 0, clippy 0, bins 0, Windows lint 0, rustdoc 0, nextest 0 over the four
product crates touched (1668 passed; audit difference failed 0, expected 0), fuzz check 0, release programs 0. nextest and rustdoc each needed
a second run: the first nextest build passed the 10 GiB ceiling (137), and the first rustdoc hung on its own lock until it was
stopped (101); with eight build jobs both ended 0. Conformance 100: 593 of 594, the one red being
`every_stamped_stage_was_read_after_its_files_last_changed`, which names files of the base's own rounds and none of this one's.
`turn_path` 0 and 0, `launch_path` 0 and 0, counted mode, no row outside. `records` alone: 0.
