# 11072 — A file manager shows the first page, drawn by us in a locked process

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3462.
Clauses: ISO 32000-2 §12.3.4, §14.3.3. Keys in square brackets are rows of `doc/products/tools-sources.md`.

## Context

**Elsewhere.** SumatraPDF's installer offers Windows Explorer's preview, small pictures and the text for the system's search, each to be chosen
[su-inst]. Microsoft's PowerToys has a preview and small pictures for PDF and says that it may clash with Outlook's [win-preview]. SumatraPDF's
installer, when updating, leaves another program's preview in its place.

**How it goes wrong.** Two programs want the same place. And a file is read by merely looking at its folder, which is the easiest way to reach a fault in a
reader; no page read speaks of it.

**Better in a specialised tool.** None found that says how such a file is held away.

**Ours.** Nothing (`git grep -l IThumbnailProvider` finds no file). But the parts are the best case for us: a locked worker for each file and a first page that is fast.

## Decision

1. **Small pictures**: `quorra thumbnail in.pdf out.png --size 256`, which draws page one in the locked worker, under a second and a memory limit, or gives
   nothing. Encrypted: nothing. A page's own miniature (§12.3.4) is not taken, since it may show something else than the page.
2. **Preview** on Windows and macOS: the page, scrolled, no links, no scripts, no fields to fill. The file is read into memory and let go.
3. **Details**, title, author, pages, on Windows and macOS in the file manager's own columns; and the text for the system's search, off unless chosen.
4. **Offered when installing, never taken**: where another program does it, it keeps it.
5. **Window**: *Settings > In the file manager*, a tick for each, showing which program does it now.

**Systems.** Linux: one line of text for the desktops' common way, which KDE and GNOME read differently, to be tried on both. Windows: two small libraries
that start the worker. macOS: an extension inside the signed program.

**Beneath.** `render-cpu` through the sandbox worker. The libraries for Windows hold no reading of PDFs.

**Scope.** None of `CLAUDE.md` needs to change. A folder of files somebody sent is untrusted input at its purest; principle 3 is the reason to do it.

**Size.** Linux 1 round, Windows 3, macOS 2. It needs 10989's packages.

**Left to the owner.** Nothing.

## Not chosen

- *The graphics device for this*: forty files at once would wait for it.
- *Showing a password box in a preview*.
