# 11148 — One table holds every command, and each system's own keys

Status: accepted, 2026-12-28. Builds ADRs 10750, 10751 (point 3), 10753, 10756, 11127 (point 5) and 11128. Amends ADRs 1192, 4140,
8632 and 8887. Context: `doc/questions/A2948`. Code: `crates/viewer-host/src/menu.rs`, `menu/table.rs`, `menu/tests.rs`, `keys.rs`,
`arrangement.rs`.
Built by ADR 11172; what each leaves open stands in it.

## The question

The menus said "Pages panel", "Hold an annotation" and "Free text annotation", four headings held everything, and a key that every other
program has did nothing or something else. The plain row, the ribbon and the search for a command each need more of an entry than a label.
Where does all of it stand, so that no window can disagree with another?

## Decision

1. **One table.** A row of `menu::ENTRIES` has the heading, the submenu, the name, one sentence on what will happen, the task, the group,
   the weight, its place in the plain row, its picture's name, other people's words for it and what it needs before it can do anything.
   Menus are built from it now; the row of buttons, the ribbon and the search are built from the same rows when they come.
2. **Only what works is in it.** A heading is shown once a command stands under it, so *Pages* and *Form* are not shown yet.
3. **An entry with a key is still the key table's own row.** Choosing it asks what the chord means. A test walks every key under every
   modifier on every system and asks that each meaning has an entry. Scrolling with an arrow is the one exception: a menu opened again for
   each finger's breadth moves no page.
4. **`System` answers for four keys and no more**: actual size, whole page, the side panel and the chord a menu shows where a command has
   two. Windows, GNOME, KDE, and *plain* for a window that draws its own controls, which has the keys most programs share. macOS gets its own
   when it has a window.
5. **Alt has a table of its own**, of three rows. Any other press with Alt means nothing; it was read as the key alone before, so Alt with a
   menu's letter could turn a page.
6. **A command that cannot be used says why.** Qt dims it and shows the reason as its tip. A GTK menu has no tips, so there it stays as
   it is and says the reason when chosen.
7. **Undo, Redo and Save have a weight of their own**, *always*, because the ribbon has them beside its tabs and in no group.
8. **GNOME gets two buttons and no menu bar**, as its programs have: `⋮` for the document and `☰`, on F10, for the program.

## Keys that changed what they did

| press | before | now |
|---|---|---|
| Control D | attach a file to the document | the document's details |
| Control Shift D | attach a file to a page | nothing, until pages can be deleted |
| Alt with any key but Left, Right and Enter | the key alone | nothing |

Every letter without a modifier does what it did.

## What it costs

The two attaching commands have no key. In a window with menus they are in them; `quorra`, which draws its own controls, has no way to them
until it has the search for a command. A C caller cannot pass Alt yet, so the Windows window leaves such a press to the system. The numbers
of the C interface were only added to.

## Not chosen

*A list for each window*: four lists drift. *Entries that say "not there yet"*: a menu that advertises is read once and then not believed.
*The reason for a dimmed command in the status line on hover*: GTK reports no hover over a menu item.
