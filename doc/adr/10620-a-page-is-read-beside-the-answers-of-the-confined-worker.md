# 10620 — A page is read beside the answers of the confined worker

Status: accepted. Session 3416. Builds on ADRs 1871, 4244, 4300, 10139, 10246, 10247, 10406 and 10442.

Code: `crates/viewer-confined/src/worker/turning.rs`, `worker.rs` (`perform`), `lib.rs` (`handle_beside`, `read_on`),
`protocol.rs` (`FRAME_COMMAND_BESIDE`, `FRAME_READ_ON`, `FRAME_EVENTS_READING`);
`crates/viewer-core/src/viewer/anticipation.rs` (`wants_the_read`, `let_go_of_the_read`, `searches_beside_the_read`);
`crates/viewer-gtk/src/confined/courier.rs`; `crates/confined-transport/src/link.rs` (`tell_a_waiting_host`).

## Context

The confined worker read a page inside the answer to the command that brought it onto the screen. While it did, the
window was answered nothing: no second turn, no scroll, no key typed into a field, no save. A page that takes ten
seconds held the window for ten seconds, and one that never ends could only be ended with the worker, and with it
every change not saved. The windows that read in their own process have read a turned page on a second thread since
ADR 2344.

## Decision

**The page on the screen is read on a thread beside the one that answers.** The host sends a command as
`FRAME_COMMAND_BESIDE`. The answer has everything the command did except the page, and is a `FRAME_EVENTS_READING`
where a page is still being read. The host then asks for the page with `FRAME_READ_ON`, which waits up to 12 ms, so
an ordinary page is in the first such answer. Between two of them it sends whatever the person has done.

**The frames stay in step.** The worker still speaks only when asked. A page that arrived unasked would have been
simpler for the worker, and would have given a worker that a document has taken over a way to say something at any
time. So there is no end of a read that nobody asked for: `FRAME_EVENTS_READING` in answer to any other frame is a
broken contract, and what a read's end raises is admitted as unprompted, so it writes no file and fills no clipboard
(ADR 10442).

**A view that goes on lets the page go.** The core says whether the screen still waits for what is being read
(`wants_the_read`). Where it does not, the read is told to stop, at the interpreter's next periodic check, and what it
read is dropped. The next page is begun once its thread has ended, so there is never more than one such read, and the
message budget counts three threads beside the pool besides the drawer's. Until that thread has ended, no command reads
the next page inside its own answer, whichever command it is, and no page is read ahead. A read is of a document and not
of its identifier: another file opened under the same one waits for none of it.

**A death while a page is read is blamed on that page**, whatever was answered in between. The host forgets which page
is being read only when an answer says that none is, and a page the view has left only when the worker says that its
thread has ended.

**What a person asks of a page before it is there is done to that page.** Everything selected on a page still being read
is selected when it arrives (`Open::selects_all_of`), unless the view has left it or another selection was made.

**A step of a search leaves alone the page that is being read**, says how many pages remain, and finds it read later.
Otherwise it would read the page a second time inside its own answer.

**`FRAME_COMMAND` keeps its meaning**: its answer has the page. A host with nobody at it, a gate and a test ask so.
`quorra-confined` does too.

**In GTK's confined window** the thread that holds the worker sends the person's next batch before it asks for more of
the page, and asks at most every 12 ms, whatever the worker answers. It asks nothing while the window has not taken the
last such answer, and the window takes one in a turn of its loop: a worker that a document has taken over can neither fill
the window's memory nor keep it from hearing Escape. The page before leaves the screen when the turn is answered, because
the controls over it are then the new page's. The title says a long wait from when that page was first asked for, and not
from an earlier page's turn. An edit is kept with the view the worker placed it in, drawn or not, so a new worker makes it
on the same page (`KeptEdits::looked`, `moved_meanwhile`). An assistive technology is told the page again once it is read.

## What still waits

- The answer to an open with a viewport has page one, as before.
- A scroll or a zoom behind a destination whose place only the page's contents give, or behind an occurrence found on
  the page, waits for the read: done before it, it would be undone by it (ADR 10139).
- A search that comes to a page nobody is reading reads it inside its step.
- A question in the core that needs a page read in place, such as a click's, is not changed by this.

In each of these Escape ends the worker, as before.
