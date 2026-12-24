# 10042 — What a page lookup reads is filed where it was read

Status: accepted. Session 3287. Review 3288 finding C01. Clause: ISO 32000-2 §7.7.3.2. Extends ADR 9985.

## Context

A lookup passes the entries of a node that earlier lookups noted, and notes those it reads itself. It asked once how many were
noted, and passed as many as were noted when it came to pass them. Another thread may note more between the two. The steps the
lookup then read stood further on than the place it filed them at, and every later lookup past that place answered another page.

## Decision

One lookup's way along one node is one value, `Passing`. It passes no entry past what was noted when it began, and files what
it read from the entry the first of it stands at. That entry is a fact about the tree, which no other thread can move.

## Consequences

A lookup may read an entry another thread noted a moment before. It is read twice and noted once. No lock is held while the tree
is read. The test interleaves two lookups in one thread in the order that failed, so it does not depend on chance.
