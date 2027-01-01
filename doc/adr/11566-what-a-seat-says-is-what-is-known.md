# 11566 — What a seat says is what is known, and "not yet" where a deed hangs on it

Status: accepted. Session 3537. Builds on [ADR 11565](11565-a-window-holds-a-seat-and-not-a-viewer.md), [ADR 10459](10459-not-yet-is-told-apart-from-nothing.md).

Code: the return types of `viewer_seat::Seat`; `native_window::clean_copies::told_or_said`; `blackout::in_a_window::taking_out`; `quorra`'s `told_of_a_copy`.

## Context

A viewer behind a pipe cannot answer everything at once, and the thread of a window must not wait. A `Query` has had `NotYet` for that since ADR 10459. The seat has some seventy methods that are no `Query`. If
each could say `NotYet`, each of some two hundred uses would have an error nothing raises and no use for it: most draw the answer, and draw it again after the next event. If none could, a window would sooner
or later do something because of a silence.

## Decision

**A method returns the nothing of its type where the viewer has not been heard** — `None`, `false`, nought, an empty list. That is also what a viewer with no document says, so every caller already
has a way through it. **Where a deed is refused, begun or done on the answer, the method returns `Result<_, NotYet>`.** Two do:

| question | what a silence would have come to |
|---|---|
| `allowed` | a copy made against the wish the document states, or refused without one |
| `marked_pages` | *nothing is marked*, said to somebody who has just marked something to be taken out |

A window says `NOT_ANSWERED_YET` on either and does nothing.

**What a side behind a pipe answers without asking.** These decide something too and stay as they are, because the window's own process knows them. A confined side answers them from there and never from a silence:

- `file_of`: the host opened the file and has it.
- `past`, `past_count`, `information_count`, `undo_and_redo`, `pages_put_in`: the edits sent since the last save are kept by the host, to be made again after a worker is lost (`doc/questions/A2670`, ADR 9821). Closing a document asks these
  whether something is unsaved.
- `in_front`, `stands_in`, `opened_over`, `page_of`, `looks_as_signed`, `as_it_was`, `went_on_over_a_certification`: what follows from the commands it sent and the events they caused, heard in the same exchange.
- `match_as`, `matching`, `departures`: what the window set.

**What it answers with nothing, and truly**: all of `reading.rs`. Such a viewer reads its pages itself and hands none out.

## Not chosen

- `NotYet` from every method. Two hundred branches for a case in which nothing can be done but to draw again.
- To put the seventy among the `Query`s. A `Query` crosses the pipe, and several of these lend from the document or hand out work for a thread.
