# 9885 — A script past its budget of changes is stopped

Status: accepted, 2026-12-23; the built part is `crates/pdf-script/src/engine/mod.rs` (`Record::push_edit`, `MAX_EDITS`), `outcome.rs` (`Exceeded::Edits`) and `wire.rs` (its tag).
Context: audit finding 3174-H07; ADR 1603 (a run that did not finish changes nothing).

## The question

A run hands back at most 4096 edits. Those past the bound were dropped without a word, so a script that
set a field in a loop left the realm's table and the document in two states: the script read what it
wrote last, and the reader was shown what it wrote 4096th.

## Decision

Two rules.

- **A write of what a field's own last edit wrote replaces that edit.** The same value, selection or
  property of the same widgets, written again with no edit between that could have read the field, leaves
  nothing of the first. A reset, a submission or a recalculation may read every field, so none is
  crossed. A counter run up in a loop is then one edit.
- **A script past the bound is stopped as one past any other budget is**, by name, and none of its edits
  is made. A part of them would leave the form in a state the script never stated.

## Not chosen

Raising the bound: the drop stays silent, further away. Keeping the first 4096 and saying so: the reader
is told, and the form is still half written.

## Consequences

`Exceeded` gains a variant and the worker's wire a tag. Host and worker are built together, so no version
of the wire is kept.
