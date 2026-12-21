# 9190 — A clipping path's marks are compared with its areas in one sweep

Session 3124. Status: **accepted, built** (`pdf-render`'s `collapsed.rs`: `a_mark_overlaps`,
`Coverage`; tests `collapsed::tests::a_grid_of_many_hairline_rules_is_one_fill_and_decided_in_a_sweep`
and `the_sweep_agrees_with_comparing_every_pair`). Review 2478's E03. Context: ADRs 1064, 1231.

## The question

`clip_region` decides whether a clipping path's collapsed marks (§10.7.4) can be appended to its
area-enclosing subpaths (§8.5.4: the clip is the area a fill would paint). The test is whether a
mark's rectangle shares an interior with an area's, or under the even-odd rule with another mark's.
It compared each mark with every area and every earlier mark: quadratic in a path the page states,
and asked by every backend per clip per draw. A clip of 120 000 hairline rules took **20.8 s**.

## The decision

- **A sweep over the rectangles' vertical sides**, left to right, closing sides before opening ones
  at one `x` (sides that only touch do not overlap). The open rectangles are coverage counts over
  the slots between consecutive distinct `y` coordinates, in a segment tree (range add, range
  maximum). A rectangle opening meets an open one exactly when its slots are not all zero. That is
  `O(n log n)` and stops at the first overlap. The same grid now takes **0.6 s** in the test build.
- **A rectangle with no interior meets nothing.** Neither an area subpath (it did not collapse) nor a
  mark (a band at least the thinnest line across) is one, so this changes no answer the pairwise test
  gave on a path `split_collapsed_fill` produces; it is stated because the old test admitted a
  zero-width rectangle strictly inside another as an overlap.
- The answer is unchanged otherwise; a randomised test over a seven-value grid of coordinates, where
  shared sides and corners are common, checks the sweep against the pairwise comparison.
