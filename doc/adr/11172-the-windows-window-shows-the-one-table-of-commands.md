# 11172 — The Windows window shows the one table of commands, and what it needs crosses the C interface

Status: accepted, 2026-12-29. Builds ADRs 10750, 10753, 10842 (point 2) and 11148 for the window behind the C interface. Amends ADRs 1145,
2136 and 11148 (what a C caller can say of Alt). Context: `doc/questions/A2948`. Code: `crates/viewer-host/src/menu/beyond.rs`,
`crates/viewer-ffi/src/menu.rs`, `src/window/commands.rs`, `src/abi/menu_calls.rs`, `hosts/windows/Quorra.App/Commands.cs`, `Menus.cs`,
`Find.cs`.

## The question

The Windows window had three buttons and keys. It could not open a file, had no search and no menu. The commands stand in one table in
`viewer-host`, which .NET cannot see. How does the window show them without a second list written in C#?

## Decision

1. **A row is a number and its words are asked for.** `quorra_menu_count`, `quorra_menu_text` and `quorra_menu_entry` give heading, name,
   tip, submenu, chord and picture; `quorra_window_menu_states` gives every row's state in one call, and `quorra_window_menu_reason` why
   one can do nothing. C# holds no name of a command and no number of a row.
2. **Choosing a row is pressing its key.** `quorra_window_menu_choose` answers with the same acts as a press, so there is one place where
   the window does what only a window can.
3. **Save a Copy… is a row beside the table, for a window with the dialogue.** The Qt and GTK windows have none yet, and a row there would
   do nothing. `menu::with_a_copy` puts it under *Save*. It moves into the table with the first of them that asks for a place.
4. **The copy is a save that goes elsewhere.** The same bytes, the same questions and refusals; only the place is the person's. It is
   written beside that place first and then takes its name, so that a copy that fails leaves the file that was there. The file of a document
   open in the window is refused. Where a whole copy is offered instead of an update, the offer names the place chosen.
5. **The window opens without a document**, and then *Open…* and *Notices* can be used. The calls take no window for that.
6. **Alt is passed and answered.** `quorra_window_press_held` says whether the press was a chord of the table. Every other press with Alt is
   Windows', so Alt+F4 closes and Alt with a heading's letter opens its menu. `quorra_key_press`, the viewer's without a window, has no
   Alt still: nobody who calls it has menus.
7. **A command that cannot be used is drawn dimmed and can still be chosen**, and then says why. WinUI shows no tip on a disabled item and
   the keyboard passes over it, so a disabled one could not give its reason to anybody. Its help text says the same to a screen reader, and
   its status says *Unavailable*.
8. **A chord works wherever the keyboard is in the window**, not over the page alone. A plain letter belongs to the field or the button that
   has the keyboard.
9. **The find bar counts the page, not the document.** "3 of 7 on page 12", "Not on page 12. Enter looks further", "Not in this document".
   Counting the whole document means reading all of it before the first answer.
10. **`/HideMenubar` takes the menus, and the button for the restriction levels stands in their place** (ADR 1145), as in Qt and GTK.
11. **The menus' rows are made after the first page is on the screen**; the headings alone are made before it, so that nothing moves later.

## What it costs

Twelve functions and one act (`QUORRA_ACT_SAVE_COPY`); the numbers were only added to, so the revision of the interface stands. A person who
chooses a dimmed command gets a sentence where Windows' own programs do nothing.

## Not chosen

*The table written again in C#, with a test that compares*: two lists and a test, for what one list does. *Real accelerators of WinUI*: they
would be a second table of keys, and each fires before the page sees the press. *The whole search counted in the background*: a number that
grows while one reads it, for the price of reading every page.
