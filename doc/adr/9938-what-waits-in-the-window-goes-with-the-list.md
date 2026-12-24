# 9938 — What waits in the window goes with the list

Status: accepted. Session 3264. Review 3263 finding C10. Depends on ADRs 9821, 9825. Clauses: ISO 32000-2 §12.3.5.1, §12.6.4.4.
Code: `KeptEdits::handed_again`, `viewer_host::kept_edits::{is_a_change, Shown}`, `viewer-gtk`'s `ConfinedWindow::start_worker`, `quorra-confined`'s `take_the_changes`.

## Context

A change made while the worker is busy waits in the window. If that worker died and the file on the disk had changed, the list of edits
was given up and named, and the waiting change was sent to the new worker, which had the other file open. An edit names its annotation
by object number or its mark by a point, so it could land on something else.

Two more ways to the same place were found beside it. A new worker opens the window's file, and the edits may have been made in a
document embedded in that file, which a link had opened: they were sent to the file around it. And a collection whose first document
is an embedded one opens twice in one exchange. The second opening was read as another document, and the list was dropped with
nothing said.

## Decision

**Where the list is given up, every waiting command that changes the document is given up with it and named in the same sentence.**
That holds for a file that changed and for a list given up by a second death, where the file is the right one and the waiting edit
rests on lost ones. A command that changes nothing (a page, a zoom, a search, a copy) stays and is sent.

**Edits made in an embedded document that a link opened are not sent to the file that holds it**, and are named as the others are.
**The document a collection presents first is the window's own**, because every worker presents it at the opening, so its edits are
made again.

## Consequences

The person may have to make one edit again that would have worked. The other error is an edit in the wrong place, unseen.

An edit made in the file after coming back to it from an embedded document is named and not made again, though the new worker would have
the right document: what opened does not say which way the reader went.
