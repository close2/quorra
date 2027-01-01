# 11572 — A dead worker's document is opened in another

Status: accepted. Session 3544. Builds on [ADR 9821](9821-a-confined-window-sends-a-new-worker-the-edits-the-dead-one-had.md), [ADR 11593](11593-a-document-has-a-worker-of-its-own.md); the owner's answer `doc/questions/A2670`.

Code: `crates/viewer-seat/src/confined/keeper.rs` (`Keeper`), `crates/viewer-seat/src/confined/courier.rs` (`starts_over`, `restore`), `crates/viewer-seat/src/confined/suspects.rs`, `crates/viewer-seat/src/kept_edits.rs`;
`Seat::replaced`; `crates/viewer-seat/tests/a_worker_that_dies.rs`.

## Context

A document can end its worker at any point, by a fault or by the ceiling on its memory. GTK's confined window and `quorra-confined` each open it again in another worker and make the person's edits once more, with `kept_edits` and
`viewer_confined::Resuming`. A window that holds a seat must not have to do any of that itself.

## Decision

**The seat does it, for each document by itself.** `Keeper` holds what was sent to the worker and nothing that it said, but for the view: the file and its password, what was said of the window, the edits
since the file opened, the layers the person switched, the levels they set for this document, the signed version that was looked at, and a print that was granted. Out of that the new worker is brought to where the dead one
was. The courier does it before it answers the window again.

- `kept_edits`, `stamp` and `entry_names` moved from `viewer-host` to `viewer-seat`, which is below it. The windows that use them by hand go on doing so, by the same names.
- **Whether another is worth starting** is `Resuming`'s, as before: a document that ends one worker after another without showing a page in between stops, and the window is told.
- **The window hears it in sentences**: that the viewer ended and why, that the document is opened again at the place they were, and by name each edit that could not be made again. `Seat::replaced`
  names the document, for a window that made something of its own out of the old answers.
- **The last view command may be what the worker died of**, so it is not sent again. An edit is made again, because losing one is worse than a second death, which `Resuming` counts.

**A question can end a worker too.** What was asked and not answered as the worker ended is asked of the new one by itself, one question an exchange. Where a second worker ends over the same one it is given up: its
answer from then on is that there is none, and the document stands. Without this a page that is only ever printed, or one small picture of a page, would end every worker until the document was given up.
The questions that go down with every exchange are left out of it, since what would be given up with them is the page.

**A worker that ends while it has nothing to do is found gone at the next thing sent.** Nobody waits for it, and the window draws from what this side holds.

## The proof

One list of commands is given to a window whose documents are read here and to one whose worker is killed at each step, once while it waits and once with the command under way, over three documents.
After each step the page count, the page, the view, the fields, the unsaved mark and the picture are the same. What is not held: a selection, a step of a search and the focus, which are the dead worker's;
a view command that was under way, which the test gives again; and the picture while a mouse button is down.

## Not chosen

- *Asking the worker to save its state from time to time.* What a taken-over worker says of the person's edits is not to be believed.
- *Trying the last view command once more.* It costs a second death where it was the cause, and nothing but one turn of the wheel where it was not.
