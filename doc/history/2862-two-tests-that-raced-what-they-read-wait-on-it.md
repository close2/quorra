# 2862 — two tests that raced what they read wait on it, and a third left with its evidence

2026-12-13, `pdf-viewer-lane7`, `round-2862` (`main` at 7e03e0248), a host round: three tests that
failed under load or in CI and passed alone (ADRs 4998, 5014, 5021, 5070). ADR 7101, trap 337.

- **`viewer-confined` `a_superseded_preparation_stops_and_the_next_is_prepared_after_it`** (CI runs
  49020463081, 49026922189: 7 threads against 6). The child counted `/proc/self/task` right after a
  join, and `join` returns before the kernel takes the task out of `/proc` (ADR 3181's finding). A
  probe saw a joined thread still listed in 547 of 20 000 joins idle and 4 465 of 5 000 pinned beside
  eight busy loops. The test itself passed 50 pinned runs before the fix. Each preparation thread now
  records its tid and whether the lingering thread's destructor had finished at its start. The child
  waits for those tids to go, and asserts the later preparation began after the earlier one was
  joined, so a dropped handle still fails. Test-only. 20 of 20 pinned runs after.
- **`viewer-gtk` `a_link_clicked_through_the_worker_is_followed_as_in_process`**. On a display shared
  with other windows, a leave arriving after the worker's answer cleared the window's point. `under`
  read `Nothing` while `heard` named the point. Reproduced in 2 of 20 runs pinned beside busy loops,
  with GTK tests opening windows on the same display (`pointer.rs:206`, `Nothing` against `Link`).
  `hover` now also requires the window to hold the test's point. Test-only. 20 of 20 after.
- **`viewer-ui` `a_floating_window_opens_shows_its_clip_and_closes_with_it_under_a_running_loop`**:
  not reproduced in 50 pinned runs on a loaded display, and nothing changed. The only failure was in
  round 2845's recheck, whose `grep` dropped the child's message. Reading the child found no step that
  reads the clip's wall clock between two turns. The next failure's full nextest log decides it.

Instrument: the handover's, eight `while :; do :; done` loops and the test under one `taskset -c N`,
with a GTK suite looping on the same Xvfb display for the two window tests, and a probe that spawns,
joins and counts `/proc/self/task` at once; worked in `~/scratch/agent/r2862/`.

**Gates.** One run of `final.sh` on the final source, over `-p viewer-confined -p viewer-gtk -p
viewer-ui` (the edited crates and every reverse dependency): fmt 0, clippy 0, bins 0, Windows lint
0, nextest 0 (496 run, 496 passed, 4 skipped; the failures equal `expected-failures-current.json`'s,
none), rustdoc 0. Conformance first read 100 on this record alone: a scratch path, and this
paragraph unwritten. Rerun after the correction and a fast-forward to `main` at 6548046f3:
conformance 0 (540 run, 540 passed). Fuzz is not owed (no public type changed).
