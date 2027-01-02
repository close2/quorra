# 11723 — There is one GTK window

Status: accepted and built. Ends what ADR 5005 began in `viewer-gtk`, and `--former-confined-window`, which ADR 11640 kept for a while. Session 3562.
Clauses: none.

## Context

`viewer-gtk` had two windows. The ordinary one reads documents through `viewer-seat`, in its own process or, with `--confined`, in a worker for each. The other was written for the confined boundary alone, before the seat. Each feature was
built twice or was missing in one, and most faults that were found in the second were such a difference.

## Decision

**The second window is gone**, with its switch, its courier and its tests. Before it went, each behaviour that only its tests held was given a test of the ordinary window over workers, or of the seat. The record of session 3562 has the table, test by test.
Three things were found to be missing in the ordinary window and were built: the check of a saved file (ADR 11720), the limit for a document that keeps asking (ADR 11722), and the end of a search whose pages do not grow fewer, which now
stands in the seat (ADR 10556). Two more could be known only by asking a worker and are known without (ADR 11724).

**The ordinary suite of the window runs twice**, in one process and with `QUORRA_TESTS_CONFINED=1` over workers. A difference between the two is a failed test.

## What does not change

Without `--confined` the window reads documents in its own process, as before. `quorra-confined`, the window of winit, stands until `quorra` has its seat over workers.
