# Q2697 — Is a print start faster than its floor on CI's runner a failure?

Source: the lane orchestrator, 2026-12-22; ADRs 5223, 7397; `doc/questions/A2223`, `A2358`.
Status: **open** — answered when `A2697-is-a-print-start-faster-than-its-floor-on-ci-s-runner-a-failure.md` exists beside this file. No merge waits for it, but CI's
`print-windows` job is red on it.

## The situation

CI run 50996335235 (`8cac5bf51`, 2026-12-22) failed `print-windows` on one figure: the median `hello_ms` of its two judged starts
was **2.705** against the `github-windows-latest` row's **2.71 .. 6.36** in `doc/checks/print-start.toml`. The start was too fast by
0.005 ms. Its other stages also read near their floors: `profile_ms` 0.328 (0.32 .. 0.80) and `created_ms` 1.633 (1.56 .. 3.68).
All three figures low at once is what ADR 5661 read as a faster runner in GitHub's pool rather than a change in the worker.

This is the row's fourth question about the pool's spread: `A2138` (measure, then widen), `A2153` (both ends recomputed over four
runs, after a run under the floor) and `A2223` (the median judged, over seven runs) each moved the band or its judge.

You answered the same question for the page turns in `A2358`: a `turn_path` figure under its floor names no slowdown and holds
nothing, at any load (ADR 7397). That answer is about `turn_path`, so the print start's judge, `start_band`, still fails both ends.

## The question

1. **`A2358`'s rule holds here too**: `start_band` prints a figure under its floor as below its band and fails only one above its
   ceiling. No band moves. The cost is ADR 7397's: a stale high band would hide a regression that only climbs back up to it.
2. **Recompute the row** over the sixteen warm starts of the eight runs by ADR 5223's rule 3: `hello_ms` becomes 2.25 .. 6.36,
   `profile_ms` 0.27 .. 0.80 and `created_ms` 1.38 .. 3.68. The next faster runner asks this again.
3. **Keep both**: the job stays red whenever a fast runner is drawn.

Recommended: 1. The floor on this clock tells us which machine GitHub gave us, not something about the program, and it needs no
further readings.
