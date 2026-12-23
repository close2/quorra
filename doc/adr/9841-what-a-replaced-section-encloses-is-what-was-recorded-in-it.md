# 9841 — What a replaced section encloses is what was recorded in it

Status: accepted. Session 3238. Review 3237 finding C05. Clauses: ISO 32000-2 §14.9.4, §14.9.2.3, §14.6.

## Context

At the `EMC` of a section with an `/ActualText`, the languages stated inside it are dropped and the codes shown inside it are
given the replacement's range. Both were found from the back of a list by where a range begins: up to the first that began
before the section. A range that begins where the section does stops nothing, and sections that add no text all begin at one
byte. n of them in a row cost n² readings; a stream of 200 000, a few kilobytes deflated, held the interpreter for 2 × 10¹⁰.
No operator count bounds that (ADR 1809).

It was also wrong. A code shown in a section replaced by nothing stands at the byte where the next section begins, so the next
section's replacement was given to it as well, and a language stated by a section before it was dropped.

## Decision

A section keeps how long the two lists were when it opened. What it encloses is what follows. Every section is closed before
the one around it, so an entry is looked at once for each section around it, of which there are `MAX_MARKED_DEPTH` at most.

The same `EMC` cuts the readback, and the cut took back the spaces inferred inside the section by walking the steps between
shows from the last one to the first that still held a space. A page without such a space was walked whole at every cut. The
steps a cut has looked at are now remembered as one range, and the next cut goes past them.

## Consequences

- The work is linear in the stream, and two numbers are written at each `BDC`.
- A list cut back while a section is open leaves a mark past its end, which encloses nothing.
- A cut of a divided stream never falls inside a section with an `/ActualText` (`Marked::records_nothing`), so a mark is
  always into the list it was taken from.
