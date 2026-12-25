# 10158 — A save hands over what it appends, and the host copies the file

Status: accepted. Sessions 3314 and 3316. `CLAUDE.md` principles 2 and 3; review 3303 finding P11.
Clause: ISO 32000-2 §7.5.6. Amends ADR 4039.

## Context

`Event::Saved` carried the whole file. One field typed into a 64 MiB document held 201 647 611 bytes at once, three times the document:
the file read whole and kept, and a copy of it that the update's first byte doubled. In the confined windows the file went
through the worker's pipe as well, to a host that had opened it and compared it with its own.

§7.5.6: "changes shall be appended to the end of the file, leaving its original contents intact". So a save *is* the section, and what it
follows is a file the host holds open.

## Decision

1. **`write::update_section` answers the section, and the length and SHA-256 of the file it follows** (`Appended`, `Prefix`). It reads the
   file once, a 64 KiB window at a time, which §14.4's second identifier needs anyway. `incremental_update_extending` is the same writer
   with the file kept, so no rule of an update is written twice.
2. **A save of a document on disk is `Event::Appended`.** A document held in memory has no file to copy and stays `Event::Saved`, whole. A
   whole copy stays `Event::FreshCopy`, its own variant; a redaction and an assembly are `pdf-transform`'s and never went by either.
3. **The host copies the file and writes the section after it**, by `Prefix::copy` and nothing of its own: in process from
   `Viewer::file_of`, in a confined window from the file it handed the worker. The renderer names no path and has no new system call.
4. **Three questions decide that the file is the one that was opened**: its length; the file system's word that it has not been written to
   since (length and time of writing), before the first byte and after the last; and the digest of the very bytes copied. ADR 4039
   compared the bytes the worker sent with the file as it was at the save. The digest asks that same question of the same bytes, and
   what a worker says of the file cannot reach the file written: it can only make the copy refused. The time of writing is new, and
   refuses what the comparison passed, a file changed between its opening and the save, whose offsets the update had been
   given from another state of it.
5. **A refusal leaves nothing**: the target is created anew, never over a file, and removed where the copy fails.
6. The C interface gains kind 37, `QUORRA_EVENT_APPENDED`, and `quorra_event_appended`; the confined wire is `PDFVCF37`.

## What this costs

- A document another program has only touched, its bytes the same, is refused too: nothing kept says what the bytes were at the opening,
  and a digest taken then would read the whole file on the launch path. The edits stay in the window.
- A program that writes in place and puts the old time back, or writes in the clock tick of the opening, is seen only where its bytes
  differ from those the update was written over.
- §12.8.4.3's revocation store is a second update over the first one's file, and still builds that file in memory. So do `pdf-vfs`'s and
  `pdf-transform`'s updates, which hand a file to a caller that asked for one.

## Measured

`viewer-host/tests/save_cost.rs`, one field of a 64 MiB document: 201 647 611 bytes held at once before, 411 116 after; its bound is 4 MiB.
`viewer-confined/tests/confined.rs`, one free text note on a document of 173 159 bytes: the pipe carried the whole of it and the update
before, and 3 673 bytes of update after.
