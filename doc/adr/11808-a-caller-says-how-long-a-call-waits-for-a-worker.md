# 11808 — A caller says how long a call waits for a worker

Status: accepted. Clauses: none.

## Context

A worker answers later. GTK is woken by a call from another thread. The C interface calls nobody back (ADRs 0247, 2088), since a call from a
thread the caller does not know is the hardest thing to get right across a language.

## Decision

The caller gives a **patience**, `wait_ms`, when it asks for workers. A call waits that long for what comes of it.

- A program without a loop gives a long one, and every call answers as it does in one process.
- A window gives 0. `quorra_window_interval` asks for a look while something is to be heard, `quorra_window_tick` takes it in, and what comes of it is owed in
  the records the window acts on anyway. A viewer has `quorra_viewer_waits` and `quorra_viewer_hear`.

What was not heard yet is `QUORRA_NOT_YET`. It differs from `QUORRA_NO_ANSWER`, which is an answer.

**What is drawn is the last answer, and what is decided on is the current one**, as in the other windows (ADR 11569). The marks on a page, the panels and
a label stand until another answer comes. A menu's commands, the losses of a print and what a screen reader is told wait for the current one.

**A silence between two equal answers is not a change.** The window owes a repaint only where what it draws differs, and a mark nobody has answered for draws
nothing, like one that is not there.

## What a caller has to know

A count that is a return value has no status beside it, and is 0 until it was heard. The header says so, and `quorra_viewer_hear` comes before such a question.
Over a worker a record may be owed once where one process owes it twice.

## Check

The C programs of the interface run on both sides from one source, the worker in another folder than the program (`c/over_workers.h`), and
`tests/over_workers.rs` has the patience of nothing and the worker that is missing.
