# 9937 — The new worker is told where the last save was

Status: accepted. Session 3264. Review 3263 finding C08, and the item round 3234 left. Amends ADR 9822 (rule 2 and its last
consequence). Clause: ISO 32000-2 §12.7.6.3. Code: `Command::OnDisk` (`viewer-core`), `viewer_host::kept_edits::KeptEdits`
(`next_exchange`, `mark`, `moved_mark`).

## Context

A worker that replaces a dead one opens the document as it was and is sent the edits again. It knew of no save, so it called all of
them unsaved, and the window worked out the unsaved mark for itself from its list. The list holds the window's commands. A reset-form
button, a note's window or a script changes the document and is no such command, so after a restart over saved work the title showed no
mark and the window closed without asking. An undo and its redo since the save erred the other way.

## Decision

1. **`Command::OnDisk` says that the document is on the disk as it stands now.** The viewer takes that as its saved state, as it
   takes a save of its own.
2. **The window sends it among the edits, at the place the last save that reached the disk has in the list.** The worker's own
   comparison is right from there on, so the mark is the worker's word and nothing else.
3. **What the worker says of unsaved work while the list is sent is not shown.** The mark is stated once, behind the list. Where the
   list was given up, a mark that is off is not stated, because the window goes on saying what was lost.

## Consequences

An undo and its redo since the save leave the mark off, and an undo alone puts it on: the file holds the work. The second was wrong
before this too, and nobody had filed it.

`edits_made_again.rs` holds each case against a worker that is ended, and `kept_edits`' unit tests the place in the list.
