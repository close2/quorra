# 3078 — a test under Miri states its claim at the least figure, and script tests hold unhurried clocks

2026-12-19, `pdf-viewer-lane3`, branch `round-3078` on `main` `e2794f9ea`. ADRs 8821 and 8822 (8823
to 8828 unused); no question. Lane 3.

- **`miri (pdf-render)`** (ADR 8821): the job's stamped log gives each test's interpreted time.
  50476063695 (timed out) spent 1 211 s on its first 243 tests, none slower than in 50166648811 (the
  last healthy run, 2 774 s of tests), then 53 minutes in one test:
  `shading::tests::a_mesh_whose_boxes_pass_the_budget_is_refused_before_it_is_painted`, new since that
  run; in 50449244898 it took 29.5 minutes. Nothing hung or grew but it. It placed 2^18 copies twice
  and drew a thousand on 63 by 63. Now 256 copies over 4096 by 4096 are refused at their boxes' count
  (255 asserted admitted), the thousand admitted over 1000 by 1000 and drawn on 4 by 4. Locally,
  that test alone under Miri, at load ~100: before, unfinished at 3 601 s, stopped by its hour's
  timeout; after, passed in 142 s wall, Miri's compile of the crate included. The whole library was
  not run to its end here: beside the gate run it reached 185 of 343 tests in 2 673 s, 5.5 times
  CI's 482 s for the same tests. No ceiling raised, no test ignored.
- **`viewer-confined` `scripts`** (ADR 8822): three tests still ran at `pdf_script_worker::DEADLINE`
  (250 ms), and a run killed there keeps nothing it raised. Two hundred busy loops pinned with the
  test (`taskset -c 11`; forty failed nothing): before, the beep test failed 3 of 4, `at_on_…` 3 of
  3, `a_script_waiting_…` 1 of 3; after `confined_unhurried`/`opening_unhurried` (and the waiting
  test's loop bounded past its runs' deadline) 4 of 4 each, and the whole file 11 of 11 under them.
- **Left**: todo 74 §16's `prepare.rs::of` cut not reached. Miri's other long tests
  (`a_uniform_run_is_the_run_every_middle_would_have_made`, 15 minutes healthy; `resampling`'s
  column sums, 9.5) are within the ceiling and unexamined.
- **Ledger**: no row touched (test code only). **Teaching**: no stage owed; none re-read or stamped.

**Gates.** `final.sh` over the two edited crates and their 40 further reverse dependencies: fmt 0,
clippy 0, bins 0, Windows lint 0, nextest 0 (12 775 of 12 775; audit-diff 0, failed 0, expected 0),
rustdoc 0, conformance 100 (this paragraph's placeholder alone); the two stamps are equal. No fuzz
stage (no public type changed) and no `pdf-model` corpus stages (no crate below `pdf-render`
edited). Then conformance alone, rerun on this paragraph: 562 of 563, `wait::the_waiters_self_test_holds`
failing once at load ~300 (a `tools/wait.sh` queue case, untouched here); it passed alone, and a
second rerun of the whole crate on this text: exit 0 (563 of 563).
