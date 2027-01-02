# 11720 — A file a worker hands over is checked before it is written

Status: accepted and built for every native window. Session 3562.
Clauses: ISO 32000-2 §7.5.6.

## Context

A save appends to the document and leaves what was there. Where a worker makes the save, the bytes that come back are its word, and a worker reads documents that nobody vouches for. The former confined window compared the
beginning of what came back with the file it had opened, and wrote nothing where they differ. The ordinary window over a worker wrote what it was given. A worker that a document had taken over could have put any file in
the place of the one the person saves.

## Decision

**Nothing is written of a save that does not begin with every byte of the file this side opened.** `NativeWindow::write_saved` asks `saving::extends` before it writes, for the window in one process too, where it costs a comparison
of bytes that are already in memory. The window then says that nothing was written, and the document keeps its mark of unsaved work.

## What it does not hold

What is appended is the worker's. A document that took its worker over can still append a page that says something else. The person's file is then still in the new one, whole, and can be had back out of it.

A copy made as a new file, which is a redaction or a copy without its history, has no such beginning. It is written only where the person asked for one, and never in the place of the document (ADR 10442).
