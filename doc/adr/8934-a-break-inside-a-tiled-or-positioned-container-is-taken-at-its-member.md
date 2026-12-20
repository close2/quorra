# 8934 — A break inside a tiled or positioned container is taken at its member

Session 3092. Status: **accepted**. Lifts the decline `xfa_form`'s pagination said of every break stated
inside a container that does not flow top to bottom (ADR 7637's "declined by name").

## What the pages state

- XFA 3.3 page 269: "each subform has a breakBefore property which controls what the layout processor does
  when it is about to lay down that subform. It also has a breakAfter property which controls what it does
  after it lays down the subform." Neither sentence, nor pages 360–366, limits a break to a member of a `tb`
  flow; page 359 says only that overflow, unlike a break, "can only happen with flowing layout".
- Page 718: `lr-tb` content "is flowed in a direction proceeding from left to right and top to bottom", and
  `rl-tb` the same from the right; pages 280–282 begin a line at the region's top and place a member that does
  not fit on a new line below.
- Page 291: a table's row is not split unless it says otherwise.
- Nothing states where a member of a positioned container goes when it breaks: its `x` and `y` place it in
  its container (page 264), and the container is on the page the break leaves.

## Decision

**What the text fixes: a tiled member.** A member about to be laid down after a break is laid down in the
next content area, where its flow begins again at the region's top, so it begins a new line there; the members
before it stay on the line they were on. The galley therefore starts a new line at a tiled member that breaks
before itself and at the member after one that breaks after itself (`Layout::flow`, only while the galley of a
flowing root is laid out — page 290 pours nothing else), and the break cuts at the member's top, or at the
bottom of the line it ends: a taller member before it on that line stays whole on the page.

**What is a choice: a positioned member.** The break cuts the galley at the member's top (or bottom), as a
tiled member's does, so the member begins the next content area, what lies below it keeps its distance from
it, and what lies wholly above it stays. It is the reading closest to page 269's sentence that adds no
position the producer did not state.

**Declined by name.** A cut that another member of a tiled or positioned container on the way spans — its box
or anything in it beginning above the cut and reaching below — would split that member where nothing asks for
a split, and is declined; a container that flows top to bottom is cut at any height, as its own members'
breaks are. A break from inside a table's row is declined (page 291). Events taken inside such containers are
sorted by height, stably, since document order need not be the order of heights there.

## Census

Linked corpus 26 → 27 generated whole: `xfa_bug1718670_1` (1922 commands; its breaks are members of an
`lr-tb` page subform). `xfa_bug1718521_3`'s six breaks are taken (each the first member of a positioned page
subform that breaks at the same height); it stays held by a presence script.
