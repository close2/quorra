# 11641 — A window hears its viewer later

Status: accepted. Session 3553. Builds on [ADR 10459](10459-not-yet-is-told-apart-from-nothing.md), [ADR 10734](10734-a-press-waits-for-its-page-and-the-window-does-not.md), [ADR 11568](11568-the-seats-confined-side-waits-on-a-thread-of-its-own.md).

Code: `crates/viewer-host/src/native_window/hearing.rs`; `crates/viewer-host/src/in_order.rs` (`Press`); `crates/viewer-host/src/annotating.rs` (`text_box`).

## Context

The window was written for a viewer that has done a command when the call returns. Over a worker the call returns at once and what came of it arrives at a later turn of the loop. A window that waited would stand still with every slow page, which is what
the worker is there to prevent.

## Decision

**What a command caused is heard at a later turn and goes through the same reactions.** `hear_the_viewer` is called at every turn and when a worker wakes the window. What would have been settled as the command returned is kept in `ToHear` until every command
is answered: what is recorded of an edit, a file that was supplied, the changes of an earlier sitting put back.

**An act that is made out of an answer waits for the answer.** It is kept as a press that waits for a page is kept, decided again when the answer is there, and given up after a second with the sentence that nothing was done. This holds for *Copy*, a clean or
locked copy, *Take Out What Is Marked…*, removing a file, the trusted lists, the revocation lists, the editor over a text box that was just drawn, and every command of a menu whose condition is not known yet. All that an act needs is asked at once.

**A save waits without an end.** Before one the window asks whether a language is to be stated, whether marked places stay in the file, and which earlier text does. A save sent before these are known would leave the question out, and a save given up would lose
what a person believes is kept.

**What a person typed is written over by no answer from before it.** Until the viewer is heard of it, a field, a note and a text box that were typed in stay as the control shows them. The editor over a text box moves and takes words only from an answer that is of
after the last command.

**A panel built too early is built again** when what it shows is known, and the list of contents is read after the first page: a worker reads one thing after another, and a long list would stand before the page.

## What it costs

A test that looks at the window right after a command sees it before the answer. The suite's runs over workers wait at the end of every turn, so they show what is done and not how long it took. What only shows without that wait, a letter typed between two
answers, has tests of its own.
