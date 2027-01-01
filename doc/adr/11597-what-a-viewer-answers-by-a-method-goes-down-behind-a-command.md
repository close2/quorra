# 11597 — What a viewer answers by a method goes down behind a command

Status: accepted. Session 3544. Builds on [ADR 11197](11197-what-a-window-asks-after-a-command-goes-down-with-it.md), [ADR 11283](11283-the-confined-window-asks-its-worker-what-an-undo-would-take-back.md), [ADR 11568](11568-the-seats-confined-side-waits-on-a-thread-of-its-own.md).

Code: `crates/viewer-confined/src/by_method.rs`, `crates/viewer-confined/src/protocol/by_method.rs`, `crates/viewer-seat/src/confined/by_method.rs`; `Seat::{undo_and_redo, allowed, marked_pages}`.

## Context

A window asks its viewer `Query`s, and some thirty things more by a method each. The queries cross and go down behind a command in its round trip. The rest had no way across but one, `Confined::undo_and_redo`, which is a round trip by itself.

## Decision

**`viewer_confined::Method` names what is asked by a method and can cross; `Answered` what comes back.** Each has a frame, its answer is read under bounds, and all go down behind a command as questions do. Three are there:

| Asked | Asked again behind each command | Why |
|---|---|---|
| what *Undo* would take back and *Redo* do again | yes, while the window asks it | it stands in a menu |
| whether the document allows an operation | no | it is asked once, before a deed, of the state the deed is done to |
| which pages have something marked for removal | no | it reads every page's annotations |

`Seat::allowed` and `Seat::marked_pages` say `NotYet` until the answer is of the state after the last command. `Seat::undo_and_redo` draws, and says what was last heard. A worker that ends over one of
them is treated as for a question ([ADR 11572](11572-a-dead-workers-document-is-opened-in-another.md)).

## What still has no way across

What was done, as a list (`past`, `past_count`): the number tells a window when to read the list again, so the two have to come of one state or the window keeps an old list for good. That wants one answer that holds
both and crosses only where the number moved, and is left to the window that draws it first. The rest is listed in the seat's own methods, each of which answers with the nothing of its type there.

## Not chosen

- *More variants of `Query`.* Each is a borrow of the viewer's own state (`Answer`), which these are not, and every host's match over the vocabulary would grow by what one window asks.
