# 9784 — A merge runs the tests a feature hides

Status: accepted. Session 3229. Review 3213 findings E05 and E08. Code: `tools/batch.sh`,
`tools/round.sh`, `tools/conformance/tests/bounded.rs`, `tools/conformance/tests/batch.rs`.

## Context

The script engine is behind the feature `engine`, which no workspace member turns on (RFC 0008
section 5.4), so the workspace's test run compiles the engine's tests to nothing and reports nothing.
The merge built with the feature for one corpus walk. The tests of a script's deadline and its memory
ceiling, and the worker's own end-to-end tests, ran in CI alone, and CI holds back neither a round
nor a merge.

`tools/batch.sh check` looks for a round's number left in a source as a name. It looked for `r1` and
three digits, and rounds have been numbered above 1999 for a long time. The line it prints was not
`none` in any case: the kernel's `O_TMPFILE`, spelled `OFlags::TMPFILE`, matched the pattern beside it.

## Decision

1. **The merge runs `cargo test -p pdf-script -p pdf-script-worker --features engine`**, CI's own
   line, and a script round's list names it.
2. **A test file compiled only with a feature must be run by a merge line that enables it.** The
   check reads every `tests/*.rs` of `crates/` and `tools/`, so the next feature is asked about too.
3. **The closing check reads any four-digit round number**, also at the head of a longer name. It
   leaves out by path the files that must spell the shape: the three certificate tests whose subjects
   carry such a name in signed bytes, and the conformance files that plant scratch paths. `TMPDIR` and
   `OFlags::TMPFILE` are names of the system.
4. The one example named after its round is renamed `separation_pixels`.

## What this costs

One more test build per merge, in the profile CI uses. After the workspace's own test run it built in
48 seconds and ran in 20, on a loaded machine. The `gates` profile of the lines beside it was tried
first and took 31 minutes 41 seconds to build there: each of the engine's test programs is linked by
thin LTO, at about fifteen processor-minutes. These tests walk no corpus, so nothing pays for that.

The line found two failures the first time it ran, in `xfa_javascript.rs`. One expected `a\.b` to be
refused, which ADR 9650 had made one name by page 105 of XFA 3.3; the round that decided it could not
see the test. The other holds a count of steps and failed on its 100 ms wall bound under load, so it
now has a bound of a minute.

## Tests

`bounded.rs` holds decision 2 and plants six command lines, two that run the file and four that do
not. `batch.rs` plants three scratch names and one certificate and reads the check's line for each.
