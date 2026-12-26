# 3355 — A mark goes to the document it was made in, and nowhere else

2026-12-26, `pdf-viewer-audit3355`, `round-3355` at `2f7536d83`. ADRs [10348](../adr/10348-what-is-opened-over-a-document-acts-on-that-document.md) and
[10349](../adr/10349-what-waited-waits-until-it-is-carried-out.md). Mends `3354-C01` to `C07`.

- **C05, C07.** One function in `viewer-host` takes a pointer event to the annotation gesture for the GTK window, the Qt window and the C interface. It has
  what waits done first. A press while the chosen tab waits opens no editor and holds nothing in it, and a box drawn meanwhile gets its editor.
- **C06.** Qt's note editor closes with its file, and a letter typed after a change of tab goes into no note.
- **The class.** Every editor, chooser, list, menu and drag of the windows was listed and asked which document it acts on. Also mended: the text editor of
  both GTK windows, the confined window's note editor and what it held or carried, the archive chooser, the menu of a document's own levels, the list a
  removal is chosen from, a measured point, the outline of what is held in a tab that waits, and a drag whose tab was left.
- **C01 to C04.** What a drain has in hand still waits; what waits twice keeps what it was given for; every command states that; a press that is passed over
  takes its drag with it.
- **Left.** The C interface's restriction menu has no number to give back with a row. No host in the tree uses it.
