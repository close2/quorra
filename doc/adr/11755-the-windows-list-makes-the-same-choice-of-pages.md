# 11755 — The Windows list makes the same choice of pages

Status: accepted. Carries ADR 11705 into the WinUI window. Clauses: ISO 32000-2 §7.7.3.3, §12.4.2.

## Context

ADR 11705 put the choosing of pages behind eight calls of the C interface, and the Windows window made none of them. Its list of pages is a
`ListView`, which has a way of choosing of its own.

## Decision

- **The list's own choosing is a picture of the library's**, as in the GTK window. A press, Shift, Ctrl, the arrows, Home, End and Ctrl+A are handed to the
  library, and the rows show what it answers. A rule stands in one place.
- **A chosen row is said to be chosen.** Windows draws it as a chosen row, in high contrast too, and Narrator reads the state from the list itself. That is
  why the list keeps a selection at all.
- **The line under the list is a live region**: *3 of 42 pages chosen* is read out as it changes.
- **The commands of the chosen pages are the library's**, one group of the menu at the pointer (`QUORRA_ASKED_IN_THE_PAGES`, a fifth place to ask at).
  The Menu key and Shift+F10 open it at the row the keyboard is on. A press of the right button on a page that is not chosen chooses it first, as in
  the other windows and in Explorer: a menu is about the thing under it.

## Consequences

- There is no drag round pages and no grid; both belong to the round that draws the grid.
- Undo is the window's own Ctrl+Z, since a rearrangement is one change among the others.
