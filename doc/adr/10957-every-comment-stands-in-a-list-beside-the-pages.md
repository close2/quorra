# 10957 — Every comment stands in a list beside the pages

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3461. Clauses: ISO 32000-2 §12.5.6.2, §12.5.6.3, §12.5.6.4, §12.5.6.14. Keys in square brackets are rows of
`doc/products/selling-features-sources.md`.

## Context

**In the products.** A pane lists comments by page, author, date or kind, filters them, and shows replies below; a click goes to the place, and a menu
sets a state such as accepted [A-track, N-comments, F-manual]. It goes wrong when a filter is still on and somebody believes that there are no more
comments.

**In special tools.** Skim lists notes beside the page while one reads [Z-skim]. Bluebeam's list is a table with columns that add up [B-price]. Zotero
offers colours the moment text is selected [Z-zotero].

**In ours.** More beneath than above: notes, replies and states can be added (`crates/pdf-model/src/view/comments.rs:139`, `:206`, `:246`;
`crates/viewer-core/src/command.rs:1566` to `:1591`), but the windows' own code only names them in lists of commands and offers no gesture. The menu
has highlight, strike out and free text (`menu.rs:239`). The panel has no such tab (`panel.rs:2162`).

## Decision

Yes, and first of all these: it is the largest gap between what is built and what is offered.

1. A **Comments** tab: by page, each with author, day, words, the text it marks, and its replies indented. A click goes there.
2. Write in the list: **Reply** below a comment, a state by one press.
3. Selecting text shows a small bar with colours, strike out and note, as in Zotero.
4. One field at the top filters by any word or name; while it filters, the tab says how many of how many are shown.
5. Everything through Undo, as edits are today.

**By system.** GTK and Qt have list widgets, the winit window draws its panel itself, Windows gets it through the C interface: a query for the list
has to cross all of them.

**Beneath the window.** One query in `viewer-core` that answers the list a page at a time so a large document does not wait; §12.5.6.3's states and
§12.5.6.14's windows are read already.

**Scope.** None of `CLAUDE.md` needs to change: what a user adds is not authoring.

**Size.** Three rounds: query, list, gestures.

**In charge.** ADR 10832 for the list (its points hold, the size is counted there), ADR 10829 for the bar at marked words. What stays here is the
reason to begin with them, and the query beneath.

## Not chosen

- Threads kept outside the file: a comment belongs to the document.
- A separate review mode one has to enter.
