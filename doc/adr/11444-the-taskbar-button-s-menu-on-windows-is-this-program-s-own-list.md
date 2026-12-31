# 11444 — The menu of the taskbar button on Windows is this program's own list

Status: accepted, 2026-12-30. For Windows what [11406](11406-the-desktop-s-own-list-is-told-only-after-a-yes.md) is for the free desktops.
Code: `hosts/windows/Quorra.App/JumpList.cs`, `viewer_ffi::window::owed`.

## Decision

- **The library says when**: `QUORRA_OWED_FILE_OPENED` and `QUORRA_OWED_FILE_FORGOTTEN` are owed only after the person's yes, and never in a private window. The caller then writes the last files into the menu, or takes them out.
- **The menu is a list of links made by the program itself** (`ICustomDestinationList`). Each link starts this program with the file.
- **Windows' own list of recent files is not told** (`SHAddToRecentDocs`). It offers no documented call that takes a single file out again, only one that clears everything, other programs' files too. A list from which *Forget This File* cannot forget is not one this program may write to.
- **A file the person takes out of the menu is forgotten here too.** Windows says at the next writing what was taken out, and refuses the whole list if such a file is put back.

## What it costs

The menu is not in Explorer's recent files. The system's dialogue for *Open…* may write a file there by itself; that is Windows' own switch, and not in this program's reach. A menu without a file is taken away, not left empty.
