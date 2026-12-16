# 8101 — A gate that judged nothing fails its own test, not the whole test binary

Session 2987. Status: **accepted**, built in `tools/conformance/test-support/not_judged.rs` (`fail`, `MARK`),
`crates/render-raster/tests/turn_path.rs`, `crates/viewer-ui/tests/launch_path.rs`, `tools/state.sh`
(`judged_nothing`, `--judged-nothing`) and `tools/batch.sh` (`run`). Amends ADR 3958's mechanism and keeps its
verdict. Answers review 2387's Y24. Test: `conformance` `state_sections::a_gate_that_judged_nothing_is_named_not_judged_and_a_sibling_failure_is_not_hidden`.

## Context

ADR 3958 ended a run that judged none of its figures with `std::process::exit(3)` from inside the gate's test.
`tools/state.sh` and `tools/batch.sh` run `turn_path` whole with `-- --ignored`, and that binary has three
`#[ignore]`d tests: the gate, the planted busy device and the fingerprint. An exit from one test ends the process,
so a sibling still waiting on `THE_DEVICE` was killed unrun and a sibling that had already failed was folded into
the 3, which `state.sh` reads as "nothing failed".

## Decision

The run that judged nothing **fails its own test** with the message `<gate>: the run is NOT JUDGED — <why>`
(`not_judged::fail`, a panic), after every assertion of the run, as before. The harness then runs every other
selected test and counts them all. `tools/state.sh --judged-nothing` reads a failed run's output: it is a run that
judged nothing exactly where at least one test failed with that message and the harness's `test result:` lines
count no more failed tests than there are such messages. `state.sh`'s `run` names such a section `NOT JUDGED` and
keeps it out of `status` as ADR 3958 did; `batch.sh`'s `run` writes it as `exit=3`, the status the train has always
read for it. A run with any other failed test beside it is a failure.

The mark is not the bare `NOT JUDGED` that one figure's line prints (`launch_path` prints several), so one figure's
line never stands for the run's verdict.

## Consequences

Run alone under `cargo test`, a run that judged nothing now exits 101 rather than 3: red, never green, which is the
direction Q03 asked for. The two scripts keep 3 as the name of the verdict. Waiting for the harness's end inside the
process was the other way; libtest has no hook after its last test, and a test that counted its siblings would have
to restate libtest's selection rules.
