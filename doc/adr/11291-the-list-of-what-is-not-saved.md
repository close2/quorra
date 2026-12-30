# 11291 — The list of what is not saved: where it lies, what is in it, when it is written

Status: accepted, 2026-12-29, *What stays* amended by [11364](11364-a-list-that-waits-for-its-document-is-asked-about-and-never-cleaned-up.md). Builds ADR 10983. With [11292](11292-what-is-never-written-into-the-list.md) and [11293](11293-how-changes-are-put-back.md). Code: `viewer_host::left_unsaved`,
`viewer_host::kept_edits::list`.

## Decision

1. **Place.** `quorra/unsaved` under the person's state directory: `$XDG_STATE_HOME` or `.local/state` in their home, *Application Support* on macOS, `LOCALAPPDATA` on
   Windows. The directory is its owner's alone (0700) and so is each file (0600), from the moment it is made. **Never beside the document**, where a folder may be
   shared.
2. **Name.** The sum of the document's full path, and one of four places, so that two windows on one document each have their own. A window holds a lock on
   its place; a list nobody holds is one that was left behind. More than four left behind for one document are not added to: the window says that this one's
   changes are not written down.
3. **What is in it.** The commands, in the encoding they cross the pipe to a locked worker with, one after the other with their levels and the order an undo
   sees; which of them the last save into the file wrote; the time; the length and SHA-256 of the bytes they were made in, and of the update such a save put behind
   them; and at the end a sum of the list itself. **It holds no part of the document.**
4. **When.** Three seconds after the first change that is not written down yet, and not three seconds after the last: a person who types without a pause for ten
   minutes would otherwise have nothing. A thread of its own sums and writes, so no key waits for the disk. The document is summed once.
5. **How.** A new file beside the old list, synced, renamed over it. A cut in the middle leaves the list before.
6. **Bound.** 16 MiB, for a picture that was placed is in its command. Past it, or where the disk refuses, the list is taken away and a line says once that these
   changes would be gone. An old list left lying would put back a state that never was.
7. **A damaged list is refused whole**, and so is one of another version of the format, each with its reason. The sum at the end is checked before a command is
   read, and a command that does not decode refuses all of them.
8. **It goes** with the save, with an undo back to what the file holds, and with a close the person was asked about.
9. **After page one** the window asks for four names; only where one is there does a thread read the list and the document. `launch_path` counts none of it.

The host writes and reads; the renderer has no file system and is told nothing. The three windows that draw in their own process use the same encoding, so
they link the crate that has it; none of them starts a worker for it.

## What stays

A list whose document was moved or deleted is found by nobody and lies there. It is small, it is the person's own, and it is not cleaned up: to look through
every list for one without a document would be a scan of what a person worked on, for the sake of kilobytes.

## Not chosen

*A copy of the document beside it*: after a crash it is mistaken for the file, and a large document would be written every few seconds.
*A list for a document that came out of another*: it has no place it could be found by again.
