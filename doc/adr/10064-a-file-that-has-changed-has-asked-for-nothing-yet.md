# 10064 — A file that has changed has asked for nothing yet

Status: accepted. Session 3291. Review 3290 finding C12. Amends ADR 9995. Clause: ISO 32000-2 §12.6.4. Code:
`KeptEdits::handed_again`.

## Context

ADR 9995 withholds what a document asks for while a new worker takes it back to where it was, because it was asked for the first
time. The way back began at every restart over a document that had been open, also where the file on the disk had changed since. What
the changed file asks for as it opens (a link followed, a file or a clip wanted) was then withheld, and the window said that it had
been asked for before. It had not: the first time it was another file.

## Decision

The way back begins only where the file handed over is the one the last worker had open. A changed file counts as never opened until
it is open, so a second worker that ends before that changes nothing.

An embedded document's window that goes back to the file around it is on the way back, as long as that file is the same: it was open,
and asked, before the embedded one was.

## Consequences

A file rebuilt on the disk while it stands in the window does what it does at a first opening, at the reader's level for each thing it
asks for, as its scripts and its report already did.
