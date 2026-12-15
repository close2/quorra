# 7766 — A joined thread is waited out of the task list before a count

Session 2945. Status: **accepted**, in `viewer-confined`'s `worker::tests`.
Context: ADR 6805 (a superseded preparation stops), review 2317 finding C08, ADR 4998.

## Context

`a_superseded_preparation_stops_and_the_next_is_prepared_after_it` counts `/proc/self/task` right
after the second document's `Preparing::start` and asserts at most one preparation thread beside the
count before it. It failed once in a workspace gate run (round 2937), at that count, and passed alone.

## The cause

`start` takes one of two branches. Where the first thread's closure has not returned, it waits and
starts nothing. Where it has returned — the test makes the thread linger a second in a thread-local
destructor after it — `start` joins it and starts the second. A join returns when the kernel clears
the thread's tid, before the kernel takes the task out of `/proc/self/task`; the test's `JOINED`
already says so and waits for that before its last count, but not before this one. Under load the
window is wide enough to count the joined thread beside the second: eight processors with 24 busy
loops, 1 of 60 runs failed unforced (8 of the 60 took the join branch), and 4 of 60 with the test
forced into the join branch, each with the count two above the one before.

## Decision

Where the second `start` took the join branch (`!preparing.waiting`), the test waits, behind a
sixty-second guard against a hang, for the first thread's name (the first entry of `JOINED`) to
leave the task list, then counts. The same helper serves the last count. The worker is unchanged:
the join is what orders the threads, and the test's ordering assertion is what proves it.

## Consequences

The wait cannot hide the defect it might seem to: a `start` that dropped the first thread unjoined
starts the second while the first still lingers, and the ordering assertion fails (planted: it fails
with `[(_, false), (_, false)]`, forced and unforced). Under the same load, 60 of 60 pass forced into
the join branch and 60 of 60 unforced.
