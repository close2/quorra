# 7865 — A `/Headers` string that names a header the output does not hold goes

Session 2957, an audit round (review 2370, finding T07). Status: **accepted and built**
(`Carry::attributes` in `crates/pdf-transform/src/structure/write.rs`, the count in
`structure/report.rs`; the test `a_header_cell_the_split_did_not_carry_leaves_the_cells_headers` in
`crates/pdf-transform/tests/split.rs`).

## The question

A split keeps the structure elements that reach a carried page and builds `/IDTree` from them. A
table whose header row is on a page not carried loses its `TH` elements, while the cells kept still
state Table 384's `/Headers`, "each string shall be the element identifier … for a TH structure
element", naming identifiers the output no longer holds.

## Decision

The review offered two constructions: keep each named `TH` as a contentless element, or take the
dangling strings out. The second is taken. A kept `TH` would need its row and head kept around it,
all contentless, against a walk that blocks exactly those elements so that nothing drags their
subtree back in (ADR 2999's contentless children are kept only where their parent is). A string that
names nothing in the derived document associates no header either way, so it goes with the element
it named: each attribute object of a carried element (direct, indirect or in an array) is read, and
one whose `/Headers` names no kept element of the same source is written directly into the element
without those strings — without the key where none is left. The count is reported under §14.8.5.7.

## Cost

A cell split away from its header row has no header association in the piece. A `/Headers` reached
through `/ClassMap` attributes is not rewritten.
