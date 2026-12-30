# 11396 — A test's directory goes when the test ends, also when it fails

Status: accepted, 2026-12-30.
Code: `tools/conformance/test-support/scratch_dir.rs`.

## Context

A full run of the tests left thousands of files in the temporary directory. Each helper that made one hoped that its test would remove it, and a test that fails does not get that far.

## Decision

**One helper, in three forms, and none needs a line at the end of a test.** `ScratchDir` is a directory a value holds. `ScratchFile` is a file in one, with room for files beside it, and reads as its path. `ScratchDir::until_the_test_ends` gives a
plain path and lets the thread of the test hold the directory, for a fixture that hands back something else.

The third is not for a test on GTK's thread. That thread serves every such test and lives until the process is gone, so those hold a value.

## Not chosen

*Removing what is old at the start of a run*: another account and another round use the same directory. *A directory for each run*: it stays when the run is stopped.
