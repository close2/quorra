# 9482 — A line break is a step across of half the larger of the two sizes

> **Amended by ADR 9608**: a step that also goes back to where the last run began is held to half its own
> size.

Status: accepted. Session 3160. Answers review 2368's X12. Clauses: ISO 32000-2 §14.8.2.6.2
(which calls any untagged word or line reading a heuristic); ADR 1490 is the reading it refines.

## Context

`separate_text` began a new line wherever the step across the line passed half the *incoming*
show's font size. A superscript or footnote mark set smaller and raised by moving the pen, not by
`Ts`, rises by more than half its own size, so `Smith¹ and` read back as three lines.

## Decision

The step across is compared with half the larger of the two sizes either side of it: the last
show's and this one's. The last show's size is carried on the page (size times the length of one
text-space unit across the line under `Tm × CTM`, `WordGaps::run_height`) and brought back into
this show's text space, so two shows under different text matrices compare it. With no earlier
show, or a map that collapses the across axis, the incoming size alone decides, as before. This
is a choice; the standard states no quantity for a line break.

## Consequences

A raised or lowered mark smaller than its line stays on it, and its return does too; a step of a
line's leading still breaks. Test `content::text::tests::a_superscript_set_smaller_is_no_line_break`,
failing first.
