# 8855 — A tiled line places each member in the zone its `hAlign` names

Session 3082. Status: **accepted**. Supersedes the decline `xfa_form::layout` gave a member of an `lr-tb` or `rl-tb`
flow that aligns itself against the flow's direction.

## What the pages state

- XFA 3.3 page 282: "since hAlign attribute is not specified, it takes the default value which is left for
  Left-To-Right layout and right for Right-To-Left layout". That sentence is all the text says of `hAlign` in a tiled
  flow; it fixes the default and nothing else.
- Page 283, Example 8.11 (`rl-tb`, ten wide: `A` right, `B` left, `C` center, each two wide): the figure draws `A` at the
  right edge and `B` at the left edge of the first line, and `C` centred on a second line, though all three would fit on
  one.
- Page 284, Example 8.12 (`lr-tb`, ten wide: `A`, `B`, `C` all right): the figure draws them on one line, in order,
  packed against the right edge.
- Page 845 defines `justify`, `justifyAll` and `radix` for lines of text.

## Decision

The figures are the only statement, so the rule is a choice, made to reproduce both of them and written down as one:

- A member's `hAlign` names a zone: the flow's own edge (the default, and `left` in `lr-tb`, `right` in `rl-tb`), the
  centre, or the opposite edge. A line holds its zones in that order: a member whose zone comes before the zone of the
  member before it on the line starts a new line, as does one that does not fit (page 280). This is what puts
  Example 8.11's `C` on a line of its own.
- On each line the start zone's members are packed from the flow's own edge and the end zone's against the opposite
  edge, each in flow order; the centre zone's members are one run centred on the line, moved off either packed run where
  they would overlap it. A line whose width has no bound is as wide as its members, so nothing moves.
- `justify`, `justifyAll` and `radix` are placed at the flow's own edge and declined by name, as they already are in a
  `tb` flow.

Example 8.12 then places `A`, `B`, `C` at 4, 6 and 8; Example 8.11 places `A` at 8 and `B` at 0 on line one, and `C` at
4 on line two. Both are tests in `layout::tests::flowed`.
