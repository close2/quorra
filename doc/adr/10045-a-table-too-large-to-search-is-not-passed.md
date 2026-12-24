# 10045 — A table too large to search is said to be unsettled, and not passed

Status: accepted. Session 3287. Review 3288 finding C03. Clauses: ISO 14289-2 8.2.5.26; ISO 32000-2 §14.8.4.8.3. Extends ADR 10037, whose point 4 it replaces.

## Context

ADR 10037 bounds the steps of the search for a table's headers at 2^22 a direction. A cell past the bound counted as a cell
with no header. ISO 14289-2 asks a table that uses `/Headers` to use it for every data cell that has a header, so a table whose
last cells leave the entry out was passed where the search stopped before them.

## Decision

- **The search has three answers for a cell**: the place of its nearest header, that the edge comes first, or that it was not read.
- **The check reports a breach it found first.** Where it found none, and a data cell without `/Headers` was not read, it says that
  the table is too large to settle. So does a document with a table past the cells that are kept, where any cell uses `/Headers`.
- A page's answer gives an unread cell no list and is said to be cut, because half a list would stand for all of the headers.

## Consequences

A conforming file with such a table is told that its claim could not be settled. A claim is a statement this program repeats, and
it does not repeat one it did not read. The table of the test is 4095 columns by 1101 rows; an ordinary table is far below it.
