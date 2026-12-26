# 10348 — What is opened over a document acts on that document, or on none

Status: accepted. Session 3355. Review 3354's C05, C06 and C07. Builds on ADRs 9603, 9743, 9993 and 10262.

Code: `crates/viewer-host/src/opened_for.rs` (`OpenedOver`), `annotating/in_a_window.rs` (`pointed`,
`delete_the_held`, `held_outline`), `annotating.rs` (`takes`, `pass_over`, `end_the_drag`), `native_window.rs`
(`archive_chosen`, `level_chosen`, `measure`); `crates/viewer-qt/src/host/notes.rs` and `cpp/window.cpp`; the confined
GTK window's `arranging.rs`.

## Context

A window puts up editors, choosers, menus and lists, and lets a person begin a drag. Each acts later than it was
opened, and the window goes on meanwhile: a dropped file takes the front, a tab is chosen, a script puts another file
in the document's place. What then acts names an object by its number or a file by its name. A copy of the document,
or its next version, has the same numbers and the same names.

Four earlier decisions had closed this one dialogue at a time, each with a check of its own, and three ways
through were left. GTK's free text editor remembered the tab and not the file in it. Qt's note editor and the
confined window's remembered nothing. And a press made while the chosen tab waited for a page's read was answered by
the document that was left and marked as the chosen one's: its editor wrote into the other document.

## Decision

**Whatever acts later than it was opened is held with the file it was opened over** (`OpenedOver`), and the window asks
at the moment it acts whether that file is still the one shown. If not, nothing is done and the window says so in
the words of what was open. The file is known by its `Sitting`, one file's stay in a window, so a file that replaced
another in one tab is another file.

**Opening and asking first bring the chosen tab to the viewer's front**, where that still waits for a read. Otherwise
the names in a list are the other document's, or the edit that follows reaches it.

**A pointer event that the annotation gesture takes has what waits done first**, and is passed over where the page
under it has gone. This is one function for the GTK window, the Qt window and the C interface. A free text box is
drawn after what waited for the same reason, so there is an annotation to type into when the editor is put up.

**What is held in a tab that waits is not outlined and not deleted.** Nothing on the screen says it is held.

**A drag ends with its tab.** Its release goes to whatever is in front by then. What the drag was for stays: the
annotation is held where it was, the rectangle is still to be drawn.

**Qt's note editor closes when its file is no longer shown.** The window asks the host before it keeps an editor over
a popup, because an equal popup of a copy looks the same to it.

## What it costs

- Text typed for a document that went behind is lost and said. It was so for the dialogues that had the check.
- A press on an annotation while something waits stands the window still for the rest of the reads, as a press on a
  form's control does (ADR 10192).
- A drag also ends when a document is opened behind the one in front, since that takes the front for a moment.

## What was not chosen

**Writing into the document the editor was opened over, though it is behind.** An edit reaches the viewer's
front, so the window would have to change tabs twice under the person's hands, and the page would show nothing of it.

**Closing every dialogue on a change of tab.** A dialogue holds what somebody typed; the check at the end lets them come
back to the tab and accept it.

**A check in `viewer-core`.** An edit names an object and not a file for every caller, and only the window knows which
file the person was looking at.

## What shows it

`crates/viewer-ffi/src/window/annotating_tests.rs` over two copies of one file; `viewer-qt`'s
`host/tests/note_of_the_shown_file.rs`; `quorra`'s `typed_during_a_read.rs`.
