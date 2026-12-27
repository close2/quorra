# 9555 — Choosing one definition of an ink is said to change colours

> **Amended by ADR 10630**: there is an answer that costs no colour, with a loss word of its own, and the shipped profiles take it.

Status: accepted. Session 3178. Review 3166 finding A07. Clauses: ISO 32000-2
§8.6.6.4; ISO 19005-2 and ISO 19005-4 section 6.2.4.4. Builds on ADR 1188.

## Context

Two `Separation` arrays name one ink and define it differently. A screen draws each through its own pair, so
writing one definition repaints the marks of the other; ADR 1188 measured a channel difference of 242.
`as-shown`, `no-data-loss` and `state-every-loss` all took `winner = "first"`, and the report did not say that a
colour had moved.

## Decision

**`as-shown`, `no-data-loss` and `state-every-loss` stop.** The first promises the window's colours. The other
two promise that nothing is lost unsaid, and the statement page has no line for a change of colour.
`keep-everything` and `as-if-printed` keep `supply`: a definition has to go whichever is chosen, and a press
holding the ink reads neither. Their comments now say what does change.

**The report says that marks change colour**, at the row and at each ink.

**No new loss word**, which the review proposed. A `Loss` is a cost the decision table takes and a grant allows.
This row has no such answer: without an operator's choice there is nothing to write, and the choice is itself
the permission. A word no `--authorise` could use would be a promise the program does not keep.

Tests: `what_a_profile_answers::a_profile_that_keeps_the_windows_colours_stops_at_one_ink_defined_two_ways`.
