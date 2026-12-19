# 8742 — A `CMap` lookup is counted, and its index checked against file order

Session 3068. Status: **accepted** and **built**. Amends the test of ADR 5928. Context: ISO 32000-2
§9.7.6.2, §9.7.5.4, Table 118 (`/UseCMap`); ADR 7885 (a cost test counts with an instrument it owns);
review 2492 finding U07.
Code: `crates/pdf-font/src/cmap.rs` (`SPANS_COMPARED`, test-only, in `Mapping::get`).
Tests: `pdf-font` `cmap::tests::a_code_in_the_last_of_many_ranges_is_found_by_bisection`,
`cmap::tests::overlapping_ranges_answer_as_the_file_order_walk_does`.

## Question

U07 is fixed by ADR 5928, but the test that held it bounded 2^20 lookups by two seconds of wall time.
A wall-time bound passes on a fast machine and fails on a loaded one, and ADR 7885's rule is a count
owned by the test.

## Decision

`Mapping::get` raises a thread-local count, compiled only under `cfg(test)`, once for each span it
compares. The test asks 2^10 codes of the last of 2^15 ranges and bounds the count at sixteen a code.
A file-order walk was 2^15 a code. A second test asks every code of a one-byte map of 200 ranges, drawn
to overlap, nest and repeat, and of a `/UseCMap` laid over it. It compares the index's answer with a
file-order walk of the ranges as written, and every code agrees.

Precedence stays ADR 5928's: the first range in file order answers. §9.7.6.2 forbids overlapping
codespace ranges and says nothing about overlapping mapping ranges. The Adobe notes it defers to
(TN 5014, TN 5099) are not in `doc/md/`, so the precedence stays a documented choice, not a derivation.
