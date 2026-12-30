# 11405 — Without a document the program shows a window, and starts again with what was chosen in it

Status: accepted, 2026-12-30. Builds ADR 10760 points 1 to 3 in the Qt, GTK and own-drawn windows.
Code: `viewer_host::start`, and `start` in `viewer-gtk`, `viewer-qt` and `quorra`.

## Context

A program started from its icon has no document, and ours printed its usage and ended. Everything in a window here begins with a document: the core, the device, the panels. An empty one would put a second case into each of them, and into the launch
path.

## Decision

1. **The window without a document is one of its own**, made of the toolkit's plain parts: *Open…* large, *or drop a file here*, and beneath, where the person said yes (ADR 11402), the last documents with name, time and folder, *Forget This File* for each,
   *Open What Was Open Last Time* and *Forget All Files*. The usage still goes to the terminal.
2. **What is chosen there starts the program again in its own place**, with the words it was started with and the file after them. So there is one launch path, and nothing of this window is on it: a document chosen here opens as one named on a command line.
3. **The own-drawn window has a line for a name instead of *Open…***, as its document window has: it has no toolkit to ask for a file dialogue.
4. **No pictures.** ADR 10760 has them drawn by the confined renderer while the document is open. The three windows that remember read their documents in their own process, and the confined ones do not remember yet; a picture would also be the only thing in the store that shows what a document says.
5. The errand *open again what I had yesterday* is in ADR 11126's table and in the drive.

## What is left of ADR 10760

*Look for It…* for a file that is gone: *Open…* finds it, and its sum gives it its page back. *Do not remember* beneath the list: the switch is in the File menu, *Forget All Files* is here. The errand tiles (ADR 11130). Coming back to this window when its last tab closes. A screen reader hears the Qt and GTK windows
through their toolkits; the own-drawn one is silent here, as its accessibility tree is a document's. The confined windows keep their usage.

## Not chosen

*The document's window with an empty page area*: the second case in every part, described above. *Keeping the process and opening in it*: the toolkits allow one application object for a process, and the device's start would stand after the choice either way.
