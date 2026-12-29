# 11127 — The tools come in two forms: a ribbon with large pictures and words, or one plain row

Status: accepted; `quorra` has the small form alone ([11297](11297-the-own-drawn-window-has-the-row-and-the-bars.md)); points 1, 2, 8 and 9 amended, and both forms built for GTK and Qt, by [11188](11188-the-ribbon-is-the-same-table-drawn-large.md), and for Windows by [11204](11204-the-ribbon-crosses-the-c-interface-and-stands-first-on-windows.md). Session 3468. The owner's word in `doc/questions/A2948`: "I think we will need ribbon icons and "normal" icons to make everybody happy." Amends ADRs 10750 and 10752, which had ruled a
ribbon out; stands on 10751, 10757, 10761, 10988 and 11126. The contents, group by group: [`ribbon.md`](../products/ribbon.md).

## Context

**Elsewhere.** Foxit, Nitro, Power PDF and the new PDF-XChange have a ribbon; browsers, Papers and Preview one row; LibreOffice offers both and lets the person choose
(<https://help.libreoffice.org/latest/en-US/text/shared/01/notebook_bar.html>, read 2026-12-28). No complaint about a ribbon was found by round 3458.

**What each is good at.** Microsoft's own guide (<https://learn.microsoft.com/en-us/windows/win32/uxguide/cmd-ribbons>, read 2026-12-28): a ribbon makes commands easier to find, "by having self-explanatory
labels"; a menu bar and one toolbar take less room; more than seven tabs are too many; one should seldom have to change tabs. So neither is better. The ribbon is for the person who looks,
the row for the person who knows or who reads.

**Ours.** Two arrows, two zoom buttons, *Fit*. No pictures at all.

## Decision

1. **Two forms of one thing**, chosen in *View ▸ Tools ▸ Large with Words · Small in One Row* and by a small button at the right end of either, whose tip names the other. It
   changes at once, keeps page, task and tool, and is remembered (10988).
2. **Seven tasks in both**: *Read, Comment, Edit, Pages, Form, Sign, Document*. ADR 10752 had six; *Document* joins them because combining, splitting, shrinking and recognising are what
   many people open such a program for, and a row that hides them behind a menu fails sentence 2 of 11126. In the ribbon the tasks are the tabs; in the row they are the choice at the
   right. A task has the same name, letter and place in the order in both.
3. **The ribbon** is two lines. *The line of tabs*: File, the seven tabs, and at its right end the page number, the zoom and *Find a Command…*; before the tabs Save, Undo, Redo. *The body*: the
   groups of the tab. In each group one to three large pictures (32) with their words beneath, the rest small (20) with words beside, the seldom ones behind the group's ▾. A click on the
   open tab, or Ctrl+F1, folds the body away; then a tab opens it over the page until something is chosen. **Page and zoom stay in sight, folded too.**
4. **The row** is one line of small pictures (20) as ADR 10757 has it, and beneath it the bar of the task. Its pictures have no words beside them, save where the picture alone would not
   be understood; the tip has name and key. The bar leaves out what the row above it already shows. *Read* has no bar, so a reader loses one line and no more.
5. **Both come from the one table** (10750). A row of it gains: the task, the group, the weight (always in sight beside the tabs, as Undo, Redo and Save; large; small; behind ▾; or menu only), whether it stands in the plain row, and its picture (11128). A window draws
   what the table says and adds nothing. **The guard**: a test finds every entry in a menu, in the ribbon and by the search, and fails for one that is missing in any. A new command thus
   arrives in both forms at once.
6. **What a person meets first**, and why:

| | first | why | the menus |
|---|---|---|---|
| Windows | the ribbon | four of the six editors read there have it, the system has no menu bar of its own above the window, and words under pictures help the one who sees the program for the first time | in ribbon form the tabs hold everything; *Menu Bar* in View brings it back |
| KDE | the row | its guide asks for a menu bar and a toolbar where there is much to hold, and an overflow for the rest (<https://develop.kde.org/hig/layout_and_nav/>) | menu bar in both forms; with the ribbon it may be hidden as in 10750 |
| GNOME | the row | its guide wants few controls in the header bar (<https://developer.gnome.org/hig/patterns/containers/header-bars.html>); the ribbon stands beneath the header bar, never in it | ⋮ and ☰ in both |
| macOS | the row, as the system's toolbar | Apple asks for a toolbar one can change and that is not crowded (<https://developer.apple.com/design/human-interface-guidelines/toolbars>) | the system's menu bar, always |
| the plain and the confined window | the row, drawn | they are for those who want little (10761) | the list of commands |

   macOS's ribbon waits until it has a window of its own to stand in; the plain window gets none.
7. **A narrow window.** The ribbon's groups lose their large pictures from the right, then become one button each that opens the group; under 700 points the tabs become one button with
   the task's name. The row puts its last things behind *more*. In both the page number goes last.
8. **Keys.** Alt shows letters on File and the tabs, a second letter chooses in the tab; Esc goes back one step. The same letter opens the menu of that name where there is a menu bar: F file, R read, C comment, E
   edit, P pages, M form, S sign, D document; V, G and H are the headings that have no tab (View and Go lead to *Read*, Help to *File*). J, Y and Z are not used, as Microsoft's guide has it. In translations the letters follow
   the words. The chords of 10756 work in both forms. On GNOME F10 opens ☰; macOS has no such letters.
9. **A screen reader** hears a list of tabs with the chosen one, and each group as a toolbar with its name; Tab goes from group to group, the arrows within. A command is read with
   its name, key and state, and a dimmed one with its reason. F6 goes round: tools, message line, panel, page.
10. **The start.** Which form it is stands in the small file read before page one (`doc/scope-ratifications.md`, principle 2's exception). Before page one only the height is kept free, in the window's colour; the tools
    are filled in after it, and of the ribbon only the open tab. `launch_path` counts it. So the page never moves (sentence 8).

**Height.** Ribbon about 134 points, folded 36. Row and menu bar 68, with a task's bar 104. These are the drawing's figures, to be measured in each toolkit.

**Beneath.** `crates/viewer-host/src/menu.rs`. Qt has no ribbon and GTK none; both are built of the toolkit's tabs and buttons, WinUI's likewise. No library is taken.

**Size.** 4 rounds: the table's new columns with the pictures 1, Qt and GTK 2, Windows 1. **Scope.** None.

**Mock-up**: both forms, light, dark, high contrast and narrow, were drawn before this was decided; session 3468 worked in `~/scratch/agent/products/r3468/`. What it shows is in [`ribbon.md`](../products/ribbon.md).

## Not chosen

*Asking at the first start which form one wants*: a question nobody can answer yet; the button at the end is in sight. *The ribbon with fewer commands and the menus for the rest*: then one must know
which is where. *A ribbon that changes its tab by what is held*: the ground moves under the hand; what is held gets a group at the end of the open tab. *Pictures of three sizes to choose*: two forms are enough to test twice.
