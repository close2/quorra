# 2945 — Two flakes read what they claim, and the assembly corpus minimised

2026-12-15, `pdf-viewer-lane5`, `round-2945` (`main` at e818fbe2f), a code round. ADRs 7765, 7766.

- **The pressing flake (ADR 7765).** `confined::tests::pressing::a_press_on_a_control_runs_the_widget_s_down_action_through_the_worker`
  asserted `held.is_empty()` for "a press beside the control is not told". Cause: every test window of a
  run shares one Xvfb pointer, and a crossing as another test's window maps or unmaps is told to the
  worker as a move at any turn of the loop, held while a batch is out. Logged: four copies at once beside
  eight pinned busy loops dispatched 77 moves in 80 runs, 61 while busy, one after `settled`. The test now
  compares what the window told or holds (held count, busy, pointer) just before and after the press;
  the window is unchanged. Plants: two moves before the press fail the old assertion and pass the new;
  a press beside the control told fails the new. Loaded and crowded: 80/80 plain, 80/80 with the moves,
  40/40 on the final source; round 2938's suite load, 10 rounds of the confined tests, 0 failures.
- **The superseded-preparation flake (ADR 7766).** `worker::tests::a_superseded_preparation_stops_and_the_next_is_prepared_after_it`
  counted `/proc/self/task` right after the second `start`. Where the first thread's closure had
  returned, `start` joins it, and a joined thread stays in the task list a moment after the join.
  Eight processors with 24 busy loops: 1/60 failed unforced, 4/60 forced into the join branch, each
  with the count two over. The test now waits that thread's name out before counting (a 60 s hang
  guard), as it already did before its last count; the worker is unchanged. Plant: a `start` that
  drops the thread unjoined fails the ordering assertion, forced or not. After: 60/60 forced, 60/60
  unforced, 40/40 on the final source.
- **The assembly corpus, minimised.** Round 2932's 11 008 seeds and the 2 224 its run found, 13 232
  inputs (618 MB), merged by libFuzzer's `-merge=1` (what `cargo fuzz cmin` runs; `tools/fuzz.sh` wraps
  only `fuzz run`) in four shards and then once over their 10 046 outputs, `-s none` under
  `tools/bounded.sh --lock --long`, 4 512 s, 0.85 GiB peak: 5 945 files (337 MB), 37 529 edges,
  148 357 features. Every input ran every verb and property once; each merge ended on its first
  attempt, so no crash, timeout or OOM, and no crasher to keep. The set is in the round's scratch.
- **The mutation run did not happen.** `tools/fuzz.sh assembly` at `doc/verify.md`'s 600 s replays the
  5 945 seeds before its first mutation, plain or `-fork=3`, about 45 minutes at 0.3 s an input. Both
  were stopped in that pass; no figure.
- Ledger: no row moved (test-only changes; no clause touched). Teaching: no stamped stage depends on
  the two files. Owner audit files: none. No question.
- Left: the assembly target's mutation run over the minimised corpus, with `-max_total_time` past
  the seed pass (an hour or more, `--long`), or `doc/verify.md`'s 600 s over a smaller seed set.

**Gates.** `final.sh` (stamps 1cfb7d76248d249f, equal), `-p` set `viewer-confined viewer-gtk
viewer-ui`, nextest under `xvfb-run -noreset`: fmt 0, clippy 0, bins 0, windows 0, nextest 0 (509 run,
509 passed, 4 skipped), audit-diff 0 (failed 0, expected 0), doc 0; conformance 100 on this
paragraph's placeholder alone (548 of 549). Conformance rerun alone after it was written: 0 (549 of 549).
