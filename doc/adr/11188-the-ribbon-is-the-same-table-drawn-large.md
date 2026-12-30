# 11188 — The ribbon is the same table drawn large, and the letters of Alt are its own

Status: accepted, 2026-12-29; point 3 amended by [11296](11296-a-tasks-bar-lies-over-the-page-until-the-page-moves-anyway.md): both forms have the same tasks; built for Windows by [11204](11204-the-ribbon-crosses-the-c-interface-and-stands-first-on-windows.md), point 9 amended there by [11205](11205-the-list-of-commands-crosses-the-c-interface-and-the-row-has-its-field.md). Session 3479. Builds the large form of ADR [11127](11127-the-tools-come-in-two-forms-large-with-words-or-small-in-a-row.md) for the GTK and the
Qt window, beside the row of [11164](11164-the-row-and-its-bars-are-one-description-and-two-toolkits.md), which stays as it was. Amends 11127 (points 1, 2, 8 and 9), 10751 (point 1),
11128 (point 6) and 11166 (*Left open*). Clause: ISO 32000-2 §12.2 (`/HideToolbar`). Context: `doc/questions/A2948`. Code: `crates/viewer-host/src/ribbon.rs`,
`crates/viewer-gtk/src/host/ribbon.rs`, `crates/viewer-qt/cpp/ribbon.cpp`, `crates/viewer-qt/src/host/ribbon.rs`.

## The question

The table of commands says for each its task, its group and its weight. What more has to be decided for a ribbon to stand in two toolkits that have none, and where?

## Decision

1. **`viewer_host::ribbon` decides everything but widths, and holds no second list.** Tabs and groups are read off the table; one array gives the order of the groups, and a test
   fails for a group without a place in it. `fit` and `fit_line` say what gives way for the widths a window measured, `letters` which letter reaches what, `press` what a key means. A test finds
   every command in the ribbon once, and no group lost in any width from 1400 points down.
2. **A tab is there when a command is in it.** *Pages* has none today, so there are six tabs; it comes by itself with its first command. An empty tab would teach a person that tabs may be empty.
3. **The row keeps its three tasks.** Who goes from the tab *Sign* to the row sees the row of *Read*, and *Sign* again on the way back: the choice is kept, not lost.
4. **The fields are the same fields.** The page, the size and the tool in the hand go over from one form to the other with whatever is being typed in them; a second pair would forget it.
5. **The change has three ways**: *View ▸ Tools ▸ Large with Words · Small in One Row*, the button at the end of either form, and *Find a Command…*. *Fold the Tools Away* stands in the same menu, since
   Ctrl+F1 is a key nobody guesses. The two buttons have a picture without words, two more than 11128's point 6 names: words there would take the room of the page's title, and the tip has them.
6. **A press on the open tab folds the groups away**, and the window says "The tools are folded away. Ctrl+F1 brings them back.", since who did it by mistake has lost their tools. The
   arrows, which only pass over a tab, never fold.
7. **Alt's letters belong to the ribbon while it is in sight.** With a menu bar both could answer Alt+F; then the headings of the menu bar have no letters and F10 still opens it. In the
   row the menu bar has its letters again. The letters of the commands are given in the order they stand in, the first letter of a word that is free, so they are the same in every width.
8. **Tab goes from group to group and the arrows within one**; from the tabs, the arrows go from tab to tab and Down goes in. F6 goes from the tools to the panel to the page, in both forms.
   The message line of 11127's point 9 is no stop, since nothing in it can be pressed.
9. **The field *Find a Command…* is the ribbon's alone.** In the row Alt+Q opens the dialogue: the row is for the person who wants it short, and the field is as wide as six of its buttons. In the ribbon Alt+Q
   goes to the field where the window has room for it, and it is the first thing to go.
10. **Nothing of it is made before a person asks.** Neither a tab nor a picture exists after page one until the form is chosen; then the open tab's groups are made, and another's when it is
    opened. A test in each window says so.
11. **The body is as high as the groups of *Read*, whatever tab is open**, so the page does not move from tab to tab.

## What it costs

The form is forgotten with the window: the small file of settings does not hold it yet. In Qt the keyboard passes over what is dimmed, as it does in every Qt window, and its reason is
read in *Find a Command…*; in GTK the keyboard stops at it. Each group is made twice, once for each of its two sizes, so that a window can be made narrower without making widgets.

## Not chosen

*A ribbon hidden behind the row from the start, for a quick change*: page one would pay for a form most readers never open. *The tabs' letters beside the menu's*: which of two answers Alt+C would hang on where the
keyboard is. *The groups of a narrow window scrolled*: what is out of sight does not exist for the person who looks for it.
