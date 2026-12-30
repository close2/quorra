# 11288 — Where a save goes is asked once, and the answer makes the save

Status: accepted, 2026-12-29. Decides how ADR 10842 point 1 is asked. With [11289](11289-a-save-into-the-file-is-a-new-file-that-takes-its-name.md) and
[11240](11240-what-a-person-chose-is-kept-in-one-small-file.md). Code: `viewer_host::saving::SaveTo`, `viewer_host::keeping::asks_where`.

## The question

A save goes into the open file or beside it, as the person says, and they are asked once and not for each file. When, with what, and what of the save
that asked?

## Decision

1. **The first save that has something to write asks**, before anything is written: *Into This File · Beside It*. A save of a document nothing was done
   to asks nothing, and neither does one whose document has no file of its own (one carried inside another), which can only go beside.
2. **The answer makes the save that asked.** A person pressed Ctrl+S; a second press would be ours to explain.
3. **It is kept as a setting**, `save = into-the-file | beside`, and is a word at the start, `--save=`. **It lies in `settings-saving.txt`, a second file beside ADR 11240's**, of the
   same form and written the same way: `CLAUDE.md` principle 2 lets the file read before page one hold what page one needs, and page one needs no word about saving. The
   second is read once page one is up, or at a save that comes sooner; `--settings` prints both. As delivered it is `ask`. It is changed
   in the list of commands under *Save Goes*, which marks the one that stands; with nothing chosen neither is marked.
4. **The windows with a line for messages ask there; the two windows of a locked worker ask on their card**, whose two answers have the same names. A card closed
   counts as *Beside It*, which leaves the file alone; one taken down because the document went says that nothing was saved.
5. ***Save a Copy…*, Ctrl+Shift+S, asks for a name and never for this**: the copy goes where the person says, the changes in the document stay unsaved in its
   own file where they were, and a name that is the open file's own is refused in a sentence, because a copy onto itself is no copy.

The window behind the C interface has a line and is not asked in it: no way of putting a file in place is built for its system yet, and a question with one possible answer
is none. It saves beside the file.

## Not chosen

*Into the file without asking*: a person finds their original changed. *Asking for each document*: the second question teaches people to press without
reading.
