# 7637 — XFA's leaders and trailers, and nested page sets

Session 2929. Status: **accepted**. Context: ADR 7613 (pagination: the galley and its cuts),
`doc/todo/78` section 4b's leaders-and-trailers slice. It reads XFA 3.3 pages 309–326, 339, 625
and 791, and moves no ISO 32000-2 ledger row (Annex K's rows stay `implemented`; the layout is in
none of them).

## What is built

- **The layout's own instances** (`xfa_form::layout::leaders`). A leader or trailer is a subform a
  `#` target names, often in a `proto` (page 322). `Template` now reads a `proto`'s containers,
  after the form's and out of every walk of it (`container_count`, `dynamic`, `calculating` and
  the merge see only the form's); `Template::subform_by_id` reaches both. The layout makes Form DOM
  nodes for each leader as an empty merge makes them (`initial` instances, page 339; default
  values, page 182), numbered after the Form DOM's, and hands out what it lays down from them as
  `layout::Source::Laid`.
- **Break leaders and trailers** (pages 314–316): the leader ends the stretch before the break and
  the trailer begins the one it goes to, both laid down even where the break does not move.
- **Bookends** (pages 317–318): the subform's own first and last content, laid out in the galley,
  so that a split puts the leader in the first fragment and the trailer in the last.
- **Overflow leaders and trailers** (pages 318–325): a trailer ends a stretch a cut through a
  subform closes, its height reserved before the cut is chosen (page 320, Example 8.40), and a
  leader begins the next; space-separated lists spent in order, each target to its `occur` maximum
  (pages 320–323), the counts kept per asserting subform, leader and trailer together (page 322),
  inherited through subforms that assert nothing and stopped by an empty assertion (pages 324–325).
- **Nested page sets** (pages 309–311): an ordered page set a member of its ordered parent, entered
  for each of its occurrences and left for the parent's next member (Example 8.31); a qualified one
  entered only by a break, which terminates the page set left first (Example 8.32).

## The choices, each a choice

- **One overflow leader and trailer a cut, the innermost subform's.** Page 320 has a field's
  overflow supplied by its containing subform and a subform's by itself or what it inherits; a cut
  crosses every container around it, and the pages lay down one, so it is the innermost subform's.
- **A leader subform with no `occur` is unlimited.** Page 339 gives an absent `occur` a maximum of
  one, but Example 8.46 lays X and Y down at every overflow with none stated; page 320 respects the
  maximum "properties", and an absent property states none. Bookend and break leaders are laid down
  once for each subform or break, and count nothing.
- **A break is not an overflow.** A subform a break moves on is continued, not overflowed; only a
  cut where a content area is full lays an overflow leader or trailer down.
- **A leader is laid down at the left of its holder's content region**, the place page 280 gives a
  member of a `tb` flow, and the holder's fragment and each around it grow to hold it. A break's
  pieces belong to the breaking subform's parent; a piece of the root's own break lies in the
  content area.
- **A start break that names a leader starts at page 288's first content area.** Page 296 satisfies
  the start's break by the start (ADR 7613), but page 315 lays the leader in the region before the
  break, and Example 8.36 draws it in content area A: with a leader there is such a region.
- **The reservation moves the cut up at most sixteen times**, each to a lower cut under which the
  trailer it then needs fits; a template that keeps finding a taller trailer ends there.
- **A page broken within itself is not laid out again by termination**: its breaks are not the new
  page area's to repeat. Termination at a break between page sets lays out the page up to the break.
- **A minimum is not padded across page sets.** A break into another page set terminates the ones it
  leaves (page 310), an ordered one by its minimums (page 301); the page areas a break passes are
  padded only within the target's own page set.

## What it does not decide

Declined by name: a leader or trailer named by a SOM expression (page 322), a subform set as one
(page 625), an overflow target (page 791), a bookend that lays itself down within itself, a
qualified page set nested in an ordered one or the reverse (page 310 forbids it). Warned (page 323):
a target that does not exist or is no subform. Not read: `orphans` and `widows` (page 291), adhesion
through a subform set (page 357). Tables and rows (page 327) are the next slice.
