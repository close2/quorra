# 11186 — An imported page is known again

Status: accepted. Session 3478. Finding 3392-N02. Extends ADR 10506. Clauses: ISO 32000-2 §8.10.1, §8.10.4. Code:
`NestedContent::of_an_imported_page`, `Interpreter::imported_pages`.

## The question

A stream inside itself, begun as it was, is cut where it closes. A page imported by a reference `XObject` was put together anew at each
reference and had no identity, so two supplied documents that import each other went to the depth bound, and two to the power of it where
each draws the other twice.

## Decision

**The content of an imported page is read once an interpretation and held**, by the supplied document and the page's index. The address of
what is held says which page it is, as the address of a stream's bytes does for a form. The chain then closes at its second round and is
named `NestingCycle`.

The cost is the content of each imported page held until the page that imports it is read.

Test: `two_documents_that_import_each_other_are_cut_where_the_chain_closes`.
