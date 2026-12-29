# 11197 — What a window asks after a command goes down with it

Status: accepted. Session 3480. Closes 3377-N02 for the boundary and the winit window.
Code: `Confined::ask_behind`, `ask_together` and `query` in `crates/viewer-confined/src/lib.rs`; `commanded` in
`crates/viewer-ui/src/bin/quorra-confined/exchange.rs`; the list counted is `crates/viewer-ui/tests/confined_sequence/mod.rs`.

## What was counted

After every command a window asks the frame, the view, the selection, the find bar's words where it has any, the highlight, the focus,
what is under the pointer (a link, text, a field), the fields and the popups, each by itself. That is eight waits for a turn of the page and
eleven for a move of the pointer. The commands themselves already went down together (ADR 4301).

## Decision

**The window names its questions before it sends the command, and they go down behind it.** The worker answers frames in the order
they arrive, so each answer is what the same question asked by itself would have had, and nothing in the worker changed. The answers are
kept as they crossed and read when the window asks: `query` looks there first. A turn, a move, a letter and a step of a search are one wait each.

- **An answer is kept for one reading, until the next message that is no question.** So none can outlive the state it is of.
- **A question that was not named, or whose bytes are others by then, is asked as before.** A window that forgets one is slower and not wrong.
- **What goes down is bounded** (16 KiB): it is written before anything is read, so it has to fit the socket's buffer while the worker is at the command.
  The answers have no such bound, because this side is reading by then.
- **The questions are one write.** `Host::send` writes twice a frame, so nine questions were eighteen system calls (`Host::send_together`).
- A command that sets the restrictions' level goes alone (ADR 5486), and the questions behind it one by one.

## What it costs

A question is named twice, once before the command and once where its answer is read: one to two thousand of the host's own instructions a gesture, against seven to
ten times the two processes waited for each other. The host's smallest counts go up by that much. Where a command is refused, its questions were
answered for nothing.

## What is left

A pointer's move that no event answered changed nothing but what is under the pointer, so eight of its eleven answers are what the window
holds already. They cost no wait now, and 0.4 KiB with the rest. Leaving them out is the GTK window's to do, which replaces everything it heard at each answer.

## Rejected

- **The worker answering a fixed list after every command.** The two windows ask different lists, and the worker would work out what nobody reads.
- **One question that holds others.** It needs a second form of every answer, with its own bounds, for what the order of the frames gives already.
