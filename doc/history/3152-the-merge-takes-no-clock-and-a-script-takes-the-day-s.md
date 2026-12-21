# 3152 — The merge takes no clock, and a script takes the day's clock rows on a drained machine

2026-12-21, `pdf-viewer-lane7`, branch `round-3152` off `main` `f26be544b`, brought to `635ee64c8`.
ADR 9415; no question. Lane 7, perf: ADR 9366's owed tooling.

- **Counted-only mode.** `turn_path` gets `PDFVIEWER_TURN_CLOCKS`: without it the gate spawns no
  child and holds each row's command witness, interpreted once in-process (`frame_cost::read`), in
  about four seconds. `launch_path` without `PDFVIEWER_LAUNCH_CLOCKS` no longer takes its two
  cold-shader-cache clocks. `tools/batch.sh gates --merge` sets neither variable; `--clocks` sets
  both. Both walks stay in `clock_gates`. `tools/bands.sh retake turn` and `doc/verify.md` set the
  new variable; `tools/state.sh turn` is counted unless a round exports it.
- **Daily clock run.** `tools/daily-clocks.sh`: refuses a tree off `main` or with tracked changes;
  waits (`--wait`) or stops (75) while a toolchain, valgrind or walk process or a load over the
  physical cores remains, naming each with its owner; builds every program first; walks
  `launch_path` then `turn_path` alone in the `--lock --clock` hold; writes
  `doc/checks/clock-runs/<date>.md` from the walks' new `clock row:` lines, with the day's merge range
  (from the newest record's commit). Red prints the bisect range. `--dry-run` and `quiet` are the
  checks alone. Place argued in ADR 9415 (a day's run is not a round; `doc/history` is per round).
- **Dry run** against the main checkout at `635ee64c8`: refused first on the `doc/pdf.js` gitlink
  (now `--ignore-submodules`), then named each process it would wait on (another account's `cargo` among
  them), the range `4a0816ee2..635ee64c8` (32 commits), five builds, two walks and the record path.
- **Finding.** Under `release` the counted `turn_path` holds all twelve witnesses; under the `test`
  profile five read differently (`issue12841_reduced` 1/2, `22060_A1_01_Plans` 54/70, `issue13931`
  512/513, `issue14415` 958/959, shared-resources p2 3/4), a clock-mode child too. Left as a question.
- **Tests.** `conformance --test daily_clocks` (new, five tests: the drain, three verdicts, the row
  prefix in both harnesses; the drain's walk pattern and the verdict's exit half each planted out and
  seen to fail); `batch`'s launch-gate test now holds both lines' clock arrays to the `--clocks`
  branch; `turn_path`'s `a_witness_that_moved_is_named_and_one_that_held_is_not`.
- **Habit.** A new `tools/*.sh` that builds runs under `--task-budget`, and a locked run sets no
  `RAYON_NUM_THREADS`: `conformance --test bounded` names both.
- No spec clause touched, so no ledger row; no owner audit file edited.
**Gates.** `final.sh` on `635ee64c8` plus this tree, `-p render-raster -p viewer-ui -p conformance` (test
files and tools alone changed, so no reverse dependency builds differently); stamps equal: fmt 0,
clippy 0, bins 0, Windows lint 0, nextest 100 (997 run, 996 passed; the one failure `records`,
this paragraph not yet written), doc 0, conformance 0, programs 0, `turn_path` 0 (counted, 12 of 12
witnesses), `launch_path` 101 (counted: 7 counted rows out), fuzz 0. The same seven, to the third
decimal, with `main`'s `launch_path.rs` in this tree: `main`'s, not this change's (the ISO open row is
Q2644's). `audit-diff`: failed 1 (`records`), expected 0. ADR and record corrected after the run;
conformance rerun whole after this paragraph, `records` with it: 573 run, 573 passed.
