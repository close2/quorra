# 11166 — *Find a Command…* is one search and four lists

Status: accepted. Session 3475. Builds the list of ADRs [10751](10751-a-command-is-found-by-typing-what-one-wants.md) and
[10761](10761-the-windows-that-draw-themselves-hold-the-same-commands-in-a-list.md); amends the first's point 4 and the second's points 1 and 4. Code:
`crates/viewer-host/src/command_search.rs`, `crates/viewer-ui/src/chrome/commands.rs`, `crates/viewer-gtk/src/host/command_list.rs`, `crates/viewer-qt/cpp/tools.cpp`.

## Context

The table of commands (11148) had the names, the ways, the keys and other people's words. Two of the four windows had no menu at all, so attaching a file there was a key one had to know.

## Decision

1. **The search is one function over the table**, `command_search::found`: what was typed, what was used last and the window's word on what can be done now go in, lines come out in order.
   Each window draws them with what it has: a dialogue in Qt and GTK, a card in the two windows that draw themselves.
2. **The order.** Every word typed has to be found at the beginning of a word. The command of that very name comes first, then one whose name begins so, then a name that has the word, then the
   other words for it, then the menu it stands in. Of two that fit alike, the one that can be done now, and then the menus' order. Words that single out nothing (*the*, *document*, *file*) are
   left out unless nothing else was typed.
3. **A line says why it is there**: beneath the name stands its menu, and the word that led to it where the name has not that word, so that who typed *bookmarks* learns that they are the *Contents*.
4. **Nothing typed**: the five used last, and then every command in the menus' order, not *Preferences…* and *Keys* alone (10751 point 4). In a window without menus the list is the menu.
5. **A command that can do nothing is found, faint, with its reason** in place of its menu. Enter on it leaves the list where it is.
6. **The confined window** says of what it lacks where it is: "Not in this locked-down window. Open the document in Quorra's usual window." With nothing typed those stand last, or a person would
   leaf through reasons. The sentence of 10761 was about files alone, and most of what is missing there is not about files.
7. **Alt+Q opens and closes it**, also from a field, since a chord writes no letter; not in a presentation. In the windows that draw themselves a right click on the page opens it too (in `quorra` by a line of the menu there since [11212](11212-one-menu-under-the-pointer-for-three-windows.md)).
   On GNOME it stands at the foot of `⋮`.
8. **The confined window's cards load their faces when one is first opened.** The restrictions card did not, and took the keys without being seen unless another card had been up before.

## What it costs

The list is made anew at every letter: 70 lines compared, nothing kept. The windows that draw themselves ask the page what is selected for each frame while the list is up, and nothing while it is not.

## Left open

The changeable row (10751 point 6). The field of its point 1 stands in the ribbon (ADR 11188). The Windows window knows the key and says that it has no list yet. macOS keeps its own search once
it has a menu bar.

## Not chosen

*Letters in any order, as programmers' editors have it*: "pt" finds *Print*, and also twenty others. *Hiding what cannot be done*: a person would think the program lacks it.
