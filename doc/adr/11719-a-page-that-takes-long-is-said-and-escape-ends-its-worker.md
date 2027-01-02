# 11719 — A page that takes long is said, and Escape ends its worker

Status: accepted and built in the GTK window over workers. Session 3562.
Clauses: none.

## Context

In one process a page that is read for long is said on the message line, and Escape stops the reading. Over a worker the window stays awake whatever the worker does, and so nobody was told why no page came.

## Decision

**The window says after the same while that the page takes long, and that Escape ends its worker.** Turning to another page takes the offer back. Escape then ends the process that reads the document, and the line says that
the document is no longer read. Nothing typed is lost to another document: each has a worker of its own.

**The worker is not started again by itself after that.** The page that held it would hold the next one. Opening the file again starts one.

## Not chosen

*Asking the worker to stop.* It asks for the good will of a process that may have none, and a process that is ended needs none.
