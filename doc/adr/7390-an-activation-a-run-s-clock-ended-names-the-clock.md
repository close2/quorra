# 7390 — An activation a run's clock ended names the clock

Session 2898, a script round. Status: **accepted and built** (`pdf_model::xfa::Ended::Stopped`,
`activate.rs`'s `stopped` and `finish`; `view/scripts/form.rs`'s `ThroughRunner` sentence; tests in
`pdf-script-worker/tests/form_script.rs`). Context: ADR 2525 item 6, ADR 7333's "The cause".

## Context

A run comes back past the steps it was handed in two cases: it spent them, or a clock its runner
holds it to stopped it — the worker's deadline (the client answers `steps_left + 1`), the form realm's
wall (the engine answers the same), or the view state's sequence budget (`ThroughRunner` answers
`u64::MAX`). XFA 3.3 page 380 has the activation end either way, and it did, but its sentence said
"the activation ended on its steps limit" for all of them. Round 2887's flaky test printed that line
for a run that had spent almost no steps, and ADR 7333 had to find by probing which clock it was.

## Decision

1. **The activation keeps the sentence of the run that ended it.** Where a run comes back past what it
   was handed with a refusal, and nothing ended the activation before it, its sentence is kept; the
   activation's last line is then "the activation ended after N runs on a run that was stopped (…)",
   quoting it. Each runner's sentence already names its bound: "its worker had not answered after
   250 ms and was stopped", "it ran longer than its wall-time budget of 100 ms", "it spent more than
   its step budget of … engine steps". The sequence budget's now does too: "the scripts' sequence
   budget of 1000 ms was spent before it ran".
2. **`Ended::Stopped` is its typed answer.** `Ended::Budget("steps")` stays for the activation's own
   pool of steps running out between runs, which no run reported.

## Rejected

- **A field on `pdf_model::xfa::Ran` naming the clock.** The owner's audit test
  `viewer-core/tests/document_trigger_timing_residual_audit.rs` builds `Ran` by struct literal, so a
  field would break it, and the clock would still have to cross `pdf-script-worker`'s `Done` frame,
  the confined relay's answer, and every runner that wraps another. The run's own sentence already
  crosses all of them unchanged.
- **Telling a clock from a count by the step figure** (`u64::MAX` against `steps_left + 1`): a
  convention between processes that no type states, and the in-process FormCalc runner answers the
  same figure for a spent step budget.

## Consequences

`pdf-formcalc`'s census example counts a stopped activation under its own line. The sentence that
ended an activation is longer, and it is the one a person most needs, so it stays kept past the
report's cap as before.
