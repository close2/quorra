# 11289 — A save into the file is a new file that takes its name

Status: accepted, 2026-12-29. Builds ADR 10842 point 1. Clause: ISO 32000-2 §7.5.6. Code: `viewer_host::saving::into`, `viewer_host::stamp`.

## The question

The save has to survive a power cut and a kill at any moment, must not write over what somebody else wrote, and must leave the document open as it was.

## Decision

1. **The producer's bytes and the update go into a side file in the same directory, the disk is asked to hold it, and then it is renamed over the
   document**, and the directory is synced. Before the rename the document is as it was; after it, whole. The side file has a name of its own beside the
   document's, is locked while it is written, and one a killed program left is taken over by the next save.
2. **The document goes on being read through the file that was opened.** The name leads to another file now, and the one held stays readable. So the place,
   the zoom and the list of changes stand, and nothing is read a second time.
3. **A second save writes one update again, over the same producer's bytes**, and not a second one behind the first. An undo that goes behind the first
   save is then saved as what it is, and the file grows by what was done and not by how often Ctrl+S was pressed. The producer's bytes are there letter
   for letter at every save.
4. **Whose the file is, is told by its record**: device, number, length and times, taken when it was opened and after each save of ours. Where only the
   record moved, as when somebody tags the file, its bytes are read and decide.
5. **The save goes beside the file, and says why, where** somebody else has written to it or put another in its place; where it has another name on the
   disk (a hard link), which would go on naming the old one; where it or its folder may not be written; or where the new file could not be given the
   owner, the permissions or the attributes of the old one. **It never fails for one of these, and it never writes over.**
6. **A symbolic link is followed**: the file it leads to is replaced, and the link stays a link.

In a locked worker's window the host does all of this. The worker sends the update and is told when it is on the disk, as before. A worker that takes a
dead one's place is handed the bytes the changes were made in, which the host still holds.

## What it costs

One copy of the document for each save, and twice its space while it is written. A copy by reference where the file system can do it is what the existing
writer already asks for.

## Not chosen

*Appending to the file that is there*: an interrupted write leaves a file whose last lines are half an update, and the reader that opens it has to repair it.
*Opening the saved file in place of the held one*: it would be read again whole, and the undo list would stand on other bytes.
