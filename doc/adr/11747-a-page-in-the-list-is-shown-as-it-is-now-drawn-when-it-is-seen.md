# 11747 — A page in the list is shown as it is now, drawn when it is seen

Status: accepted. Builds item 7 of ADR 10822 and goes past it in one thing, said below. Clause: ISO 32000-2 §12.3.4.

## Context

The list of pages drew the `/Thumb` a producer put into the file, and for a page without one its number on nothing. Most files have none. §12.3.4
says of them that they "are not required, and can be included for some pages and not for others". A person who is to choose, move and delete pages
has to see them.

## Decision

`viewer_host::page_pictures::PagePictures` draws a page small when its row is on the screen: two at once, each on a thread of its own, from the page
as `viewer_core::PagesReader` reads it, so with every change that was made and not saved.

- **Every page that is seen, also one with a `/Thumb`.** ADR 10822 asked for the others only. A producer's miniature is at most a hundred and some
  pixels wide and is blurred in a grid, and it shows the page as it was when the file was written: a page turned or blacked out since would stand in
  the list as it was before, which for a page somebody is about to give away is the wrong thing to show. The `/Thumb` is shown until this program's own
  picture is there, which is what it is good for.
- **After 120 ms of rest.** While the list is scrolled nothing is begun, and what went out of sight is stopped.
- **Not beside a page that is waited for.** The page in front has the machine to itself, and nothing is begun before it is on the screen: nothing of
  this is on the launch path.
- **32 MiB at most**, though never fewer than are in sight, and one document's at a time. What was not seen for longest goes first.
- **A change shows the old picture until the new one is drawn.** An empty sheet in between would flicker through the whole list after each edit. A
  page that went to another place keeps its picture, since the page is the same.
- A picture up to twice as large as it is shown is not drawn again, so that the grid and the list share them.

A page that cannot be drawn is not tried again until something changes.

## Consequences

A row costs a page's reading and drawing when it is first seen, off the window's own thread. A heavy page appears in the list when it is done, and
the rest of the list does not wait for it, as there are two threads and not one. Over the C interface a caller says what is in sight
(`quorra_window_pages_in_sight`) and is told which pages have another picture.
