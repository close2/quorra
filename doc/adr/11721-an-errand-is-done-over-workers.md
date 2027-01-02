# 11721 — An errand is done over workers

Status: accepted and built in the GTK window. Takes the place of the part of ADR 11701 that refuses an errand where workers read the documents. Session 3562.
Clauses: none.

## Context

`--errand`, a tile of the first window and *Next…* lead to an archive, a smaller copy and the other things a person does to a file without reading it first. ADR 11701 refused them where workers read the documents, because the
errand read the file in the program's own process, and the window over workers was not one a person could work in. It is now the window that the other confined one gives way to.

## Decision

**An errand asks its questions of a document through the same seat as a window does.** With `--confined` the seat starts a worker, and the program's own process reads the file's bytes only to hand them over. What an errand makes is
made by the worker that makes it in the window: the conversion in the transform worker, a smaller copy by the worker that has the document open.

**The archive's three steps do the same.** Its first step says whether the document is tagged, which the worker answers.

**What the errand cannot learn it does not say.** A worker that does not start or that ends is named, with what was not done.

## Not chosen

*One worker for all the files of an errand.* Each file has its own, as each tab has: a file that ends its worker leaves the others.
