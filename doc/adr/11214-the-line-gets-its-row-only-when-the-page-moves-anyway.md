# 11214 — The line gets a row of its own only when the page moves anyway

Status: accepted, 2026-12-29; the bar of a task has the same room, above the line ([11296](11296-a-tasks-bar-lies-over-the-page-until-the-page-moves-anyway.md)). Beneath ADR [11213](11213-one-line-above-the-page-its-kinds-and-the-list-that-keeps-them.md), builds point 1 of ADR
[10759](10759-what-the-program-has-to-say-stands-in-one-line-above-the-page.md). Code: `crates/viewer-host/src/message_line/room.rs`.

## The question

ADR 10759 asks that the line never covers the page and never moves it. A line that comes while one reads, in a window that kept no place for it, must do one of the two: a row of its own makes the page's
area shorter, and no row means that it lies over something. An empty row kept always would take that height from every document that has nothing to say.

## Decision

1. **A document that will have something to say has the row from the start.** What opening the file read is enough to know it: a damaged file, a form, restrictions, a signature. The row is there before
   page one is drawn, and the line comes into it after. Nothing moves and nothing is covered, and this is by far the most common case.
2. **Otherwise the line lies over the top of the area**, as if the page were scrolled by its height, until the page next moves: a turn to another page, a turned view, a scroll, a zoom, another size, another document. Then the row is given.
   Another size is one of the area and the row together (`Room::another_size`): the window's, or what a panel leaves; the row's own coming and going is none.
   A page being scrolled at that moment is scrolled on by as much, so that it stays under the hand.
3. **A line that goes leaves its row empty** until the page next moves.
4. **The early drawing of page one is made beneath the row.** A page that is read for longer than half a second is drawn while it is read, and its first frame is finished from that drawing (ADR 1855). The
   window tells the thread that opens the document how tall its row would be; that thread knows, before anything is drawn, whether the document will have something to say, and settles the size itself
   (`viewer_host::loading::Window::line`). The half-drawn page is shown where the finished one will stand, so it does not jump when the document is taken in.
   The tests of it hold the read until the drawing begins (`Ahead::holding_the_read`), so that no machine is too fast for them; no window does.
5. **What is asked before page one is asked at a glance**: what opening the file read, the header, and the catalog as it stands. A version that only an earlier revision of the file states is not looked
   for there; the document's report tells it.

So the one case left is a line nobody could foresee, over the topmost strip of the page, until the first scroll. That is a departure from the letter of ADR 10759, and the smaller one: a page that
jumps under the eye loses the reader's place, and a strip at the top edge is rarely where one reads.

## What it costs

A document with something to say shows its page a little smaller where the whole page is fitted to the window.

**The early drawing**, counted as pages finished from it: one page of 1.8 million operators, plain, with a form, with its cross-reference table lost, and stating a newer version, opened in each window with
nothing else done to it.

| | plain | form | damaged | newer | the page's top edge, while it was read → after |
|---|---|---|---|---|---|
| before there was a line | 1 of 1 in all three | 1 of 1 in all three | 1 of 1 in all three | 1 of 1 in all three | the same |
| drawn without the row | 1 of 1 in all three | own window 0, GTK 0, Qt 1 | own window 0, GTK 0, Qt 1 | own window 0, GTK 0, Qt 1 | own window 40 and GTK 44 pixels lower |
| drawn beneath the row | 1 of 1 in all three | 1 of 1 in all three | 1 of 1 in all three | 1 of 1 in all three | the same |

The edge was not measured in Qt, whose window takes another size when the document is in; the test of the look's place holds it there. Qt kept its drawing in the middle row only because its first size there was too narrow for the height to matter; a test holds it at a size where it does. For a page read in less than half a second nothing is
drawn early, and no document of the launch's walk reads longer, so that walk cannot see any of this.

**The question itself**, in instructions before page one. Through `Document::version`, which reads the catalog of every revision, it was 230 million on the committed copy of ISO 32000-2, against 87 million for
the whole of its first frame; at a glance it is 0.18 million there and between 6 and 80 thousand on the walk's other documents. The walk now asks it twice, as a window does, so its count holds it:
the first frame of ISO 32000-2 went from 87 130 to 87 204 thousand instructions, the filled XFA form's from 3 031 to 3 071, and the other four moved by less than seven thousand; the open, what it reads
and what is held in memory stayed.

## Not chosen

*Drawing early without the row and putting the line over the page*: a form's line stands until it is hidden, and the page would be covered that long. *Moving the page at once*: it is what ADR 10759 forbids. *An empty row always*: every document pays for the few. *Lying over the page always*: a form's line stands until it is hidden, and would cover the
top of the page that long.
