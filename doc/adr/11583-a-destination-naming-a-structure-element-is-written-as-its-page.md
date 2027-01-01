# 11583 — A destination naming a structure element is written as its page's

Status: accepted, 2026-12-31; built in `structure_destinations.rs` and `lowering.rs`. Supersedes ADR 6893's
refusal of a destination with no page destination beside it. Clause: ISO 32000-2 §12.3.2.3. Tests:
`tests/archive/later_constructs.rs`.

## The problem

PDF 2.0 lets a link name a structure element where PDF 1.7 names a page. Written at PDF/A-2 the array starts
with an object a PDF 1.7 reader takes for no page, so the document was refused.

## What can be done, by what each costs

1. **Write the page the element is on, the rest of the array as it was.** The clause itself says a reader goes
   to the element's page and shows it as the array says. The link leads to the same place. What goes is the
   name of the element, which says nothing the page does not to a reader that follows it.
2. **Keep it** at `later-construct`: a PDF 1.7 reader's link is dead.
3. Remove the link, a picture of every page, or no file.

## Decision

The first, losing nothing a reader follows. The page is the one this viewer goes to: the element's own `/Pg`, an
ancestor's or a child's, or else the first page. A structure destination in a go-to action's `/SD` with no
`/D` beside it stays refused: it needs a `/D` written into the action, which no rewrite here does yet.
