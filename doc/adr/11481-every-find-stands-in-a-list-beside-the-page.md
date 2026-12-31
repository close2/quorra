# 11481 — Every find stands in a list beside the page

Status: accepted, 2026-12-31. Builds point 2 of ADR 10982. Clauses: none. Code: `crates/viewer-host/src/find_list.rs`, `crates/viewer-host/src/find_list/said.rs`, `crates/viewer-core/src/command.rs`,
`crates/viewer-gtk/src/host/finds.rs`, `crates/viewer-qt/cpp/finds.cpp`, `crates/viewer-ui/src/chrome/finds.rs`.

## The question

*Find Next* forty times is no way to see where a word is used. Where does the list go, what does a row say, and what does a press do?

## Decision

1. **A panel *Finds*, after *Comments***, opened by *List* in the find bar, by its tab and by its command. It is dimmed while there is nothing in the bar, with the reason. Its rows are a heading for each page and one for each
   find, with the words around it.
2. **The word is bold and underlined among its words.** It must not hang on a colour which one it is.
3. **A press, or Enter, goes there and marks it**, by `Find::Show`, which sets the same mark `Find::Next` sets. *Find Next* then goes on from there, and the number in the bar says which one it is. The arrows go through the list and the page
   follows.
4. **One list, three drawings**, as ADR 11378 has it: `viewer_host::find_list` holds the rows and hands a window the changes, and a window draws the rows it shows.
5. **Bounds, said where they are met**: all finds are counted, the list shows the first 100 000 that come and holds at most 64 MiB of their words.
6. **A screen reader hears page and words in one sentence**, and the number as it changes without leaving the field.

## The windows

- **The own window's bar takes two rows where the window is narrower than 900 logical pixels**, since number and switches do not fit beside the words. The panel begins under the bar, so that its tabs stay in reach.
  A row of its list is one line, cut on the left at a whole word so that the find is always in sight.
- **In a narrow Qt window *Same capitals* and *List* go behind the bar's arrow**, as Qt does with every tool bar. The list has its tab as well.
- **Tab goes from the words through the switches and *List* and back** in all three.
- **The confined windows dim the switches, *List* and the panel with the reason.** Their protocol carries a find and no switch, and changing it is a work of its own.
- **The Windows window has no such panel yet**: its header is a published list, and the menu's row says that the command does nothing there.

## Left out

- **Finds in comments and bookmarks.** The search reads what a page says, and those are not on it. The panel *Comments* has a search of its own (ADR 11379).
- **Marking all finds for removal** is ADR 10955's.
- **A folder** is point 3 of ADR 10982.
