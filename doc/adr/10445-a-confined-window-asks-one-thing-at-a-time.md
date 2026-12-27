# 10445 — A confined window asks one thing at a time

Status: accepted. Session 3379. Finding 3208-B09. Builds on ADRs 9741, 9837 and 10370.

Code: `crates/viewer-host/src/question_queue.rs` (`MOST_WAITING`, `LONGEST_ASKED`), `crates/viewer-gtk/src/confined/asking.rs`.

## Context

The confined GTK window put up a dialogue for every question as it arrived. Two stood on top of each other, and a press aimed at the first
could answer the second, which a document can time. The other windows keep one card and a queue (ADR 9741).

## Decision

- **Every dialogue a document raises in the confined GTK window goes through one function and one queue for the window**, whichever tab
  asked: this program's questions, a script's `app.alert` and `app.response`, and the password prompt. The next is put up when the one
  before it is answered or withdrawn, as a new dialogue, so no press for one reaches another. The script's matters most, because the
  worker takes its question back when it likes: over another dialogue, its going would hand a press to the one beneath.
- **At most 16 wait.** One more is answered no and the reader is told. A flood of questions is not read by anybody.
- A script's second question while its first is up or waits is dismissed and said, because the script's worker waits for one. A second
  password asked for while the prompt is up or waits is said, and the worker holding the file is told that none comes; the prompt stays about
  its own file. `quorra-confined` does the same with its card.
- **A script's question that waits still runs out** when its time does, and leaves the queue unseen. A tab that closes takes its waiting
  dialogues along, and a worker that ends takes its script's and its prompt.

`quorra-confined` keeps no queue: it answers a question that finds another on the window no, and says so (`ALREADY_ASKED`).

## What it costs

- A question of a tab in the back waits behind one in the front, and is shown over whichever tab is in front then.
- The chooser for a fresh copy is outside the queue. Only a person's own save opens it.
