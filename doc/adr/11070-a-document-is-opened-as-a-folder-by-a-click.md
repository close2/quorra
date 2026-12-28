# 11070 — A document is opened as a folder by a click

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3462.
Clauses: ISO 32000-2 §7.5.6. Keys in square brackets are rows of `doc/products/tools-sources.md`.

## Context

**Elsewhere.** Hardly anybody has it. Fuse::PDF, a module of 2007, keeps files inside a PDF and saves them only when the folder is closed, which its
author calls a fault [fuse-pdf]. No page found describes a file manager's plug-in that shows a PDF's pages as files. For archives like zip every system does
just this by a double click, so people know it.

**How it goes wrong.** Where it exists it is started by hand at a terminal, and a folder left open keeps the file busy.

**Better in a specialised tool.** None. **This is something only we have**, and no person can find it.

**Ours.** Three faces (`crates/pdf-fuse/src/main.rs:104`, `crates/pdf-projfs/src/main.rs:55`, `kio/src/pdfworker.cpp:442`), pages, pictures, text and
attachments as files, changes written back at once as updates. The KDE part is installed by nothing (`doc/todo/58`); the Windows one takes no
password and ends by Enter in a console; the Linux one wants an empty folder made first.

## Decision

1. **Window**: *Document > Open as a folder*. The system's file manager opens at the document's pages; the window's title says that the folder is open, and closing
   the document, or the same entry again, closes it. If a file in it is in use, that is said with its name.
2. **File manager**: *Open as a folder* in a PDF's menu (ADR 11073).
3. **Command line**: `quorra mount a.pdf [folder]`; without a folder it makes one and prints where; `quorra mount --list`, `quorra unmount`.
4. **A change in the folder shows in the window**, and one in the window in the folder. Undo in the window takes back a deleted file too.
5. The first time, one line says what it is: *Files you delete here leave the document. Pages you drop in are put in.* The level for changing a document holds as
   everywhere: *off, on, ask, warn*.
6. The Windows face takes a password as the others do (ADR 11063) and needs no console.

**Systems.** Linux: the kernel's file systems for users, and KDE's address besides; GNOME's file manager shows the former as a drive. Windows: a feature of the
system an administrator turns on once; where it is off, the entry says so and what to do. macOS: not studied in this round;
until it is, the entry is absent there.

**Beneath.** All there: `crates/pdf-vfs`, its worker. The window starts the program.

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** 2 rounds, 1 more for the KDE part in the packages.

**Left to the owner.** Nothing.

## Not chosen

- *Another maker's driver for macOS*: an installation with rights no reader should ask for.
