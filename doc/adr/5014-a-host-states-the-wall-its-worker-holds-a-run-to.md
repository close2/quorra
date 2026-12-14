# 5014 — A host states the wall its worker holds a run to

Session 2601. Status: **accepted**. Built in `pdf-script-worker` (`wire::Run::wall`,
`wire::DEFAULT_WALL`, `ScriptWorker::with_wall`, `worker.rs`'s `DocumentRealm`). Context: ADRs 1609
(the worker and its deadline), 1794 (`OUT_OF_THE_WAY`), 4998 (counts raced by clocks).

**Amended by ADR 7333 (session 2891): a form's run carries the wall too (`form_wire::FormRun::wall`, `VERSION` 4), and the worker builds its form realm under the first one it is sent.**

## Context

`end_to_end::what_the_budgets_admit_runs_and_what_they_refuse_is_named_not_fatal` asserts two
counts: a 16 MiB `ArrayBuffer` the byte budget admits, and a repeat the iteration limit refuses.
On one processor with eight test threads (`taskset -c 7`) it failed three of three at its first
assertion: zeroing sixteen mebibytes took longer than `Budget::FIELD_EVENT`'s 100 ms of wall, and the
worker built its realm under that budget, fixed in `worker.rs`. The host could move its deadline
(`with_deadline`) but not the wall; ADR 4998 moved the in-process tests' walls and left this one.

## Decision

1. **The wall is a field of the run, which the host states.** `Run` carries `wall` (whole
   milliseconds on the wire, `VERSION` 2); `ScriptWorker` sends `DEFAULT_WALL`,
   `FIELD_EVENT`'s 100 ms, unless built `with_wall`. The worker builds its realm under
   `Budget { wall, ..FIELD_EVENT }` from the first run; every other budget stays the worker's own.
2. **One wall for a worker's life.** The realm is built once (ADR 1602), so a later run stating
   another wall is refused by name rather than run under a budget it did not ask for.
3. **This weakens nothing a product host runs under.** No host but the tests calls `with_wall`; the
   wall was never the outer bound — a worker that does not keep it is killed at the host's deadline,
   which a host could already move — and the worker is the untrusted side, so the host saying what
   the wall is takes nothing from the confinement.

## Rejected

- **The test measuring a count without the allocation**: the 16 MiB admitted at face value is the
  test's subject (ADR 1609's abort), and a smaller buffer tests a different budget.
- **An environment variable read by the worker**: a knob no protocol names, set where the worker is
  spawned, and readable by anything that can set the worker's environment.
- **A `Budget` on the wire**: every budget but the wall is the worker's to hold against a host it
  must not believe (`MAX_SCRIPT_BYTES`' reason); only the wall is a measure of the machine.

## Consequences

The test takes `with_deadline(OUT_OF_THE_WAY).with_wall(OUT_OF_THE_WAY)` and passes on one
processor; with the iteration limit planted out of reach it still fails on the repeat. A new test
(`the_wall_a_host_states_is_the_one_the_worker_holds_a_run_to`) has a 1 ms wall end a loop by name,
and `worker.rs`'s unit test refuses a second wall. Three more runs on one processor found a second
count raced by a clock, `an_expression_past_the_depth_budget_is_stopped_and_the_worker_lives` (one
of three, killed at the 250 ms deadline before its depth sentence came back); it is held off both
clocks the same way.
