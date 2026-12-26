# 10363 — An update's own stream takes no number in use

Status: accepted, 2026-12-26. ISO 32000-2 §7.5.6, §7.5.8, §7.5.5 (Table 15). Extends ADR 10334. Code: `Document::next_object_number_beside` in
`crates/pdf-syntax/src/document/numbering.rs`, `cross_reference_stream` in `crates/pdf-syntax/src/write.rs`.
Tests: the module's own, `crates/pdf-syntax/tests/update_numbering.rs`.

## Context

An update that ends in a cross-reference stream gives that stream a number. It took the first free number or the number after the highest object the
update writes, whichever was higher. The second is right only while the free numbers are above the file's. In a file whose numbers reach the last ones a
table can hold, the free row is further down, and the number after the highest object written is a neighbour's. The stream was written over it: in
the test, over the contents of the page.

The same reading trusted a long file at its `/Size`. Table 15 lets that be 4294967295, after which every new object was given one and the same number.

## Decision

**The question is asked with what is written already.** `next_object_number_beside(written)` weighs those numbers with the ones the file states and names.
The answer is after all of them, or in a free row that holds none of them.

**A `/Size` is trusted only where it leaves room**: a million numbers below the bound of a table. Otherwise the file is searched, as a short one is.

**Cost.** Nothing new for a file with room, which is every file known. A long file with a `/Size` at the bound pays the search of ADR 10334 once.
