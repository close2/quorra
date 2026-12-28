# 10802 — A change is shown against what stood there before it is kept

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3459. Clauses: ISO 32000-2 §7.5.6. Stands on 10800; used by 10803, 10806, 10808, 10815.

## Context

**Elsewhere.** The page changes as one types, and what it was is gone but for *Undo*. Foxit's reflow mode has *Apply* and *Exit* [F-manual]. The
replace dialogue asks for the reach of a change and shows nothing [S-reflow]. Running heads, watermarks and crops do have a preview in their dialogues
[A-header] [X-crop]. A person whose line fell by two millimetres noticed because the other column did not [U-drop]; most will not.

**Better in a specialised tool.** Comparing two files, one over the other, is a feature of its own (round 3461), used after the fact to find what an
editor did.

**Ours.** The interpreter draws a page as a function of the file and the log, so the page *before* and the page *after* are both there at no cost but
drawing. No product that throws the paragraph away can say this. The measure of what moved is exact: the place of every code, before and after.

## Decision

1. **While a line is open**, the old text lies under the new in grey, a little above it, and goes when the line is kept. A key held down (the space
   bar with Ctrl) shows the page as it was, for as long as it is held.
2. **What moved is outlined.** Every letter whose place changed gets a line under it in the accent colour while the line is open. Nothing underlined
   means nothing moved.
3. **One sentence in the bar** says it in words: *2 letters new, 31 moved to the right by up to 4 mm*, or *Nothing else moved.*
4. **For a change in many places** (10806, 10815) a list on the side: page, before, after, a tick. A click goes there. Ticks are taken away one by
   one; *Keep 41 of 43* does it as one step of undo.
5. **After it is kept**, *Show changes* in the View heading marks every changed place of this sitting, page by page, until the document is closed. It
   is the window's and is not saved.
6. A screen reader is told the sentence of 3 when the line is left.

**Systems.** None.

**Beneath.** Two draws of one region and a comparison of placed codes. The first exists; the second is the count `redact/` already makes to check
itself. **Size:** 3 rounds, 1 for the list.

**Scope.** None of its own.

**Left to the owner.** Whether *Show changes* should also be offered as a report to send, which would be the comparison of round 3461.

## Not chosen

*A dialogue "Apply this change?"* after every line: it asks when the person already knows. *Two pages side by side*: right for comparing files, too
small for a letter. *Colour in the text itself*: it hides the very colour one wants to check.
