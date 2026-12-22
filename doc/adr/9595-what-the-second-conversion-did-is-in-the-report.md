# 9595 — What the second conversion did is in the report

Status: accepted. Session 3184. Review 3166 finding A10. Builds on ADRs 2534, 9594.

## Context

Where the first output does not stand, it is converted once more (ADR 2534), and the second report is folded into the
first. The fold took the rows, the faces and the appearances. An action removed, a packet replaced or a loss taken
by the second pass alone was in the file and in no report.

## Decision

**Every record of the second conversion joins the first's.** `settle::fold` takes the second `Conversion` apart
without `..`, so a record added later does not compile until the fold says what becomes of it.

**A requirement both passes decided keeps both decisions**, as `Decided::again` and as `second_conversion` in the
JSON. They answer different places, and either may cost a loss the other does not. `losses` counts both.

**The second pass's object numbers are the first output's**, a file nobody holds. The report says so beside them
rather than translating them, since an object the second pass split has no single number in the source.

Tests: two in `settle`.
