# 7733 — A ledger row's test is found as a test, not as text

Session 2941. Status: **accepted**. Answers 2346-Q08. Context: ADR 0016 (the ledger), ADR 1497 (what
kind of evidence a `test =` entry is), `doc/PLAN.md` §5a.

## The finding

`missing_site` accepted a `test = ["path::name"]` entry when the file held the text `fn name(`. A
test commented out, renamed to a plain helper, or left with its attribute dropped still matched, so
an `implemented` row stayed green over evidence no harness runs.

## Decision

- **A function site is a definition the layout reader finds** — `read_functions`, the reader
  `TestClassifier` already used — so a line comment, a `/* … */` block and a string are not
  definitions.
- **Outside a program it must carry a test attribute**: `#[test]`, or a harness's own whose path
  ends `::test`. The census of the ledger's 4 139 function sites found 35 marked `#[gtk4::test]`,
  which a bare `#[test]` match would have refused. `#[ignore]` stays admitted on a test, as ADR
  1497's walk, and no longer makes a plain function a walk.
- **Under `src/bin/` or `examples/`** a function is a census (ADR 1497), found as a definition.
- `TestClassifier::classify` says `missing` for a plain function in a test file, where it said
  `census`, so the holdings `tools/conformance/src/bin/ledger.rs` prints agree with the check.
- `check` reads each file once through one classifier, rather than once per site.

`ledger::tests::a_test_site_is_found_as_a_test_and_not_as_text` plants each way a test stops being
one. The real ledger passes unchanged.

## What it cannot see

Whether the test asserts anything. That is a reading of its body, and the layout reader does not
claim it.
