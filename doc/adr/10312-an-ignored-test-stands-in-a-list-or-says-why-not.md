# 10312 — An ignored test stands in a list, or says why not

Status: accepted, 2026-12-26. Context: ADRs 1036, 10310. Tests: `tools/conformance/tests/ignored_tests.rs`.

## The question

A test marked `#[ignore]` runs when somebody names it. The check that watched them printed the ones it found in some places and failed for none. So
24 ignored tests stood in no list, and both `pdf_ua_claim` walks, which `doc/todo/02-every-round.md` names, were missing from the merge's command.

## Decision

A test reads every `#[ignore]` of the tree and fails unless one of these is true:

- a line of `gates()` in `tools/batch.sh` runs it;
- a line of the CI workflow runs it;
- the file says `// not a gate:` with a reason, beside the test.

It fails in the other direction too: for an excuse beside a test that a list now runs, for a line of either list that runs no test, and for a line of
`doc/todo/02-every-round.md` that `gates()` does not have.

The match is on package, target, features and name filter, as Cargo and nextest read them, and not on the file's name appearing somewhere.

Tests ignored only under Miri are not walks and are not counted.

## What it costs

A new ignored test cannot be merged without a decision about who runs it. That is the point.
