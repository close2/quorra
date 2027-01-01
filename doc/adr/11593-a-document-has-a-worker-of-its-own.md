# 11593 — A document has a worker of its own

Status: accepted. Session 3544. Builds on [ADR 11568](11568-the-seats-confined-side-waits-on-a-thread-of-its-own.md), whose "one worker holds all the documents of a seat" it ends.

Code: `crates/viewer-seat/src/confined.rs` (`Across`), `crates/viewer-seat/src/confined/one.rs` (`One`), `crates/viewer-seat/src/confined/window_wide.rs`, `crates/viewer-seat/src/confined/numbered.rs`;
`Seat::ended_of`.

## Context

A window holds several documents. With one worker for all of them, a page that never ends in one document holds back the others, and a file that ends its worker ends every document of the window.

## Decision

**Each document has a worker, a thread that waits for it, and an inbox. They start with `Command::Open` and end with the document.** What hangs or dies is one document's.

- **Whom a command is for is decided on the window's side.** `window_wide::whom` sorts every command: for a document it names, for the one in front, or for the window. What is of the window (its size, its colours, the
  person's levels and trusted certificates, the time) goes to every worker and is kept for those still to come. A match without a remainder, so a new command does not compile until it is sorted.
- **Which document is in front is known here**, and a change of it is answered at once: the page that comes in front is announced and its pictures asked for again out of what this side holds. A document
  that hangs cannot keep the window from leaving it.
- **What a document behind another says of its page is not told to the window**, which shows none of it. What it reports, asks or saves is told.
- **The window's numbers are counted here.** Every worker counts its questions, requests and saves from one, so each number a worker says becomes one of the seat's on the way in, and its own on the way back.
- **A size reaches the document in front**, and another when it comes there: a drag of the window's edge reads no page that nobody sees.
- **Time does not pile up** before a worker that does not answer.
- **The second word closes.** `Close` asks the worker, which may have something to say. Where the document does not end on it, a second `Close` ends the worker. That matches what a person does who presses the button again.
- **An earlier state** of a document (`OpenEarlierState`, `OpenSignedRevision`) gets a worker of its own, which is handed the file of the other document, opens that and the state out of it, and says only what concerns the state.
- **A worker that does not start beside an open document** is a file that did not open, `Event::OpenFailed` with the reason. Where nothing is open it is what became of the window, `Seat::ended`.

`Command::Beside` is not sent to a worker: two documents beside each other are two workers' pages, and the one window that lays them out does it from its own side.

## What it costs

A process for each document, and its start at the opening of each rather than once. That start goes on beside the window, as the read of the file does. What a worker holds is what one held for that document before, and the
program's pages are shared among them. Nothing starts before a document is opened, so a window that opens none starts none.

## Not chosen

- *One worker, ended and started again for the others.* The others would then be opened again for a fault that is not theirs, and their view and edits brought back each time.
- *A bound on the number of workers.* The documents of a window are opened by a person. A window that asks before it opens a hundred does so already, on either side of the seat.
