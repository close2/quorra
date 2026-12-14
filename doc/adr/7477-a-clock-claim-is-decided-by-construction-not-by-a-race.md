# 7477 — A test whose claim raced a clock decides it by construction

Session 2909, a host round. Status: **accepted and built** (`pdf_model::popup`'s `thread`; tests in
`pdf-script-worker/tests/form_script.rs`, `pdf-model/src/popup.rs`, `pdf-model/tests/hostile_host_reads.rs`,
`pdf-sandbox/tests/run_here_within.rs`). ADRs 4998, 5014, 5021, 5070, 7390, 3150, 1590; amends 4830.

## Context

Three tests failed on machines where nothing was wrong with the code. In each, a clock decided the claim:

1. `an_activation_a_run_s_deadline_ends_names_the_deadline` handed the worker a 1 ms deadline and trusted
   the realm's build to outlast it. On a CI runner the deadline's watchdog thread woke after the answer
   had come, and the run's value was kept.
2. `a_page_of_replies_to_one_note_threads_in_time_linear_in_the_page` compared the quickest of three wall
   times at two sizes (ADR 4830). Under load the ratio moved, and the test failed in rechecks and in CI.
3. `run_here_within.rs` asked a 50 ms sleep to answer inside a 200 ms budget. On macOS no thread's
   processor time can be read, so the wall is the whole budget (ADR 3150), and the runner's sleep
   overran it.

## Decision

Each test now asserts the claim it was making, and no machine speed can decide it.

1. **A run only the deadline can end.** The script is 10^18 callbacks inside three nested `map` calls.
   This is ADR 1590's named gap: inside one native call no slice yields, so the engine looks at
   neither its wall nor its steps, and each call stays under its loop, recursion and element limits.
   So the worker answers nothing until it is killed, whatever the deadline's length. Probed with a
   3 s deadline, it said "had not answered after 3000 ms". The 1 ms stays, so the test stays quick.
2. **The threading's work is counted.** `popups` now hands the identities to `thread`, which is generic
   in the key and makes every comparison through it. The unit test counts comparisons with a key
   whose `Ord` counts. The counts are 425 000 and 1 800 000 at 12 500 and 50 000 replies (×4.24).
   With the B11 scan planted they are 156 312 500 and 2 500 250 000 (×16). The test asserts under
   ×8, the geometric middle, as ADR 4830 did. The integration test keeps the hostile file and asserts
   what it threads into: one window, its 49 999 replies in the page's order. Its processor bound is
   the harness's hang guard.
3. **A run that waits on its caller.** The work waits on the caller's first look for other work, so
   the look comes before the answer by construction. Each budget of work that ends by itself is a
   one-minute hang guard (ADR 5021). The comment's sentence about a processor budget shorter than a
   sleep was never what the code tested: its budget was longer than its sleep. ADR 3150's proof and
   `clock.rs`'s unit tests carry that claim.

The sibling `a_form_s_javascript_is_held_to_the_wall_its_host_states` is not this race. Its 1 ms wall is
the worker's own clock, read inside the worker against its own elapsed time. Load stretches that time,
so load only makes the wall fire sooner. Only a machine some 400 times faster than this one could finish
its 20 000 iterations inside a millisecond. It stays, under the load run below.

## Rejected

- **A counter in `popups` for the test's sake** (ADR 4830's reason not to count). The generic `thread`
  adds no counter to library code. It moves the identity decisions into a function of their own, and
  the count comes from the key the test supplies.
- **A wider bound or more repetitions**, which only move the load at which each test fails.

## Consequences

`thread` makes every identity decision `popups` takes. A scan added back into `popups` outside it would
not be counted, so `popups` keeps no lookups of its own. The load run is ADR 5070's: each test pinned to
one processor beside eight busy loops. Record 2909 has the counts.
