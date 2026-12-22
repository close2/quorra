# 9831 — An instantiated page states what its template states

Status: accepted. Session 3236. Review 3235 finding C07. Clauses: ISO 32000-2 §7.7.3.3, §12.7.7, §12.8.2.2.2. Extends
ADR 9701's fifth decision.

## Context

An added page was a template's where its content, resources, boxes, rotation and unit were. An annotation written directly in
its `/Annots` has no object number, so nothing else in the comparison saw it: a page carrying a sentence the signer never saw
was reported as an instantiation, permitted at level 2. So was a page with actions or a transparency group of its own.

## Decision

1. **The page and the template agree on every entry of Table 31**, in either direction, but for a closed list: what makes it
   a page of the tree (`Type`, `Parent`), what is compared by what it holds (`Contents`, `Annots`, the resources, boxes,
   rotation and unit), and what records when it was written and where it is filed (`LastModified`, `Metadata`,
   `PieceInfo`, `StructParents`, `ID`).
2. **An annotation written in the page is one the template has, in the same place.** One that is an object of its own is
   classified by itself where the update added or changed it; one the update left alone must be the template's.

The first is wider than the finding, which names `/Annots` and `/AA`. A list of what may differ refuses an entry nobody
thought of; a list of what must agree permits it.

## Consequences

An entry a producer writes as a new object for the page, where the template names another, is refused though the two may say
the same: values are compared as they are written, one reference deep. No signed file at hand instantiates a template.
