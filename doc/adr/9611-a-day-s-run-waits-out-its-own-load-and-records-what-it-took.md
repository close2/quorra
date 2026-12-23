# 9611 — A day's run waits out its own load, and records what it took

Status: accepted. Session 3189. Review 3185 finding K15. Amends ADR 9415. No band moves. Code: `tools/daily-clocks.sh`
(`run`, `drained_within`, `record`).

## Context

`tools/daily-clocks.sh` asks for a drained machine before each walk as well as before its builds. Two things followed.

- Where the run judges the whole machine, it reads the one-minute load average, and just after a cold release build that
  is the build's own. A run given no `--wait` stopped there with status 75 each time its builds were cold.
- Where the machine became busy between two walks, the script returned before it wrote the record. The launch walk's rows,
  taken on a drained machine, were dropped, and the script said that nothing had been taken.

## Decision

1. **Before a walk the run waits up to five minutes, or `--wait` where that is longer.** A one-minute average falls to a
   third in a minute, so five are enough for a load the run made itself, and bound the wait for one it did not make.
   Before the first build `--wait` stands as given: a machine busy then is somebody's.
2. **A machine busy again ends the walking and not the run.** The walks made are recorded; the others are named, as not
   walked, and count as unjudged: the day is `PARTLY JUDGED`, or red for a row that was red, and its range stays open
   (ADR 9610).
3. **Status 75 means that nothing was taken**, and only that.

## Tests

`tools/conformance/tests/daily_clocks.rs` runs the script in a planted repository whose hold is a stub, so that the whole run is
exercised and nothing is built: `a_run_stopped_between_its_walks_records_the_rows_it_took` and
`a_run_waits_out_what_its_own_builds_left_busy`. Both failed on the script as it was, each with status 75.
`DAILY_CLOCKS_SETTLE` is the five minutes, for the tests.
