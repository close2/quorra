# 7605 — XFA's flowed layout: `tb`, `lr-tb` and `rl-tb`

Session 2925. Status: **accepted**. Context: ADR 4278 (the positioned layout), ADR 7581 (`para` and
line breaking), `doc/todo/78` section 4b's flowed-layout slice. It reads XFA 3.3 pages 268, 275–286,
290, 327, 714, 732, 845 and 846, and moves no ISO 32000-2 ledger row (Annex K's rows stay
`implemented`; the layout is in none of them).

## What is built

`xfa_form::layout` places the members of a subform whose `layout` is `tb`, `lr-tb` or `rl-tb`:

- **One after another, offsets ignored** (page 280). Each member is laid out as before — its own
  members, its text, its fixed or grown size — and the flowing container, as it closes, moves each to
  its place in the flow: the member's `x`, `y` and anchor are not read. A member grown by its data
  moves the ones after it (pages 284–285, Examples 8.14–8.15), because the flow reads each member's
  extent after it has grown.
- **`tb`** (page 280): each member below the last, against the left edge of the usable region (page
  279: the content region less a caption beside it). **`lr-tb`** (page 281): each right of the last,
  or where it will not fit the line's remaining width, at the left edge below the line. **`rl-tb`**
  (page 282): the same lines mirrored from the right edge.
- **A container's size** is what the flow fills, between its bounds as for any growable object
  (pages 275–277); an empty one takes its minimum.
- **A member of a `tb` parent aligns itself** by its own `hAlign`, `left`, `center` or `right` across
  the parent's usable width (page 845, page 284's Example 8.13), `left` where it states none.
- **An exclusion group** takes its parent's flow (pages 268 and 280); an `area` is always positioned
  (page 268).

## The choices, each a choice

- **"Below it" is below the line.** Page 281 places a member that does not fit "immediately below
  [the previous object] aligned with the left edge"; read literally, a short previous object under a
  tall one's line would put the new member over the tall one. Page 280 calls flowed positions
  "abutting", so the new line starts below the line's tallest member.
- **Where a line ends.** A line's width is the container's fixed `w`, or the `maxW` its growth stops
  at, less its margins and a caption beside it — the same width text wraps at (ADR 7581). A width
  that grows without a bound holds every member on one line, and the container grows to it, as page
  278 has text do. A member that exactly fills the remaining width fits; one wider than the whole
  line takes a line of its own and extends past the edge, as page 280's Example 8.7 shows D doing
  (no split is made across).
- **An exclusion group that states a `layout` keeps it.** Pages 268 and 280 make an exclusion group
  transparent to layout strategy; page 714's grammar still lists `layout` for it, with the default
  `position`. Both are honoured where they can be: absent, the group inherits; stated, the statement
  stands.
- **The subform's own `hAlign`, not its `para`'s.** Page 845 calls the container's `hAlign`
  deprecated in favour of "the hAlign attribute of the para element" without saying whose `para`; a
  container's `para` already aligns its text (page 59), so reading it as the container's own
  alignment would move every right-aligned field. Only the container's own attribute is read.
- **Declined by name, the member still placed**: an `hAlign` against a tiled flow's direction (pages
  283–284's Examples 8.11 and 8.12 show the result only in figures; the text gives only the default,
  page 282), `justify`, `justifyAll` or `radix` on a member of a `tb` parent (page 845 defines them
  for lines of text), a rotated member (page 286 flows along the turned axes), and content past a
  fixed height or below the content area (page 280 splits it into the next content area, page 290,
  which is the pagination slice). Tables and rows (page 327) and a `layout` value the grammar does not
  list (page 846) have their members declined, as every flowed layout's were.

## What it does not decide

Pagination: splitting, the next content area and page, breaks, leaders, trailers and `keep` (pages
290–332) are the next slice; a flowed root subform taller than its content area is placed on the one
page there is and declined by name until then.
