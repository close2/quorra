# 8230 — An overflow target by an XML ID

Session 3003. Status: **accepted**. Context: ADRs 7613 and 7637 (pagination as cuts of a galley),
which declined every overflow `target` by name. It reads XFA 3.3 pages 292, 294, 320, 366–367 and
791, and moves no ISO 32000-2 ledger row.

## What the pages state

Page 791: the `target` "points to a contentArea or pageArea which becomes the next layout
container. When this property is empty or blank the next layout container is determined by the
properties of the current (overflowing) layout container." Page 366: "A layout object may specify
that when it does not fit in the current pageArea or contentArea, the object (or remaining fragment
of the object) must be placed in a pageArea or contentArea matching a particular XML ID or SOM
expression ... If overflow occurs and there is an object of the correct type matching the target
specification, the layout processor breaks to the specified target." Example 9.28 is the test.

## The construction

- `Paging::overflow_target` keeps the target (a deprecated `break`'s `overflowTarget` where no
  `overflow` states one). The galley's `Overflow` keeps each subform's `#` target beside it.
- **Whose target.** A cut crosses nested subforms, and none of them fits; page 366 lets each object
  that does not fit say where it goes. The innermost subform the cut crosses that states a target
  decides (`Overflow::target_at`) — the subform page 320 already makes the overflowing one for
  leaders, or the nearest that holds it that states one.
- **Where it goes.** `Pager::overflow_to` takes the target as a break with `startNew` would: the
  named content area later on this page, else a new page of the page area that holds it, its first
  content area for a page area. A target naming nothing is warned of and the next content area
  taken, as page 366's "if ... there is an object of the correct type" has it.
- **A `pageArea` keep** asks whether the next container is on this page (page 292), which the
  target at the cut decides: the cut is taken with the target at the content area's floor, and
  taken again once where the target at the cut found disagrees.

## What is still declined, by name

A target named by a SOM expression: every one of the census's 68 is (`Page1`,
`MasterPage1.MainContentArea`, `flowed.flowedContent`), and layout evaluates no SOM; the next
content area is taken. The `#` form reaches none of them; Example 9.28's test is its evidence.
