# 11568 — The seat's confined side waits on a thread of its own

Status: accepted. Session 3542. Builds on [ADR 11565](11565-a-window-holds-a-seat-and-not-a-viewer.md), [ADR 10620](10620-a-page-is-read-beside-the-answers-of-the-confined-worker.md), [ADR 11197](11197-what-a-window-asks-after-a-command-goes-down-with-it.md).

Code: `viewer_seat::Seat::Confined`, `viewer_seat::Across`; `crates/viewer-seat/src/confined/courier.rs` (`run`, `Inbox`), `crates/viewer-seat/src/confined/pages.rs`.

## Context

A window holds a `Seat`, whose one side read the document in the window's process. The other side is a confined worker, spoken to through `viewer_confined::Confined`, whose every call blocks until
the worker has answered. GTK's confined window solved that for itself with a thread that holds the `Confined` and a queue each way.

## Decision

**`Seat::Confined` holds a courier: a thread that owns the `Confined`, and no call of the seat waits.**

- `handle` puts the command on a channel and returns. The courier performs it, and what it caused stands in an inbox. The seat's `wake`, given when it is made, is called on the courier's thread whenever
  something stands there, and the window then calls `hear` on its own thread, which returns the events. `Seat::Here` returns nothing from `hear` and never waits.
- **The inbox holds one state and no queue.** A window slow to take gets every event in order and the last answer to each question. While something stands there the worker is asked for no more of a page it
  is reading, so a worker that a document has taken over cannot fill the window's process.
- **Small commands go down together**, up to 32, where none is ever refused; the rest go alone.
- **Pages.** One that crossed as pixels is held and lent. One that crossed as marks becomes `Event::NeedsRender` under a token of the seat's own, so a window draws it as it draws every page and
  hands it back with `Command::RenderReady`, which is taken in on the spot and never crosses. A page whose marks have not changed is asked for once.
- `stop` ends the worker from outside, `confinement` says what confines it, `ended` why it is gone, `traffic` what has crossed. Dropping the seat ends the worker and does not wait for it.
- **No worker program, no reader.** The seat says `ConfinedError::WorkerMissing`, which names the program, answers `NotYet` to everything, and does not read the document in this process.

**One worker holds all the documents of a seat.** The plan wants one for each document. That belongs with what follows a worker's death, where it matters which documents went with it, and is left to the round that does that.

**GTK's confined window keeps its own courier until it moves onto the seat.** Its thread answers in the shapes of that window's panels, printing and saves. Taking them out is most of that move and larger
than this one, so the pace, the bound of one answer waiting and the exchange are here a second time until then.

## What this side does not answer yet

It answers with the nothing of the type (ADR 11566), or `NotYet` where a deed hangs on it: a page for paper; the attached files, whose contents do not cross on purpose; a search matched otherwise than the
worker matches; `allowed` and `marked_pages`; marks, comments, words, facts and the report; what the signatures' strip asks; what was done, and what an undo takes back; earlier states; reading ahead; and faces of
the machine's lent to the worker. After the worker ended nothing is performed and nothing known. No window holds this side until these have come.

## Not chosen

- *An asynchronous runtime.* One thread and one channel do it, and `CLAUDE.md` principle 2 asks for a reason.
- *Reading the pipe on the window's thread when it is readable.* An answer is a frame that may arrive in parts, so the thread would wait within one.
- *A silent return to this process where no worker is found.* The person would believe the document confined.
