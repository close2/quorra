# 11806 — A host says in which folder the workers are

Status: accepted. Clauses: none.

## Context

A worker is looked for beside the program that starts it (ADR 2914). A program that loads the C interface is somebody else's, stands in a folder of
its own and has no worker beside it.

## Decision

`quorra_workers_in(folder)` says where they are, for the whole process and for every kind of worker: the one that reads documents, those that
convert, compare and print, and the decoder's. **The folder is then the whole search.** A worker that is not there is missing, also where one lies
beside the program: a host that named a folder is not given a program from another one.

A folder without the worker that reads documents is refused with `QUORRA_NO_WORKER`, and what was said before stands. A null folder brings the search
beside the program back. It is for a host to say and never for a document, and a worker that runs already goes on.

## Alternatives

- *The environment variable each worker has.* It is for development, one for each program, and a library should not write its host's environment.
- *A folder for each viewer.* Two folders of workers in one process are two versions of one product, which nobody asked for.
