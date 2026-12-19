# 8822 — Every script test whose claim is not the clock is held to unhurried clocks

Session 3078. Status: **accepted, built** (`crates/viewer-confined/tests/scripts.rs`). Completes ADR
8727; ADRs 1609 (the deadline), 1794 (`OUT_OF_THE_WAY`), 5416, 5445, 5447, 4998, 5070, 7885.

## The failure

`a_script_s_beep_and_console_cross_as_the_in_process_viewer_raises_them` failed once in a gate run
under load (the in-process side raised no events) and passed alone. ADR 8727 held three tests to
`unhurried`'s clocks; three more still opened with `viewer_host::scripting(Scripts::On)`, whose worker
kills a run at `pdf_script_worker::DEADLINE`, 250 ms, and a killed run keeps nothing it raised or
assigned: this one, `at_on_a_document_whose_scripts_hold_nothing_is_polled_without_a_call` and
`a_script_waiting_on_a_person_is_polled_until_it_has_finished`.

## Reproduced

Two hundred busy loops pinned with the test to one processor (`taskset -c 11`, the test's threads
and its workers inherit the mask), `--test-threads 1`. Forty loops, ADR 8727's figure, failed none
of five runs of the beep test: the exchange sleeps between frames and the scheduler's wake-up credit
carries it past forty spinners. Before: the beep test failed 3 runs of 4 (either side empty),
`at_on_…` 3 of 3 ("the calculation ran"), `a_script_waiting_…` 1 of 3 (its thirty-second wait for
the resumed run, which had been killed at the deadline and could never resume). After: 4 of 4 each.

## The decision

1. The three open with `confined_unhurried` (and the beep test's in-process side with
   `opening_unhurried`): the deadline and the wall are `OUT_OF_THE_WAY`, the runners otherwise the
   product's. What a run leaves is their claim, not how soon it leaves it.
2. The waiting test's loop is bounded by twice `OUT_OF_THE_WAY`, past the deadline its runs are
   held to: a run that has not resumed by then was killed on this side and never will, so the loop
   ends either way and a bound shorter than the deadline no longer decides the result.
3. `a_looping_script_is_killed_at_the_deadline_on_this_side` and
   `a_document_whose_scripts_kill_their_worker_stops_running_scripts` keep the product's clocks: the
   deadline is their subject.
