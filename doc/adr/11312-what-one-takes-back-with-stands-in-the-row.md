# 11312 — What one takes back with stands in the row, and every command is one click away

Status: accepted, 2026-12-29. Amends point 1 of ADR [10757](10757-the-page-number-and-the-zoom-are-always-in-sight-and-can-be-typed.md). Follows ADRs 11126, 11167, 11188, 11204, 11297 and 11298. Clauses: none. Code:
`crates/viewer-host/src/tools.rs`, `crates/viewer-host/src/menu/table.rs`, `crates/viewer-host/src/keys.rs`.

## The question

The walk of ADR 11298 found errands longer than the table of ADR 11126 allows. By mouse, taking back took two steps or three, and so did a command whose name one does not know. By key,
nothing went to a page's number. How are they shorter without a crowded row?

## Decision

1. ***Undo* and *Redo* stand in the row** between the zoom and the highlighter, a group of their own. Each says in its tip what it would take back or do again, in the words of ADR 11256, and
   each is pale where there is nothing.
2. ***Find a Command…* is a button beside *Find…***, a lightbulb. A press opens the list with the keyboard in it. The own-drawn window has it already: its *more* is that list (ADR 11297).
3. **On GNOME they stand at the foot** and not in the header bar, which its guide wants short: the page, the arrows, *Undo*, *Redo*, *Text Box* at the left; the command, the zoom at the right.
   There the command is said in words, since a foot has the room.
4. **The page's number has a key**: *Go to Page…*, Ctrl + Shift + N, and Ctrl + L on GNOME, where that is the key for a place typed. It puts the keyboard into the field. A row that was hidden comes
   back for it. Where the document asked for a window without tools the window says that the field is not there.
5. **What stands at which width.** A window gives up the command's button first, since the list opens without it, then the last thing before the others, then the size, and the page's number last.
   Measured with the platforms' plain themes, in logical pixels:

| window | the whole row from | below it goes, in this order |
|---|---|---|
| Qt | 1070 | *Find a Command…*, then the last things: the large form's button, *Print…*, *Save*; at 640 the task, *Find…*, *Text Box*, *Highlight* and *Redo* are gone too |
| own-drawn | 940 | *Print…*, *Save*, then the task; at 800 the rest still stands |
| GNOME, the foot | 1080 | *Find a Command…*; the rest stands down to the narrowest window its header bar allows, about 750 |

   The page's number and the size stand at every one of them.

## What it costs

Three buttons more in Qt's row and two in the own-drawn one. No button is wider for it: a window that has no room for them shows what it showed.

## Not chosen

- **The tip alone, and the menu for the act.** The errand is one step or it is not.
- ***Undo* in GNOME's header bar.** Its guide names few things for that bar, and the foot is in sight as long as the page is.
- **A dialogue for the page's number.** The field is there and says where one is.
