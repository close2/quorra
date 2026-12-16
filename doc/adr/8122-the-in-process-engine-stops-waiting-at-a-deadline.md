# 8122 — The in-process engine stops waiting at a deadline

Session 2989. Status: **accepted**. Finding 2483-J06. Context: ADR 1590 (the budgets, and the
worker's kill for what they cannot see), ADR 1609 (the worker's deadline, measured),
`crates/pdf-script/src/engine/mod.rs`.

## What was wrong

`pdf_script::Engine` is public and documented as a runner a view state can be handed.
`run_request` waited on its realm's answer with no deadline. Work inside one native call that calls
back into script (a `forEach` callback, a sort comparator) never yields to the budget's poll loop,
and ADR 1590 gives that case to the worker's kill, which `Engine` does not have. A host taking the
type at its word would hang its thread for good, holding the engine's mutex.

## Decision

`run_request` waits `Engine::deadline`. A run not answered by then is abandoned with its realm. A
thread cannot be killed, so it is sent nothing more and left to end. That run and every later one
are declined with the sentence saying so, as a lost worker's scripts are.

The default, `Engine::default_deadline`, is twice the budget's wall and never under a second. The
wall is measured between slices, so twice it is a slice's room at any budget. The floor is there
because an unoptimised build on a loaded machine is slower than the worker's measured 103 ms, and
this deadline exists for the run that never answers, not to race a slow one. `with_deadline` sets
another. The realm is built before `start` returns, so the deadline bounds the run, never the build.

## Test

`realm.rs`'s `an_engine_stops_waiting_for_a_run_at_its_deadline` (the finding's own script, a
300 ms deadline, answered in under 3 s, the next run declined).
