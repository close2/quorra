# 10487 — What many elements state once is published to a bound

Status: accepted. Session 3389. The rest of ADR 10415. Clauses: ISO 32000-2 §14.7.2, §14.8.5.7, §14.9.2, §14.9.3. Extends ADRs 9934 and 10037.

## Context

Many elements may state one `/Alt`, `/T`, `/Lang` or `/Short` through one reference, and each was given its own copy. The number of elements is
bounded and the bytes were not: 8192 elements of one megabyte are eight gigabytes, from a file of two megabytes.

## Decision

1. **A page publishes eight megabytes of what its elements and annotations state**, a kilobyte for each element it may have (`StructureCut::STATED_TEXT`).
   Words are cut at the end of the room. A language tag is whole or absent, because a part of one is another one.
   A type's name is counted apart, to a kilobyte each, so that an element after a long description is still called what it is.
2. **It is counted where an element is gathered**, before the page is told apart from the document, because that is where the memory goes.
3. **The page says it**: `StructureCut::stated_text`, over the wire and the C boundary, and in a sentence to a screen reader.
4. **The identifiers a table's cells keep are held to four megabytes.** A cell whose `/Headers` do not fit names none, and `cell_headers` says so.
5. **An annotation's languages are read to one megabyte for a page.**

## Consequences

The bound is one page's and not the document's: nothing keeps these strings for more than the pages shown. The numbers are chosen.
