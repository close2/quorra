# 10311 — The walks of hours have a short form for the merge

Status: accepted, 2026-12-26. Context: RFC 0008 section 6.7; ADR 10310. Code: `weekly_gates` in `tools/batch.sh`. Tests:
`tools/conformance/tests/train_walks.rs`.

## The question

Two walks run every script of the script census, once through the parser's tier and once through the engine's. Each takes more than an hour.
Together they are more than all other walks of the merge, and they are the largest reason why the merge's command was not run at all.

## Decision

Both walks have a held form already: with `PDFVIEWER_SCRIPT_CORPUS_HELD=1` they run the scripts whose answers are held by name. The merge runs
the held form. `gates --train` never starts the whole walk. It says that it is **due** once its last green is seven days old and something in its
reach has changed, and ends 3 so that this is not read as nothing owed. `tools/batch.sh gates --week` runs what is due.

A regression in a held answer is seen at the merge. Only the whole walk can find a script that newly needs holding, and that waits for a week
at most.

`gates --merge` still runs both whole. It asks for everything and is told so.

## What was not done

The whole walk was not cut into slices, one a merge. Its verdict is over the whole population, and a slice that is green says nothing about
that verdict.
