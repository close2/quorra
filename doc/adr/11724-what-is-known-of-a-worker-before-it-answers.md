# 11724 — What is known of a worker before it answers

Status: accepted and built in the seat. Session 3562.
Clauses: none.

## Context

A window over a worker knows what the worker said last. Two things it does cannot wait for the next answer: a close, which has to ask about unsaved work, and a key that turns the page, which has to know whether a field takes the key. Right
behind a change, or on a page that is read for long, the last answer is of an earlier state.

## Decision

**A change that is sent and not answered counts as unsaved work.** A window closed right behind one asks, as it does in one process. Where the change turns out to have done nothing, the person was asked once too often, and nothing is lost.

**Nothing has the keyboard's focus where the worker said so and nothing was sent since that may have given it to anything.** So an arrow key leaves a page whose reading does not end. Every command but those that are known to leave the focus
alone ends that knowledge, so a command that is added later is on the careful side.

## Not chosen

*Waiting for the answer.* A worker that is busy, or has no good will, would then decide whether a window can be closed or a page left.
