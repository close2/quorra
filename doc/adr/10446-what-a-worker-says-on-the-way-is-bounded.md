# 10446 — A worker's diagnostics are bounded, and one stopped at the deadline is a death

Status: accepted. Session 3379. Findings 3208-B08 and 3271-N4.

Code: `crates/pdf-sandbox/src/last_words.rs` (`MOST_SHOWN`), `crates/pdf-script-worker/src/client.rs` (`Cause::Late`).

## Context

The host writes what a worker says on its standard error on to its own, escaped and line by line, with no total. A worker taken over by
a document could fill the disk a log is on. And a script worker stopped by the deadline just as its answer arrived was started again
without being counted, so a document whose every script takes the whole deadline had a new worker each time, for ever.

## Decision

- **The first mebibyte of what one worker says is written on**, and then one line says that the rest is not. The rest is still read: a
  worker blocked on a full pipe answers nothing, and its last words are still kept, because they say why it ended.
- **A script worker stopped at the deadline counts as a death**, whether or not its answer arrived, and the count that ends the scripts of
  a document ends these. The answer is kept. A second question from a worker before the first is answered is a garbled answer, and counts too.

## What it costs

- An honest worker with more than a mebibyte to say loses the rest from the log. That is hours of its diagnostics.
- A script that is slow because the machine is loaded counts towards the end of the document's scripts.
