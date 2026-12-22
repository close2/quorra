# 9608 — A step back under a larger line is a line break

Status: accepted. Session 3188. Amends ADR 9482. Answers review 3186's M05. Code: `separate_text` in
`crates/pdf-model/src/content/text/readback.rs`.

## Context

ADR 9482 holds the step across the line to half the *larger* of the two sizes either side of it, so that a
superscript set by moving the pen is no line break, and says a step of a line's leading still breaks. That is
not so under a large title: a 12-unit line set 20 units below a 48-unit one is under half of 48. The pen had also
gone back over the title, so no space was written either, and `Title` over `by` read `Titleby`.

ISO 32000-2 gives no quantity for this: where untagged text breaks is a reader's choice.

## Decision

**What tells the two apart is where the pen goes along the line.** A superscript goes on; a new line goes back.
A step that also goes back to where the last run began, or before it, is held to half the incoming size, and
every other step to half the larger, as ADR 9482 has it.

## Consequences

A limit set under a wide operator, starting left of it, is a line of its own, as it was before ADR 9482. The
second measurement is made only for a step between the two bounds, so a run on its line costs what it did.
