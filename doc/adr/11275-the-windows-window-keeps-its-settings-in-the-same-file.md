# 11275 — The Windows window keeps its settings in the same file

Status: accepted, 2026-12-29. Session 3490. Brings ADRs [11240](11240-what-a-person-chose-is-kept-in-one-small-file.md) and [11241](11241-the-person-s-arrangement-stands-where-the-document-states-none.md) to a caller of `quorra_window`.
Code: `viewer_ffi::settings::{Kept, Stated}`, `abi::kept_calls`, `hosts/windows/Quorra.App/Stated.cs`, `WindowRoom.cs`. Tests: `kept_settings_tests`, `tools/check-winui-window.ps1`.

## Decision

1. **`quorra_settings_kept` reads the file, `quorra_settings_new` never does.** A caller that is no person's window, a test or a converter, cannot read or write a person's file by taking a newer library.
2. **The file first, the command line's words over it**, on one handle. The four words about the window and the file are known to a handle that has read one, and refused by the other as before.
3. **The caller tells sizes, the library decides whose they are.** It is told each size the window has while neither full screen nor maximised; one it had before the first frame was up, or took because a document asked for it, is not the person's.
   It is written at closing, and only where this window changed it, over the file as it then is: so of two windows that close together neither undoes the other.
4. **The Windows window comes up at 1000 by 1100, as GTK's and Qt's do**, or as it was left, held to the screen there is now and moved so that all of it is in sight. Before, Windows chose the size.
5. **`--settings` writes the list to the terminal it was started from.** A program with a window has none of its own, so it attaches to that one; output sent to a file or a pipe stays there.

## What it costs

One small file read before the first window, as in the other windows. `--as-delivered` reads none.

The window has no strip of tabs and its *Preferences* are still a dialogue, so a kept level is changed where it always was.
