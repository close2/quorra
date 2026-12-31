# 11164 — The row and its bars are one description, shown by two toolkits

Status: accepted, 2026-12-28. Builds ADRs 10752 and 10757 and the small form of 11127, for the Qt and the GTK window. Amends ADRs 4046 and 4142 (the
tool buttons and their names). Clauses: ISO 32000-2 §12.2 (`/HideToolbar`, `/HideWindowUI`), §12.4.2 (page labels). Amended by ADR 11296 (point 4: the tasks are the ribbon's tabs) and ADR 11297 (the
own-drawn window has them). Context: `doc/questions/A2948`. Code:
`crates/viewer-host/src/tools.rs`, `crates/viewer-qt/cpp/tools.cpp`, `crates/viewer-gtk/src/host/tools.rs`.
Built by ADRs 11173, 11188; what each leaves open stands in it.

## The question

Two arrows, two zoom buttons and *Fit* said neither which page was shown nor how large, and a number could nowhere be typed. A tool in the hand could not be
seen. The plan has a row, three bars and two fields for every window; what of it is decided once, and what is each toolkit's?

## Decision

1. **`viewer_host::tools` says everything but widths.** `layout` and `bar` are the places, over the one table of commands (11148). `look` is one value that
   compares: what is lit, what is dimmed and why, both fields, the task, the tool in the hand, the pointer. A window keeps the last one and touches a widget only when it
   differs. `page_typed` and `size_typed` answer with a command or with the sentence for the person.
2. **A tool taken up brings its bar, and two are never in the hand.** `look` does it, since every way of taking a tool up ends there: a menu, a letter, a button.
3. **Escape goes back one step a press**: the box or path begun, the tool, then the bar, and the bar only when nothing is marked. A double click on *Text Box* keeps it
   in the hand; of the tools there are, only that one puts itself down.
4. **The tasks are Read, Comment and Document.** A bar that repeats two entries of a menu would promise the rest.
5. **A narrow row** gives up its last things first, behind *more*; the size goes last but one and the page's number last. The window measures, `fit` chooses. Qt's own toolbar would hide the
   end whatever stands there.
6. **The tools come after page one.** Their room is kept free from the start, so that the page is not drawn twice for their sake, and the widgets are made at the first
   frame on the screen; in Qt after a second at the latest, for a document that shows no page.
7. **On GNOME** the header bar has *Side Panel*, *Open…*, *Find…* and the task, and the foot has page and size with the window's sentence between them, on two lines where it needs
   them. *Highlight* and *Text Box* are in the bar of *Comment*, and *Highlight* at the foot too while words are marked ([11167](11167-highlight-comes-with-the-marking-on-gnome.md)). `/HideWindowUI` takes the foot, `/HideToolbar` the tools in it and in the header.
8. **What is on is shown twice**: by the toolkit's own ground and by a line beneath. The pictures are shapes filled in the colour of the words beside them, so they follow a
   dark theme and a dimmed button without a second set.
9. **The row is hidden by *Tool Bar* in *View* alone**, and the window then says how it comes back. No right click hides a bar.

## What it costs

Whether the row is hidden, and the task, are forgotten when the window closes: the
small file of settings holds neither yet. The confined GTK window, the windows that draw their own controls and the Windows window have none of it yet. *Note* is in no row, since no window can make
one. *Go to Page…* has no key yet: the field is reached with the mouse or with Tab. The task's list in GTK has no tips.

## Not chosen

*A row built by each window from the table*: the rules on what is lit and what goes first would be written twice. *Buttons that turn themselves on when pressed*: a refused command would
leave its button on. *A line of its own for the sentence at GNOME's foot*: a second line on every page for something said now and then.
