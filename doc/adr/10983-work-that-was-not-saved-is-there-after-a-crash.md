# 10983 — Work that was not saved is there after a crash

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3461. Clauses: ISO 32000-2 §7.5.6. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.
Built by ADRs 11291 to 11293; what each leaves open stands in it.

## Context

**In the products.** Copies are written every few minutes; after a crash a pane lists what can be had back, with open, save and discard [X-recovery,
F-manual p. 50]. It goes wrong when a recovered copy is mistaken for the file.

**In ours.** Edits survive the death of a document's worker, since the window keeps the commands (`crates/viewer-host/src/kept_edits.rs:1`). They do
not survive the window or a power cut. Closing asks (`crates/viewer-host/src/unsaved.rs:64`).

## Decision

Yes. We have an easier task than the others: what is kept is a short list of commands and no copy of the document.

1. A few seconds after each edit the list is written beside our other state, never beside the document.
2. Opening that document again shows: **Eleven changes from Tuesday were not saved. Put them back / Look first / Throw away**. Put back, they are
   ordinary edits with Undo.
3. If the file was changed meanwhile, that is said, and only looking is offered.
4. A document with a password gets no such list unless the person agrees, since what was typed would lie there open.
5. Saving or throwing away deletes it.

**Beneath the window.** The log's own commands in the encoding they cross the pipe with, a sum of the document's bytes beside them. The host writes;
the renderer has no file system. Nothing is read on the launch path but whether a file of that name is there, after page one.

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** Two rounds.

**In charge.** This ADR for work that was not saved; point 6 of ADR 10842 leads here. *Repair* is the word of ADR 11065 alone.

## Not chosen

- Saving into the document by itself.
- Keeping earlier states of a file: every save here appends, and earlier states can be opened from the file.
