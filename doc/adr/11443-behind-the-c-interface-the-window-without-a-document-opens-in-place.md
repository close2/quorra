# 11443 — Behind the C interface the window without a document opens a file in place

Status: accepted, 2026-12-30. The counterpart of [11405](11405-without-a-document-the-program-shows-a-window-and-starts-again-with-what-was-chosen.md) for a caller of the C interface.
Code: `viewer_ffi::start`, `abi/start_calls.rs`, `hosts/windows/Quorra.App/StartPage.cs`.

## Decision

`quorra_start` is what a window shows before it has a document: the words, the last files, whether *Open What Was Open Last Time* has anything to open, and the forgetting of one file or all. It is not a window and draws nothing.

- **The caller keeps the window it has.** ADR 11405 starts the program again, because those windows are built round a document. Behind the C interface the document's window is a handle the caller makes when it wants one, so nothing has to end.
- **Several files at once**: the first is in front, the others are tabs behind it. They are opened when the window has its first size, as those of a command line are (`quorra_window_open_behind`).
- **The dialogue for *Open…* is the system's.** The library is told the path only.
- **A person's no is kept.** While the switch is off the page shows no file. A private window says that it is one.
- **The last files are looked for when the page is asked for.** A window started with a document never asks, so nothing of it lies before page one.

## What follows

*Settings…* works there through the calls of [11442](11442-the-last-files-cross-the-c-interface-as-a-list-with-a-second-button.md).
