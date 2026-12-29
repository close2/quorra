# 10761 — The windows that draw themselves hold the same commands in a list

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3458. The list is built, and points 1 and 4 amended, by ADR 11166. Follows ADRs 10750 and 10751. Touches ADR 7198 (the confined window's chooser in words).

## Context

**Elsewhere.** SumatraPDF can hide its menu bar (F9; Alt shows it for a moment) and has a list of all commands. Bare readers without any menu were not
part of this study. Every macOS program has a menu bar, because it belongs to the system ([`menus-compared.md`](../products/menus-compared.md)).

**How it goes wrong.** A bare window is taken for a broken one. A person presses a key and learns from the terminal that it means nothing here.

**Better in a specialised tool.** SumatraPDF's list: one key, all commands, each with its key.

**Ours.** `quorra` draws pages, cards and a sidebar and knows all commands by key alone (`crates/viewer-ui/src/bin/quorra/window.rs:1020`).
`quorra-confined` answers most of them with *not in this window*, on the terminal (`crates/viewer-ui/src/bin/quorra-confined/input.rs:396`). On macOS
the first is the only window there is.

## Decision

1. **On Linux and Windows no menu bar is drawn.** The list of commands (10751) is the menu: all headings and entries of the
   [map](../products/menu-map-winit.md), opened by Alt+Q, by *more* in the row, and by a right click on nothing (in `quorra` by a line of the menu there: [11212](11212-one-menu-under-the-pointer-for-three-windows.md)).
2. **The row is drawn** (10757), and F9 hides it. At the first start it is there, so the window explains itself.
3. **On macOS the system's menu bar is filled** from the same table. This is not a matter of taste: a program without *File* and *Edit* there is
   unfinished in the eyes of everybody who uses that system.
4. **The confined window shows the same entries**, and those it cannot do are dimmed with the sentence *Not in the confined window: it cannot open
   files*. What it says goes to the line above the page (10759) and not to the terminal alone.
5. **Read aloud**: list, row and cards are described to screen readers as lists and buttons, as the page is.
6. **No feature is built for this window first.** It shows what the shared table and the shared cards give it.

**Systems.** Above. On Linux and Windows this window is for those who want little; the toolkit windows are the ones we show to others.

**Beneath.** A card with a typing field exists for finding and for opening. macOS needs calls to its menu system, in the host and never in the worker.
**Size:** 1 round for list and row; 2 for the macOS bar, which needs a Mac to be seen on.

**Scope.** None.

**Answered** (`doc/questions/A2948`). This window, until there is a Mac to look at (item 5).

## Not chosen

*A drawn menu bar*: a copy of somebody's toolkit that is wrong on every system. *Leaving it with keys alone*: then no one but us can use it.
