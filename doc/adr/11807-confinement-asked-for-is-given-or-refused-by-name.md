# 11807 — Confinement asked for is given or refused by name

Status: accepted. Clauses: ISO 32000-2 §7.5.6.

## Context

The C interface read every document in its caller's process. GTK and `quorra` can hold the ordinary window over workers (ADRs 11565 to 11569), and the
seat they use is there for a C caller too.

## Decision

`quorra_viewer_new_confined` is a viewer whose documents workers read, one each, and `quorra_settings_confined` says the same of a window. The
default stays as it is.

**A caller that asked for workers has them or is told.** Where the worker is not there, the viewer or the window is not made, and the status is
`QUORRA_NO_WORKER`. Nothing falls back to reading in the caller's process: that would be a promise of confinement quietly broken. A worker that ends
later is `QUORRA_WORKER_ENDED` to every question after it.

`quorra_viewer_confinement` and `quorra_window_confinement` say in one line what holds the worker and what does not, layer by layer, as the worker
itself read it back. They name a missing layer, so a system without one is not silent about it.

**A save that does not begin with the document is not handed over.** The caller writes the bytes of a `SAVED` event, so the check of ADR 11720 is made
before it has them: `quorra_event_bytes` answers `QUORRA_NOT_THE_DOCUMENT`. That holds in one process too, where it costs a comparison.

## Consequence

What a submission could not do of what its form asked for (`quorra_event_submit_owed`) had been left out of the confined wire. A person who pressed the
button over a worker was not told. The wire has it now. The files offered for §8.10.4's references that were refused are asked for once the worker has
opened the document, and said, as in one process.
