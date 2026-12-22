# 9661 — The painted paths of a redacted page are read by a second reader

Status: accepted. Session 3197. Review 3201 finding T20. Clauses: ISO 32000-2 §8.5.2.1, §8.5.3, §12.5.6.23. Builds on
ADR 1236.

## Context

A segment after `h` begins a new subpath at the point `h` returned to (§8.5.2.1). The redaction's walk forgot that point,
so the segment was neither cut nor seen, and the report said the region was clear. The check of the written file did not
notice, because it is the same walk run again: what the walk cannot see it cannot see twice. The glyphs do not have this
hole, because their codes are held to the interpreter's placed codes; a path had no second reader.

## Decision

- `line` and `curve` after a closed subpath begin a new one at its start. With no current point they mark nothing.
- A construction operator reads the last operands before it, as the interpreter does (§7.8.2), so a spare one in front
  does not lose the segment.
- The check of the written page has a second reading. The read-back walk hands over the bytes of every path object it
  saw painted, with the transform and line parameters in force, and the content interpreter runs them as one page of
  nothing else. A fill or an outline of its display list that reaches the region by more than half the cut's margin
  refuses the page.

## What each reading can see

The walk sees where a path object starts and ends, the state it is painted in, and which marks are a tiling cell's. The
second reading takes those from it and shares nothing else: the operands each operator takes, the current point and the
stroke's outline are the interpreter's. So a path neither reader starts, or one painted under a transform the walk has
wrong, is outside this check; the first is what the count of codes catches where text stands beside it, the second is the
subject of ADR 9662.

The cost is one interpretation of the page's own paths, at the read-back of a redaction and nowhere else.

Tests: `redaction_walk_state::a_segment_after_a_closed_subpath_is_walked_from_that_subpath_s_start`,
`a_segment_with_an_operand_to_spare_is_walked`, and the three of `redact::paths_again`.
