# 9667 — A cut fill and stroke stay one object

Status: accepted. Session 3197. Review 3201 finding T30. Clauses: ISO 32000-2 §8.5.3, §8.7.3.1, §8.10.2, §11.6.4.3, §11.7.4.4.
Amends ADRs 1236 and 1351.

## Context

A path that `B` or one of its relatives paints is written back as two fills, the interior's and the outline's. §11.7.4.4
treats the two marks as one object, in a group in which the stroke replaces the fill it covers. Written as two objects, a
translucent stroke lets the fill show through its inner half, outside the region.

## Decision

Where the stroke does not simply replace the fill — an alpha constant below one, a blend mode other than Normal, or a soft
mask in force — the two cuts are written as the content of a form `XObject` that is a transparency group, which is how the
clause's second note says to state the effect with separate path objects. Which group is the clause's choice:

- Both overprint parameters true and the alphas equal: a non-isolated, non-knockout group, its elements at an alpha of 1.0
  and the group at the alpha and blend mode in force.
- Otherwise: a non-isolated knockout group, its elements at the alphas and blend mode in force and the group at 1.0 and
  Normal.

An opaque path under the Normal blend mode is written as before.

**A path painted in a pattern is refused by name.** §8.7.3.1 places a pattern against its parent content stream, and
inside the group that stream would be the form. Undoing the transform with a `cm` would put rounded numbers under the cut,
whose margin is proved for unrounded ones.

Subtracting the outline from the fill was the other way. It needs the difference of two curved regions, which no
construction in this crate gives exactly, and the two edges would then share an anti-aliased seam.

Tests: `redaction_walk_state::a_translucent_fill_and_stroke_are_one_object_after_the_cut`,
`a_translucent_fill_and_stroke_in_a_pattern_are_refused_by_name`.
