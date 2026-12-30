# 11421 — The box of a note and the bar at the marked words cross the C interface as two records

Status: accepted, 2026-12-30. Follows [11354](11354-a-note-is-read-written-and-answered-in-one-box-beside-it.md) and [11355](11355-a-bar-comes-beside-marked-words-and-goes-by-itself.md) for the window behind the C interface.
Code: `viewer_ffi::window::noting`, `hosts/windows/Quorra.App/NoteBox.cs`, `MarkedBar.cs`.

## Decision

What the box says, what a press in it does and when the bar comes stays `viewer_host`'s. The window behind the C interface **carries all of it out itself**, as it does a free text box (ADR 8430), and owes its caller two records:

- `QUORRA_OWED_NOTE_BOX`: the box is another, says something else or stands elsewhere. The caller reads it, a `quorra_note_box`, and asks `quorra_note_box_stands_as` whether it is the one it shows. Then it moves that one, and what a person is typing in it is left alone.
- `QUORRA_OWED_MARKED_BAR`: the bar comes, goes, or is given the keyboard.

Where each stands is asked with the size it came to have in the caller's own font, and with the room the caller's own rows leave.

No act is new. *Note*, *Reply*, *Done* and *Mark As* do in this window what they do in the others, and none of them leaves anything to the caller.

## Why not the shape of a list (ADR 11419)

A list is a dialogue: it is asked for by an act, holds its answer until a button, and stands alone. The box stands over a page that goes on living, moves with it, changes under an undo and ends by a press beside it. A person who scrolls has asked for none of this, so the library has to say it. The bar is a row of the menus' own commands and needs nothing but their rows.

## What follows for a caller

- The popup the box stands for is not among `quorra_window_popups_read`'s any more, or the comment would be on the page twice. `quorra_window_open_note` puts the box in the place of another one that is pressed.
- What is typed is told after every key and answers nothing: a press beside the box, which the caller sends as a press on the page, keeps it.
- In the Windows window the box takes the keyboard a moment after it is shown. The key that brought it is read as a letter by Windows only then, and would be the first one in the field.
- `J` has a number, `QUORRA_KEY_J`: *Wavy Underline* has its key in this window too.

Eighteen functions; no structure changes.
