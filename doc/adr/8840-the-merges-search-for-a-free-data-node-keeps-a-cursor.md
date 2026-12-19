# 8840 — The merge's search for a free data node keeps a cursor

Session 3080. Status: **accepted** and **built**. Corrects ADR 3917's sentence on the cost of a
list of records. Context: XFA 3.3 pages 200 and 341–344 (a repeatable container's instances),
page 349 (choice and unordered sets); CLAUDE.md principle 3; review 2318 finding X01. Code:
`crates/xfa-form/src/merge.rs` (`Data::unconsumed`, `Data::free_attribute`, `Data::give_back`,
`Merge::chosen`, `Merge::data_first`, `Merge::free_groups`). Test: `xfa-form`
`merge::tests::a_long_list_of_records_merges_in_linear_work`.

## Context

ADR 3917 says a list of records "costs one pass and not one pass per instance". That is true of the
name index `by_name` and not of the search over it: each instance of a repeatable container
`find`s from the first same-named entry and skips every one the instances before it bound, so `N`
records cost `N²/2` inspections. A choice or unordered set cloned the scope's children and rescanned
them per instance. With the test's instrument planted back, 8 192 records cost 33 574 912
inspections.

## Decision

A cursor per group, name and kind stands at the first entry not known to be bound or of the other
kind; the search starts there and advances it. Binding only takes, so the cursors only advance
until `give_back` frees a node of the packet — a record entered, a budget's take-back — which
clears them, so a cursor is never past a free entry. Attributes keep the same kind of cursor. The
choice and unordered sets ask `unconsumed` for each member's first free group and order the answers
by Data DOM position — the packet's children by element index, which is document order, then the
made nodes in the order made — which is the order the rescan found. Global data was already indexed
once.

## Consequences

The 8 192-record list and the 8 192-instance choice set are each held to a small multiple of `N`
inspections by a test-only counter (ADR 7885: counted, not timed). The bindings are unchanged: the
crate's merge tests pass unedited, and the XFA page-one census prints the same lines before and
after. A take-back that frees packet nodes once per instance would make the search quadratic again;
no merge path does that today, and the counting test is where it would show.
