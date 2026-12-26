# 10349 — What waited goes on waiting until it is carried out, as what it was

Status: accepted. Session 3355. Review 3354's C01 to C04. Amends ADR 10262.

Code: `crates/viewer-host/src/in_order.rs` (`Order`, `next_due`, `Due`, `Given::to`), `native_window.rs`
(`still_waits`, `next_command`), `crates/viewer-ui/src/bin/quorra/dispatch.rs`.

## Context

When a read lands, a drain takes the commands that waited and carries them out one by one. Four things
went wrong between the taking and the last of them.

An event of one command can start a drain inside the drain. The inner one saw empty queues, took the chosen
tab's document to be in the viewer's front, and built the panels and obeyed the catalog out of the other document's
answers. One command could turn to an unread page: the rest then waited again, each given anew as things stood,
and what came after a waiting change of tab was asked about before that change had been made. A save of the tab that was
left was taken for the tab chosen since, a file attached to the chosen tab was asked about too early, and both were passed over. Four commands about a document — copy, print, archive, and a level of the document's own —
were given for nothing, by a catch-all arm. And a press that was passed over left its drag, which moved
the end of an older selection.

## Decision

**A drain counts what it holds** (`Order`), and `WindowState::still_waits` is the one question: behind a read, come to
its turn, or in a drain's hands. The panels, the catalog, a search's next step and the change of tab all ask it.

**What has to wait again goes back as it is**, with what it was first given for, before it is asked whether that
stands. The order is kept, so nothing is asked about ahead of a command that waits before it.

**Every command says what it is given for.** The match has no catch-all arm, so a command added to the vocabulary does
not compile until it is placed. A copy is given for the document that was shown, whose selection it is. Printing,
archiving and a level of the document's own are given for the chosen tab, as a save is.

**A press that is passed over takes its gesture with it**: the pointer's way to the release, and a mark or a copy of
what it would have selected. The release is told to the viewer, and the next press is a gesture of its own.

## What it costs

- One number per window, kept by one function that every drain already called.
- A highlight asked for after a press that was passed over is not made. The window says once that what was meant has
  gone, and the older selection is still on the screen to be marked.

## What was not chosen

**Leaving what waits in the window's queue and taking one at a time.** A drain inside the drain would then carry out the
rest out of turn, which is what holding them prevents.

## What shows it

`crates/viewer-host/tests/what_waits_was_given_for.rs` and `crates/viewer-ffi/src/window/in_order_tests.rs`.
