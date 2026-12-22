# 9732 — A number is judged where it is narrowed, an entry's as an operand's

Status: accepted. Session 3220. Review 3211 finding I06. Carries ADR 2759 decision 6 from operands to entries. Clauses:
ISO 32000-2 Table 93's `/BBox`, §8.10.1, §7.9.5, Table 57 and Annex C.

## Context

A number past `f32`'s range narrows to an infinity, and an infinity in a display list makes a backend refuse the whole
page. ADR 2759 has an operand of that size read as no number. A dictionary's entry was not asked: `/BBox`, `/Matrix`,
`/MediaBox`, `/LW`, `/ML`, `/SM`, a dash, `/Font`'s size, a `TJ` adjustment and a Type 3 `/FontMatrix` narrowed freely,
and `re` added two finite numbers to an infinite one. A form whose `/BBox` says "no clip" with very large numbers lost
its page.

## Decision

- **`narrowing::finite` is the one narrowing of the content reader**, and `number_at` is made of it. Past the range each
  entry gets what it already gets for a value that is no number: its repair or its report, and the parameter left as it was.
- **A form's `/BBox` is `narrowing::saturated` instead.** A corner that far out states that nothing is clipped on that side,
  and dropping it would lose the three corners beside it.
- **A rectangle's clip reaches 2 to the 48th units of its own space from its origin and no farther.** A corner that is a
  number is not enough: the box's width is a difference and its place on the target a product, and at the largest `f32`
  either is an infinity. The bound is on the box's own coordinates and not on what a transform makes of them, since one
  scaled up along one axis and down along the other would lose its extent on the second.
- **A tiling's `/BBox` and steps are `finite`.** Its lattice counts cells from them, so a saturated box would be every cell
  of an unbounded page. A box past the range leaves the cell unclipped, as before; a step past it is said to be missing.

Tests: `pdf-model`'s `stream_faults_by_name`: `a_form_whose_box_is_past_the_range_of_a_real_is_drawn_unclipped`,
`a_media_box_past_the_range_of_a_real_is_substituted_and_said`,
`an_appearance_past_the_range_of_a_real_leaves_the_page_drawn`,
`no_number_past_the_range_of_a_real_reaches_the_display_list`; `narrowing::tests`.
