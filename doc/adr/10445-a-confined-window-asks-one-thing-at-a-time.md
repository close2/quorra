# 10445 — A confined window asks one thing at a time

Status: accepted. Session 3379. Finding 3208-B09. Builds on ADRs 9741, 9837 and 10370.

Code: `crates/viewer-host/src/question_queue.rs` (`MOST_WAITING`), `crates/viewer-gtk/src/confined/asking.rs`.

## Context

The confined GTK window put up a dialogue for every question as it arrived. Two stood on top of each other, and a press aimed at the first
could answer the second, which a document can time. The other windows keep one card and a queue (ADR 9741).

## Decision

- **Every question of the confined GTK window goes through one function and one queue for the window**, whichever tab asked. The next is
  put up when the one before it is answered, as a new dialogue, so no press for one reaches another.
- **At most 16 wait.** One more is answered no and the reader is told. A flood of questions is not read by anybody.
- A script's second question while its first is up is dismissed and said, because the script's worker waits for one. A second prompt for
  a password does not cover the first.

`quorra-confined` keeps no queue: it answers a question that finds another on the window no, and says so (`ALREADY_ASKED`).

## What it costs

- A question of a tab in the back waits behind one in the front, and is shown over whichever tab is in front then.
- The chooser for a fresh copy is outside the queue. Only a person's own save opens it.
