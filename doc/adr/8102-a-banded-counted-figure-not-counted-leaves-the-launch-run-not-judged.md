# 8102 — A banded counted figure that was not counted leaves the launch run NOT JUDGED

Session 2987. Status: **accepted**, built in `crates/viewer-ui/tests/launch_path.rs`
(`uncounted_banded`, the final verdict). Context: ADR 3958, ADR 8101, ADR 0917 (the counted open), ADR 2944,
ADR 3934; `doc/todo/02` section 2; the owner's `doc/questions/A29`. Answers review 2387's Y25.

## Context

`doc/todo/02` section 2 says the counted half of the launch gate judges "the figures a machine cannot move ... on any
machine at any load". Without `valgrind`, or without the `script_first_run` example, a row's
`open_kinstructions`, `frame_kinstructions` or `script_first_run_kinstructions` is printed `NOT COUNTED` and the
run still passed: `opt_demo`'s script band could go unjudged in a green run. ADR 3958 closed the same hole for
clocks only.

## Decision

Each counted figure **whose row states a band** and that the run could not count is named, by row and figure and
missing tool, and after every assertion the run ends `NOT JUDGED` (ADR 8101) naming them, beside the clocks' reason
where both hold. Not a failure: a gate fails only on a figure it judged (ADR 3958), and the figure was not judged.
No band moves; a figure whose row states `none` is printed and costs nothing, as before.

## Consequences

A machine without `valgrind`, or a run without the example built, can no longer be green on the launch gate. The
round's `tools/state.sh launch` and the merge's line both build the example inside the hold, so neither changes on a
machine that has the tool.
