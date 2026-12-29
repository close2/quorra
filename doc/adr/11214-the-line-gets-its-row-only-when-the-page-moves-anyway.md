# 11214 — The line gets a row of its own only when the page moves anyway

Status: accepted, 2026-12-29. Beneath ADR [11213](11213-one-line-above-the-page-its-kinds-and-the-list-that-keeps-them.md), builds point 1 of ADR
[10759](10759-what-the-program-has-to-say-stands-in-one-line-above-the-page.md). Code: `crates/viewer-host/src/message_line/room.rs`.

## The question

ADR 10759 asks that the line never covers the page and never moves it. A line that comes while one reads, in a window that kept no place for it, must do one of the two: a row of its own makes the page's
area shorter, and no row means that it lies over something. An empty row kept always would take that height from every document that has nothing to say.

## Decision

1. **A document that will have something to say has the row from the start.** What opening the file read is enough to know it: a damaged file, a form, restrictions, a signature. The row is there before
   page one is drawn, and the line comes into it after. Nothing moves and nothing is covered, and this is by far the most common case.
2. **Otherwise the line lies over the top of the area**, as if the page were scrolled by its height, until the page next moves: a turn, a scroll, a zoom, another size, another document. Then the row is given.
   A page being scrolled at that moment is scrolled on by as much, so that it stays under the hand.
3. **A line that goes leaves its row empty** until the page next moves.

So the one case left is a line nobody could foresee, over the topmost strip of the page, until the first scroll. That is a departure from the letter of ADR 10759, and the smaller one: a page that
jumps under the eye loses the reader's place, and a strip at the top edge is rarely where one reads.

## What it costs

A document with something to say shows its page a little smaller where the whole page is fitted to the window. The drawing of page one that is begun while the file is still being read is made for an
area without the row, so for these documents it is thrown away. Neither was measured by the launch's counted walk in this round.

## Not chosen

*Moving the page at once*: it is what ADR 10759 forbids. *An empty row always*: every document pays for the few. *Lying over the page always*: a form's line stands until it is hidden, and would cover the
top of the page that long.
