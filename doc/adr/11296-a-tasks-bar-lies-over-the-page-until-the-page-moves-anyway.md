# 11296 — A task's bar lies over the page until the page moves anyway

Status: accepted, 2026-12-29. Builds ADR 10752 for every tab of the ribbon and sentence 8 of ADR 11126. Amends ADRs 11164 (its points 4 and what it
says of the page), 11188 (its point 3) and 11214 (what a line's room is asked of). Clauses: none. Context: `doc/questions/A2948`. Code:
`crates/viewer-host/src/tools.rs`, `crates/viewer-host/src/native_window.rs`, `crates/viewer-host/src/loading.rs`,
`crates/viewer-gtk/src/host/message_line.rs`, `crates/viewer-qt/cpp/message_line.cpp`.

## The question

The bar of a task came between the row and the page and pushed the page down by its height. A letter that takes up a tool brings the bar too, so the page jumped under the
hand that was about to draw on it. And the choice offered three tasks where the ribbon has six tabs, so that somebody who changed the form lost three of them.

## Decision

1. **The bar lies over the top of the page**, in the room the message line already uses (ADRs 11213 and 11214), and the line stands beneath it. The page neither moves nor
   changes its size when a bar comes, goes or changes.
2. **It gets a row of its own as soon as the page moves anyway**: a scroll, another size, another page, a window made larger. Then nothing of the page is covered.
3. **A bar that goes leaves its row empty** until the page next moves, for the same reason.
4. **The tasks are the tabs**: *Read*, *Comment*, *Edit*, *Form*, *Sign* and *Document*, one list, `TASKS`, for both forms. *Read* has no bar. *Pages* is not offered: no command
   of it exists, and it comes with its first. A new tab is one entry and has its choice, its bar and its test by that.
5. **A tool brings the bar it stands in**, whichever that is. Escape goes back as ADR 11164 point 3 has it.
6. **The task is not kept** when the window closes. The settings file holds the form alone, as ADRs 10988 and 11164 have it: what somebody last did is no wish for the next document.

## What it costs

For as long as the page stands still, the bar covers a strip of it as high as itself. A person who opens a task to read what is under the strip scrolls.

## Not chosen

*Room kept free for the bar from the start*: a strip of nothing over every page, for those who only read. *A bar that pushes and a page scrolled back by as much*: right in the middle
of a page and impossible at its top, where most documents are when a tool is first taken. *A bar at the foot*: far from the choice that brings it, and GNOME's foot is taken.
