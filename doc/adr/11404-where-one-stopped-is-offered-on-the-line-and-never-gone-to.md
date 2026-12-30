# 11404 — Where one stopped is offered on the line, and never gone to

Status: accepted, 2026-12-30. Builds ADR 10978 points 2 and 3.
Code: `viewer_host::remembered`, `viewer_host::message_line::about::stopped_at`.

## Decision

1. ***You were on page 214.* with *Go There*** stands on the line above the page once page one is up. Not where the page was the first one, not where a link or a command named a page, and not where the document has fewer pages now.
2. **Turning a page oneself takes the offer away**: the person went somewhere.
3. **A short look loses no place.** Until a page was turned, the page remembered before stays: who opens a file, reads its title and closes it is still on page 214.
4. **A page alone is written within five seconds**, gathered, and at once when a tab or the window closes, so that a window that is killed loses little and reading writes seldom.
5. ***Reopen Closed Tab* and *Open What Was Open Last Time* go to the page themselves**: they are asked for the state as it was. The last time is the window before this one that had documents, whichever ended last.
6. **How long ago is said in hours and days**, and as a date after a week. The program knows no time zone, so *yesterday at five* could be wrong; *18 hours ago* cannot.

## Not chosen

*The place within the page and the zoom*: the page is what a person remembers too, and a zoom belongs to a window's size.
