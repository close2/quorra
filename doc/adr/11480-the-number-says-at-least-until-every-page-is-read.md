# 11480 — The number says *at least* until every page is read

Status: accepted, 2026-12-31. Builds the number of point 1 of ADR 10982. Clauses: ISO 32000-2 §9.10.2, §O.2.2. Code: `crates/viewer-core/src/words.rs`, `crates/viewer-host/src/find_list.rs`, `crates/viewer-host/src/find_list/walk.rs`.

## The question

*3 of 41* needs every page read, and a page must be read to know what it says. `Command::Find` reads one page for each turn of the window's loop and stops at the first find (ADR 0250). A number that waited for the
whole document would come late, and one that read it on the drawing thread would stop the typing.

## Decision

1. **The core gives out a reader and starts no thread**: `Viewer::words` answers a `WordsReader` with handles on the document and a copy of the view, as `Viewer::comments` does for comments (ADR 11378).
   `viewer_host::find_list` runs it on a thread of its own.
2. **The thread starts when there are words in the bar.** Nothing is read before, so nothing of it is on the way to page one.
3. **It keeps the pages it has read**, up to 32 MiB of words. Another letter or a switch pressed searches what is held and reads no page twice; a page past the bound is read again. After an edit only the pages it moved
   are read again.
4. **The page in view is read first, then the others from page one.** So *3 of at least 17* is said as soon as the pages before the third find are read. Where they are not, only *at least 17* is said.
   No number is ever said that a page still to be read could make false.
5. **The window looks ten times a second while something is on its way**, and not at all after.
6. **Where the system refuses a thread, the bar says *Not counted*.** Find and *Find Next* go on, since they do not need it.

`Command::Find` stays as it is, and with it §O.2.2's `search`, whose first find is still found by reading as little as it takes. The two read a page twice where both come to it, which is the price of a search that stops at the first find
and a count that does not.

## Not chosen

- **Counting in `Command::Find`'s own steps.** One page for each turn of the loop is right for a search a person waits for; for a thousand pages behind their back it is a thousand turns taken from the drawing.
- **An index beside the file.** ADR 10982 point 5.
