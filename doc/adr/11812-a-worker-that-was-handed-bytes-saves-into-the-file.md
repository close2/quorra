# 11812 — A worker that was handed bytes saves into the file

Status: accepted. Clauses: §7.5.6.

## Context

Where the platform can pass a descriptor, a worker reads the document by it, and a save comes back as the update alone. Windows passes none here, so
there the file crosses as its bytes. Such a worker holds a document in memory and answers a save with the whole file. A window took a whole file for
that of a document without a file of its own and wrote it beside. So a person who had pressed *Into This File* had the change in another file, and
the line said "Saved.".

## Decision

What decides is the file the window holds, and not the form of the answer. Where the document is a file on disk, and the bytes begin with all of it
(ADR 11720), what follows is the update, and it is written by the one way every update goes: into the file, beside it or as a copy, as the person
said (ADR 11289). Only a document that was never on disk is still written beside.

## Consequences

The bytes cross the pipe whole on Windows, which a large document pays for at every save. The worker could send the update alone if it were told that
the window has the file; that changes the wire and is left.
