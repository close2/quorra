# 7397 — `issue14415` joins ADR 7061's load rows, and a `turn_path` figure below its band holds nothing

Session 2899. Status: **accepted**. Amends ADR 7061 (the owner's `doc/questions/A2358`, 2026-12-14: yes to both parts of
`doc/questions/Q2358`). ADR 7061 stays as written, with an amendment line at its top.

## What the owner decided

1. **`issue14415.pdf` p1 joins ADR 7061's list, under the same counts rule.** Its **turn and seventh** are named: those are the
   two figures round 2857's gate run read outside (43.42 and 44.08 ms against 26.1 .. 41.0 and 24.6 .. 37.9, at loads of 15 to 20),
   and the counts behind them are in ADR 7061's last section (six children an arm, least ratio 0.979, median ratio 1.006,
   `commands` 959 and `step_bytes` 1 767 084 in all twelve). Its **step** is not named: no reading of this row's step missed,
   so a miss there still holds, as every figure of a listed page that is not named does (ADR 7061 decision 5).
   The rule is ADR 7061's, unchanged: a run read at a one-minute load over ten, at least six children an arm of the gate's
   child under `perf stat -e instructions:u`, `main`'s binary beside the branch's, the branch's least and median each within 3 %
   of `main`'s, `commands`, `step_bytes` and `step_uploads` equal.
2. **A figure below its band holds nothing, at any load.** A figure under the floor names no slowdown, and a band taken at a
   busier machine's load reads a quicker one this way (round 2857: `issue12841_reduced`'s turn 70.19, seventh 70.18 and step
   4.40 ms against floors of 78.10, 77.60 and 6.52). It needs no counts, only the figure's direction. A figure above its
   ceiling is read as before.

## How the rule is encoded

- `crates/render-raster/tests/turn_path.rs`: `Band::side` names the three places a figure can lie, and `Tally::figure` prints a
  figure under its floor as `BELOW (holds nothing, ADR 7397)` and does not push it onto the failures; only `Side::Above` fails.
  The row's `commands` witness still fails the run whatever the clock says, so a page that drew less cannot hide under this
  (`only_a_figure_above_its_band_is_a_failure` tests it).
- `doc/checks/turn-path.toml`'s header states it where it formerly said a figure out of the bottom fails.
- `tools/state.sh turn` keeps the `BELOW` lines beside the `OUTSIDE` ones.
- The list of rows ADR 7061 names is prose and is not in a check file: the machine files hold bands, and **no band moves**.
  A band is never widened upward to hold a figure (ADR 6766 allows a retake only at a load under ten).

## Consequences

- Habit 197, `doc/HANDOVER.md`, `doc/todo/02-every-round.md` and `doc/verify.md` name the sixth row and the below-band reading.
- A band left too high holds less than it could: a regression that only brings a figure back up to a stale high band is not
  seen. That is the cost, and retaking at a load under ten is how it is paid.
