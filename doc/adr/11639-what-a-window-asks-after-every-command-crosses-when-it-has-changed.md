# 11639 — What a window asks after every command crosses when it has changed

Status: accepted. Session 3553. Builds on [ADR 11597](11597-what-a-viewer-answers-by-a-method-goes-down-behind-a-command.md), [ADR 11598](11598-what-a-gesture-costs-the-window-across-the-boundary.md).

Code: `crates/viewer-confined/src/protocol/by_method.rs`; `crates/viewer-seat/src/confined/by_method.rs`; `crates/viewer-seat/src/confined/held.rs` (`AS_IT_OPENS`); `crates/viewer-host/src/printing/losses.rs`; `crates/viewer-seat/src/confined/one.rs` (`take_the_paper`).

## Context

The ordinary window asks its viewer some thirty things, most of them after every command: what an undo would take back, what was changed, where the signature marks stand, what a field holds. Each that the worker did not answer was a command of the
window that did nothing. Each that it answers in full after every command is work for the window's process on every move of the pointer.

## Decision

**All of it crosses.** What the window asks by a method has a question and an answer of its own on the wire, with the bounds of the other answers, a row in the fuzz target, and a row in the test that asks both sides the same.

**What is asked after every command is sent again only where it is another answer.** The worker keeps a mark of what it said last and says "as before" otherwise. The list of changes of a long sitting is the case that decides: it is read after
every command and it changes with few of them.

**What a window asks as a document opens goes down with the opening**: how it wants to be shown, its preferences, its properties and its collection. The first frame otherwise waits for four ways to the worker and back.

**The sizes of a print's pages are kept apart from the other answers and without a count.** A job asks for the size of every page before it draws the first. Answers that name a page are held for the last 256 of them, so a job of more pages than that
never had all its sizes at once and waited for ever. A size is eight bytes.

**A place from the list of finds crosses.** It was refused because a confined window had no list of finds; now it has.
