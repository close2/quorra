# 9568 — A confined window says work is unsaved, says when it is lost, and takes no save it did not ask for

**Amended by ADR 10320**: a change the worker has not answered counts as unsaved at a close.
**Amended by ADR 10442**: `Owed` is gone; an answer nobody asked for ends in `viewer-confined`, before any window.

Session 3180. Status: **accepted**, built in `crates/viewer-host/src/unsaved.rs` (`Edits`, `Closing`),
`crates/viewer-host/src/saving.rs` (`Owed`), and both confined windows. Answers review 3174's H04, H05 and H14 and
review 3170's C20 and the first half of its C06.

## Context

The GTK confined tab stored `Event::Dirty` and showed it nowhere, so a close dropped edits in silence. When a worker
died, both windows started another and reopened the file from the disk: the edits had lived in the dead worker, the
terminal was told a page number, and the mark stayed on a document that no longer held them. A tab closed over a
deferred page left GTK's print operation waiting for ever, and one closed over a playing clip left its window up.

## Decision

- **One type holds what a window knows of unsaved work**: saved, unsaved, or lost. The mark and the first edit's
  sentence follow the viewer's word. A worker's end over unsaved work takes the mark off and says the changes were lost,
  in the window and in the title, until the next edit or save.
- **A close says what it drops and does not ask**, which is what `quorra-confined` already did and what the reader's
  other close in this window, Escape, does by ADR 0729.
- **What closes ends all it has running** in one function for a tab and for the window: the print job, whose deferred
  page is cancelled and finished; the sound; the clip and the window it plays in; the prompt; the worker.
- **The saves and copies asked for are counted in both windows**, and in the GTK tab the embedded files taken out, which
  `quorra-confined` never asks for and always refuses. A worker is untrusted, and a file nobody asked for is refused
  before its bytes are looked at. A save the document's restrictions refuse leaves its count standing,
  so the count bounds the files a worker can have written by the number the person asked for.

## What stays open

Keeping the edits across a worker's death is C06's other half: the log would have to live on the window's side and be
replayed into the next worker. Nothing here stands in its way. ADR 9821 does it: *lost* is now what is said of edits that
could not be made again.
