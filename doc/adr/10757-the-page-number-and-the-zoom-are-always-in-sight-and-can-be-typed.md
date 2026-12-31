# 10757 — The page number and the zoom are always in sight and can be typed

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3458. Clauses: ISO 32000-2 §12.4.2 (page labels). Follows ADR 10750; touches ADR 4046 (the names of the tool buttons). Amended by ADR 11312: the row has *Undo*, *Redo* and *Find a Command…*.
Built by ADRs 11164, 11173, 11297; what each leaves open stands in it.

## Context

**Elsewhere.** The browsers' row is what most people meet first: panel, page number, zoom, fit, find, marks, print, save. Foxit, Okular and SumatraPDF
have both numbers in a row or a status bar. Papers hides its number behind Ctrl+L ([`menus-compared.md`](../products/menus-compared.md)).

**How it goes wrong.** Acrobat moved the page controls to the lower right and dropped the way to a number of one's own for the zoom; one thread about
it has some twenty thousand readers. A row vanished by a stray click on a handle without a label.

**Better in a specialised tool.** SumatraPDF: Ctrl+G and a number, wherever the keyboard is.

**Ours.** Buttons ‹ › − + in Qt (`crates/viewer-qt/cpp/window.cpp:2170`) and GTK (`crates/viewer-gtk/src/window.rs:655`); none elsewhere. A number can
nowhere be typed, though `PageTarget::Index` (`crates/viewer-core/src/command.rs:2325`) and `Zoom` (`:2485`) take one.

## Decision

1. **One row, always there** in the plain form; in the ribbon page and zoom stand at the end of the line of tabs and stay when it is folded (11127). They are in sight because
   *where am I* and *how large is it* are asked on every page (11126, sentence 1). **In this order**: *Side Panel* · back, forward · **page** · ‹ › · − **zoom** + · Highlight, Note, Text Box · *(space)* ·
   *Find…* · the task · Save, Print · more.
2. **The page field** shows the name the document gives the page and its place: *iv (4 of 212)*. It takes either; when both fit (*4* is a label and a
   place), the label wins, and the tip says so. A wrong entry stays in the field, marked, and the page does not move.
3. **The zoom field** takes a number with or without %, and has a list: Fit Page, Fit Width, Actual Size, 50 to 400. It shows which of the fits is on,
   so that a changed window is understood.
4. **Enter gives the keyboard back to the page**, Esc too, with the old value.
5. **The row can be hidden** by *Tool Bar* in the menu alone, never by a stray click; hidden, the message line says once how it comes back.
6. **In a narrow window** the last things go behind *more* first; the page number goes last.

**Systems.** GNOME: the two fields in a small row at the foot, because the header bar should hold few things. macOS: the toolbar, which the person may
change. Windows: `CommandBar`.

**Beneath.** Nothing: both commands exist, and the labels are read already. **Size:** 1 round for all windows.

**Scope.** None.

**Left to the owner.** Nothing.

## Not chosen

*A status bar*: a second row for two fields. *The page number only while scrolling*, as on telephones: it cannot be typed into.
