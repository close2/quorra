# 9728 — A field's lines are measured by what they show, at the leading they are laid at

Status: accepted for decisions 2 and 3; decision 1 is **proposed**, and is not in the tree (`doc/questions/Q2721`). Session 3220. Review 3211 findings I10 and I16. Clauses: ISO 32000-2 §12.7.4.3, §9.3.5, Table 228's
`/Q`. Where a line of a multiline value ends and what a font size of zero becomes are the processor's by §12.7.4.3, so
both decisions are choices of this program, made consistent.

## Context

`wrap` breaks a line after the space that ends it, so the space stays in the line's codes. `write_lines` placed the line
by the width of all of them: a right-justified line ended a space short of the edge the last line reached, a centred one
was off by half a space. The rich text layout leaves such spaces out (CSS2 section 16.6.1), so one value was placed two
ways. The automatic size counted the space against the room as well.

The automatic size also counted a line at 13/12 of the size where the `/DA` states a `TL`, though the lines are then laid
at the `TL`: it chose a size that wrapped the value to more lines than the box holds.

## Decision

1. **A line `wrap` broke is placed and fitted without the spaces it was broken after.** They stay in the codes, past the
   end the line reads to, so the caret's and the selection's offsets stand. Spaces before a break of the value's own and
   at the value's end were typed, and are measured. One `raster_golden` line moves with this, so its patch waits in the
   question.
2. **The automatic size counts the height at the stated leading**, one line and a leading for each further one.
3. **Where no size fits at the stated leading the size is chosen as if none were stated.** The value has more lines of its
   own than the leading leaves room for, and shrinking the type brings none of them back.

Test: `pdf-model`'s `variable_text`: `an_automatic_size_is_chosen_at_the_leading_the_lines_are_laid_at`. Decision 1's test is
in its patch.
