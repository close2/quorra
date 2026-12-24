# 9887 — A run's deadline is tested by processor time

Status: accepted, 2026-12-23; the built part is `crates/pdf-script-worker/tests/end_to_end.rs`.
Context: `a_run_the_engines_budgets_stop_answers_inside_the_deadline`, which failed on a loaded machine.

## The question

The test proves that a script the engine's own budgets stop is stopped before the worker's watchdog would
end the process. It measured that on the wall, so five other builds could make it fail with nothing wrong.

## Decision

The test sums the processor time the worker's process spent on each stopped run and holds that to the same
`DEADLINE`. A run is one thread at work without waiting, so its processor time is what the wall reads on
an idle machine. The runs themselves are given a deadline out of the way, so that load alone cannot end
one by the watchdog; the watchdog has tests of its own. `DEADLINE` is unchanged.

## Not chosen

A longer deadline for the test, which weakens what it proves; a retry on the wall, which passes one time
in several where the budgets are in truth too large; leaving the test out of a merge.

## Consequences

The clock is `/proc`'s, whose tick is ten milliseconds, so the test is compiled on Linux alone, where the
worker ships confined.
