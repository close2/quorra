# 11445 — The menu of a comment's row on Windows is made of the buttons over the rows

Status: accepted, 2026-12-30. Follows [11422](11422-the-list-of-comments-crosses-the-c-interface-row-by-row.md).
Code: `hosts/windows/Quorra.App/CommentsPanel.cs`.

## Decision

The right button, a long press or the menu key on a row of the list opens a menu with the same acts as the buttons over the rows, in the same words and the same order. The library already says which there are, and why one of them cannot be done now.

- **A row that is not chosen is chosen first**, as by a click, so the page goes there. *Go There* is therefore no line of the menu.
- **On one of several chosen rows the menu is for all of them**, and its name for a screen reader says so.
- **The name of a page has no menu.**

## Why not the menu under the pointer on the page

`viewer_host::context_menu` offers what fits one annotation on the page: *Move or Resize*, the states. In the list a person has several in hand, and the buttons a finger's width above say something else. Two sets of words for one row would have to be learned twice.
