# 9801 — A /Count below the number of the node's own children is counted

Status: accepted. Session 3231. Review 3223 finding T16. Clause: ISO 32000-2 §7.7.3.2 Table 30. Extends ADR 0782.

## Context

The root's `/Count` is the document's length and a subtree's is what a lookup steps over it by, so that a long document opens
as fast as a short one. A root of three pages stating 2 had two pages, a subtree of two stating 1 lost its second page and
moved every number after it, and nothing was said.

## Decision

- Every child of a node holds at least one page, so a `/Count` below the length of `/Kids` contradicts the array beside it.
  That is seen with no further read, and it is the test.
- On open it is asked of each node on the way down to page one, which are read already. Where one fails, the whole tree is
  counted, and where the count is larger it is the length and `model/page-count-unusable` is recorded. Where it is not larger
  the entry stands: a child that could not be read is not known to hold no page (ADR 0782).
- A lookup does not step over such a subtree. It walks it, and records the same repair where it holds more than it states.
- A writer that raises a `/Count` starts from the larger number too.

## What this does not find

A `/Count` that is wrong and still at least the number of children, and an understated subtree away from the way to page one
under a root that repeats its error: the pages before the end answer to their right numbers and the last ones are not reached,
with the repair recorded when a lookup passes the subtree. Finding either costs a read of every node, which opening a document
may not do. A check after page one is up could; it is not built.
