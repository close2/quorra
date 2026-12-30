# 11364 — A list that waits for its document is asked about, and never cleaned up by itself

Status: accepted, 2026-12-30. Session 3506. Amends [11291](11291-the-list-of-what-is-not-saved.md), *What stays*. Code: `crates/viewer-host/src/left_unsaved/elsewhere.rs`.

## The question

A list of changes that were not saved is offered when its document is opened again. A document that was moved, deleted or replaced is never opened at that place again, and its
list lay there for good. How long should it stand, and who may take it away?

## Decision

1. **Only a person takes one away.** What it holds is somebody's work, and a program cannot tell a document that is gone from one on a drive in a drawer.
2. **After a while the person is asked, once.** *3 changes to plan.pdf from 6 weeks ago were never saved, and the file is not where it was.* The answer is *Throw Away*, or nothing;
   with nothing it stands, and is asked about again only after as long once more.
   - 30 days, where the document is missing from a folder that is there;
   - 365 days in every other case: the document is there and nobody opened it, its folder cannot be seen (a drive that is not plugged in), or the list is an old one that does
     not say what it is of.
3. **One at a time**, the one that has waited longest, and one in a sitting.
4. **Never at a launch.** The lists are looked through on a thread after a window has written the first list of its own.
5. **A list whose document was changed by others** goes on being offered whenever that document is opened, with *Look First* and *Throw Away*, as before.

For this the list's place now says the path of its document, in the file beside the list that is locked while a window has it: the owner's alone to read, as the list is. Before,
the directory held a sum of the path and nothing could say which document a list was of. It is no scan of what a person worked on: only lists that exist are read, and a list
exists only for work that was lost.

## Not chosen

*Taking it away after a year.* A year in a drawer is not gone. The lists are small.
*Looking for the document elsewhere.* It would search a person's folders for the sake of a list.
