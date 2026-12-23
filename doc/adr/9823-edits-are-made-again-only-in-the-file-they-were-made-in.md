# 9823 — Edits are made again only in the file they were made in

Status: accepted. Session 3234. `doc/questions/A2670`. Depends on ADRs 9567, 9821.

## Context

A restart opens the path again. An edit names a field, an annotation's number or a place on a page, and another file at that path
may have each of them.

## Decision

**The window compares what the file system says of the two open files**: device and number where there are any, length, time of
last writing and, on Unix, the time its record last changed, which no program can put back. It asks the descriptor and not the path (`FileBytes::metadata`), so a file renamed over the path in between
answers for itself. Where they differ, or where the file system does not say, the file is opened as it is now, the edits are named
as not made again, and the document's scripts are asked about again.

Handing the new worker the old descriptor was the alternative. It keeps the edits across a file renamed over the path, and
it leaves the window showing a file that is no longer at its name; it does not help where the file was written in place.

## Consequences

Other bytes of the same length under the old time of writing are noticed, without the file being read again. The cost is a file
whose permissions or extended attributes alone changed since the opening: it counts as another, and the edits are named as not made
again. Losing them with a sentence was chosen over making them in a file that may not be the one.

A file system that keeps no such time, and any that is not Unix's, is left with length and time of writing. No confined window runs
on one.
