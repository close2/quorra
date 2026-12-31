# 11422 — The list of comments crosses the C interface row by row, and tells what moved

Status: accepted, 2026-12-30. Follows [11378](11378-every-comment-stands-in-one-list-that-reads-along.md), [11379](11379-a-search-of-the-comments-leaves-the-others-pale.md) and [11380](11380-several-comments-are-done-with-in-one-step.md) for the window behind the C interface.
Code: `viewer_ffi::window::commenting`, `hosts/windows/Quorra.App/CommentsPanel.cs`, `CommentRecords.cs`.

## Decision

What the list holds, finds, chooses and does stays `viewer_host::comment_list`'s. The caller has as many empty rows as there are, and asks for the words of a row only when it draws it.

- `quorra_window_comments_in_sight` says whether the list is on the screen. Nothing is read before it is, and the reading stops when it is not.
- While the pages are being read the window asks to be called again after a tenth of a second at most, and `QUORRA_OWED_COMMENTS` says that the list has something else to say.
- `quorra_window_comments_read` then gives what is round the rows, and **what moved**: so many rows gone and so many come at a place, in the order to carry them out. A caller that has no rows, or another document's, is told to take them all anew.
- `quorra_window_comment_read` gives one row.

The panel's number is 6, after the six there were, though it stands elsewhere in the other windows: the numbers of the panels are published.

## Why not the rows in one piece

A document of 50 000 comments on 1000 pages is the size this was tried with, on the library alone. All of it was read in 1.7 s, in 16 looks. The longest look took 7 ms, and the most rows that moved in one were 3366. Every row's words copied across at every look would have been the whole list 16 times, for some twenty rows on the screen. Choosing all of them took 42 ms, a search 34 ms, a step with an arrow 7 ms.

## What the Windows window does its own way

- **The buttons for one comment stand over the rows**, where those for several stand, and not in the chosen row as in the Qt window. A button inside a row of WinUI's list is not reached with the Tab key as a person expects, and a screen reader does not name it with the row.
- **More than 400 rows that move at once are given to the list together**, and the place in it is kept. One by one, each would be an event of its own for the list.
- **The arrows are the library's**, because it knows which rows are the names of pages. Page Up and Page Down go eight comments; Home and End go to the ends; Shift takes along what lies between.
- **The rows keep a room of 160 at least.** With large text the search, the switches and the buttons over them would take all of it, so these scroll.
- Whoever scrolls the list pins it, with the wheel, the bar or a finger.

## What follows for a caller

- The chosen rows are given and taken as runs, first and how many, so *all of them* is one pair of numbers.
- A comment pointed at has a ring on the page. It is among the marks the caller already draws, and `quorra_window_comment_ring` says where it is.
- A row of the list has a menu, which the caller makes of the acts it is told ([11445](11445-the-menu-of-a-comment-s-row-on-windows-is-made-of-the-buttons-over-the-rows.md)).

Twenty-one functions; no structure changes, and no act is new.
