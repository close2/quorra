# 11513 — The finds cross the C interface as the comments do

Status: accepted, 2026-12-31. Follows [11480](11480-the-number-says-at-least-until-every-page-is-read.md), [11481](11481-every-find-stands-in-a-list-beside-the-page.md) and [11482](11482-what-could-not-be-searched-is-said.md) for the window behind the C interface, in the shape of [11422](11422-the-list-of-comments-crosses-the-c-interface-row-by-row.md).
Code: `viewer_ffi::window::finding`, `hosts/windows/Quorra.App/FindsPanel.cs`, `Find.cs`, `MovingRows.cs`.

## Decision

What the list finds, counts and says stays `viewer_host::find_list`'s. The caller has as many empty rows as there are and asks for the words of a row when it draws it.

- **The number needs no list.** While words stand in the find bar the window looks at the finds with everything else, asks to be called again after a tenth of a second while pages are still read, and `QUORRA_OWED_FINDS` says that `quorra_window_find_standing` is another. That function now gives the document's number, *3 of 41*; it gave the page's.
- **The moves of the rows are kept only while the list is in sight**, which `quorra_window_finds_in_sight` tells. A caller whose list was not in sight takes all rows anew.
- **The two switches are one call that sets both**, and one that reads them. They count in every document of the window and for *Black Out Every Place…* ([11511](11511-what-is-listed-marked-and-taken-out-is-found-by-one-function.md)).
- The names and tips of the bar come from the library, so that they are the words of the other windows.
- The panel's number is 7, after the seven there were: the numbers of the panels are published.

Fifteen functions; no structure changes, and the row of the menu that said the window has no such list leads to it.

## What the Windows window does its own way

- **The bar goes on in a second line where the first is full**, instead of shortening the number: at 560 pixels or with large text a button nobody sees is no button.
- **A screen reader is told of the number once it has rested for 0.7 seconds.** It goes up with every page that is read, and each step spoken would be all that is heard.
- **The arrows are the library's**, because it knows which rows are the names of pages. Page Up and Page Down go eight finds, Home and End to the ends. Enter gives the page the keyboard and Escape the words in the bar.
- **The find in a row is bold and underlined**, so that no look of Windows has to show it by a colour.
- The rows that move are `MovingRows`, for the comments and the finds: more than 400 at once are given to the list together.

## Not chosen

- **Another function beside `quorra_window_find_standing` for the document's number.** Two numbers for one bar, one of them the page's, is how a person reads *2 of 2* and stops looking.
- **The rows in one piece.** A hundred thousand finds are shown at most, some twenty of them at once.
