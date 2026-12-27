# 10415 — What a screen reader is told of a page is bounded and read once

Status: accepted. Session 3373. Review 3174 findings H12 and H19. Clauses: ISO 32000-2 §14.8.4.8.3, §14.9.2.3. Extends ADR 10037.

## Context

ADR 10037 bounded the headers a cell names. The window then said each header whole for every cell under it. A header may hold a
page of text, so a small table said the product of the two. And a line of text was cut into runs of one language by asking,
for each character, for the language from the beginning.

## Decision

1. **A header is said to a kilobyte and a cell's headers to four.** A header cut ends with `…`, and headers left out are counted:
   "and 12 more". The header itself is on the page whole, where a person can go to it.
2. **A line's languages are read once**, by one cursor that goes with its characters.

## Consequences

The numbers are chosen. A header longer than a kilobyte is not one a person waits for in front of each cell. The tests count the
bytes said and the languages read, not time.

## Not mended here

`pdf-model` and `viewer-core` give each element its own copy of a string that many elements share, such as an `/Alt` or a
`/Short` behind one reference. The number of elements is bounded and the bytes are not. Both files are held by round 3366.
