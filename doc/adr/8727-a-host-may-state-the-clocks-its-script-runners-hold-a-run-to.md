# 8727 — A host may state the clocks its script runners hold a run to

Session 3066. Status: **accepted, built** (`viewer_host::scripting_held_to`, `ScriptClocks`).
Amends ADR 5014's construction; ADRs 1609 (the deadline), 1794 (`OUT_OF_THE_WAY`), 5501, 5486,
4998, 5070.

## The failure

`viewer-confined`'s `scripts` tests `a_calculation_through_the_worker_is_the_in_process_one`,
`a_batch_crosses_at_once_and_the_calls_inside_it_are_answered` and
`at_warn_a_form_s_runs_are_said_as_in_process` failed under load and passed alone. The first two
opened with `viewer_host::scripting(Scripts::On)`, whose worker kills a run at
`pdf_script_worker::DEADLINE`, 250 ms; the third had the test's own `Unhurried` runner only at
`on`, so at `warn` it fell back to the same deadline. Reproduced: forty busy loops pinned with the
test to one processor (`taskset -c 11`), `at_warn` failed two runs of three — the worker side's
`Total` was 0, the in-process side's 42.

## The decision

The product's deadline stays: CLAUDE.md names a wall-clock budget for scripts and ADR 1609
measured it. What changes is that a test can state other clocks without rebuilding the runner:
`scripting_held_to(level, ScriptClocks { deadline, wall })` is `scripting(level)` with each worker
built `with_deadline` and `with_wall`, so the desk a held question crosses and `warn`'s sentence
are the product's. The tests' `unhurried` uses it at every level, and the two that opened at `on`
open with `opening_unhurried`, which is `opening` with `unhurried`'s two commands where the level
was. After: the same forty loops, the three tests passed five runs of five, and the whole file
passed under them.

Opening with scripts off and handing the level over afterwards, as the form tests do, was tried
first: the asking half of the batch test then saw no question cross. That ordering is not this
change's subject and is left as found.

No window calls it, so ADR 5014's third point stands: the clocks are a host's to state, and the
worker the untrusted side is killed at whichever deadline the host chose.

## Rejected

Raising `DEADLINE`: it is the product's answer to a person typing, and a test that needs a minute
under load would buy it for every reader.
