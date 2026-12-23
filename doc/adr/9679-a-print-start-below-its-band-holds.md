# 9679 — A print start below its band is said and holds; only one above it fails

Status: accepted, on the owner's word: `doc/questions/A2697` (2026-12-22, "Agreed"). Applies ADR 7397's rule to ADR 5223's
judge.

## Context

`start_band` judged both ends of a machine's band. CI's `print-windows` job failed on a median `hello_ms` of 2.705 against a
floor of 2.71. A start that is too fast says which machine of the pool the run was given, and names no slowdown.

## Decision

`Verdict::holds` is false only for a figure above its band's upper end. A figure under the lower end is printed as below
its band and holds. No band in `doc/checks/print-start.toml` moves, and the lower ends stay there to be printed against.

## Consequences

The cost is ADR 7397's: a band that has become too high hides a regression that climbs only back up to it. The runs that
print "below its band" are what shows that.
